//! Contrato Silver para comércio exterior por município (Comex Stat / MDIC).

/// Identificador da regra Silver.
pub const REGRA: &str = "comex-municipio-comercio-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/comex_mun.sql");
