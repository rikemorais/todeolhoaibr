//! Contrato Silver para safra de grãos da CONAB.

/// Identificador da regra Silver.
pub const REGRA: &str = "conab-safras-produtos-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/conab_safras.sql");
