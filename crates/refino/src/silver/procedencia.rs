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

    /// Lockfile do workspace, para conferir a versão contra a fonte da verdade.
    const LOCK: &str = include_str!("../../../../Cargo.lock");

    /// Versão do pacote guarda-chuva `datafusion` no lockfile.
    fn versao_do_lock() -> String {
        let mut nome = String::new();
        for linha in LOCK.lines().map(str::trim) {
            if let Some(valor) = linha.strip_prefix("name = ") {
                nome = valor.trim_matches('"').to_owned();
            } else if nome == "datafusion"
                && let Some(valor) = linha.strip_prefix("version = ")
            {
                return valor.trim_matches('"').to_owned();
            }
        }
        panic!("Cargo.lock sem o pacote datafusion");
    }

    #[test]
    fn chave_carrega_entradas_motor_e_regra() {
        let chave = versao_de_entrada("bronze-2", "teste-v1");
        assert_eq!(
            chave,
            format!("bronze-2|motor={VERSAO_MOTOR_SQL}|regra=teste-v1")
        );
    }

    #[test]
    fn entradas_diferentes_geram_chaves_diferentes() {
        assert_ne!(
            versao_de_entrada("bronze-2", "teste-v1"),
            versao_de_entrada("bronze-3", "teste-v1")
        );
        assert_ne!(
            versao_de_entrada("bronze-2", "teste-v1"),
            versao_de_entrada("bronze-2", "teste-v2")
        );
    }

    #[test]
    fn motor_bate_com_a_versao_do_lock() {
        let versao = versao_do_lock();
        assert!(
            VERSAO_MOTOR_SQL.starts_with(&format!("datafusion-{versao}+")),
            "motor resolvido ({VERSAO_MOTOR_SQL}) não bate com o Cargo.lock (datafusion-{versao})"
        );
    }
}
