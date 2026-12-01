//! Mortalidade infantil por município — Atlas do Desenvolvimento Humano.
//!
//! Séries de mortalidade até 1 ano e até 5 anos de idade, por município,
//! extraídas da API OData do Ipeadata (Atlas do Desenvolvimento Humano /
//! Censo). Dados censitários de 1991, 2000 e 2010.

use std::time::Duration;

use todeolho_nucleo::{FonteDeDados, LimiteHttp, PerfilHttp, TarefaPlanejada};

use crate::ingestao_http::TarefaDeIngestaoHttp;

const NOME: &str = "mortalidade-infantil";

const BASE_IPEADATA: &str = "https://www.ipeadata.gov.br/api/odata4/Metadados";

struct Serie {
    slug: &'static str,
    codigo: &'static str,
}

const SERIES: &[Serie] = &[
    Serie {
        slug: "taxa-mortalidade-1ano",
        codigo: "ADH_MORT1",
    },
    Serie {
        slug: "taxa-mortalidade-5anos",
        codigo: "ADH_MORT5",
    },
];

fn url_serie(serie: &Serie) -> String {
    format!("{BASE_IPEADATA}('{}')/Valores", serie.codigo)
}

/// Mortalidade infantil — Atlas do Desenvolvimento Humano (Ipeadata OData).
pub struct FonteMortalidadeInfantil;

impl FonteDeDados for FonteMortalidadeInfantil {
    fn nome(&self) -> &str {
        NOME
    }

    fn descricao(&self) -> &str {
        "Mortalidade infantil por município — Atlas do Desenvolvimento Humano (Ipeadata)"
    }

    fn sob_demanda(&self) -> bool {
        true
    }

    fn perfil_http(&self) -> PerfilHttp {
        PerfilHttp {
            redirecionamento: todeolho_nucleo::RedirecionamentoHttp::Seguir,
            credencial: None,
            limite: Some(LimiteHttp {
                host: "www.ipeadata.gov.br",
                requisicoes: 2,
                intervalo: Duration::from_secs(1),
            }),
            agente: None,
            aceitar_certificado_invalido: false,
        }
    }

    fn criar_tarefas(&self) -> Vec<TarefaPlanejada> {
        SERIES
            .iter()
            .map(|serie| {
                let recurso = format!("adh/{}", serie.slug);
                TarefaPlanejada::nova(
                    TarefaDeIngestaoHttp::sem_paginacao(NOME, &recurso, url_serie(serie))
                        .com_tamanho_tipico(50_000_000),
                )
                .com_etiquetas([("origem", "ipeadata"), ("serie", serie.slug)])
            })
            .collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gera_duas_tarefas() {
        assert_eq!(FonteMortalidadeInfantil.criar_tarefas().len(), 2);
    }

    #[test]
    fn e_sob_demanda() {
        assert!(FonteMortalidadeInfantil.sob_demanda());
    }

    #[test]
    fn host_do_limite_e_ipeadata() {
        let perfil = FonteMortalidadeInfantil.perfil_http();
        assert_eq!(perfil.limite.unwrap().host, "www.ipeadata.gov.br");
    }

    #[test]
    fn nao_exige_credencial() {
        assert!(FonteMortalidadeInfantil.perfil_http().credencial.is_none());
    }

    #[test]
    fn nome_e_mortalidade_infantil() {
        assert_eq!(FonteMortalidadeInfantil.nome(), "mortalidade-infantil");
    }

    #[test]
    fn descricao_nao_e_vazia() {
        assert!(!FonteMortalidadeInfantil.descricao().is_empty());
    }

    #[test]
    fn urls_das_series_contam_ipeadata() {
        for serie in SERIES {
            assert!(url_serie(serie).contains("ipeadata.gov.br"));
        }
    }
}
