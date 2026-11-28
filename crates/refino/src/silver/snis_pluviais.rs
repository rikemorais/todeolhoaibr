//! Contrato Silver para indicadores municipais de drenagem pluvial do SINISA (ex-SNIS).

/// Identificador da regra Silver.
pub const REGRA: &str = "snis-pluviais-indicadores-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/snis_pluviais.sql");
