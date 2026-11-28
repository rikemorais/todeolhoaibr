//! Contrato Silver para indicadores municipais de resíduos sólidos do SINISA (ex-SNIS).

/// Identificador da regra Silver.
pub const REGRA: &str = "snis-residuos-indicadores-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/snis_residuos.sql");
