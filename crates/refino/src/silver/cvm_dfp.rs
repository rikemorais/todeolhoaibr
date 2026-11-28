//! Contrato Silver para demonstrações financeiras anuais da CVM (DFP).

/// Identificador da regra Silver.
pub const REGRA: &str = "cvm-dfp-demonstracao-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/cvm_dfp.sql");
