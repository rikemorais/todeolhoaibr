//! Contrato Silver para Relatório Resumido da Execução Orçamentária do SICONFI (RREO).

/// Identificador da regra Silver.
pub const REGRA: &str = "siconfi-rreo-relatorio-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/siconfi_rreo.sql");
