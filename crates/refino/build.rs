//! Resolve a identidade do motor SQL em tempo de compilação.
//!
//! A chave de procedência da camada Silver precisa mudar quando o motor muda:
//! resultado produzido por uma versão não é o mesmo resultado de outra. Ler o
//! `Cargo.lock` no build evita uma constante mantida à mão que, mais cedo ou
//! mais tarde, esquece de acompanhar o bump.
//!
//! A impressão cobre o datafusion e todos os seus crates-irmãos
//! (`datafusion-common`, `datafusion-functions`, ...): corrigir só um componente
//! também muda a saída e precisa invalidar o cache. Se o lockfile trouxer mais de
//! uma versão do guarda-chuva, todas entram no rótulo — nenhuma é escolhida como
//! "a primeira".

use std::collections::BTreeSet;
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
    let versoes: Vec<&str> = pacotes
        .iter()
        .filter(|(nome, _)| nome == MOTOR)
        .map(|(_, versao)| versao.as_str())
        .collect();
    if versoes.is_empty() {
        panic!("motor SQL indeterminado: {LOCK} não tem o pacote `{MOTOR}`");
    }

    println!(
        "cargo:rustc-env=TODEOLHO_VERSAO_MOTOR_SQL={MOTOR}-{}+{}",
        versoes.join("+"),
        impressao(&pacotes)
    );
}

/// Pares nome/versão de todos os pacotes do motor no lockfile.
///
/// O conjunto preserva nomes e versões distintos: duas versões do mesmo crate
/// não podem colapsar em uma só.
fn versoes_do_motor(lock: &str) -> BTreeSet<(String, String)> {
    let mut pacotes = BTreeSet::new();
    let mut nome: Option<String> = None;
    for linha in lock.lines() {
        let linha = linha.trim();
        if linha == "[[package]]" {
            nome = None;
        } else if let Some(valor) = linha.strip_prefix("name = ") {
            let valor = valor.trim_matches('"');
            nome = (valor == MOTOR || valor.starts_with("datafusion-")).then(|| valor.to_owned());
        } else if let (Some(nome), Some(valor)) = (&nome, linha.strip_prefix("version = ")) {
            pacotes.insert((nome.clone(), valor.trim_matches('"').to_owned()));
        }
    }
    pacotes
}

/// Impressão estável (FNV-1a) do conjunto nome/versão do motor.
///
/// Não usa `DefaultHasher`: ele não tem estabilidade garantida entre versões do
/// compilador, e a chave do cache não pode mudar só porque o rustup atualizou.
fn impressao(pacotes: &BTreeSet<(String, String)>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (nome, versao) in pacotes {
        for byte in format!("{nome}={versao};").bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}
