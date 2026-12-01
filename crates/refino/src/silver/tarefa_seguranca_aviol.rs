use std::sync::Arc;

use async_trait::async_trait;
use todeolho_nucleo::{
    ArmazenamentoRaw, ContextoDeExecucao, ErroDeIngestao, ResumoDaTarefa, Tarefa, estado_na_raw,
};

use super::ipeadata::esquema_ipeadata;
use super::publicacao::{ConfiguracaoDePublicacao, publicar_transformacao_sql};
use crate::{SnapshotBronze, executor_sql::ConfiguracaoExecutorSql};

const REGRA: &str = "seguranca-aviol-observacao-v1";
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
        let versao = format!("{}|regra={REGRA}", self.snapshot.manifesto().id_execucao);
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
        publicar_transformacao_sql(
            self.bronze.as_ref(),
            contexto.armazenamento.as_ref(),
            &self.snapshot,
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
