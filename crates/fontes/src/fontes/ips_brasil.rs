//! Índice de Progresso Social do Brasil (IPS Brasil).
//!
//! CSV com IPS, 3 dimensões, 12 componentes e ~60 indicadores para todos
//! os 5.570 municípios brasileiros, publicado pelo Imazon em
//! ipsbrasil.org.br. Separador `,`, ~2.5 MB, atualizado anualmente.

use std::time::Duration;

use todeolho_nucleo::{FonteDeDados, LimiteHttp, PerfilHttp, TarefaPlanejada};

use crate::ingestao_arquivo::TarefaDeArquivo;

const NOME: &str = "ips-brasil";

const URL: &str = "https://ipsbrasil.org.br/explore/data/export";

/// Índice de Progresso Social — IPS Brasil (5.570 municípios).
pub struct FonteIpsBrasil;

impl FonteDeDados for FonteIpsBrasil {
    fn nome(&self) -> &str {
        NOME
    }

    fn descricao(&self) -> &str {
        "IPS Brasil — Índice de Progresso Social por município (CSV, Imazon)"
    }

    fn sob_demanda(&self) -> bool {
        true
    }

    fn perfil_http(&self) -> PerfilHttp {
        PerfilHttp {
            redirecionamento: todeolho_nucleo::RedirecionamentoHttp::Seguir,
            credencial: None,
            limite: Some(LimiteHttp {
                host: "ipsbrasil.org.br",
                requisicoes: 2,
                intervalo: Duration::from_secs(5),
            }),
            agente: None,
            aceitar_certificado_invalido: false,
        }
    }

    fn criar_tarefas(&self) -> Vec<TarefaPlanejada> {
        vec![TarefaPlanejada::nova(TarefaDeArquivo::nova(
            "tabela-dados".to_string(),
            NOME,
            "tabela-dados/brasil".to_string(),
            URL.to_string(),
        ))]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gera_uma_tarefa() {
        let tarefas = FonteIpsBrasil.criar_tarefas();
        assert_eq!(tarefas.len(), 1);
    }

    #[test]
    fn e_sob_demanda() {
        assert!(FonteIpsBrasil.sob_demanda());
    }

    #[test]
    fn host_do_limite_e_ips() {
        let perfil = FonteIpsBrasil.perfil_http();
        assert_eq!(perfil.limite.unwrap().host, "ipsbrasil.org.br");
    }

    #[test]
    fn nao_exige_credencial() {
        assert!(FonteIpsBrasil.perfil_http().credencial.is_none());
    }
}
