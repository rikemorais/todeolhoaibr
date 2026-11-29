//! Executor SQL Gold: registra tabelas silver e executa consultas de agregação.

use std::path::Path;

use datafusion::execution::context::SessionContext;
use datafusion::execution::runtime_env::RuntimeEnvBuilder;
use datafusion::physical_plan::SendableRecordBatchStream;
use datafusion::prelude::{ParquetReadOptions, SessionConfig};

use crate::executor_sql::{ConfiguracaoExecutorSql, ErroExecutorSql};

/// Tabela silver a registrar no contexto DataFusion.
pub struct TabelaSilver {
    /// Nome com que a tabela ficará visível no SQL (ex.: `ibge_municipios`).
    pub nome: String,
    /// Caminhos dos Parquets da versão vigente desta tabela.
    pub arquivos: Vec<String>,
}

/// Executa uma consulta SQL Gold registrando múltiplas tabelas silver.
pub async fn executar_sql_gold(
    tabelas: &[TabelaSilver],
    diretorio_spill: &Path,
    sql: &str,
    configuracao: &ConfiguracaoExecutorSql,
) -> Result<SendableRecordBatchStream, ErroExecutorSql> {
    if configuracao.limite_memoria_bytes == 0
        || configuracao.limite_spill_bytes == 0
        || configuracao.particoes == 0
        || configuracao.tamanho_lote == 0
    {
        return Err(ErroExecutorSql::Configuracao(
            "memória, spill, partições e tamanho de lote devem ser maiores que zero".into(),
        ));
    }

    let mut config = SessionConfig::new()
        .with_target_partitions(configuracao.particoes)
        .with_batch_size(configuracao.tamanho_lote);
    config.options_mut().sql_parser.map_string_types_to_utf8view = false;
    config
        .options_mut()
        .execution
        .parquet
        .schema_force_view_types = false;
    let runtime = RuntimeEnvBuilder::new()
        .with_temp_file_path(diretorio_spill)
        .with_max_temp_directory_size(configuracao.limite_spill_bytes)
        .with_memory_limit(configuracao.limite_memoria_bytes, 1.0)
        .build_arc()?;
    let contexto = SessionContext::new_with_config_rt(config, runtime);

    for tabela in tabelas {
        if tabela.arquivos.is_empty() {
            continue;
        }
        if tabela.arquivos.len() == 1 {
            contexto
                .register_parquet(
                    &tabela.nome,
                    &tabela.arquivos[0],
                    ParquetReadOptions::default(),
                )
                .await?;
        } else {
            let selects: Vec<String> = tabela
                .arquivos
                .iter()
                .map(|f| {
                    format!(
                        "SELECT * FROM read_parquet('{}', union_by_name = true)",
                        f.replace('\'', "''")
                    )
                })
                .collect();
            let union_sql = format!(
                "CREATE OR REPLACE VIEW \"{}\" AS {}",
                tabela.nome.replace('"', "\"\""),
                selects.join(" UNION ALL ")
            );
            contexto.sql(&union_sql).await?;
        }
    }

    let dataframe = contexto.sql(sql).await?;
    Ok(dataframe.execute_stream().await?)
}
