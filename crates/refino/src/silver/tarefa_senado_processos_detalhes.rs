//! Tarefa Silver para detalhes de processos legislativos do Senado.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use todeolho_nucleo::{
    ArmazenamentoRaw, ContextoDeExecucao, ErroDeIngestao, ResumoDaTarefa, Tarefa, estado_na_raw,
};

use super::{
    publicacao::{ConfiguracaoDePublicacao, publicar_transformacao_sql_com_json_original},
    senado_processos_detalhes::esquema_senado_processos_detalhes,
};
use crate::{SnapshotBronze, executor_sql::ConfiguracaoExecutorSql};

const REGRA: &str = "senado-processo-detalhe-v2";
const SQL: &str = include_str!("../../sql/silver/senado_processos_detalhes.sql");

/// Tarefa para publicar um recurso anual de detalhes de processos do Senado.
pub struct TarefaDeSilverSenadoProcessosDetalhes {
    bronze: Arc<dyn ArmazenamentoRaw>,
    snapshot: Arc<SnapshotBronze>,
    recurso: String,
}

impl TarefaDeSilverSenadoProcessosDetalhes {
    /// Cria a tarefa para um snapshot Bronze de detalhes de processos.
    pub fn nova(
        bronze: Arc<dyn ArmazenamentoRaw>,
        snapshot: Arc<SnapshotBronze>,
        recurso: impl Into<String>,
    ) -> Self {
        Self {
            bronze,
            snapshot,
            recurso: recurso.into(),
        }
    }

    /// Indica se a Silver acompanha o snapshot Bronze e a regra de transformação atuais.
    pub async fn pendente(&self, silver: &dyn ArmazenamentoRaw) -> Result<bool, ErroDeIngestao> {
        let versao =
            super::procedencia::versao_de_entrada(&self.snapshot.manifesto().id_execucao, REGRA);
        Ok(!matches!(
            estado_na_raw(silver, "senado", &self.recurso).await?,
            Some(ref estado)
                if estado.completa && estado.integra && estado.versao.as_deref() == Some(versao.as_str())
        ))
    }
}

#[async_trait]
impl Tarefa for TarefaDeSilverSenadoProcessosDetalhes {
    fn nome(&self) -> &str {
        &self.recurso
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<ResumoDaTarefa, ErroDeIngestao> {
        publicar_senado_processos_detalhes(
            self.bronze.as_ref(),
            contexto.armazenamento.as_ref(),
            &self.snapshot,
            &self.recurso,
            contexto.iniciada_em,
            &contexto.id_execucao,
        )
        .await
    }
}

/// Publica a tabela de processos com campos de origem preservados como JSON.
pub async fn publicar_senado_processos_detalhes(
    bronze: &dyn ArmazenamentoRaw,
    silver: &dyn ArmazenamentoRaw,
    snapshot: &SnapshotBronze,
    recurso: &str,
    iniciada_em: DateTime<Utc>,
    id_execucao: &str,
) -> Result<ResumoDaTarefa, ErroDeIngestao> {
    let Some(ano) = recurso.strip_prefix("processos-detalhes/ano=") else {
        return Err(erro_recurso(recurso));
    };
    if ano.len() != 4 || !ano.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(erro_recurso(recurso));
    }
    ano.parse::<u16>().map_err(|_| erro_recurso(recurso))?;

    publicar_transformacao_sql_com_json_original(
        bronze,
        silver,
        snapshot,
        ConfiguracaoDePublicacao {
            fonte: "senado",
            recurso,
            recurso_destino: None,
            regra: REGRA,
            esquema: Some(esquema_senado_processos_detalhes()),
            iniciada_em,
            id_execucao,
        },
        SQL,
        &ConfiguracaoExecutorSql::default(),
    )
    .await
}

fn erro_recurso(recurso: &str) -> ErroDeIngestao {
    ErroDeIngestao::Manifesto {
        recurso: recurso.to_owned(),
        detalhe: "recurso de processos-detalhes deve conter um ano válido".into(),
    }
}

#[cfg(test)]
mod testes {
    use std::collections::HashMap;

    use arrow::{array::StringArray, record_batch::RecordBatch};
    use async_trait::async_trait;
    use bytes::Bytes;
    use chrono::Utc;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
    use sha2::{Digest, Sha256};
    use todeolho_nucleo::{LocalizacaoRaw, ManifestoRaw, ObjetoRaw, ParteRaw, UltimaVersao};
    use tokio::io::{AsyncRead, AsyncReadExt};

    use super::*;

    #[derive(Default)]
    struct Memoria(std::sync::Mutex<HashMap<String, Vec<u8>>>);

    #[async_trait]
    impl ArmazenamentoRaw for Memoria {
        async fn preparar(&self) -> Result<(), ErroDeIngestao> {
            Ok(())
        }
        async fn gravar(&self, objeto: ObjetoRaw) -> Result<(), ErroDeIngestao> {
            self.0.lock().unwrap().insert(objeto.chave, objeto.conteudo);
            Ok(())
        }
        async fn gravar_fluxo(
            &self,
            chave: &str,
            _: &str,
            fluxo: &mut (dyn AsyncRead + Send + Unpin),
        ) -> Result<(), ErroDeIngestao> {
            let mut bytes = Vec::new();
            fluxo
                .read_to_end(&mut bytes)
                .await
                .map_err(|erro| ErroDeIngestao::Armazenamento {
                    chave: chave.into(),
                    detalhe: erro.to_string(),
                })?;
            self.0.lock().unwrap().insert(chave.into(), bytes);
            Ok(())
        }
        async fn ler(&self, chave: &str) -> Result<Option<Vec<u8>>, ErroDeIngestao> {
            Ok(self.0.lock().unwrap().get(chave).cloned())
        }

