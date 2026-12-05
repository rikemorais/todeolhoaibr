use std::sync::Arc;

use async_trait::async_trait;
use todeolho_nucleo::{
    ArmazenamentoRaw, ContextoDeExecucao, ErroDeIngestao, ResumoDaTarefa, Tarefa, estado_na_raw,
};

use super::ipeadata::esquema_ipeadata;
use super::publicacao::{ConfiguracaoDePublicacao, publicar_transformacao_sql_com_fonte_bronze};
use crate::{SnapshotBronze, executor_sql::ConfiguracaoExecutorSql};

const REGRA: &str = "seguranca-aviol-observacao-v2";
const SQL: &str = include_str!("../../sql/silver/seguranca_atlas_violencia.sql");

/// Publica séries do Atlas da Violência (Ipea) a partir de snapshots Bronze.
pub struct TarefaDeSilverSegurancaAviol {
    bronze: Arc<dyn ArmazenamentoRaw>,
    snapshot: Arc<SnapshotBronze>,
    recurso: String,
}

impl TarefaDeSilverSegurancaAviol {
    /// Cria a tarefa para o recurso do Atlas da Violência indicado.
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

    /// Informa se o snapshot ainda precisa ser publicado na camada Silver.
    pub async fn pendente(&self, silver: &dyn ArmazenamentoRaw) -> Result<bool, ErroDeIngestao> {
        let versao =
            super::procedencia::versao_de_entrada(&self.snapshot.manifesto().id_execucao, REGRA);
        Ok(!matches!(
            estado_na_raw(silver, "seguranca-aviol", &self.recurso).await?,
            Some(ref estado) if estado.completa && estado.integra && estado.versao.as_deref() == Some(versao.as_str())
        ))
    }
}

#[async_trait]
impl Tarefa for TarefaDeSilverSegurancaAviol {
    fn nome(&self) -> &str {
        &self.recurso
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<ResumoDaTarefa, ErroDeIngestao> {
        publicar_transformacao_sql_com_fonte_bronze(
            self.bronze.as_ref(),
            contexto.armazenamento.as_ref(),
            &self.snapshot,
            "seguranca",
            ConfiguracaoDePublicacao {
                fonte: "seguranca-aviol",
                recurso: &self.recurso,
                recurso_destino: None,
                regra: REGRA,
                esquema: Some(esquema_ipeadata()),
                iniciada_em: contexto.iniciada_em,
                id_execucao: &contexto.id_execucao,
            },
            SQL,
            &ConfiguracaoExecutorSql::default(),
        )
        .await
    }
}

#[cfg(test)]
mod testes {
    use std::collections::HashMap;

    use arrow::array::StringArray;
    use arrow::record_batch::RecordBatch;
    use async_trait::async_trait;
    use chrono::Utc;
    use sha2::{Digest, Sha256};
    use todeolho_nucleo::{
        ErroDeIngestao, LocalizacaoRaw, ManifestoRaw, ObjetoRaw, ParteRaw, UltimaVersao,
    };
    use tokio::io::{AsyncRead, AsyncReadExt};

    use super::*;
    use crate::silver::publicacao::publicar_transformacao_sql;

    const TIPO_PARQUET: &str = "application/vnd.apache.parquet";

    #[derive(Default)]
    struct ArmazenamentoEmMemoria {
        objetos: std::sync::Mutex<HashMap<String, Vec<u8>>>,
    }

    #[async_trait]
    impl ArmazenamentoRaw for ArmazenamentoEmMemoria {
        async fn preparar(&self) -> Result<(), ErroDeIngestao> {
            Ok(())
        }

        async fn gravar(&self, objeto: ObjetoRaw) -> Result<(), ErroDeIngestao> {
            self.objetos
                .lock()
                .unwrap()
                .insert(objeto.chave, objeto.conteudo);
            Ok(())
        }

        async fn gravar_fluxo(
            &self,
            chave: &str,
            _tipo_de_conteudo: &str,
            fluxo: &mut (dyn AsyncRead + Send + Unpin),
        ) -> Result<(), ErroDeIngestao> {
            let mut conteudo = Vec::new();
            fluxo.read_to_end(&mut conteudo).await.map_err(|erro| {
                ErroDeIngestao::Armazenamento {
                    chave: chave.into(),
                    detalhe: erro.to_string(),
                }
            })?;
            self.objetos.lock().unwrap().insert(chave.into(), conteudo);
            Ok(())
        }

        async fn ler(&self, chave: &str) -> Result<Option<Vec<u8>>, ErroDeIngestao> {
            Ok(self.objetos.lock().unwrap().get(chave).cloned())
        }

