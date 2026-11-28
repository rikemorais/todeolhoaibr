//! Contrato Silver para indicadores municipais de esgoto do SINISA (ex-SNIS).

/// Identificador da regra Silver.
pub const REGRA: &str = "snis-esgoto-indicadores-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/snis_esgoto.sql");
