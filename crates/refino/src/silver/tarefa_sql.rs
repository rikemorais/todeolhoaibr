//! Adaptador de tarefa Dagron para contratos Silver SQL/DataFusion.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow::datatypes::SchemaRef;
use async_trait::async_trait;
use todeolho_nucleo::{
    ArmazenamentoRaw, ContextoDeExecucao, ErroDeIngestao, ResumoDaTarefa, Tarefa, estado_na_raw,
};

use crate::{
    SnapshotBronze,
    executor_sql::{ConfiguracaoExecutorSql, FiltrosSqlEmendas},
};

use super::publicacao::{ConfiguracaoDePublicacao, publicar_transformacao_sql};

/// Tarefa reutilizável para executar um contrato SQL Silver sobre um snapshot Bronze.
pub struct TarefaDeSilverSql {
    bronze: Arc<dyn ArmazenamentoRaw>,
    snapshot: Arc<SnapshotBronze>,
    fonte: String,
    fonte_bronze: Option<String>,
    recurso: String,
    recurso_destino: Option<String>,
    regra: String,
    sql: &'static str,
    esquema: Option<SchemaRef>,
    executor: ConfiguracaoExecutorSql,
    filtros_emendas: Option<FiltrosSqlEmendas>,
    limites_rejeicao: Option<BTreeMap<String, u64>>,
}

impl TarefaDeSilverSql {
    /// Cria uma tarefa SQL com configuração operacional padrão.
    #[allow(clippy::too_many_arguments)]
    pub fn nova(
        bronze: Arc<dyn ArmazenamentoRaw>,
        snapshot: Arc<SnapshotBronze>,
        fonte: impl Into<String>,
        recurso: impl Into<String>,
        recurso_destino: Option<String>,
        regra: impl Into<String>,
        sql: &'static str,
        esquema: SchemaRef,
    ) -> Self {
        Self {
            bronze,
            snapshot,
            fonte: fonte.into(),
            fonte_bronze: None,
            recurso: recurso.into(),
            recurso_destino,
            regra: regra.into(),
            sql,
            esquema: Some(esquema),
            executor: ConfiguracaoExecutorSql::default(),
            filtros_emendas: None,
            limites_rejeicao: None,
        }
    }

    /// Cria uma tarefa SQL com o schema versionado conhecido para a fonte.
    /// Fontes passthrough sem contrato Arrow registrado inferem o schema da consulta.
    #[allow(clippy::too_many_arguments)]
    pub fn nova_para_contrato(
        bronze: Arc<dyn ArmazenamentoRaw>,
        snapshot: Arc<SnapshotBronze>,
        fonte: impl Into<String>,
        recurso: impl Into<String>,
        recurso_destino: Option<String>,
        regra: impl Into<String>,
        sql: &'static str,
    ) -> Self {
        let fonte = fonte.into();
        let esquema = match fonte.as_str() {
            "ana" => Some(super::ana::esquema_ana()),
            "b3" => Some(super::b3::esquema_b3()),
            "cnpj-empresas" => Some(super::cnpj_empresas::esquema_cnpj_empresas()),
            "cnpj-estabelecimentos" => {
                Some(super::cnpj_estabelecimentos::esquema_cnpj_estabelecimentos())
            }
            "cnpj-simples" => Some(super::cnpj_simples::esquema_cnpj_simples()),
            "cnpj-socios" => Some(super::cnpj_socios::esquema_cnpj_socios()),
            "mapa_empresas" => Some(super::mapa_empresas::esquema_mapa_empresas()),
            "undp" => Some(super::undp::esquema_undp()),
            "world-bank" => Some(super::world_bank::esquema_world_bank()),
            _ => None,
        };
        Self {
            bronze,
            snapshot,
            fonte,
            fonte_bronze: None,
            recurso: recurso.into(),
            recurso_destino,
            regra: regra.into(),
            sql,
            esquema,
            executor: ConfiguracaoExecutorSql::default(),
            filtros_emendas: None,
            limites_rejeicao: None,
        }
    }

    /// Define a fonte Bronze esperada quando a saída usa outra identidade Silver.
    pub fn com_fonte_bronze(mut self, fonte: impl Into<String>) -> Self {
        self.fonte_bronze = Some(fonte.into());
        self
    }

    /// Substitui os limites operacionais desta tarefa.
    pub fn com_executor(mut self, executor: ConfiguracaoExecutorSql) -> Self {
        self.executor = executor;
        self
    }

    /// Define filtros de linha tipados para uma relação de emendas.
    pub fn com_filtros_emendas(mut self, filtros: FiltrosSqlEmendas) -> Self {
        self.filtros_emendas = Some(filtros);
        self
    }

    /// Habilita rejeição recuperável para motivos declarados pelo contrato SQL.
    pub fn com_limites_rejeicao(mut self, limites: BTreeMap<String, u64>) -> Self {
        self.limites_rejeicao = Some(limites);
        self
    }

    /// Indica se a tabela publicada ainda precisa acompanhar o snapshot e a regra.
    pub async fn pendente(&self, silver: &dyn ArmazenamentoRaw) -> Result<bool, ErroDeIngestao> {
        let destino = self.recurso_destino.as_deref().unwrap_or(&self.recurso);
        let versao = super::procedencia::versao_de_entrada(
            &self.snapshot.manifesto().id_execucao,
            &self.regra,
        );
        let atualizada = matches!(
            estado_na_raw(silver, &self.fonte, destino).await?,
            Some(ref estado)
                if estado.completa && estado.integra && estado.versao.as_deref() == Some(versao.as_str())
        );
        if !atualizada {
            return Ok(true);
        }
        if self.limites_rejeicao.is_some() {
            return Ok(
                !super::publicacao::quarentena_disponivel(silver, &self.fonte, destino).await?,
            );
        }
        Ok(false)
    }
}

#[async_trait]
impl Tarefa for TarefaDeSilverSql {
    fn nome(&self) -> &str {
        self.recurso_destino.as_deref().unwrap_or(&self.recurso)
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<ResumoDaTarefa, ErroDeIngestao> {
        let configuracao = ConfiguracaoDePublicacao {
            fonte: &self.fonte,
            recurso: &self.recurso,
            recurso_destino: self.recurso_destino.as_deref(),
            regra: &self.regra,
            esquema: self.esquema.clone(),
            iniciada_em: contexto.iniciada_em,
            id_execucao: &contexto.id_execucao,
        };
        if let Some(limites) = self.limites_rejeicao.as_ref() {
            if self.fonte_bronze.is_some() || self.filtros_emendas.is_some() {
                return Err(ErroDeIngestao::Manifesto {
                    recurso: self.recurso.clone(),
                    detalhe: "rejeição recuperável não pode ser combinada com fonte Bronze alternativa ou filtros de emendas".into(),
                });
            }
            super::publicacao::publicar_transformacao_sql_com_rejeicoes(
                self.bronze.as_ref(),
                contexto.armazenamento.as_ref(),
                &self.snapshot,
                configuracao,
                self.sql,
                &self.executor,
                limites,
            )
            .await
        } else if let Some(fonte_bronze) = self.fonte_bronze.as_deref() {
            super::publicacao::publicar_transformacao_sql_com_fonte_bronze(
                self.bronze.as_ref(),
                contexto.armazenamento.as_ref(),
                &self.snapshot,
                fonte_bronze,
                configuracao,
                self.sql,
                &self.executor,
            )
            .await
        } else if let Some(filtros) = self.filtros_emendas.as_ref() {
            super::publicacao::publicar_transformacao_sql_com_filtros_emendas(
                self.bronze.as_ref(),
                contexto.armazenamento.as_ref(),
                &self.snapshot,
                configuracao,
                self.sql,
                &self.executor,
                filtros,
            )
            .await
        } else {
            publicar_transformacao_sql(
                self.bronze.as_ref(),
                contexto.armazenamento.as_ref(),
                &self.snapshot,
                configuracao,
                self.sql,
                &self.executor,
            )
            .await
        }
    }
}

#[cfg(test)]
mod testes {
    use std::collections::{BTreeMap, HashMap};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use arrow::array::{
        Array, Date32Array, Decimal128Array, Int64Array, StringArray, UInt16Array, UInt32Array,
        UInt64Array,
    };
    use arrow::datatypes::{DataType, Field, Schema};
    use async_trait::async_trait;
    use bytes::Bytes;
    use chrono::{TimeZone, Utc};
    use futures::StreamExt;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
    use sha2::{Digest, Sha256};
    use todeolho_nucleo::{
        ClienteHttp, ContextoDeExecucao, DownloadHttp, ErroDeIngestao, InformacoesDoArquivo,
        LocalizacaoRaw, ManifestoRaw, ObjetoRaw, ParteRaw, RespostaHttp, Tarefa, UltimaVersao,
    };
    use tokio::io::{AsyncRead, AsyncReadExt};
    use tokio::sync::Notify;

    use super::*;
    use crate::{
        SnapshotBronze, Tabela,
        executor_sql::{executar_sql, preparar_snapshot as preparar_entrada_sql},
        silver::tarefa_tse_despesas_candidatos_2016::publicar_tse_despesas_candidatos_2016,
        silver::tarefa_tse_despesas_comites_2014::publicar_tse_despesas_comites_2014,
        silver::tarefa_tse_despesas_contratadas::publicar_tse_despesas_contratadas_2024,
        silver::tarefa_tse_despesas_contratadas_2018::publicar_tse_despesas_contratadas_2018,
        silver::tarefa_tse_despesas_contratadas_2020::publicar_tse_despesas_contratadas_2020,
        silver::tarefa_tse_despesas_contratadas_2022::publicar_tse_despesas_contratadas_2022,
        silver::tarefa_tse_despesas_pagas_2018::publicar_tse_despesas_pagas_2018,
        silver::tarefa_tse_despesas_pagas_2020::publicar_tse_despesas_pagas_2020,
        silver::tarefa_tse_despesas_pagas_2022::publicar_tse_despesas_pagas_2022,
        silver::tarefa_tse_despesas_partidos_2016::publicar_tse_despesas_partidos_2016,
        silver::tarefa_tse_receitas_candidatos::publicar_tse_receitas_candidatos_2024,
        silver::tarefa_tse_receitas_candidatos_2016::publicar_tse_receitas_candidatos_2016,
        silver::tarefa_tse_receitas_candidatos_2018::publicar_tse_receitas_candidatos_2018,
        silver::tarefa_tse_receitas_candidatos_2020::publicar_tse_receitas_candidatos_2020,
        silver::tarefa_tse_receitas_candidatos_2022::publicar_tse_receitas_candidatos_2022,
        silver::tarefa_tse_receitas_comites_2014::publicar_tse_receitas_comites_2014,
        silver::tarefa_tse_receitas_doador_originario::publicar_tse_receitas_doador_originario_2024,
        silver::tarefa_tse_receitas_doador_originario_2018::publicar_tse_receitas_doador_originario_2018,
        silver::tarefa_tse_receitas_doador_originario_2020::publicar_tse_receitas_doador_originario_2020,
        silver::tarefa_tse_receitas_doador_originario_2022::publicar_tse_receitas_doador_originario_2022,
        silver::tarefa_tse_receitas_partidos_2016::publicar_tse_receitas_partidos_2016,
    };

