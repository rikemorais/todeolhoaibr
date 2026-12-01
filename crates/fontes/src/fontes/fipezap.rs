//! Índice FipeZAP de Locação Residencial — preço médio R$/m² por cidade.
//!
//! O FipeZAP publica informes mensais em PDF com preço médio de locação
//! residencial por metro quadrado em 36 cidades brasileiras. Como não há
//! API pública nem CSV, os dados extraídos dos informes ficam em um
//! arquivo JSON de referência no repositório (`crates/refino/dados/
//! fipezap_preco_m2.json`), servido via GitHub raw.

use std::time::Duration;

use todeolho_nucleo::{FonteDeDados, LimiteHttp, PerfilHttp, TarefaPlanejada};

use crate::ingestao_http::TarefaDeIngestaoHttp;

const NOME: &str = "fipezap";

const URL: &str = "https://raw.githubusercontent.com/rikemorais/todeolhoaibr/\
                   main/crates/refino/dados/fipezap_preco_m2.json";

/// Índice FipeZAP de Locação Residencial — preço R$/m² por cidade.
pub struct FonteFipeZap;

impl FonteDeDados for FonteFipeZap {
    fn nome(&self) -> &str {
        NOME
    }

    fn descricao(&self) -> &str {
        "FipeZAP — Índice de Locação Residencial (preço médio R$/m² por cidade)"
    }

    fn perfil_http(&self) -> PerfilHttp {
        PerfilHttp {
            redirecionamento: todeolho_nucleo::RedirecionamentoHttp::Seguir,
            credencial: None,
            limite: Some(LimiteHttp {
                host: "raw.githubusercontent.com",
                requisicoes: 4,
                intervalo: Duration::from_secs(1),
            }),
            agente: None,
            aceitar_certificado_invalido: false,
        }
    }

    fn criar_tarefas(&self) -> Vec<TarefaPlanejada> {
        vec![TarefaPlanejada::nova(TarefaDeIngestaoHttp::sem_paginacao(
            NOME,
            "preco-m2/cidades",
            URL.to_string(),
        ))]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_correto() {
        assert_eq!(FonteFipeZap.nome(), "fipezap");
    }

    #[test]
    fn descricao_nao_e_vazia() {
        assert!(!FonteFipeZap.descricao().is_empty());
    }

    #[test]
    fn uma_tarefa() {
        let tarefas = FonteFipeZap.criar_tarefas();
        assert_eq!(tarefas.len(), 1);
    }

    #[test]
    fn url_contem_github() {
        assert!(URL.contains("raw.githubusercontent.com"));
    }
}