        async fn gravar_condicional(
            &self,
            objeto: ObjetoRaw,
            conteudo_vigente: Option<&[u8]>,
        ) -> Result<bool, ErroDeIngestao> {
            let mut objetos = self.0.lock().unwrap();
            if objetos.get(&objeto.chave).map(Vec::as_slice) != conteudo_vigente {
                return Ok(false);
            }
            objetos.insert(objeto.chave, objeto.conteudo);
            Ok(true)
        }
    }

    fn resultado_silver(silver: &Memoria, recurso: &str) -> RecordBatch {
        let objetos = silver.0.lock().unwrap();
        let ponteiro: UltimaVersao =
            serde_json::from_slice(&objetos[&LocalizacaoRaw::ultima_versao("senado", recurso)])
                .unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&objetos[&ponteiro.manifesto]).unwrap();
        let parte = &manifesto.partes[0];
        ParquetRecordBatchReaderBuilder::try_new(Bytes::copy_from_slice(&objetos[&parte.chave]))
            .unwrap()
            .build()
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
    }

    async fn fonte(ids: &[&str]) -> (Memoria, Arc<SnapshotBronze>) {
        let bronze = Memoria::default();
        let inicio = Utc::now();
        let recurso = "processos-detalhes/ano=2024";
        let local = LocalizacaoRaw::nova("senado", recurso, inicio, "bronze-1");
        let ids = ids.iter().copied().map(Some).collect::<Vec<_>>();
        let quantidade = ids.len();
        let lote = RecordBatch::try_from_iter(vec![
            ("id", Arc::new(StringArray::from(ids)) as _),
            (
                "ano",
                Arc::new(StringArray::from(vec![Some("2024"); quantidade])) as _,
            ),
            (
                "despachos",
                Arc::new(StringArray::from(vec![
                    Some(r#"[{"ordem":1}]"#);
                    quantidade
                ])) as _,
            ),
        ])
        .unwrap();
        let mut bytes = Vec::new();
        let mut writer =
            parquet::arrow::ArrowWriter::try_new(&mut bytes, lote.schema(), None).unwrap();
        writer.write(&lote).unwrap();
        writer.close().unwrap();
        let parte = ParteRaw {
            chave: local.parte(1, "parquet"),
            url: "processos-detalhes?ano=2024".into(),
            bytes: bytes.len() as u64,
            sha256: hex::encode(Sha256::digest(&bytes)),
            tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            versao: Some("raw-1".into()),
        };
        let manifesto = ManifestoRaw {
            fonte: "senado".into(),
            recurso: recurso.into(),
            id_execucao: "bronze-1".into(),
            url_inicial: "https://legis.senado.leg.br/dadosabertos/processo?ano=2024".into(),
            iniciada_em: inicio,
            concluida_em: Utc::now(),
            partes: vec![parte.clone()],
        };
        for objeto in [
            ObjetoRaw {
                chave: parte.chave,
                conteudo: bytes,
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            },
            ObjetoRaw {
                chave: local.manifesto(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            },
            ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("senado", recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some("bronze-1".into()),
                    manifesto: local.manifesto(),
                    iniciada_em: Some(inicio),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            },
        ] {
            bronze.gravar(objeto).await.unwrap();
        }
        let snapshot = SnapshotBronze::vigente(&bronze, "senado", recurso)
            .await
            .unwrap()
            .unwrap();
        (bronze, Arc::new(snapshot))
    }

    #[tokio::test]
    async fn publica_e_reaproveita_a_versao_silver() {
        let (bronze, snapshot) = fonte(&["00825"]).await;
        let silver = Memoria::default();
        let recurso = "processos-detalhes/ano=2024";
        let tarefa = TarefaDeSilverSenadoProcessosDetalhes::nova(
            Arc::new(Memoria::default()),
            snapshot.clone(),
            recurso,
        );
        assert!(tarefa.pendente(&silver).await.unwrap());
        let resumo = publicar_senado_processos_detalhes(
            &bronze,
            &silver,
            &snapshot,
            recurso,
            Utc::now(),
            "silver-1",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);
        let publicada = resultado_silver(&silver, recurso);
        let original: serde_json::Value = serde_json::from_str(
            publicada
                .column(2)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
        )
        .unwrap();
        assert_eq!(original["id"], "00825");
        assert_eq!(original["ano"], "2024");
        assert_eq!(original["despachos"][0]["ordem"], 1);
        assert!(!tarefa.pendente(&silver).await.unwrap());
        assert!(
            publicar_senado_processos_detalhes(
                &bronze,
                &silver,
                &snapshot,
                recurso,
                Utc::now(),
                "silver-2",
            )
            .await
            .unwrap()
            .reaproveitada
        );
    }

    #[tokio::test]
    async fn recusa_recurso_sem_ano_anual() {
        let (bronze, snapshot) = fonte(&["P1"]).await;
        assert!(
            publicar_senado_processos_detalhes(
                &bronze,
                &Memoria::default(),
                &snapshot,
                "processos-detalhes/recente",
                Utc::now(),
                "silver-1",
            )
            .await
            .is_err()
        );
    }

    #[tokio::test]
    async fn rejeita_id_duplicado_sem_publicar_ponteiro() {
        let (bronze, snapshot) = fonte(&["P1", "P1"]).await;
        let silver = Memoria::default();
        let recurso = "processos-detalhes/ano=2024";

        assert!(
            publicar_senado_processos_detalhes(
                &bronze,
                &silver,
                &snapshot,
                recurso,
                Utc::now(),
                "silver-duplicado",
            )
            .await
            .is_err()
        );
        assert!(
            silver
                .ler(&LocalizacaoRaw::ultima_versao("senado", recurso))
                .await
                .unwrap()
                .is_none()
        );
    }
}
