//! Dados Estatísticos do Transporte Aéreo da ANAC.
//!
//! Microdados por etapa básica de voo (CSV, separador `;`), cobrindo
//! passageiros, carga, decolagens, RPK e ASK desde 2000. O arquivo
//! `Dados_Estatisticos.csv` (~361 MB) é publicado no servidor de dados
//! abertos da ANAC e atualizado mensalmente.

use std::time::Duration;

use todeolho_nucleo::{FonteDeDados, LimiteHttp, PerfilHttp, TarefaPlanejada};

use crate::ingestao_arquivo::TarefaDeArquivo;

const NOME: &str = "anac";

const URL: &str = "https://sistemas.anac.gov.br/dadosabertos/\
                   Voos%20e%20opera%C3%A7%C3%B5es%20a%C3%A9reas/\
                   Dados%20Estat%C3%ADsticos%20do%20Transporte%20A%C3%A9reo/\
                   Dados_Estatisticos.csv";

/// Dados Estatísticos do Transporte Aéreo — ANAC (microdados por etapa de voo).
pub struct FonteAnac;

impl FonteDeDados for FonteAnac {
    fn nome(&self) -> &str {
        NOME
    }

    fn descricao(&self) -> &str {
        "ANAC — Dados Estatísticos do Transporte Aéreo (microdados por etapa de voo, CSV)"
    }

    fn sob_demanda(&self) -> bool {
        true
    }

    fn perfil_http(&self) -> PerfilHttp {
        PerfilHttp {
            redirecionamento: todeolho_nucleo::RedirecionamentoHttp::Seguir,
            credencial: None,
            limite: Some(LimiteHttp {
                host: "sistemas.anac.gov.br",
                requisicoes: 2,
                intervalo: Duration::from_secs(5),
            }),
            agente: None,
            aceitar_certificado_invalido: false,
        }
    }

    fn criar_tarefas(&self) -> Vec<TarefaPlanejada> {
        vec![TarefaPlanejada::nova(TarefaDeArquivo::nova(
            "dados-estatisticos".to_string(),
            NOME,
            "dados-estatisticos/etapa-basica".to_string(),
            URL.to_string(),
        ))]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gera_uma_tarefa() {
        let tarefas = FonteAnac.criar_tarefas();
        assert_eq!(tarefas.len(), 1);
    }

    #[test]
    fn e_sob_demanda() {
        assert!(FonteAnac.sob_demanda());
    }

    #[test]
    fn host_do_limite_e_anac() {
        let perfil = FonteAnac.perfil_http();
        assert_eq!(perfil.limite.unwrap().host, "sistemas.anac.gov.br");
    }

    #[test]
    fn nao_exige_credencial() {
        assert!(FonteAnac.perfil_http().credencial.is_none());
    }
}
