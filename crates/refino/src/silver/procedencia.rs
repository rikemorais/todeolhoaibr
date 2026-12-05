//! Chave de procedência dos resultados Silver.
//!
//! Um resultado Silver é função de três coisas: o snapshot Bronze consumido, a
//! regra aplicada e o motor SQL que a executou. As duas primeiras já estavam na
//! chave; a terceira entra aqui para que subir o DataFusion invalide o cache.

/// Identidade do motor SQL, resolvida pelo `build.rs` a partir do `Cargo.lock`.
pub(crate) const VERSAO_MOTOR_SQL: &str = env!("TODEOLHO_VERSAO_MOTOR_SQL");

/// Monta a chave que identifica um resultado Silver.
///
/// `entradas` identifica os manifestos Bronze consumidos (um ou dois
/// `id_execucao`, no caso de contratos que comparam snapshots). `regra` entra
/// junto porque o mesmo snapshot pode originar resultados diferentes.
pub(crate) fn versao_de_entrada(entradas: &str, regra: &str) -> String {
    format!("{entradas}|motor={VERSAO_MOTOR_SQL}|regra={regra}")
}

#[cfg(test)]
mod testes {
    use super::VERSAO_MOTOR_SQL;
    use super::versao_de_entrada;

    #[test]
    fn chave_carrega_entradas_motor_e_regra() {
        let chave = versao_de_entrada("bronze-2", "teste-v1");
        assert!(chave.starts_with("bronze-2|motor=datafusion-"));
        assert!(chave.ends_with("|regra=teste-v1"));
    }

    #[test]
    fn motor_tem_nome_e_versao() {
        let versao = VERSAO_MOTOR_SQL
            .strip_prefix("datafusion-")
            .expect("prefixo do motor");
        assert!(versao.chars().next().is_some_and(|c| c.is_ascii_digit()));
    }
}
