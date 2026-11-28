//! Contrato Silver para cadastro de entes federativos do SICONFI.

/// Identificador da regra Silver.
pub const REGRA: &str = "siconfi-entes-cadastro-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/siconfi_entes.sql");
