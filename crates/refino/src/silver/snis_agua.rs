//! Contrato Silver para indicadores municipais de água do SINISA (ex-SNIS).

/// Identificador da regra Silver.
pub const REGRA: &str = "snis-agua-indicadores-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/snis_agua.sql");
