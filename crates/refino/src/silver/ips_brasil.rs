//! Contrato Silver para o Índice de Progresso Social (IPS Brasil).

/// Identificador da regra Silver.
pub const REGRA: &str = "ips-brasil-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/ips_brasil.sql");
