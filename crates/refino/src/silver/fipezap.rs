//! Contrato Silver para FipeZAP — preço de locação R$/m².

/// Identificador da regra Silver.
pub const REGRA: &str = "fipezap-preco-m2-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/fipezap_preco_m2.sql");

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn regra_nao_e_vazia() {
        assert!(!REGRA.is_empty());
    }

    #[test]
    fn sql_contem_select() {
        assert!(SQL.contains("SELECT"));
    }
}
