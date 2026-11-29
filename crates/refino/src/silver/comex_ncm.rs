//! Contrato Silver para comércio exterior por NCM (Comex Stat / MDIC).

/// Identificador da regra Silver.
pub const REGRA: &str = "comex-ncm-comercio-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/comex_ncm.sql");
