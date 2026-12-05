//! Tarefa reutilizável para contratos Gold SQL sobre tabelas silver publicadas.

use std::io::Read;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use futures::StreamExt;
use sha2::{Digest, Sha256};
use todeolho_nucleo::{
    ArmazenamentoRaw, ContextoDeExecucao, ErroDeIngestao, LocalizacaoRaw, ManifestoRaw, ObjetoRaw,
    ParteRaw, ResumoDaTarefa, Tarefa, UltimaVersao, bloquear_publicacao, estado_na_raw,
    publicar_ponteiro_sob_guarda,
};

use crate::EscritorParquetTipado;
use crate::executor_sql::ConfiguracaoExecutorSql;

use super::executor::{TabelaSilver, executar_sql_gold};

const TIPO_PARQUET: &str = "application/vnd.apache.parquet";

/// Função que resolve os Parquets de cada tabela silver de entrada.
///
/// Recebe o armazenamento silver e retorna a lista de tabelas com seus arquivos,
/// além de um identificador de versão combinado (hash dos manifestos silver de entrada).
pub type ResolvedorSilver = Box<
    dyn Fn(
            &dyn ArmazenamentoRaw,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<(Vec<TabelaSilver>, String), ErroDeIngestao>,
                    > + Send
                    + '_,
            >,
        > + Send
        + Sync,
>;

/// Tarefa Gold que executa SQL sobre tabelas silver e publica no bucket gold.
pub struct TarefaDeGoldSql {
    silver: Arc<dyn ArmazenamentoRaw>,
    fonte_gold: String,
    recurso_gold: String,
    regra: String,
    sql: &'static str,
    executor: ConfiguracaoExecutorSql,
    resolvedor: ResolvedorSilver,
}

impl TarefaDeGoldSql {
    /// Cria uma tarefa Gold.
    pub fn nova(
        silver: Arc<dyn ArmazenamentoRaw>,
        fonte_gold: impl Into<String>,
        recurso_gold: impl Into<String>,
        regra: impl Into<String>,
        sql: &'static str,
        resolvedor: ResolvedorSilver,
    ) -> Self {
        Self {
            silver,
            fonte_gold: fonte_gold.into(),
            recurso_gold: recurso_gold.into(),
            regra: regra.into(),
            sql,
            executor: ConfiguracaoExecutorSql::default(),
            resolvedor,
        }
    }

    /// Substitui os limites operacionais desta tarefa.
    pub fn com_executor(mut self, executor: ConfiguracaoExecutorSql) -> Self {
        self.executor = executor;
        self
    }

    /// Verifica se a view gold precisa ser recalculada.
    pub async fn pendente(&self, gold: &dyn ArmazenamentoRaw) -> Result<bool, ErroDeIngestao> {
        let (_, versao_silver) = (self.resolvedor)(self.silver.as_ref()).await?;
        let versao_gold = versao_gold(&versao_silver, &self.regra);
        let atualizada = matches!(
            estado_na_raw(gold, &self.fonte_gold, &self.recurso_gold).await?,
            Some(ref estado)
                if estado.completa && estado.integra && estado.versao.as_deref() == Some(versao_gold.as_str())
        );
        Ok(!atualizada)
    }
}

fn erro_manifesto(recurso: &str, detalhe: impl std::fmt::Display) -> ErroDeIngestao {
    ErroDeIngestao::Manifesto {
        recurso: recurso.into(),
        detalhe: detalhe.to_string(),
    }
}

#[async_trait]
impl Tarefa for TarefaDeGoldSql {
    fn nome(&self) -> &str {
        &self.recurso_gold
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<ResumoDaTarefa, ErroDeIngestao> {
        let (tabelas, versao_silver) = (self.resolvedor)(self.silver.as_ref()).await?;
        let versao_gold = versao_gold(&versao_silver, &self.regra);

        let gold = contexto.armazenamento.as_ref();
        if let Some(estado) = estado_na_raw(gold, &self.fonte_gold, &self.recurso_gold).await?
            && estado.completa
            && estado.integra
            && estado.versao.as_deref() == Some(versao_gold.as_str())
        {
            return Ok(ResumoDaTarefa {
                reaproveitada: true,
                ..ResumoDaTarefa::default()
            });
        }

        let temporario = tempfile::Builder::new()
            .prefix("todeolho-gold-")
            .tempdir()
            .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;
        let diretorio_spill = temporario.path().join("spill");
        std::fs::create_dir(&diretorio_spill).map_err(|e| erro_manifesto(&self.recurso_gold, e))?;

        let mut fluxo = executar_sql_gold(&tabelas, &diretorio_spill, self.sql, &self.executor)
            .await
            .map_err(|e| {
                erro_manifesto(
                    &self.recurso_gold,
                    format!("falha ao planejar contrato Gold: {e}"),
                )
            })?;

        let esquema = fluxo.schema();
        let arquivo = tempfile::Builder::new()
            .prefix("todeolho-gold-")
            .suffix(".parquet")
            .tempfile_in(temporario.path())
            .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;
        let mut escritor = EscritorParquetTipado::novo_em(
            arquivo
                .reopen()
                .map_err(|e| erro_manifesto(&self.recurso_gold, e))?,
            esquema,
        )
        .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;

        let mut linhas_saida = 0u64;
        while let Some(lote) = fluxo.next().await {
            let lote = lote.map_err(|e| {
                erro_manifesto(&self.recurso_gold, format!("falha na execução Gold: {e}"))
            })?;
            linhas_saida += lote.num_rows() as u64;
            escritor
                .escrever_lote(&lote)
                .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;
        }
        drop(fluxo);
        escritor
            .fechar()
            .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;

        if linhas_saida == 0 {
            return Ok(ResumoDaTarefa::default());
        }

        let bytes = arquivo
            .as_file()
            .metadata()
            .map_err(|e| erro_manifesto(&self.recurso_gold, e))?
            .len();
        let mut hash = Sha256::new();
        let mut leitura = arquivo
            .reopen()
            .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;
        let mut bloco = [0u8; 64 * 1024];
        loop {
            let lidos = leitura
                .read(&mut bloco)
                .map_err(|e| erro_manifesto(&self.recurso_gold, e))?;
            if lidos == 0 {
                break;
            }
            hash.update(&bloco[..lidos]);
        }

        let local = LocalizacaoRaw::nova(
            &self.fonte_gold,
            &self.recurso_gold,
            contexto.iniciada_em,
            &contexto.id_execucao,
        );
        let chave = local.parte(1, "parquet");
        let mut fluxo_upload = tokio::fs::File::from_std(
            arquivo
                .reopen()
                .map_err(|e| erro_manifesto(&self.recurso_gold, e))?,
        );
        gold.gravar_fluxo(&chave, TIPO_PARQUET, &mut fluxo_upload)
            .await?;

        let guarda = bloquear_publicacao(&self.fonte_gold, &self.recurso_gold).await;
        let manifesto = ManifestoRaw {
            fonte: self.fonte_gold.clone(),
            recurso: self.recurso_gold.clone(),
            id_execucao: contexto.id_execucao.clone(),
            url_inicial: format!("silver/{}", self.recurso_gold),
            iniciada_em: contexto.iniciada_em,
            concluida_em: Utc::now(),
            partes: vec![ParteRaw {
                chave,
                url: self.recurso_gold.clone(),
                bytes,
                sha256: hex::encode(hash.finalize()),
                tipo_de_conteudo: TIPO_PARQUET.into(),
                versao: Some(versao_gold.clone()),
            }],
        };
        let mut manifesto_json =
            serde_json::to_value(&manifesto).map_err(|e| erro_manifesto(&self.recurso_gold, e))?;
        manifesto_json["qualidade"] = serde_json::json!({
            "versao": 1,
            "camada": "gold",
            "regra": self.regra,
            "versao_silver_entrada": versao_silver,
            "linhas_saida": linhas_saida,
        });
        gold.gravar(ObjetoRaw {
            chave: local.manifesto(),
            conteudo: serde_json::to_vec_pretty(&manifesto_json)
                .map_err(|e| erro_manifesto(&self.recurso_gold, e))?,
            tipo_de_conteudo: "application/json".into(),
        })
        .await?;
        publicar_ponteiro_sob_guarda(
            gold,
            &self.fonte_gold,
            &self.recurso_gold,
            &UltimaVersao {
                versao: Some(versao_gold),
                manifesto: local.manifesto(),
                iniciada_em: Some(contexto.iniciada_em),
            },
            &guarda,
        )
        .await?;

        Ok(ResumoDaTarefa {
            partes: 1,
            bytes,
            ..ResumoDaTarefa::default()
        })
    }
}

/// Chave de procedência de uma view gold: herda a do Silver e acrescenta a regra.
///
/// Herdar a chave do Silver é o que faz o gold acompanhar mudanças do motor SQL
/// sem precisar repetir a lógica aqui.
fn versao_gold(versao_silver: &str, regra: &str) -> String {
    format!("{versao_silver}|regra={regra}")
}

#[cfg(test)]
mod testes {
    use super::versao_gold;

    #[test]
    fn chave_gold_herda_a_do_silver() {
        let silver = "bronze-2|motor=datafusion-56.0.0+0123456789abcdef|regra=silver-v1";
        let chave = versao_gold(silver, "gold-v1");
        assert!(chave.starts_with(silver));
        assert!(chave.ends_with("|regra=gold-v1"));
    }

    #[test]
    fn regra_diferente_muda_a_chave_gold() {
        let silver = "bronze-2|motor=datafusion-56.0.0+0123456789abcdef|regra=silver-v1";
        assert_ne!(
            versao_gold(silver, "gold-v1"),
            versao_gold(silver, "gold-v2")
        );
    }
}