        async fn gravar_condicional(
            &self,
            objeto: ObjetoRaw,
            conteudo_vigente: Option<&[u8]>,
        ) -> Result<bool, ErroDeIngestao> {
            let mut objetos = self.objetos.lock().unwrap();
            if objetos.get(&objeto.chave).map(Vec::as_slice) != conteudo_vigente {
                return Ok(false);
            }
            objetos.insert(objeto.chave, objeto.conteudo);
            Ok(true)
        }
    }

    fn fixture_seguranca_aviol() -> Vec<u8> {
        let lote = RecordBatch::try_from_iter(vec![
            (
                "SERCODIGO",
                Arc::new(StringArray::from(vec!["AVIOL12_THOMIC", "AVIOL12_THOMIC"])) as _,
            ),
            (
                "TERCODIGO",
                Arc::new(StringArray::from(vec!["0", "1100015"])) as _,
            ),
            (
                "VALDATA",
                Arc::new(StringArray::from(vec![
                    "2020-01-01T00:00:00-03:00",
                    "2020-01-01T00:00:00-03:00",
                ])) as _,
            ),
            (
                "NIVNOME",
                Arc::new(StringArray::from(vec!["Brasil", "Municípios"])) as _,
            ),
            (
                "VALVALOR",
                Arc::new(StringArray::from(vec!["23.6", "15.2"])) as _,
            ),
        ])
        .unwrap();
        let mut bytes = Vec::new();
        let mut writer =
            parquet::arrow::ArrowWriter::try_new(&mut bytes, lote.schema(), None).unwrap();
        writer.write(&lote).unwrap();
        writer.close().unwrap();
        bytes
    }

    async fn snapshot_seguranca_aviol(bronze: &ArmazenamentoEmMemoria) -> SnapshotBronze {
        let recurso = "atlas-violencia/taxa-homicidios";
        let iniciada_em = Utc::now();
        let local = LocalizacaoRaw::nova("seguranca-aviol", recurso, iniciada_em, "bronze-1");
        let bytes = fixture_seguranca_aviol();
        let parte = ParteRaw {
            chave: local.parte(1, "parquet"),
            url: "https://www.ipeadata.gov.br/api/odata4/Metadados('AVIOL12_THOMIC')/Valores"
                .into(),
            bytes: bytes.len() as u64,
            sha256: hex::encode(Sha256::digest(&bytes)),
            tipo_de_conteudo: TIPO_PARQUET.into(),
            versao: Some("raw-1".into()),
        };
        let manifesto = ManifestoRaw {
            fonte: "seguranca-aviol".into(),
            recurso: recurso.into(),
            id_execucao: "bronze-1".into(),
            url_inicial: parte.url.clone(),
            iniciada_em,
            concluida_em: Utc::now(),
            partes: vec![parte.clone()],
        };
        bronze
            .gravar(ObjetoRaw {
                chave: parte.chave,
                conteudo: bytes,
                tipo_de_conteudo: TIPO_PARQUET.into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: local.manifesto(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("seguranca-aviol", recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some("bronze-1".into()),
                    manifesto: local.manifesto(),
                    iniciada_em: Some(iniciada_em),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "seguranca-aviol", recurso)
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    async fn publica_serie_e_reaproveita() {
        let bronze = ArmazenamentoEmMemoria::default();
        let silver = ArmazenamentoEmMemoria::default();
        let snapshot = Arc::new(snapshot_seguranca_aviol(&bronze).await);

        let tarefa = TarefaDeSilverSegurancaAviol::nova(
            Arc::new(ArmazenamentoEmMemoria::default()),
            Arc::clone(&snapshot),
            "atlas-violencia/taxa-homicidios",
        );
        assert!(tarefa.pendente(&silver).await.unwrap());

        let primeiro = publicar_transformacao_sql(
            &bronze,
            &silver,
            &snapshot,
            ConfiguracaoDePublicacao {
                fonte: "seguranca-aviol",
                recurso: "atlas-violencia/taxa-homicidios",
                recurso_destino: None,
                regra: REGRA,
                esquema: Some(esquema_ipeadata()),
                iniciada_em: Utc::now(),
                id_execucao: "silver-1",
            },
            SQL,
            &ConfiguracaoExecutorSql::default(),
        )
        .await
        .unwrap();
        assert_eq!(primeiro.partes, 1);
        assert!(!tarefa.pendente(&silver).await.unwrap());

        let repetido = publicar_transformacao_sql(
            &bronze,
            &silver,
            &snapshot,
            ConfiguracaoDePublicacao {
                fonte: "seguranca-aviol",
                recurso: "atlas-violencia/taxa-homicidios",
                recurso_destino: None,
                regra: REGRA,
                esquema: Some(esquema_ipeadata()),
                iniciada_em: Utc::now(),
                id_execucao: "silver-2",
            },
            SQL,
            &ConfiguracaoExecutorSql::default(),
        )
        .await
        .unwrap();
        assert!(repetido.reaproveitada);
    }
}
