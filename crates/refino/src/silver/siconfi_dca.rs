//! Contrato Silver para Declaração de Contas Anuais do SICONFI (DCA).

/// Identificador da regra Silver.
pub const REGRA: &str = "siconfi-dca-declaracao-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/siconfi_dca.sql");
