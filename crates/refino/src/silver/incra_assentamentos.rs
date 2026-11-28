//! Contrato Silver para assentamentos da reforma agrária (INCRA/SIPRA).

/// Identificador da regra Silver.
pub const REGRA: &str = "incra-assentamentos-projetos-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/incra_assentamentos.sql");