    const FONTE: &str = "teste-sql";
    const RECURSO: &str = "recurso";
    const REGRA: &str = "teste-v1";
    const SQL: &str = "SELECT CAST(a.id AS BIGINT) AS id, CAST(a.valor AS BIGINT) AS valor, a._tdoa_origem_manifesto AS _tdoa_origem_manifesto, a._tdoa_origem_parte AS _tdoa_origem_parte, a._tdoa_origem_ordinal AS _tdoa_origem_ordinal FROM bronze AS a INNER JOIN bronze AS b ON a.id = b.id WHERE CAST(a.valor AS BIGINT) >= 20";
    const SQL_REJEICAO: &str = "SELECT CAST(a.id AS BIGINT) AS id, CAST(a.valor AS BIGINT) AS valor, a._tdoa_origem_manifesto, a._tdoa_origem_parte, a._tdoa_origem_ordinal, a._tdoa_origem_url, CASE WHEN CAST(a.valor AS BIGINT) < 20 THEN 'valor_baixo' ELSE NULL END AS _tdoa_rejeicao_motivo FROM bronze AS a ORDER BY a._tdoa_origem_parte, a._tdoa_origem_ordinal";
    const SQL_CONVERSOES: &str = "SELECT CAST(a.id AS BIGINT) AS id, CAST(a.valor AS BIGINT) AS valor, a._tdoa_origem_manifesto, a._tdoa_origem_parte, a._tdoa_origem_ordinal, a._tdoa_origem_url, CAST(NULL AS VARCHAR) AS _tdoa_rejeicao_motivo, CASE WHEN CAST(a.valor AS BIGINT) = 20 THEN '[\"valor_normalizado\",\"texto_original_preservado\"]' ELSE NULL END AS _tdoa_conversoes_motivos FROM bronze AS a ORDER BY a._tdoa_origem_parte, a._tdoa_origem_ordinal";
    const SQL_COPIAS: &str = "SELECT CAST(a.id AS BIGINT) AS id, CAST(a.valor AS BIGINT) AS valor, a._tdoa_origem_manifesto, a._tdoa_origem_parte, a._tdoa_origem_ordinal, a._tdoa_origem_url, CAST(NULL AS VARCHAR) AS _tdoa_rejeicao_motivo, ROW_NUMBER() OVER (PARTITION BY a.id, a.valor ORDER BY a._tdoa_origem_parte, a._tdoa_origem_ordinal) > 1 AS _tdoa_copia_removida FROM bronze AS a ORDER BY a._tdoa_origem_parte, a._tdoa_origem_ordinal";
    const SQL_CONVERSAO_INVALIDA: &str = "SELECT CAST(a.id AS BIGINT) AS id, CAST(a.valor AS BIGINT) AS valor, a._tdoa_origem_manifesto, a._tdoa_origem_parte, a._tdoa_origem_ordinal, a._tdoa_origem_url, CAST(NULL AS VARCHAR) AS _tdoa_rejeicao_motivo, 'motivo-sem-json' AS _tdoa_conversoes_motivos FROM bronze AS a";

    #[derive(Default)]
    struct Memoria {
        objetos: Mutex<HashMap<String, Vec<u8>>>,
        leituras_de_partes: AtomicUsize,
        bloqueio_upload: Mutex<Option<Arc<ControleUpload>>>,
        falha_upload_quarentena: AtomicBool,
    }

    #[derive(Default)]
    struct ControleUpload {
        iniciou: Notify,
        continuar: Notify,
    }

    #[async_trait]
    impl ArmazenamentoRaw for Memoria {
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
            _: &str,
            fluxo: &mut (dyn AsyncRead + Send + Unpin),
        ) -> Result<(), ErroDeIngestao> {
            if chave.starts_with("_quarentena/")
                && self.falha_upload_quarentena.load(Ordering::Relaxed)
            {
                return Err(ErroDeIngestao::Armazenamento {
                    chave: chave.to_owned(),
                    detalhe: "falha simulada no upload da quarentena".into(),
                });
            }
            let mut conteudo = Vec::new();
            fluxo.read_to_end(&mut conteudo).await.map_err(|erro| {
                ErroDeIngestao::Armazenamento {
                    chave: chave.to_owned(),
                    detalhe: erro.to_string(),
                }
            })?;
            let bloqueio = self.bloqueio_upload.lock().unwrap().clone();
            if let Some(bloqueio) = bloqueio {
                bloqueio.iniciou.notify_one();
                bloqueio.continuar.notified().await;
            }
            self.objetos
                .lock()
                .unwrap()
                .insert(chave.to_owned(), conteudo);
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

        async fn ler_fluxo(
            &self,
            chave: &str,
            escrita: &mut (dyn tokio::io::AsyncWrite + Send + Unpin),
        ) -> Result<bool, ErroDeIngestao> {
            let Some(conteudo) = self.ler(chave).await? else {
                return Ok(false);
            };
            self.leituras_de_partes.fetch_add(1, Ordering::Relaxed);
            tokio::io::AsyncWriteExt::write_all(escrita, &conteudo)
                .await
                .map_err(|erro| ErroDeIngestao::Armazenamento {
                    chave: chave.to_owned(),
                    detalhe: erro.to_string(),
                })?;
            Ok(true)
        }
    }

    struct HttpInerte;

    #[async_trait]
    impl ClienteHttp for HttpInerte {
        async fn obter(&self, _: &str, _: &str) -> Result<RespostaHttp, ErroDeIngestao> {
            unreachable!("a tarefa Silver SQL não acessa HTTP")
        }

        async fn informacoes(&self, _: &str) -> Result<InformacoesDoArquivo, ErroDeIngestao> {
            unreachable!("a tarefa Silver SQL não acessa HTTP")
        }

        async fn baixar(&self, _: &str) -> Result<DownloadHttp, ErroDeIngestao> {
            unreachable!("a tarefa Silver SQL não acessa HTTP")
        }
    }

    fn parquet(linhas: &[(&str, &str)]) -> Vec<u8> {
        let mut tabela = Tabela::nova(["id", "valor"]);
        for (id, valor) in linhas {
            tabela = tabela.com_linha([Some((*id).into()), Some((*valor).into())]);
        }
        tabela.para_parquet().unwrap()
    }

    async fn preparar_snapshot(bronze: &Memoria) -> SnapshotBronze {
        preparar_snapshot_com_versao(
            bronze,
            "bronze-1",
            vec![
                vec![("1", "10"), ("2", "20")],
                vec![("3", "30"), ("4", "40")],
            ],
        )
        .await
    }

