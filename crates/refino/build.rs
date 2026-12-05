//! Resolve a versão do motor SQL em tempo de compilação.
//!
//! A chave de procedência da camada Silver precisa mudar quando o DataFusion
//! muda: resultado produzido por um motor não é o mesmo resultado de outro.
//! Ler o `Cargo.lock` no build evita uma constante mantida à mão que, mais cedo
//! ou mais tarde, esquece de acompanhar o bump.

use std::fs;
use std::path::Path;

/// Caminho do lockfile do workspace, relativo ao diretório do crate.
const LOCK: &str = "../../Cargo.lock";

fn main() {
    println!("cargo:rerun-if-changed={LOCK}");
    println!("cargo:rerun-if-changed=build.rs");

    let versao = fs::read_to_string(Path::new(LOCK))
        .ok()
        .and_then(|lock| versao_do_pacote(&lock, "datafusion"))
        .unwrap_or_else(|| "desconhecida".to_owned());
    println!("cargo:rustc-env=TODEOLHO_VERSAO_MOTOR_SQL=datafusion-{versao}");
}

/// Extrai a versão de um pacote de um `Cargo.lock` no formato do Cargo.
fn versao_do_pacote(lock: &str, pacote: &str) -> Option<String> {
    let alvo = format!("name = \"{pacote}\"");
    lock.lines()
        .position(|linha| linha.trim() == alvo)
        .and_then(|indice| lock.lines().nth(indice + 1))
        .and_then(|linha| linha.trim().strip_prefix("version = "))
        .map(|valor| valor.trim_matches('"').to_owned())
}
