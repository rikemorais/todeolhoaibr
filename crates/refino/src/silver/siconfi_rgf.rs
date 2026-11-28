//! Contrato Silver para Relatório de Gestão Fiscal do SICONFI (RGF).

/// Identificador da regra Silver.
pub const REGRA: &str = "siconfi-rgf-relatorio-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/siconfi_rgf.sql");