    async fn preparar_snapshot_com_versao(
        bronze: &Memoria,
        id_bronze: &str,
        linhas_por_parte: Vec<Vec<(&str, &str)>>,
    ) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap();
        let local = LocalizacaoRaw::nova(FONTE, RECURSO, instante, id_bronze);
        let mut partes = Vec::new();
        for (indice, linhas) in linhas_por_parte.into_iter().enumerate() {
            let conteudo = parquet(&linhas);
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("parte-{indice}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.into()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let obsoleta = parquet(&[("999", "999")]);
        bronze
            .gravar(ObjetoRaw {
                chave: "teste-sql/recurso/execucao-antiga/parte.parquet".into(),
                conteudo: obsoleta,
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            })
            .await
            .unwrap();
        let manifesto = ManifestoRaw {
            fonte: FONTE.into(),
            recurso: RECURSO.into(),
            id_execucao: id_bronze.into(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao(FONTE, RECURSO),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.into()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, FONTE, RECURSO)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_receitas(bronze: &Memoria, ano: u16) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0).unwrap();
        let ano_texto = ano.to_string();
        let recurso = format!("prestacao-contas/ano={ano}");
        let id_bronze = format!("bronze-receitas-{ano}");
        let mut tabela = Tabela::nova([
            "AA_ELEICAO",
            "CD_ELEICAO",
            "SQ_PRESTADOR_CONTAS",
            "SQ_RECEITA",
            "DT_RECEITA",
            "VR_RECEITA",
            "DS_RECEITA",
        ])
        .com_linha([
            Some(ano_texto.clone()),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("-1".into()),
            Some(format!("15/11/{ano}")),
            Some("123,45".into()),
            Some("recurso sem sequência".into()),
        ])
        .com_linha([
            Some(ano_texto.clone()),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("500".into()),
            Some(format!("16/11/{ano}")),
            Some("250,00".into()),
            Some("doação estimável".into()),
        ])
        .com_linha([
            Some(ano_texto.clone()),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("500".into()),
            Some(format!("16/11/{ano}")),
            Some("275,50".into()),
            Some("doação estimável retificada".into()),
        ])
        .com_linha([
            Some(ano_texto.clone()),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("-1".into()),
            Some("-1".into()),
            Some("15,50".into()),
            Some("data não informada".into()),
        ]);
        if ano == 2018 {
            tabela = tabela.com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("500".into()),
                Some(format!("16/11/{ano}")),
                Some("250,00".into()),
                Some("doação estimável".into()),
            ]);
        }
        if ano == 2020 {
            tabela = tabela
                .com_linha([
                    Some(ano_texto.clone()),
                    Some("547".into()),
                    Some("123456789012345".into()),
                    Some("-3".into()),
                    Some(String::new()),
                    Some("20,00".into()),
                    Some("sequência sentinela".into()),
                ])
                .com_linha([
                    Some(ano_texto.clone()),
                    Some("547".into()),
                    Some("123456789012345".into()),
                    Some(String::new()),
                    Some(String::new()),
                    Some("30,00".into()),
                    Some("sequência ausente".into()),
                ]);
        }
        let conteudo = tabela.para_parquet().unwrap();
        let local = LocalizacaoRaw::nova("tse", &recurso, instante, &id_bronze);
        let parte = ParteRaw {
            chave: local.parte(1, "parquet"),
            url: format!("https://dados.tse.jus.br/receitas_candidatos_{ano}_BRASIL.csv"),
            bytes: conteudo.len() as u64,
            sha256: hex::encode(Sha256::digest(&conteudo)),
            tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            versao: Some(id_bronze.clone()),
        };
        bronze
            .gravar(ObjetoRaw {
                chave: parte.chave.clone(),
                conteudo,
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            })
            .await
            .unwrap();
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.clone(),
            id_execucao: id_bronze.clone(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes: vec![parte],
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", &recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.clone()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", &recurso)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_comites_2014(bronze: &Memoria) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 12, 21, 30, 0).unwrap();
        let recurso = "prestacao-contas/ano=2014";
        let id_bronze = "bronze-receitas-comites-2014";
        let colunas = [
            "Cód. Eleição",
            "Sequencial Comite",
            "CNPJ Prestador Conta",
            "UF",
            "Tipo Comite",
            "Data da receita",
            "Valor receita",
            "Tipo receita",
            "Descrição da receita",
        ];
        let linha = |data: &str, valor: &str| {
            [
                "143",
                "12345",
                "12345678000190",
                "AC",
                "Financeiro",
                data,
                valor,
                "Doação",
                "Teste",
            ]
            .map(|v| Some(v.into()))
        };
        let nacional = Tabela::nova(colunas)
            .com_linha(linha("10/10/201412:30:00", "100"))
            .com_linha(linha("10/10/201412:30:00", "100"))
            .com_linha(linha("", ",25"));
        let estadual = Tabela::nova(colunas).com_linha(linha("11/10/201412:30:00", "10"));
        let colunas_despesa = [
            "Cód. Eleição",
            "Sequencial Comite",
            "CNPJ Prestador Conta",
            "UF",
            "Tipo Comite",
            "Data da despesa",
            "Valor despesa",
            "Tipo despesa",
            "Descrição da despesa",
        ];
        let linha_despesa = |data: &str, valor: &str| {
            [
                "143",
                "12345",
                "12345678000190",
                "AC",
                "Financeiro",
                data,
                valor,
                "Serviço",
                "Teste",
            ]
            .map(|v| Some(v.into()))
        };
        let despesa_nacional = Tabela::nova(colunas_despesa)
            .com_linha(linha_despesa("10/10/201412:30:00", "100"))
            .com_linha(linha_despesa("10/10/201412:30:00", "100"))
            .com_linha(linha_despesa("", ",25"));
        let despesa_estadual =
            Tabela::nova(colunas_despesa).com_linha(linha_despesa("11/10/201412:30:00", "10"));
        let local = LocalizacaoRaw::nova("tse", recurso, instante, id_bronze);
        let mut partes = Vec::new();
        for (indice, (nome, tabela)) in [
            ("receitas_comites_2014_brasil.txt", nacional),
            ("receitas_comites_2014_AC.txt", estadual),
            ("despesas_comites_2014_brasil.txt", despesa_nacional),
            ("despesas_comites_2014_AC.txt", despesa_estadual),
        ]
        .into_iter()
        .enumerate()
        {
            let conteudo = tabela.para_parquet().unwrap();
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("https://dados.tse.jus.br/{nome}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.into()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.into(),
            id_execucao: id_bronze.into(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.into()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", recurso)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_datas_2016(bronze: &Memoria) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 12, 12, 0, 0).unwrap();
        let recurso = "prestacao-contas/ano=2016";
        let id_bronze = "bronze-datas-2016";
        let despesa = Tabela::nova([
            "Cód. Eleição",
            "Sequencial Candidato",
            "CPF do candidato",
            "Data da despesa",
            "Valor despesa",
            "Tipo despesa",
            "Descriçao da despesa",
        ])
        .com_linha(
            [
                "220",
                "12345",
                "12345678901",
                "10/10/201612:30:00",
                "100",
                "Serviço",
                "Teste",
            ]
            .map(|v| Some(v.into())),
        )
        .com_linha(
            ["220", "12345", "12345678901", "", "1,5", "Serviço", "Teste"].map(|v| Some(v.into())),
        );
        let receita = Tabela::nova([
            "Cód. Eleição",
            "Sequencial Candidato",
            "CPF do candidato",
            "Data da receita",
            "Valor receita",
            "Tipo receita",
            "Descricao da receita",
        ])
        .com_linha(
            [
                "220",
                "12345",
                "12345678901",
                "11/10/201613:40:00",
                "2,5",
                "Doação",
                "Teste",
            ]
            .map(|v| Some(v.into())),
        )
        .com_linha(
            ["220", "12345", "12345678901", "", "3", "Doação", "Teste"].map(|v| Some(v.into())),
        );
        let receita_partido = Tabela::nova([
            "Cód. Eleição",
            "Sequencial prestador conta",
            "CNPJ Prestador Conta",
            "Data da receita",
            "Valor receita",
            "Tipo receita",
            "Descrição da receita",
        ])
        .com_linha(
            [
                "220",
                "12345",
                "12345678000190",
                "10-OCT-16",
                "4,5",
                "Doação",
                "Teste",
            ]
            .map(|v| Some(v.into())),
        )
        .com_linha(
            ["220", "12345", "12345678000190", "", "5", "Doação", "Teste"].map(|v| Some(v.into())),
        );
        let local = LocalizacaoRaw::nova("tse", recurso, instante, id_bronze);
        let mut partes = Vec::new();
        for (indice, (nome, tabela)) in [
            (
                "despesas_candidatos_prestacao_contas_final_2016_brasil.txt",
                despesa,
            ),
            (
                "receitas_candidatos_prestacao_contas_final_2016_brasil.txt",
                receita,
            ),
            (
                "receitas_partidos_prestacao_contas_final_2016_brasil.txt",
                receita_partido,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let conteudo = tabela.para_parquet().unwrap();
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("https://dados.tse.jus.br/{nome}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.into()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.into(),
            id_execucao: id_bronze.into(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.into()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", recurso)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_despesas_partidos_2016(bronze: &Memoria) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 11, 12, 0, 0).unwrap();
        let recurso = "prestacao-contas/ano=2016";
        let id_bronze = "bronze-despesas-partidos-2016";
        let colunas = [
            "Cód. Eleição",
            "Sequencial do Prestador de conta",
            "CNPJ Prestador Conta",
            "Data da despesa",
            "Valor despesa",
            "Tipo despesa",
            "Descrição da despesa",
        ];
        let linha = |data: &str, valor: &str| {
            [
                Some("220".into()),
                Some("12345".into()),
                Some("12345678000190".into()),
                Some(data.into()),
                Some(valor.into()),
                Some("Serviços".into()),
                Some("Teste histórico".into()),
            ]
        };
        let nacional = Tabela::nova(colunas)
            .com_linha(linha("10-OCT-16", "100"))
            .com_linha(linha("10-OCT-16", "100"))
            .com_linha(linha("", ",25"))
            .com_linha(linha("11-OCT-16", "-1,5"));
        let estadual = Tabela::nova(colunas).com_linha(linha("12-OCT-16", "10,00"));
        let local = LocalizacaoRaw::nova("tse", recurso, instante, id_bronze);
        let mut partes = Vec::new();
        for (indice, (nome, tabela)) in [
            (
                "despesas_partidos_prestacao_contas_final_2016_brasil.txt",
                nacional,
            ),
            (
                "despesas_partidos_prestacao_contas_final_2016_AC.txt",
                estadual,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let conteudo = tabela.para_parquet().unwrap();
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("https://dados.tse.jus.br/{nome}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.into()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.into(),
            id_execucao: id_bronze.into(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.into()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", recurso)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_despesas_contratadas(bronze: &Memoria, ano: u16) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0).unwrap();
        let ano_texto = ano.to_string();
        let recurso = format!("prestacao-contas/ano={ano}");
        let id_bronze = format!("bronze-despesas-contratadas-{ano}");
        let colunas = [
            "AA_ELEICAO",
            "CD_ELEICAO",
            "SQ_PRESTADOR_CONTAS",
            "SQ_DESPESA",
            "DT_DESPESA",
            "DS_DESPESA",
            "VR_DESPESA_CONTRATADA",
        ];
        let nacional = Tabela::nova(colunas)
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("7".into()),
                Some(format!("10/10/{ano}")),
                Some("serviço contratado".into()),
                Some("100,00".into()),
            ])
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("7".into()),
                Some(format!("10/10/{ano}")),
                Some("serviço contratado retificado".into()),
                Some("120,00".into()),
            ])
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("-1".into()),
                Some("-1".into()),
                Some("despesa sem sequência".into()),
                Some("50,25".into()),
            ])
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("-3".into()),
                Some("#NE".into()),
                Some("".into()),
                Some("25,00".into()),
            ]);
        let nacional = if ano == 2020 || ano == 2018 {
            nacional.com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("7".into()),
                Some(format!("10/10/{ano}")),
                Some("serviço contratado".into()),
                Some("100,00".into()),
            ])
        } else {
            nacional
        };
        let estadual = Tabela::nova(colunas).com_linha([
            Some(ano_texto.clone()),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("8".into()),
            Some(format!("11/10/{ano}")),
            Some("parte estadual".into()),
            Some("10,00".into()),
        ]);
        let local = LocalizacaoRaw::nova("tse", &recurso, instante, &id_bronze);
        let mut partes = Vec::new();
        for (indice, (nome, tabela)) in [
            (
                format!("despesas_contratadas_candidatos_{ano}_BRASIL.csv"),
                nacional,
            ),
            (
                format!("despesas_contratadas_candidatos_{ano}_AC.csv"),
                estadual,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let conteudo = tabela.para_parquet().unwrap();
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("https://dados.tse.jus.br/{nome}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.clone()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.clone(),
            id_execucao: id_bronze.clone(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", &recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.clone()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", &recurso)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_despesas_pagas(bronze: &Memoria, ano: u16) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0).unwrap();
        let ano_texto = ano.to_string();
        let recurso = format!("prestacao-contas/ano={ano}");
        let id_bronze = format!("bronze-despesas-pagas-{ano}");
        let colunas = [
            "AA_ELEICAO",
            "CD_ELEICAO",
            "SQ_PRESTADOR_CONTAS",
            "SQ_DESPESA",
            "SQ_PARCELAMENTO_DESPESA",
            "DT_PAGTO_DESPESA",
            "VR_PAGTO_DESPESA",
        ];
        let linha = |pagamento: &str, valor: &str| {
            [
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("200".into()),
                Some(pagamento.into()),
                Some(format!("16/08/{ano}")),
                Some(valor.into()),
            ]
        };
        let nacional = Tabela::nova(colunas)
            .com_linha(linha("1", "125,50"))
            .com_linha(linha("1", "125,50"))
            .com_linha(linha("2", "50,00"));
        let estadual = Tabela::nova(colunas).com_linha([
            Some(ano_texto.clone()),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("201".into()),
            Some("1".into()),
            Some(format!("17/08/{ano}")),
            Some("10,00".into()),
        ]);
        let local = LocalizacaoRaw::nova("tse", &recurso, instante, &id_bronze);
        let mut partes = Vec::new();
        for (indice, (nome, tabela)) in [
            (
                format!("despesas_pagas_candidatos_{ano}_BRASIL.csv"),
                nacional,
            ),
            (format!("despesas_pagas_candidatos_{ano}_AC.csv"), estadual),
        ]
        .into_iter()
        .enumerate()
        {
            let conteudo = tabela.para_parquet().unwrap();
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("https://dados.tse.jus.br/{nome}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.clone()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.clone(),
            id_execucao: id_bronze.clone(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", &recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze.clone()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", &recurso)
            .await
            .unwrap()
            .unwrap()
    }

    async fn preparar_snapshot_receitas_doador_originario(
        bronze: &Memoria,
        ano: u16,
    ) -> SnapshotBronze {
        let instante = Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0).unwrap();
        let ano_texto = ano.to_string();
        let recurso = format!("prestacao-contas/ano={ano}");
        let id_bronze = format!("bronze-receitas-doador-originario-{ano}");
        let colunas = [
            "AA_ELEICAO",
            "CD_ELEICAO",
            "SQ_PRESTADOR_CONTAS",
            "NR_CPF_CNPJ_DOADOR_ORIGINARIO",
            "NM_DOADOR_ORIGINARIO",
            "NM_DOADOR_ORIGINARIO_RFB",
            "TP_DOADOR_ORIGINARIO",
            "CD_CNAE_DOADOR_ORIGINARIO",
            "DS_CNAE_DOADOR_ORIGINARIO",
            "SQ_RECEITA",
            "DT_RECEITA",
            "DS_RECEITA",
            "VR_RECEITA",
        ];
        let mut nacional = Tabela::nova(colunas)
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("00123456789".into()),
                Some("Doadora de teste".into()),
                Some("Doadora de teste RFB".into()),
                Some("FISICA".into()),
                Some("1234567".into()),
                Some("Atividade de teste".into()),
                Some("700".into()),
                Some(format!("10/10/{ano}")),
                Some("doação declarada".into()),
                Some("100,00".into()),
            ])
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("00123456789".into()),
                Some("Doadora de teste retificado".into()),
                Some("Doadora de teste RFB".into()),
                Some("FISICA".into()),
                Some("1234567".into()),
                Some("Atividade de teste".into()),
                Some("700".into()),
                Some(format!("10/10/{ano}")),
                Some("doação retificada".into()),
                Some("125,50".into()),
            ])
            .com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("-1".into()),
                Some("Doador sem identificação".into()),
                Some("#NULO".into()),
                Some("#NE".into()),
                Some("#NULO".into()),
                Some("#NE".into()),
                Some("-1".into()),
                Some("-1".into()),
                Some("".into()),
                Some("25,00".into()),
            ]);
        if ano == 2020 || ano == 2018 {
            nacional = nacional.com_linha([
                Some(ano_texto.clone()),
                Some("547".into()),
                Some("123456789012345".into()),
                Some("00123456789".into()),
                Some("Doadora de teste".into()),
                Some("Doadora de teste RFB".into()),
                Some("FISICA".into()),
                Some("1234567".into()),
                Some("Atividade de teste".into()),
                Some("700".into()),
                Some(format!("10/10/{ano}")),
                Some("doação declarada".into()),
                Some("100,00".into()),
            ]);
        }
        let estadual = Tabela::nova(colunas).com_linha([
            Some(ano_texto),
            Some("547".into()),
            Some("123456789012345".into()),
            Some("00987654321".into()),
            Some("Doador estadual de teste".into()),
            Some("Doador estadual de teste RFB".into()),
            Some("FISICA".into()),
            Some("7654321".into()),
            Some("Outra atividade".into()),
            Some("701".into()),
            Some(format!("11/10/{ano}")),
            Some("parte estadual".into()),
            Some("10,00".into()),
        ]);
        let local = LocalizacaoRaw::nova("tse", &recurso, instante, &id_bronze);
        let mut partes = Vec::new();
        for (indice, (nome, tabela)) in [
            (
                format!("receitas_candidatos_doador_originario_{ano}_BRASIL.csv"),
                nacional,
            ),
            (
                format!("receitas_candidatos_doador_originario_{ano}_AC.csv"),
                estadual,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let conteudo = tabela.para_parquet().unwrap();
            let parte = ParteRaw {
                chave: local.parte(indice + 1, "parquet"),
                url: format!("https://dados.tse.jus.br/{nome}"),
                bytes: conteudo.len() as u64,
                sha256: hex::encode(Sha256::digest(&conteudo)),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: Some(id_bronze.clone()),
            };
            bronze
                .gravar(ObjetoRaw {
                    chave: parte.chave.clone(),
                    conteudo,
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                })
                .await
                .unwrap();
            partes.push(parte);
        }
        let manifesto = ManifestoRaw {
            fonte: "tse".into(),
            recurso: recurso.clone(),
            id_execucao: id_bronze.clone(),
            url_inicial: "fixture".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes,
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao("tse", &recurso),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some(id_bronze),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        SnapshotBronze::vigente(bronze, "tse", &recurso)
            .await
            .unwrap()
            .unwrap()
    }

    fn esquema_saida() -> SchemaRef {
        Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, true),
            Field::new("valor", DataType::Int64, true),
            Field::new("_tdoa_origem_manifesto", DataType::Utf8, false),
            Field::new("_tdoa_origem_parte", DataType::Utf8, false),
            Field::new("_tdoa_origem_ordinal", DataType::UInt64, false),
        ]))
    }

    fn nova_tarefa(
        bronze: Arc<Memoria>,
        snapshot: Arc<SnapshotBronze>,
        regra: &str,
        sql: &'static str,
    ) -> TarefaDeSilverSql {
        TarefaDeSilverSql::nova(
            bronze,
            snapshot,
            FONTE,
            RECURSO,
            None,
            regra,
            sql,
            esquema_saida(),
        )
        .com_executor(ConfiguracaoExecutorSql {
            limite_entrada_bytes: 1_000_000,
            limite_memoria_bytes: 64 * 1024 * 1024,
            limite_spill_bytes: 64 * 1024 * 1024,
            particoes: 1,
            tamanho_lote: 1,
        })
    }

    fn contexto(silver: Arc<Memoria>, id_execucao: &str) -> ContextoDeExecucao {
        ContextoDeExecucao {
            id_execucao: id_execucao.into(),
            iniciada_em: Utc.with_ymd_and_hms(2026, 11, 6, 12, 30, 0).unwrap(),
            armazenamento: silver,
            http: Arc::new(HttpInerte),
            progresso: None,
        }
    }

    #[tokio::test]
    async fn tarefa_sql_filtra_snapshot_preserva_linhagem_publica_e_reaproveita() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let chaves_partes_bronze = snapshot
            .manifesto()
            .partes
            .iter()
            .map(|parte| parte.chave.clone())
            .collect::<Vec<_>>();
        let silver = Arc::new(Memoria::default());
        let tarefa = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL);

        assert_eq!(tarefa.nome(), RECURSO);
        assert!(tarefa.pendente(silver.as_ref()).await.unwrap());
        let resumo = tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-1"))
            .await
            .unwrap();
        assert_eq!(resumo.partes, 1);
        assert!(!tarefa.pendente(silver.as_ref()).await.unwrap());
        let tarefa_com_regra_nova =
            nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), "teste-v2", SQL);
        assert!(
            tarefa_com_regra_nova
                .pendente(silver.as_ref())
                .await
                .unwrap()
        );

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let bytes_manifesto = silver.ler(&ponteiro.manifesto).await.unwrap().unwrap();
        let manifesto_json: serde_json::Value = serde_json::from_slice(&bytes_manifesto).unwrap();
        assert_eq!(manifesto_json["qualidade"]["versao"], 2);
        assert_eq!(
            manifesto_json["qualidade"]["manifesto_bronze"],
            snapshot.chave_manifesto()
        );
        assert_eq!(manifesto_json["qualidade"]["linhas_bronze_preparadas"], 4);
        assert_eq!(manifesto_json["qualidade"]["linhas_saida"], 3);
        assert_eq!(manifesto_json["qualidade"]["linhas_rejeitadas"], 0);
        assert_eq!(
            manifesto_json["qualidade"]["politica_rejeicao"],
            "falha_total"
        );
        let manifesto: ManifestoRaw = serde_json::from_slice(&bytes_manifesto).unwrap();
        assert_eq!(manifesto.partes.len(), 1);
        let bytes_parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(bytes_parquet))
            .unwrap()
            .with_batch_size(1)
            .build()
            .unwrap();
        let mut ids = Vec::new();
        let mut origens = Vec::new();
        let mut ordinais = Vec::new();
        for lote in leitor {
            let lote = lote.unwrap();
            ids.extend(
                lote.column(0)
                    .as_any()
                    .downcast_ref::<Int64Array>()
                    .unwrap()
                    .values()
                    .iter()
                    .copied(),
            );
            origens.extend(
                lote.column(3)
                    .as_any()
                    .downcast_ref::<StringArray>()
                    .unwrap()
                    .iter()
                    .map(|valor| valor.unwrap().to_owned()),
            );
            ordinais.extend(
                lote.column(4)
                    .as_any()
                    .downcast_ref::<UInt64Array>()
                    .unwrap()
                    .values()
                    .iter()
                    .copied(),
            );
        }
        assert_eq!(ids, [2, 3, 4]);
        assert_eq!(
            origens,
            [
                chaves_partes_bronze[0].clone(),
                chaves_partes_bronze[1].clone(),
                chaves_partes_bronze[1].clone()
            ]
        );
        assert_eq!(ordinais, [2, 1, 2]);

        let leituras_antes = bronze.leituras_de_partes.load(Ordering::Relaxed);
        let repetido = tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-2"))
            .await
            .unwrap();
        assert!(repetido.reaproveitada);
        assert_eq!(
            bronze.leituras_de_partes.load(Ordering::Relaxed),
            leituras_antes
        );
    }

    #[tokio::test]
    async fn rejeicao_abaixo_do_limite_publica_diagnostico_sem_dados_da_linha() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let tarefa = nova_tarefa(
            Arc::clone(&bronze),
            Arc::clone(&snapshot),
            REGRA,
            SQL_REJEICAO,
        )
        .com_limites_rejeicao(BTreeMap::from([("valor_baixo".into(), 1)]));

        tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-qualidade"))
            .await
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto: serde_json::Value =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        assert_eq!(manifesto["qualidade"]["linhas_bronze_preparadas"], 4);
        assert_eq!(manifesto["qualidade"]["linhas_saida"], 3);
        assert_eq!(manifesto["qualidade"]["linhas_rejeitadas"], 1);
        assert_eq!(
            manifesto["qualidade"]["rejeicoes_por_motivo"]["valor_baixo"],
            1
        );
        let chave = manifesto["qualidade"]["quarentena"]["chave"]
            .as_str()
            .unwrap();
        let diagnosticos = String::from_utf8(silver.ler(chave).await.unwrap().unwrap()).unwrap();
        let linhas = diagnosticos.lines().collect::<Vec<_>>();
        assert_eq!(linhas.len(), 1);
        let diagnostico: serde_json::Value = serde_json::from_str(linhas[0]).unwrap();
        assert_eq!(diagnostico["motivo"], "valor_baixo");
        assert_eq!(diagnostico["regra"], REGRA);
        assert_eq!(diagnostico["ordinal_bronze"], 1);
        assert_eq!(diagnostico["tabela_bronze"], "parte-0");
        assert!(diagnostico.get("valor").is_none());
        assert!(diagnostico.get("id").is_none());

        let repetido = tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-qualidade-2"))
            .await
            .unwrap();
        assert!(repetido.reaproveitada);
        assert_eq!(
            silver
                .objetos
                .lock()
                .unwrap()
                .keys()
                .filter(|chave| chave.contains("_quarentena/"))
                .count(),
            1
        );
        silver.objetos.lock().unwrap().get_mut(chave).unwrap()[0] ^= 1;
        assert!(tarefa.pendente(silver.as_ref()).await.unwrap());
        let mut contexto_novo = contexto(Arc::clone(&silver), "silver-recuperada");
        contexto_novo.iniciada_em = Utc.with_ymd_and_hms(2026, 11, 6, 13, 0, 0).unwrap();
        let recuperada = tarefa.executar(&contexto_novo).await.unwrap();
        assert!(!recuperada.reaproveitada);
        assert!(!tarefa.pendente(silver.as_ref()).await.unwrap());
        let ponteiro_novo: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto_novo: serde_json::Value =
            serde_json::from_slice(&silver.ler(&ponteiro_novo.manifesto).await.unwrap().unwrap())
                .unwrap();
        let chave_nova = manifesto_novo["qualidade"]["quarentena"]["chave"]
            .as_str()
            .unwrap();
        assert_ne!(chave, chave_nova);
        silver.objetos.lock().unwrap().remove(chave_nova);
        assert!(tarefa.pendente(silver.as_ref()).await.unwrap());
    }

    #[tokio::test]
    async fn rejeicao_acima_do_limite_preserva_ponteiro_anterior() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let anterior = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL);
        anterior
            .executar(&contexto(Arc::clone(&silver), "silver-anterior"))
            .await
            .unwrap();
        let chave_ponteiro = LocalizacaoRaw::ultima_versao(FONTE, RECURSO);
        let ponteiro_anterior = silver.ler(&chave_ponteiro).await.unwrap().unwrap();
        let tarefa = nova_tarefa(bronze, snapshot, "teste-v2", SQL_REJEICAO)
            .com_limites_rejeicao(BTreeMap::from([("valor_baixo".into(), 0)]));

        assert!(
            tarefa
                .executar(&contexto(Arc::clone(&silver), "silver-rejeitada"))
                .await
                .unwrap_err()
                .to_string()
                .contains("excedem o limite")
        );
        assert_eq!(
            silver.ler(&chave_ponteiro).await.unwrap().unwrap(),
            ponteiro_anterior
        );
        assert!(
            !silver
                .objetos
                .lock()
                .unwrap()
                .keys()
                .any(|chave| chave.contains("_quarentena/"))
        );
    }

    #[tokio::test]
    async fn conta_conversoes_opcionais_sem_remover_linhas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let tarefa = nova_tarefa(bronze, snapshot, REGRA, SQL_CONVERSOES)
            .com_limites_rejeicao(BTreeMap::new());

        tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-conversoes"))
            .await
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto: serde_json::Value =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        assert_eq!(manifesto["qualidade"]["linhas_saida"], 4);
        assert_eq!(manifesto["qualidade"]["linhas_rejeitadas"], 0);
        assert!(manifesto["qualidade"]["quarentena"].is_null());
        assert_eq!(
            manifesto["qualidade"]["conversoes_opcionais_por_motivo"]["valor_normalizado"],
            1
        );
        assert_eq!(
            manifesto["qualidade"]["conversoes_opcionais_por_motivo"]["texto_original_preservado"],
            1
        );
        assert!(!tarefa.pendente(silver.as_ref()).await.unwrap());
    }

    #[tokio::test]
    async fn conta_copias_removidas_declaradas_pelo_contrato() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(
            preparar_snapshot_com_versao(
                &bronze,
                "bronze-copias",
                vec![vec![("1", "10"), ("1", "10")], vec![("2", "20")]],
            )
            .await,
        );
        let silver = Arc::new(Memoria::default());
        let tarefa =
            nova_tarefa(bronze, snapshot, REGRA, SQL_COPIAS).com_limites_rejeicao(BTreeMap::new());

        tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-copias"))
            .await
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto: serde_json::Value =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        assert_eq!(manifesto["qualidade"]["linhas_bronze_preparadas"], 3);
        assert_eq!(manifesto["qualidade"]["linhas_saida"], 2);
        assert_eq!(manifesto["qualidade"]["copias_removidas"], 1);
        assert_eq!(manifesto["qualidade"]["linhas_rejeitadas"], 0);
        assert!(!tarefa.pendente(silver.as_ref()).await.unwrap());
    }

    #[tokio::test]
    async fn conversao_opcional_invalida_preserva_ponteiro_anterior() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let tarefa = nova_tarefa(bronze, snapshot, REGRA, SQL_CONVERSAO_INVALIDA)
            .com_limites_rejeicao(BTreeMap::new());

        let erro = tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-invalida"))
            .await
            .unwrap_err();
        assert!(erro.to_string().contains("motivos de conversão inválidos"));
        assert!(
            silver
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn falha_no_upload_da_quarentena_preserva_ponteiro_anterior() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL)
            .executar(&contexto(Arc::clone(&silver), "silver-anterior"))
            .await
            .unwrap();
        let chave_ponteiro = LocalizacaoRaw::ultima_versao(FONTE, RECURSO);
        let ponteiro_anterior = silver.ler(&chave_ponteiro).await.unwrap().unwrap();
        silver
            .falha_upload_quarentena
            .store(true, Ordering::Relaxed);
        let tarefa = nova_tarefa(bronze, snapshot, "teste-v2", SQL_REJEICAO)
            .com_limites_rejeicao(BTreeMap::from([("valor_baixo".into(), 1)]));

        assert!(
            tarefa
                .executar(&contexto(Arc::clone(&silver), "silver-falha-upload"))
                .await
                .unwrap_err()
                .to_string()
                .contains("falha simulada")
        );
        assert_eq!(
            silver.ler(&chave_ponteiro).await.unwrap().unwrap(),
            ponteiro_anterior
        );
    }

    #[tokio::test]
    async fn tarefa_sql_reconcilia_novo_snapshot_sem_alterar_bronze() {
        let bronze = Arc::new(Memoria::default());
        let snapshot_v1 = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let tarefa_v1 = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot_v1), REGRA, SQL);
        tarefa_v1
            .executar(&contexto(Arc::clone(&silver), "silver-v1"))
            .await
            .unwrap();

        let snapshot_v2 = Arc::new(
            preparar_snapshot_com_versao(
                &bronze,
                "bronze-2",
                vec![
                    vec![("1", "11"), ("2", "20")],
                    vec![("3", "30"), ("5", "50")],
                ],
            )
            .await,
        );
        let ponteiro_bronze = bronze
            .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
            .await
            .unwrap()
            .unwrap();
        let manifesto_bronze = snapshot_v2.manifesto().clone();
        let tarefa_v2 = nova_tarefa(Arc::clone(&bronze), snapshot_v2, REGRA, SQL);

        assert!(tarefa_v2.pendente(silver.as_ref()).await.unwrap());
        let mut contexto_v2 = contexto(Arc::clone(&silver), "silver-v2");
        contexto_v2.iniciada_em += chrono::Duration::seconds(1);
        tarefa_v2.executar(&contexto_v2).await.unwrap();
        assert!(!tarefa_v2.pendente(silver.as_ref()).await.unwrap());
        assert_eq!(
            bronze
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .unwrap(),
            ponteiro_bronze
        );

        let ponteiro_silver = silver
            .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
            .await
            .unwrap()
            .unwrap();
        let ponteiro_silver: UltimaVersao = serde_json::from_slice(&ponteiro_silver).unwrap();
        let esperada = crate::silver::procedencia::versao_de_entrada("bronze-2", "teste-v1");
        assert_eq!(ponteiro_silver.versao.as_deref(), Some(esperada.as_str()));
        let manifesto_silver = silver
            .ler(&ponteiro_silver.manifesto)
            .await
            .unwrap()
            .unwrap();
        let manifesto_silver: ManifestoRaw = serde_json::from_slice(&manifesto_silver).unwrap();
        assert_eq!(manifesto_silver.id_execucao, "silver-v2");
        assert_eq!(manifesto_bronze.id_execucao, "bronze-2");
    }

    #[tokio::test]
    async fn tarefa_sql_publica_em_identidade_silver_distinta_da_fonte_bronze() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let bronze_armazenamento: Arc<dyn ArmazenamentoRaw> = bronze.clone();
        let tarefa = TarefaDeSilverSql::nova(
            bronze_armazenamento,
            snapshot,
            "silver-alias",
            RECURSO,
            None,
            REGRA,
            SQL,
            esquema_saida(),
        )
        .com_fonte_bronze(FONTE);

        tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-alias-1"))
            .await
            .unwrap();

        assert!(
            silver
                .ler(&LocalizacaoRaw::ultima_versao("silver-alias", RECURSO))
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            silver
                .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn despesas_contratadas_tse_preserva_variantes_e_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_contratadas(&bronze, 2024).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_contratadas_2024(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-despesas-contratadas",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2024/despesas-contratadas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];

        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        assert_eq!(sequencias.value(0), 7);
        assert_eq!(sequencias.value(1), 7);

        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 2);
        let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        let dia_10 = chrono::NaiveDate::from_ymd_opt(2024, 10, 10)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
        assert_eq!(datas.value(0), dia_10);
        assert_eq!(datas.value(1), dia_10);

        let descricoes = lote
            .column(5)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(descricoes.null_count(), 1);
        assert_eq!(descricoes.value(0), "serviço contratado");
        assert_eq!(descricoes.value(1), "serviço contratado retificado");

        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut valores_centavos = (0..valores.len())
            .map(|indice| valores.value(indice))
            .collect::<Vec<_>>();
        valores_centavos.sort_unstable();
        assert_eq!(valores_centavos, [2_500, 5_025, 10_000, 12_000]);

        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4]);

        let originais = lote
            .column(7)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert!(
            (0..originais.len())
                .any(|i| originais.value(i).contains("serviço contratado retificado"))
        );
    }

    #[tokio::test]
    async fn despesas_comites_2014_preserva_copias_e_separa_parte_estadual() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_comites_2014(&bronze).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_comites_2014(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 12, 22, 0, 0).unwrap(),
            "silver-despesas-comites-2014",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);
        let destino = "prestacao-contas/ano=2014/despesas-comites";
        let ponteiro: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao("tse", destino))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let mut leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .build()
            .unwrap();
        let lote = leitor.next().unwrap().unwrap();
        assert_eq!(lote.num_rows(), 3);
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!((0..3).all(|i| anos.value(i) == 2014));
        let datas = lote
            .column(6)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        let esperado = chrono::NaiveDate::from_ymd_opt(2014, 10, 10)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
        assert_eq!(datas.value(0), esperado);
        assert_eq!(datas.value(1), esperado);
        let valores = lote
            .column(7)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        assert_eq!(
            (0..3).map(|i| valores.value(i)).collect::<Vec<_>>(),
            [10_000, 10_000, 25]
        );
        let ordinais = lote
            .column(13)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        assert_eq!(ordinais.values(), &[1, 2, 3]);
    }

    #[tokio::test]
    async fn receitas_comites_2014_preserva_copias_e_separa_parte_estadual() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_comites_2014(&bronze).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_comites_2014(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 12, 22, 0, 0).unwrap(),
            "silver-receitas-comites-2014",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);
        let destino = "prestacao-contas/ano=2014/receitas-comites";
        let ponteiro: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao("tse", destino))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let mut leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .build()
            .unwrap();
        let lote = leitor.next().unwrap().unwrap();
        assert_eq!(lote.num_rows(), 3);
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!((0..3).all(|i| anos.value(i) == 2014));
        let datas = lote
            .column(6)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        let esperado = chrono::NaiveDate::from_ymd_opt(2014, 10, 10)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
        assert_eq!(datas.value(0), esperado);
        assert_eq!(datas.value(1), esperado);
        let valores = lote
            .column(7)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        assert_eq!(
            (0..3).map(|i| valores.value(i)).collect::<Vec<_>>(),
            [10_000, 10_000, 25]
        );
        let ordinais = lote
            .column(13)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        assert_eq!(ordinais.values(), &[1, 2, 3]);
    }

    #[tokio::test]
    async fn contratos_2016_convertem_datas_historicas_no_datafusion() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_datas_2016(&bronze).await;
        let silver = Arc::new(Memoria::default());
        let instante = Utc.with_ymd_and_hms(2026, 11, 12, 12, 30, 0).unwrap();
        for destino in [
            "despesas-candidatos",
            "receitas-candidatos",
            "receitas-partidos",
        ] {
            let resumo = match destino {
                "despesas-candidatos" => {
                    publicar_tse_despesas_candidatos_2016(
                        bronze.as_ref(),
                        silver.as_ref(),
                        &snapshot,
                        instante,
                        destino,
                    )
                    .await
                }
                "receitas-candidatos" => {
                    publicar_tse_receitas_candidatos_2016(
                        bronze.as_ref(),
                        silver.as_ref(),
                        &snapshot,
                        instante,
                        destino,
                    )
                    .await
                }
                _ => {
                    publicar_tse_receitas_partidos_2016(
                        bronze.as_ref(),
                        silver.as_ref(),
                        &snapshot,
                        instante,
                        destino,
                    )
                    .await
                }
            }
            .unwrap();
            assert_eq!(resumo.partes, 1, "{destino}");
            let recurso = format!("prestacao-contas/ano=2016/{destino}");
            let ponteiro: UltimaVersao = serde_json::from_slice(
                &silver
                    .ler(&LocalizacaoRaw::ultima_versao("tse", &recurso))
                    .await
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            let manifesto: ManifestoRaw =
                serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                    .unwrap();
            let parquet = silver
                .ler(&manifesto.partes[0].chave)
                .await
                .unwrap()
                .unwrap();
            let mut leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
                .unwrap()
                .build()
                .unwrap();
            let lote = leitor.next().unwrap().unwrap();
            assert_eq!(lote.num_rows(), 2, "{destino}");
            let ano = lote
                .column(0)
                .as_any()
                .downcast_ref::<UInt16Array>()
                .unwrap();
            assert_eq!(ano.value(0), 2016, "{destino}");
            let datas = lote
                .column(4)
                .as_any()
                .downcast_ref::<Date32Array>()
                .unwrap();
            assert_eq!(datas.null_count(), 1, "{destino}");
            let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
            let esperado = chrono::NaiveDate::from_ymd_opt(
                2016,
                10,
                if destino == "receitas-candidatos" {
                    11
                } else {
                    10
                },
            )
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
            assert_eq!(datas.value(0), esperado, "{destino}");
        }
    }

    #[tokio::test]
    async fn despesas_partidos_tse_2016_preserva_copias_e_valores_historicos() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_partidos_2016(&bronze).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_partidos_2016(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 11, 12, 30, 0).unwrap(),
            "silver-despesas-partidos-2016",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let ponteiro: UltimaVersao = serde_json::from_slice(
            &silver
                .ler(&LocalizacaoRaw::ultima_versao(
                    "tse",
                    "prestacao-contas/ano=2016/despesas-partidos",
                ))
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];
        let valores = lote
            .column(5)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut centavos = (0..valores.len())
            .map(|i| valores.value(i))
            .collect::<Vec<_>>();
        centavos.sort_unstable();
        assert_eq!(centavos, [-150, 25, 10_000, 10_000]);
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let ordinais = lote
            .column(11)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordem = ordinais.values().to_vec();
        ordem.sort_unstable();
        assert_eq!(ordem, [1, 2, 3, 4]);
    }

    #[tokio::test]
    async fn despesas_contratadas_tse_2018_preserva_copias_exatas_e_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_contratadas(&bronze, 2018).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_contratadas_2018(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-despesas-contratadas-2018",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2018/despesas-contratadas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 5);
        let lote = &lotes[0];

        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2018));
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        assert_eq!(
            (0..sequencias.len())
                .filter(|indice| !sequencias.is_null(*indice) && sequencias.value(*indice) == 7)
                .count(),
            3
        );
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 2);
        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        assert_eq!(valores.null_count(), 0);
        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4, 5]);
    }

    #[tokio::test]
    async fn despesas_contratadas_tse_2020_preserva_copias_exatas_e_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_contratadas(&bronze, 2020).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_contratadas_2020(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-despesas-contratadas-2020",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2020/despesas-contratadas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 5);
        let lote = &lotes[0];

        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2020));
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        assert_eq!(
            (0..sequencias.len())
                .filter(|indice| !sequencias.is_null(*indice) && sequencias.value(*indice) == 7)
                .count(),
            3
        );
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 2);
        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        assert_eq!(valores.null_count(), 0);
        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4, 5]);
    }

    #[tokio::test]
    async fn despesas_contratadas_tse_2022_preserva_repeticoes_e_trata_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_contratadas(&bronze, 2022).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_contratadas_2022(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-despesas-contratadas-2022",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2022/despesas-contratadas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2022));
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        assert_eq!(sequencias.value(0), 7);
        assert_eq!(sequencias.value(1), 7);
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 2);
        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        assert_eq!(valores.null_count(), 0);
        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4]);
    }

    #[tokio::test]
    async fn receitas_doador_originario_tse_preserva_variantes_e_dados_ausentes() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas_doador_originario(&bronze, 2024).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_doador_originario_2024(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-doador-originario",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2024/receitas-doador-originario",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 3);
        let lote = &lotes[0];

        let documentos = lote
            .column(3)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(documentos.null_count(), 1);
        assert_eq!(documentos.value(0), "00123456789");
        assert_eq!(documentos.value(1), "00123456789");
        let nomes = lote
            .column(4)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(nomes.value(0), "Doadora de teste");
        assert_eq!(nomes.value(1), "Doadora de teste retificado");
        for indice in [5, 6, 7, 8, 11] {
            assert_eq!(
                lote.column(indice)
                    .as_any()
                    .downcast_ref::<StringArray>()
                    .unwrap()
                    .null_count(),
                1
            );
        }
        let sequencias = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 1);
        assert_eq!(sequencias.value(0), 700);
        assert_eq!(sequencias.value(1), 700);
        let datas = lote
            .column(10)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        let dia_10 = chrono::NaiveDate::from_ymd_opt(2024, 10, 10)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
        assert_eq!(datas.value(0), dia_10);
        assert_eq!(datas.value(1), dia_10);
        let valores = lote
            .column(12)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut centavos = (0..valores.len())
            .map(|i| valores.value(i))
            .collect::<Vec<_>>();
        centavos.sort_unstable();
        assert_eq!(centavos, [2_500, 10_000, 12_550]);
        let ordinais = lote
            .column(16)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut publicados = ordinais.values().to_vec();
        publicados.sort_unstable();
        assert_eq!(publicados, [1, 2, 3]);
        let originais = lote
            .column(13)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert!(
            (0..originais.len())
                .any(|i| originais.value(i).contains("Doadora de teste retificado"))
        );
    }

    #[tokio::test]
    async fn despesas_pagas_tse_2022_preserva_ocorrencias_e_tipa_campos() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_pagas(&bronze, 2022).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_pagas_2022(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-despesas-pagas-2022",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2022/despesas-pagas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 3);
        let lote = &lotes[0];

        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2022));
        let despesas = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert!(despesas.values().iter().all(|sequencia| *sequencia == 200));
        let pagamentos = lote
            .column(4)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(pagamentos.values(), &[1, 1, 2]);
        let datas = lote
            .column(5)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 0);
        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut valores_centavos = valores.values().to_vec();
        valores_centavos.sort_unstable();
        assert_eq!(valores_centavos, [5_000, 12_550, 12_550]);
        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3]);
    }

    #[tokio::test]
    async fn despesas_pagas_tse_2018_preserva_ocorrencias_e_tipa_campos() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_pagas(&bronze, 2018).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_pagas_2018(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 11, 12, 30, 0).unwrap(),
            "silver-despesas-pagas-2018",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2018/despesas-pagas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 3);
        let lote = &lotes[0];

        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2018));
        let despesas = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert!(despesas.values().iter().all(|sequencia| *sequencia == 200));
        let pagamentos = lote
            .column(4)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(pagamentos.values(), &[1, 1, 2]);
        let datas = lote
            .column(5)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 0);
        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut valores_centavos = valores.values().to_vec();
        valores_centavos.sort_unstable();
        assert_eq!(valores_centavos, [5_000, 12_550, 12_550]);
        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3]);
    }

    #[tokio::test]
    async fn despesas_pagas_tse_2020_preserva_ocorrencias_e_tipa_campos() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_despesas_pagas(&bronze, 2020).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_despesas_pagas_2020(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 11, 12, 30, 0).unwrap(),
            "silver-despesas-pagas-2020",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2020/despesas-pagas",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 3);
        let lote = &lotes[0];

        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2020));
        let despesas = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert!(despesas.values().iter().all(|sequencia| *sequencia == 200));
        let pagamentos = lote
            .column(4)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(pagamentos.values(), &[1, 1, 2]);
        let datas = lote
            .column(5)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 0);
        let valores = lote
            .column(6)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut valores_centavos = valores.values().to_vec();
        valores_centavos.sort_unstable();
        assert_eq!(valores_centavos, [5_000, 12_550, 12_550]);
        let ordinais = lote
            .column(10)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3]);
    }

    #[tokio::test]
    async fn receitas_doador_originario_tse_2022_seleciona_brasil_e_preserva_ocorrencias() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas_doador_originario(&bronze, 2022).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_doador_originario_2022(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-doador-originario-2022",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2022/receitas-doador-originario",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 3);
        let lote = &lotes[0];
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2022));
        let sequencias = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 1);
        assert_eq!(sequencias.value(0), 700);
        assert_eq!(sequencias.value(1), 700);
        let ordinais = lote
            .column(16)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut publicados = ordinais.values().to_vec();
        publicados.sort_unstable();
        assert_eq!(publicados, [1, 2, 3]);
    }

    #[tokio::test]
    async fn receitas_doador_originario_tse_2018_seleciona_brasil_e_preserva_ocorrencias() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas_doador_originario(&bronze, 2018).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_doador_originario_2018(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-doador-originario-2018",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2018/receitas-doador-originario",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2018));
        let sequencias = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 1);
        assert_eq!(sequencias.value(0), 700);
        assert_eq!(sequencias.value(1), 700);
        let ordinais = lote
            .column(16)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut publicados = ordinais.values().to_vec();
        publicados.sort_unstable();
        assert_eq!(publicados, [1, 2, 3, 4]);
        let originais = lote
            .column(13)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(originais.value(0), originais.value(3));
    }

    #[tokio::test]
    async fn receitas_doador_originario_tse_2020_seleciona_brasil_e_preserva_ocorrencias() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas_doador_originario(&bronze, 2020).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_doador_originario_2020(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-doador-originario-2020",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2020/receitas-doador-originario",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2020));
        let sequencias = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 1);
        assert_eq!(sequencias.value(0), 700);
        assert_eq!(sequencias.value(1), 700);
        let ordinais = lote
            .column(16)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut publicados = ordinais.values().to_vec();
        publicados.sort_unstable();
        assert_eq!(publicados, [1, 2, 3, 4]);
        let originais = lote
            .column(13)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(originais.value(0), originais.value(3));
    }

    #[tokio::test]
    async fn receitas_tse_preserva_variantes_e_tipa_sentinelas_e_valores() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas(&bronze, 2024).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_candidatos_2024(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2024/receitas-candidatos",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];
        assert_eq!(lote.num_rows(), 4);
        assert!(
            lote.column(0)
                .as_any()
                .downcast_ref::<UInt16Array>()
                .unwrap()
                .values()
                .iter()
                .all(|ano| *ano == 2024)
        );
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        let mut sequencias_validas = (0..sequencias.len())
            .filter(|indice| !sequencias.is_null(*indice))
            .map(|indice| sequencias.value(indice))
            .collect::<Vec<_>>();
        sequencias_validas.sort_unstable();
        assert_eq!(sequencias_validas, [500, 500]);
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let mut datas_desde_epoch = (0..datas.len())
            .filter(|indice| !datas.is_null(*indice))
            .map(|indice| datas.value(indice))
            .collect::<Vec<_>>();
        datas_desde_epoch.sort_unstable();
        let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        let dia_15 = chrono::NaiveDate::from_ymd_opt(2024, 11, 15)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
        let dia_16 = chrono::NaiveDate::from_ymd_opt(2024, 11, 16)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32;
        assert_eq!(datas_desde_epoch, [dia_15, dia_16, dia_16]);
        let valores = lote
            .column(5)
            .as_any()
            .downcast_ref::<Decimal128Array>()
            .unwrap();
        let mut valores_centavos = (0..valores.len())
            .map(|indice| valores.value(indice))
            .collect::<Vec<_>>();
        valores_centavos.sort_unstable();
        assert_eq!(valores_centavos, [1_550, 12_345, 25_000, 27_550]);
        let ordinais = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4]);
        let originais = lote
            .column(6)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        let conteudo_original = (0..originais.len())
            .map(|indice| originais.value(indice))
            .collect::<Vec<_>>();
        assert!(
            conteudo_original
                .iter()
                .any(|linha| linha.contains("doação estimável retificada"))
        );
    }

    #[tokio::test]
    async fn receitas_candidatos_tse_2022_preserva_repeticoes_e_tipa_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas(&bronze, 2022).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_candidatos_2022(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-2022",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2022/receitas-candidatos",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 4);
        let lote = &lotes[0];
        assert_eq!(lote.num_rows(), 4);
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2022));
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        assert_eq!(sequencias.value(1), 500);
        assert_eq!(sequencias.value(2), 500);
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let ordinais = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4]);
    }

    #[tokio::test]
    async fn receitas_candidatos_tse_2018_preserva_repeticoes_e_tipa_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas(&bronze, 2018).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_candidatos_2018(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-2018",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2018/receitas-candidatos",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 5);
        let lote = &lotes[0];
        assert_eq!(lote.num_rows(), 5);
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2018));
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 2);
        assert_eq!(sequencias.value(1), 500);
        assert_eq!(sequencias.value(2), 500);
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 1);
        let ordinais = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4, 5]);
    }

    #[tokio::test]
    async fn receitas_candidatos_tse_2020_preserva_repeticoes_e_tipa_sentinelas() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot_receitas(&bronze, 2020).await;
        let silver = Arc::new(Memoria::default());
        let resumo = publicar_tse_receitas_candidatos_2020(
            bronze.as_ref(),
            silver.as_ref(),
            &snapshot,
            Utc.with_ymd_and_hms(2026, 11, 10, 12, 30, 0).unwrap(),
            "silver-receitas-2020",
        )
        .await
        .unwrap();
        assert_eq!(resumo.partes, 1);

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(
                "tse",
                "prestacao-contas/ano=2020/receitas-candidatos",
            ))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let parquet = silver
            .ler(&manifesto.partes[0].chave)
            .await
            .unwrap()
            .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(parquet))
            .unwrap()
            .with_batch_size(10)
            .build()
            .unwrap();
        let lotes = leitor.map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(lotes.iter().map(|lote| lote.num_rows()).sum::<usize>(), 6);
        let lote = &lotes[0];
        assert_eq!(lote.num_rows(), 6);
        let anos = lote
            .column(0)
            .as_any()
            .downcast_ref::<UInt16Array>()
            .unwrap();
        assert!(anos.values().iter().all(|ano| *ano == 2020));
        let sequencias = lote
            .column(3)
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap();
        assert_eq!(sequencias.null_count(), 4);
        assert_eq!(sequencias.value(1), 500);
        assert_eq!(sequencias.value(2), 500);
        let datas = lote
            .column(4)
            .as_any()
            .downcast_ref::<Date32Array>()
            .unwrap();
        assert_eq!(datas.null_count(), 3);
        let ordinais = lote
            .column(9)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap();
        let mut ordinais_publicados = ordinais.values().to_vec();
        ordinais_publicados.sort_unstable();
        assert_eq!(ordinais_publicados, [1, 2, 3, 4, 5, 6]);
    }

    #[tokio::test]
    async fn executor_emite_multiplos_batches_sem_materializar_o_resultado() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = preparar_snapshot(&bronze).await;
        let entrada = preparar_entrada_sql(bronze.as_ref(), &snapshot, 1_000_000)
            .await
            .unwrap();
        let spill = entrada.diretorio_execucao().join("spill-teste");
        std::fs::create_dir(&spill).unwrap();
        let mut fluxo = executar_sql(
            entrada.diretorio_bronze(),
            &spill,
            SQL,
            &ConfiguracaoExecutorSql {
                limite_entrada_bytes: 1_000_000,
                limite_memoria_bytes: 64 * 1024 * 1024,
                limite_spill_bytes: 64 * 1024 * 1024,
                particoes: 1,
                tamanho_lote: 1,
            },
        )
        .await
        .unwrap();
        let mut lotes = 0;
        let mut linhas = 0;
        while let Some(lote) = fluxo.next().await {
            lotes += 1;
            linhas += lote.unwrap().num_rows();
        }
        assert!(lotes > 1);
        assert_eq!(linhas, 3);
    }

    #[tokio::test]
    async fn falha_sql_preserva_o_ponteiro_silver_vigente() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let tarefa_valida = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL);
        tarefa_valida
            .executar(&contexto(Arc::clone(&silver), "silver-1"))
            .await
            .unwrap();
        let chave_ponteiro = LocalizacaoRaw::ultima_versao(FONTE, RECURSO);
        let ponteiro_anterior = silver.ler(&chave_ponteiro).await.unwrap().unwrap();

        let tarefa_invalida = nova_tarefa(
            Arc::clone(&bronze),
            snapshot,
            "teste-v2",
            "SELECT coluna_inexistente FROM bronze",
        );
        assert!(
            tarefa_invalida
                .executar(&contexto(Arc::clone(&silver), "silver-2"))
                .await
                .is_err()
        );
        assert_eq!(
            silver.ler(&chave_ponteiro).await.unwrap().unwrap(),
            ponteiro_anterior
        );
    }

    #[tokio::test]
    async fn destino_distingue_tarefas_irmas_no_dag() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let origem = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL);
        let destino = TarefaDeSilverSql::nova(
            bronze,
            snapshot,
            FONTE,
            RECURSO,
            Some("outra-tabela".into()),
            REGRA,
            SQL,
            esquema_saida(),
        );
        assert_eq!(origem.nome(), RECURSO);
        assert_eq!(destino.nome(), "outra-tabela");
    }

    #[tokio::test]
    async fn ponteiro_mais_novo_recusado_nao_informa_publicacao() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let ponteiro = UltimaVersao {
            versao: Some("versao-mais-nova".into()),
            manifesto: "manifesto-mais-novo".into(),
            iniciada_em: Some(Utc.with_ymd_and_hms(2026, 11, 6, 13, 0, 0).unwrap()),
        };
        let chave = LocalizacaoRaw::ultima_versao(FONTE, RECURSO);
        let bytes = serde_json::to_vec(&ponteiro).unwrap();
        silver
            .gravar(ObjetoRaw {
                chave: chave.clone(),
                conteudo: bytes.clone(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        let tarefa = nova_tarefa(bronze, snapshot, REGRA, SQL);
        let erro = tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-antiga"))
            .await
            .unwrap_err();
        assert!(erro.to_string().contains("não foi publicada"));
        assert_eq!(silver.ler(&chave).await.unwrap().unwrap(), bytes);
    }

    #[tokio::test]
    async fn linhas_duplicadas_no_bronze_passam_para_silver_com_linhagem_distinta() {
        let bronze = Arc::new(Memoria::default());
        let instante = Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap();
        let local = LocalizacaoRaw::nova(FONTE, RECURSO, instante, "bronze-dup");
        let conteudo = parquet(&[("5", "50"), ("5", "50"), ("6", "60")]);
        let parte = ParteRaw {
            chave: local.parte(1, "parquet"),
            url: "parte-dup".into(),
            bytes: conteudo.len() as u64,
            sha256: hex::encode(Sha256::digest(&conteudo)),
            tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            versao: Some("bronze-dup".into()),
        };
        bronze
            .gravar(ObjetoRaw {
                chave: parte.chave.clone(),
                conteudo,
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
            })
            .await
            .unwrap();
        let manifesto = ManifestoRaw {
            fonte: FONTE.into(),
            recurso: RECURSO.into(),
            id_execucao: "bronze-dup".into(),
            url_inicial: "fixture-dup".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes: vec![parte],
        };
        let chave_manifesto = local.manifesto();
        bronze
            .gravar(ObjetoRaw {
                chave: chave_manifesto.clone(),
                conteudo: serde_json::to_vec(&manifesto).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        bronze
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao(FONTE, RECURSO),
                conteudo: serde_json::to_vec(&UltimaVersao {
                    versao: Some("bronze-dup".into()),
                    manifesto: chave_manifesto,
                    iniciada_em: Some(instante),
                })
                .unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();
        let snapshot = Arc::new(
            SnapshotBronze::vigente(bronze.as_ref(), FONTE, RECURSO)
                .await
                .unwrap()
                .unwrap(),
        );
        let sql_dup = "SELECT CAST(a.id AS BIGINT) AS id, CAST(a.valor AS BIGINT) AS valor, a._tdoa_origem_manifesto AS _tdoa_origem_manifesto, a._tdoa_origem_parte AS _tdoa_origem_parte, a._tdoa_origem_ordinal AS _tdoa_origem_ordinal FROM bronze AS a";
        let silver = Arc::new(Memoria::default());
        let tarefa = nova_tarefa(Arc::clone(&bronze), snapshot, "dup-v1", sql_dup);
        tarefa
            .executar(&contexto(Arc::clone(&silver), "silver-dup"))
            .await
            .unwrap();

        let bytes_ponteiro = silver
            .ler(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO))
            .await
            .unwrap()
            .unwrap();
        let ponteiro: UltimaVersao = serde_json::from_slice(&bytes_ponteiro).unwrap();
        let manifesto_silver: ManifestoRaw =
            serde_json::from_slice(&silver.ler(&ponteiro.manifesto).await.unwrap().unwrap())
                .unwrap();
        let leitor = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(
            silver
                .ler(&manifesto_silver.partes[0].chave)
                .await
                .unwrap()
                .unwrap(),
        ))
        .unwrap()
        .build()
        .unwrap();
        let mut ordinais = Vec::new();
        for lote in leitor {
            let lote = lote.unwrap();
            ordinais.extend(
                lote.column(4)
                    .as_any()
                    .downcast_ref::<UInt64Array>()
                    .unwrap()
                    .values()
                    .iter()
                    .copied(),
            );
        }
        assert_eq!(
            ordinais,
            [1, 2, 3],
            "duplicatas Bronze preservam ordinais distintos"
        );
    }

    #[tokio::test]
    async fn race_bronze_silver_rejeita_publicacao_quando_ponteiro_bronze_muda() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());

        let controle = Arc::new(ControleUpload::default());
        *silver.bloqueio_upload.lock().unwrap() = Some(Arc::clone(&controle));

        let tarefa = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL);
        let bronze_clone = Arc::clone(&bronze);
        let execucao =
            tokio::spawn(async move { tarefa.executar(&contexto(silver, "silver-race")).await });

        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            controle.iniciou.notified(),
        )
        .await
        .expect("a tarefa deveria chegar ao upload do Parquet");

        let instante_novo = Utc.with_ymd_and_hms(2026, 11, 7, 0, 0, 0).unwrap();
        let novo_ponteiro = UltimaVersao {
            versao: Some("bronze-2".into()),
            manifesto: "manifesto-novo".into(),
            iniciada_em: Some(instante_novo),
        };
        bronze_clone
            .gravar(ObjetoRaw {
                chave: LocalizacaoRaw::ultima_versao(FONTE, RECURSO),
                conteudo: serde_json::to_vec(&novo_ponteiro).unwrap(),
                tipo_de_conteudo: "application/json".into(),
            })
            .await
            .unwrap();

        controle.continuar.notify_one();
        let resultado = execucao.await.unwrap();
        assert!(
            resultado.is_err(),
            "Silver deve falhar quando o ponteiro Bronze mudou durante a transformação"
        );
    }

    #[tokio::test]
    async fn cancelamento_durante_upload_preserva_o_ponteiro_silver_vigente() {
        let bronze = Arc::new(Memoria::default());
        let snapshot = Arc::new(preparar_snapshot(&bronze).await);
        let silver = Arc::new(Memoria::default());
        let tarefa_valida = nova_tarefa(Arc::clone(&bronze), Arc::clone(&snapshot), REGRA, SQL);
        tarefa_valida
            .executar(&contexto(Arc::clone(&silver), "silver-1"))
            .await
            .unwrap();
        let chave_ponteiro = LocalizacaoRaw::ultima_versao(FONTE, RECURSO);
        let ponteiro_anterior = silver.ler(&chave_ponteiro).await.unwrap().unwrap();

        let controle = Arc::new(ControleUpload::default());
        *silver.bloqueio_upload.lock().unwrap() = Some(Arc::clone(&controle));
        let tarefa_reprocessamento = nova_tarefa(Arc::clone(&bronze), snapshot, "teste-v2", SQL);
        let silver_execucao = Arc::clone(&silver);
        let execucao = tokio::spawn(async move {
            tarefa_reprocessamento
                .executar(&contexto(silver_execucao, "silver-2"))
                .await
        });
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            controle.iniciou.notified(),
        )
        .await
        .expect("a tarefa deveria chegar ao upload do Parquet");
        execucao.abort();
        assert!(execucao.await.unwrap_err().is_cancelled());
        assert_eq!(
            silver.ler(&chave_ponteiro).await.unwrap().unwrap(),
            ponteiro_anterior
        );
    }

    #[test]
    fn nenhum_sql_silver_orfao_nem_contrato_sem_consulta() {
        let dir_sql = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sql/silver");
        let dir_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/silver");

        let sqls_no_disco: std::collections::BTreeSet<String> = std::fs::read_dir(&dir_sql)
            .unwrap()
            .filter_map(|e| {
                let nome = e.ok()?.file_name().to_str()?.to_owned();
                nome.ends_with(".sql").then_some(nome)
            })
            .collect();

        let mut sqls_referenciados = std::collections::BTreeSet::new();
        for entrada in std::fs::read_dir(&dir_src).unwrap() {
            let caminho = entrada.unwrap().path();
            if caminho.extension().is_some_and(|ext| ext == "rs") {
                let conteudo = std::fs::read_to_string(&caminho).unwrap();
                for linha in conteudo.lines() {
                    let padrao = "include_str!(\"../../sql/silver/";
                    if let Some(pos) = linha.find(padrao) {
                        let resto = &linha[pos + padrao.len()..];
                        if let Some(fim) = resto.find('"') {
                            sqls_referenciados.insert(resto[..fim].to_owned());
                        }
                    }
                }
            }
        }

        let orfaos: Vec<_> = sqls_no_disco.difference(&sqls_referenciados).collect();
        assert!(
            orfaos.is_empty(),
            "SQLs no disco sem include_str! correspondente: {orfaos:?}"
        );

        let fantasmas: Vec<_> = sqls_referenciados.difference(&sqls_no_disco).collect();
        assert!(
            fantasmas.is_empty(),
            "include_str! referencia SQLs inexistentes: {fantasmas:?}"
        );
    }
}
