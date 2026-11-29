//! Camada Gold do medalhão: dados agregados por município + ano (ADR 0022).
//!
//! A gold lê da silver (Parquets publicados) e produz views agregadas no bucket
//! `gold`. Usa o mesmo motor SQL/DataFusion dos contratos silver, registrando
//! múltiplas tabelas silver antes de executar o SQL de agregação.

pub mod executor;
pub mod resolvedor;
pub mod tarefa;

pub use resolvedor::{
    EntradaSilver, EntradaSilverParticionada, resolver_tabelas_silver,
    resolver_tabelas_silver_misto,
};
pub use tarefa::TarefaDeGoldSql;
