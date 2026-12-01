//! Contrato Silver para mortalidade infantil (Atlas do Desenvolvimento Humano).

/// Identificador da regra Silver.
pub const REGRA: &str = "mortalidade-infantil-adh-v1";
/// SQL de transformação bronze → silver.
pub const SQL: &str = include_str!("../../sql/silver/mortalidade_infantil.sql");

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
