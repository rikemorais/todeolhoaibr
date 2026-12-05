//! Resolve a identidade do motor SQL em tempo de compilação.
//!
//! A chave de procedência da camada Silver precisa mudar quando o motor muda:
//! resultado produzido por uma versão não é o mesmo resultado de outra. Ler o
//! `Cargo.lock` no build evita uma constante mantida à mão que, mais cedo ou
//! mais tarde, esquece de acompanhar o bump.
//!
//! A impressão cobre o datafusion e todos os seus crates-irmãos
//! (`datafusion-common`, `datafusion-functions`, ...): corrigir só um componente
//! também muda a saída e precisa invalidar o cache.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Caminho do lockfile do workspace, relativo ao diretório do crate.
const LOCK: &str = "../../Cargo.lock";

/// Nome do pacote guarda-chuva do motor.
const MOTOR: &str = "datafusion";

fn main() {
    println!("cargo:rerun-if-changed={LOCK}");
    println!("cargo:rerun-if-changed=build.rs");

    let conteudo = fs::read_to_string(Path::new(LOCK)).unwrap_or_else(|erro| {
        panic!("motor SQL indeterminado: não foi possível ler {LOCK} ({erro})")
    });
    let pacotes = versoes_do_motor(&conteudo);
    let versao = pacotes
        .get(MOTOR)
        .unwrap_or_else(|| panic!("motor SQL indeterminado: {LOCK} não tem o pacote `{MOTOR}`"));

    println!(
        "cargo:rustc-env=TODEOLHO_VERSAO_MOTOR_SQL={MOTOR}-{versao}+{}",
        impressao(&pacotes)
    );
}

/// Versões de todos os pacotes do motor presentes no lockfile.
fn versoes_do_motor(lock: &str) -> BTreeMap<String, String> {
    let mut pacotes = BTreeMap::new();
    let mut nome: Option<String> = None;
    for linha in lock.lines() {
        let linha = linha.trim();
        if linha == "[[package]]" {
            nome = None;
        } else if let Some(valor) = linha.strip_prefix("name = ") {
            let valor = valor.trim_matches('"');
            if valor == MOTOR || valor.starts_with("datafusion-") {
                nome = Some(valor.to_owned());
            } else {
                nome = None;
            }
        } else if let (Some(nome), Some(valor)) = (&nome, linha.strip_prefix("version = ")) {
            pacotes.insert(nome.clone(), valor.trim_matches('"').to_owned());
        }
    }
    pacotes
}

/// Impressão estável (FNV-1a) do conjunto nome/versão do motor.
///
/// Não usa `DefaultHasher`: ele não tem estabilidade garantida entre versões do
/// compilador, e a chave do cache não pode mudar só porque o rustup atualizou.
fn impressao(pacotes: &BTreeMap<String, String>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (nome, versao) in pacotes {
        for byte in format!("{nome}={versao};").bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}
