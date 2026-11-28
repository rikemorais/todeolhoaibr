//! Contrato Silver para informações trimestrais da CVM (ITR).

/// Identificador da regra Silver.
pub const REGRA: &str = "cvm-itr-demonstracao-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/cvm_itr.sql");
