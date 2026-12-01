//! Contrato Silver para dados estatísticos do transporte aéreo (ANAC).

/// Identificador da regra Silver.
pub const REGRA: &str = "anac-etapa-basica-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/anac_demanda_oferta.sql");
