//! Salário formal médio por município — IBGE CEMPRE (Cadastro Central de Empresas).
//!
//! Dois indicadores do CEMPRE via API Pesquisas do IBGE (v1):
//! - Pessoal ocupado assalariado (143536)
//! - Salários e outras remunerações em R$ mil (143580)
//!
//! O salário formal médio é calculado no gold: salários ÷ pessoal.

use std::time::Duration;

use todeolho_nucleo::{FonteDeDados, LimiteHttp, PerfilHttp, TarefaPlanejada};

use crate::ingestao_http::TarefaDeIngestaoHttp;

const NOME: &str = "salario-formal";
const BASE: &str = "https://servicodados.ibge.gov.br/api/v1/pesquisas/19/periodos";

struct Indicador {
    slug: &'static str,
    id: u32,
}

const INDICADORES: &[Indicador] = &[
    Indicador {
        slug: "pessoal-assalariado",
        id: 143536,
    },
    Indicador {
        slug: "salarios-remuneracoes",
        id: 143580,
    },
];

const PRIMEIRO_ANO: u16 = 2022;
const ULTIMO_ANO: u16 = 2024;

fn url(indicador_id: u32, ano: u16) -> String {
    format!("{BASE}/{ano}/indicadores/{indicador_id}/resultados/N6")
}

/// Salário formal médio por município — IBGE CEMPRE.
pub struct FonteSalarioFormal;

impl FonteDeDados for FonteSalarioFormal {
    fn nome(&self) -> &str {
        NOME
    }

    fn descricao(&self) -> &str {
        "Salário formal médio por município — IBGE CEMPRE (Cadastro Central de Empresas)"
    }

    fn sob_demanda(&self) -> bool {
        true
    }

    fn perfil_http(&self) -> PerfilHttp {
        PerfilHttp {
            redirecionamento: todeolho_nucleo::RedirecionamentoHttp::Seguir,
            credencial: None,
            limite: Some(LimiteHttp {
                host: "servicodados.ibge.gov.br",
                requisicoes: 4,
                intervalo: Duration::from_secs(1),
            }),
            agente: None,
            aceitar_certificado_invalido: false,
        }
    }

    fn criar_tarefas(&self) -> Vec<TarefaPlanejada> {
        let mut tarefas = Vec::new();
        for ano in PRIMEIRO_ANO..=ULTIMO_ANO {
            let ano_s = ano.to_string();
            for ind in INDICADORES {
                let recurso = format!("cempre/{}/ano={ano}", ind.slug);
                tarefas.push(
                    TarefaPlanejada::nova(
                        TarefaDeIngestaoHttp::sem_paginacao(NOME, &recurso, url(ind.id, ano))
                            .com_tamanho_tipico(500_000),
                    )
                    .com_etiquetas([("ano", ano_s.as_str()), ("indicador", ind.slug)]),
                );
            }
        }
        tarefas
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gera_seis_tarefas() {
        let t = FonteSalarioFormal.criar_tarefas();
        assert_eq!(t.len(), 6);
    }

    #[test]
    fn e_sob_demanda() {
        assert!(FonteSalarioFormal.sob_demanda());
    }

    #[test]
    fn host_do_limite_e_ibge() {
        let perfil = FonteSalarioFormal.perfil_http();
        assert_eq!(perfil.limite.unwrap().host, "servicodados.ibge.gov.br");
    }

    #[test]
    fn nao_exige_credencial() {
        assert!(FonteSalarioFormal.perfil_http().credencial.is_none());
    }

    #[test]
    fn nome_e_salario_formal() {
        assert_eq!(FonteSalarioFormal.nome(), "salario-formal");
    }

    #[test]
    fn descricao_nao_e_vazia() {
        assert!(!FonteSalarioFormal.descricao().is_empty());
    }

    #[test]
    fn urls_contam_ibge() {
        for ind in INDICADORES {
            assert!(url(ind.id, 2024).contains("servicodados.ibge.gov.br"));
        }
    }

    #[test]
    fn etiquetas_presentes() {
        for t in &FonteSalarioFormal.criar_tarefas() {
            assert!(t.etiquetas.contains_key("ano"));
            assert!(t.etiquetas.contains_key("indicador"));
        }
    }
}
