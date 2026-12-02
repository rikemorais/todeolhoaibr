//! Catálogo de refino: liga cada fonte do bronze ao seu decodificador e ao recurso no raw.
//!
//! Espelha o papel do catálogo da ingestão (`fontes::catalogo`), mas para a decodificação:
//! diz de qual fonte/prefixo do raw cada refino lê e qual [`Decodificador`] usa.

use std::sync::Arc;

use crate::decodificador::Decodificador;
use crate::fontes::{
    DecodificadorAssentamentosIncra, DecodificadorCnpj, DecodificadorConabSafra,
    DecodificadorCotahist, DecodificadorCsv, DecodificadorCsvOuZip, DecodificadorEmendasSiga,
    DecodificadorIbgeAgregados, DecodificadorJson, DecodificadorMapaEmpresas,
    DecodificadorSenadoProcessosDetalhes, DecodificadorSiconfi, DecodificadorSnis,
    DecodificadorXlsx, DecodificadorXmlDataset, DecodificadorZipCsv,
};

/// Uma fonte do bronze: o nome no catálogo, de onde lê no raw e como decodifica.
pub struct FonteDeRefino {
    /// Nome usado na CLI e no painel (ex.: `camara-despesas`).
    pub nome: &'static str,
    /// Fonte no raw de onde os recursos são lidos (ex.: `camara`).
    pub fonte_raw: &'static str,
    /// Prefixo dos recursos desta fonte dentro do raw (ex.: `despesas/`).
    pub prefixo_recurso: &'static str,
    cria_decodificador: fn() -> Arc<dyn Decodificador>,
}

impl FonteDeRefino {
    /// Cria o decodificador desta fonte.
    pub fn decodificador(&self) -> Arc<dyn Decodificador> {
        (self.cria_decodificador)()
    }
}

/// Fontes do bronze disponíveis. Cresce conforme novos decodificadores entram.
pub fn catalogo_refino() -> Vec<FonteDeRefino> {
    vec![
        // O XLSX mensal tem blocos municipal e estadual lado a lado; publica só o bloco UF.
        FonteDeRefino {
            nome: "mapa_empresas",
            fonte_raw: "mapa_empresas",
            prefixo_recurso: "movimentacao/",
            cria_decodificador: || Arc::new(DecodificadorMapaEmpresas),
        },
        // ANAC: Dados Estatísticos do Transporte Aéreo (CSV grande, `;`).
        FonteDeRefino {
            nome: "anac",
            fonte_raw: "anac",
            prefixo_recurso: "dados-estatisticos/",
            cria_decodificador: || {
                Arc::new(DecodificadorCsv::novo("etapa-basica", b';', 1).com_versao("v2-skip1"))
            },
        },
        // CEAP da Câmara: ZIP com um CSV anual (`;`).
        FonteDeRefino {
            nome: "camara-despesas",
            fonte_raw: "camara",
            prefixo_recurso: "despesas/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::novo(b';')),
        },
        // Pacotes do TSE: ZIP com vários CSVs/TXT por UF (`;`, Latin-1), decodificados em
        // fluxo (o part é baixado para disco e o ZIP é lido de lá — ZIPs de >1 GB não cabem
        // na memória; ver #171).
        FonteDeRefino {
            nome: "tse-prestacao-contas",
            fonte_raw: "tse",
            prefixo_recurso: "prestacao-contas/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::em_fluxo(b';')),
        },
        FonteDeRefino {
            nome: "tse-votacao-secao",
            fonte_raw: "tse",
            prefixo_recurso: "votacao_secao/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::em_fluxo(b';')),
        },
        FonteDeRefino {
            nome: "tse-candidaturas",
            fonte_raw: "tse",
            prefixo_recurso: "candidaturas/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::em_fluxo(b';')),
        },
        FonteDeRefino {
            nome: "tse-bens",
            fonte_raw: "tse",
            prefixo_recurso: "bens/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::em_fluxo(b';')),
        },
        // CEAPS do Senado: CSV solto em Latin-1 com uma linha de preâmbulo antes do cabeçalho.
        FonteDeRefino {
            nome: "senado-despesas",
            fonte_raw: "senado",
            prefixo_recurso: "despesas/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("despesas", b';', 1)),
        },
        // Orientações de votação da Câmara: CSV solto em UTF-8 com BOM.
        FonteDeRefino {
            nome: "camara-votacoes",
            fonte_raw: "camara",
            prefixo_recurso: "votacoes/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("votacoes", b';', 0)),
        },
        // --- JSON de API: array de registros (no topo, ou sob uma chave) ---
        // Emendas CGU: respostas anuais paginadas, array de objetos no topo.
        FonteDeRefino {
            nome: "emendas-cgu",
            fonte_raw: "emendas",
            prefixo_recurso: "cgu/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("emendas-cgu")),
        },
        // Repasses do Tesouro: CSV histórico integral, Latin-1/Windows-1252 e `;`.
        FonteDeRefino {
            nome: "emendas-tesouro",
            fonte_raw: "emendas",
            prefixo_recurso: "repasses/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("emendas-tesouro", b';', 0)),
        },
        // Transferegov: beneficiários por emenda em envelope paginado sob `data`.
        FonteDeRefino {
            nome: "emendas-transferegov",
            fonte_raw: "emendas",
            prefixo_recurso: "transferegov/beneficiario-emenda/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho(
                    "beneficiarios-emenda",
                    &["data"],
                ))
            },
        },
        // SIGA Brasil: uma planilha XLSX completa, com uma linha por favorecido agregado.
        FonteDeRefino {
            nome: "emendas-siga-brasil",
            fonte_raw: "emendas-siga-brasil",
            prefixo_recurso: "favorecidos-pagamento/",
            cria_decodificador: || Arc::new(DecodificadorEmendasSiga),
        },
        // BCB (SGS): array no topo [{data, valor}].
        FonteDeRefino {
            nome: "bcb",
            fonte_raw: "bcb",
            prefixo_recurso: "series/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("serie")),
        },
        // CONAB: XLSX de safra de grãos (aba "Brasil - Total por Produto").
        FonteDeRefino {
            nome: "conab-safras",
            fonte_raw: "conab",
            prefixo_recurso: "safras/",
            cria_decodificador: || Arc::new(DecodificadorConabSafra),
        },
        // Comex Stat (MDIC): CSV anual de comércio exterior por NCM (Latin-1, `;`).
        FonteDeRefino {
            nome: "comex-ncm",
            fonte_raw: "comex",
            prefixo_recurso: "ncm/",
            cria_decodificador: || {
                Arc::new(DecodificadorCsv::novo_windows1252("comercio", b';', 0))
            },
        },
        // Comex Stat (MDIC): CSV anual de comércio exterior por município/SH4.
        FonteDeRefino {
            nome: "comex-mun",
            fonte_raw: "comex",
            prefixo_recurso: "mun/",
            cria_decodificador: || {
                Arc::new(DecodificadorCsv::novo_windows1252("comercio_mun", b';', 0))
            },
        },
        // IPS Brasil: Índice de Progresso Social por município (CSV, `,`).
        FonteDeRefino {
            nome: "ips-brasil",
            fonte_raw: "ips-brasil",
            prefixo_recurso: "tabela-dados/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("brasil", b',', 0)),
        },
        // Salário formal (IBGE CEMPRE): resultado por município sob `[0].res`.
        FonteDeRefino {
            nome: "salario-formal",
            fonte_raw: "salario-formal",
            prefixo_recurso: "cempre/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho("cempre", &["0", "res"]))
            },
        },
        // Mortalidade infantil (Atlas DH / Ipeadata OData).
        FonteDeRefino {
            nome: "mortalidade-infantil",
            fonte_raw: "mortalidade-infantil",
            prefixo_recurso: "adh/",
            cria_decodificador: || Arc::new(DecodificadorJson::com_caminho("adh", &["value"])),
        },
        // FipeZAP — preço médio de locação R$/m² por cidade (array raiz).
        FonteDeRefino {
            nome: "fipezap",
            fonte_raw: "fipezap",
            prefixo_recurso: "preco-m2/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("fipezap")),
        },
        // Ipeadata (OData): registros sob a chave `value`.
        FonteDeRefino {
            nome: "ipeadata",
            fonte_raw: "ipeadata",
            prefixo_recurso: "series/",
            cria_decodificador: || Arc::new(DecodificadorJson::com_caminho("serie", &["value"])),
        },
        // APIs de dados abertos da Câmara: registros sob a chave `dados`.
        FonteDeRefino {
            nome: "camara-tramitacoes",
            fonte_raw: "camara",
            prefixo_recurso: "tramitacoes/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho("tramitacoes", &["dados"]))
            },
        },
        FonteDeRefino {
            nome: "camara-deputados",
            fonte_raw: "camara",
            prefixo_recurso: "deputados/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho("deputados", &["dados"]))
            },
        },
        FonteDeRefino {
            nome: "camara-partidos",
            fonte_raw: "camara",
            prefixo_recurso: "partidos/",
            cria_decodificador: || Arc::new(DecodificadorJson::com_caminho("partidos", &["dados"])),
        },
        FonteDeRefino {
            nome: "camara-legislaturas",
            fonte_raw: "camara",
            prefixo_recurso: "legislaturas/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho("legislaturas", &["dados"]))
            },
        },
        // Listas do IBGE (localidades): array de objetos no topo.
        FonteDeRefino {
            nome: "ibge-estados",
            fonte_raw: "ibge",
            prefixo_recurso: "estados/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("estados")),
        },
        FonteDeRefino {
            nome: "ibge-regioes",
            fonte_raw: "ibge",
            prefixo_recurso: "regioes/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("regioes")),
        },
        FonteDeRefino {
            nome: "ibge-municipios",
            fonte_raw: "ibge",
            prefixo_recurso: "municipios/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("municipios")),
        },
        // IBGE SIDRA: array flat de objetos com colunas codificadas.
        FonteDeRefino {
            nome: "ibge-demografia-empresas",
            fonte_raw: "ibge",
            prefixo_recurso: "demografia-empresas/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("demografia-empresas")),
        },
        FonteDeRefino {
            nome: "ibge-renda-per-capita",
            fonte_raw: "ibge",
            prefixo_recurso: "renda-per-capita/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("renda-per-capita")),
        },
        // Senado (dados abertos): array de objetos no topo.
        FonteDeRefino {
            nome: "senado-processos",
            fonte_raw: "senado",
            prefixo_recurso: "processos/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("processos")),
        },
        FonteDeRefino {
            nome: "senado-votacoes",
            fonte_raw: "senado",
            prefixo_recurso: "votacoes/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("votacoes")),
        },
        // Detalhes de processos do Senado: um JSON por processo, agregados por ano.
        FonteDeRefino {
            nome: "senado-processos-detalhes",
            fonte_raw: "senado",
            prefixo_recurso: "processos-detalhes/",
            cria_decodificador: || Arc::new(DecodificadorSenadoProcessosDetalhes),
        },
        // Senadores por legislatura: array aninhado fundo no JSON do Senado.
        FonteDeRefino {
            nome: "senado-parlamentares",
            fonte_raw: "senado",
            prefixo_recurso: "parlamentares/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho(
                    "parlamentares",
                    &[
                        "ListaParlamentarLegislatura",
                        "Parlamentares",
                        "Parlamentar",
                    ],
                ))
            },
        },
        // --- IBGE agregados (API v3): série aninhada explodida em linhas ---
        FonteDeRefino {
            nome: "ibge-ipca",
            fonte_raw: "ibge",
            prefixo_recurso: "ipca/",
            cria_decodificador: || Arc::new(DecodificadorIbgeAgregados::novo("ipca")),
        },
        FonteDeRefino {
            nome: "ibge-inpc",
            fonte_raw: "ibge",
            prefixo_recurso: "inpc/",
            cria_decodificador: || Arc::new(DecodificadorIbgeAgregados::novo("inpc")),
        },
        FonteDeRefino {
            nome: "ibge-pib-municipios",
            fonte_raw: "ibge",
            prefixo_recurso: "pib-municipios/",
            cria_decodificador: || Arc::new(DecodificadorIbgeAgregados::novo("pib-municipios")),
        },
        FonteDeRefino {
            nome: "ibge-pib-trimestral",
            fonte_raw: "ibge",
            prefixo_recurso: "pib-trimestral/",
            cria_decodificador: || Arc::new(DecodificadorIbgeAgregados::novo("pib-trimestral")),
        },
        FonteDeRefino {
            nome: "ibge-pnad-desocupacao",
            fonte_raw: "ibge",
            prefixo_recurso: "pnad-desocupacao/",
            cria_decodificador: || Arc::new(DecodificadorIbgeAgregados::novo("pnad-desocupacao")),
        },
        FonteDeRefino {
            nome: "ibge-populacao-municipios",
            fonte_raw: "ibge",
            prefixo_recurso: "populacao-municipios/",
            cria_decodificador: || {
                Arc::new(DecodificadorIbgeAgregados::novo("populacao-municipios"))
            },
        },
        // --- Fontes que gravam CSV solto no raw ---
        // UNDP Human Development Report: CSV Windows-1252 com vírgula, sem preâmbulo.
        FonteDeRefino {
            nome: "undp",
            fonte_raw: "undp",
            prefixo_recurso: "indices-compostos",
            cria_decodificador: || {
                Arc::new(DecodificadorCsv::novo_windows1252(
                    "indices-compostos",
                    b',',
                    0,
                ))
            },
        },
        // Remuneração estadual de MG: CSV com ponto-e-vírgula do CKAN.
        FonteDeRefino {
            nome: "remuneracao-estadual-mg",
            fonte_raw: "remuneracao-estadual",
            prefixo_recurso: "uf=MG/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("remuneracao-mg", b';', 0)),
        },
        // Remuneração estadual de GO: CSV com ponto-e-vírgula do CKAN.
        FonteDeRefino {
            nome: "remuneracao-estadual-go",
            fonte_raw: "remuneracao-estadual",
            prefixo_recurso: "uf=GO/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("remuneracao-go", b';', 0)),
        },
        // --- Fontes JSON ---
        // World Bank Open Data: resposta `[meta, [registros]]`, array sob índice 1.
        FonteDeRefino {
            nome: "world-bank",
            fonte_raw: "world-bank",
            prefixo_recurso: "indicadores/",
            cria_decodificador: || Arc::new(DecodificadorJson::com_caminho("indicador", &["1"])),
        },
        // TCE-CE (SIM): registros sob a chave `elements`.
        FonteDeRefino {
            nome: "remuneracao-municipal-tce-ce",
            fonte_raw: "remuneracao-municipal-tce-ce",
            prefixo_recurso: "folhas-pagamentos/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho(
                    "folhas-pagamentos",
                    &["elements"],
                ))
            },
        },
        // Portal da Transparência - benefícios: array de registros no topo por página.
        FonteDeRefino {
            nome: "transparencia-beneficios",
            fonte_raw: "transparencia",
            prefixo_recurso: "beneficios/",
            cria_decodificador: || Arc::new(DecodificadorJson::novo("beneficios")),
        },
        // --- ZIP com CSV ---
        // Portal da Transparência - servidores ativos: ZIP com CSV (`;`).
        // Forçado Windows-1252: os CSVs do BACEN misturam trechos ASCII longos com
        // bytes Latin-1 esparsos que enganam a auto-detecção por amostra de 16 KB.
        FonteDeRefino {
            nome: "transparencia-servidores-ativos",
            fonte_raw: "transparencia",
            prefixo_recurso: "servidores-ativos/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::novo_windows1252(b';')),
        },
        // --- XML DataSet ---
        // ANA/SNIRH: estações hidrológicas em XML DataSet (dois recursos: fluvio e pluvio).
        FonteDeRefino {
            nome: "ana",
            fonte_raw: "ana",
            prefixo_recurso: "estacoes-",
            cria_decodificador: || Arc::new(DecodificadorXmlDataset::novo("estacoes")),
        },
        // --- Fixed-width (ZIP) ---
        // B3 COTAHIST: cotações históricas em ZIP com TXT de 245 bytes por registro.
        FonteDeRefino {
            nome: "b3",
            fonte_raw: "b3",
            prefixo_recurso: "cotahist/",
            cria_decodificador: || Arc::new(DecodificadorCotahist),
        },
        // --- SICONFI (Tesouro Nacional): JSON com envelope ORDS {items} ---
        FonteDeRefino {
            nome: "siconfi-entes",
            fonte_raw: "siconfi",
            prefixo_recurso: "entes",
            cria_decodificador: || Arc::new(DecodificadorJson::com_caminho("entes", &["items"])),
        },
        FonteDeRefino {
            nome: "siconfi-dca",
            fonte_raw: "siconfi",
            prefixo_recurso: "dca/",
            cria_decodificador: || Arc::new(DecodificadorSiconfi::novo("dca")),
        },
        FonteDeRefino {
            nome: "siconfi-rreo",
            fonte_raw: "siconfi",
            prefixo_recurso: "rreo/",
            cria_decodificador: || Arc::new(DecodificadorSiconfi::novo("rreo")),
        },
        FonteDeRefino {
            nome: "siconfi-rgf",
            fonte_raw: "siconfi",
            prefixo_recurso: "rgf/",
            cria_decodificador: || Arc::new(DecodificadorSiconfi::novo("rgf")),
        },
        // --- SINISA (ex-SNIS): ZIP com XLSX de saneamento por município ---
        FonteDeRefino {
            nome: "snis-agua",
            fonte_raw: "snis",
            prefixo_recurso: "agua/",
            cria_decodificador: || Arc::new(DecodificadorSnis),
        },
        FonteDeRefino {
            nome: "snis-esgoto",
            fonte_raw: "snis",
            prefixo_recurso: "esgoto/",
            cria_decodificador: || Arc::new(DecodificadorSnis),
        },
        FonteDeRefino {
            nome: "snis-residuos",
            fonte_raw: "snis",
            prefixo_recurso: "residuos/",
            cria_decodificador: || Arc::new(DecodificadorSnis),
        },
        FonteDeRefino {
            nome: "snis-pluviais",
            fonte_raw: "snis",
            prefixo_recurso: "pluviais/",
            cria_decodificador: || Arc::new(DecodificadorSnis),
        },
        // --- CNPJ Receita Federal: ZIP de CSV sem cabeçalho, Latin-1, separador `;` ---
        FonteDeRefino {
            nome: "cnpj",
            fonte_raw: "cnpj",
            prefixo_recurso: "",
            cria_decodificador: || Arc::new(DecodificadorCnpj),
        },
        // --- INCRA: CSV tabular de assentamentos (SIPRA), Windows-1252/`;` ---
        FonteDeRefino {
            nome: "incra-assentamentos",
            fonte_raw: "incra",
            prefixo_recurso: "assentamentos-csv/",
            cria_decodificador: || Arc::new(DecodificadorAssentamentosIncra),
        },
        // --- CVM: DFP (anual) e ITR (trimestral), ZIP de CSVs Latin-1 com `;` ---
        FonteDeRefino {
            nome: "cvm-dfp",
            fonte_raw: "cvm",
            prefixo_recurso: "dfp/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::novo(b';')),
        },
        FonteDeRefino {
            nome: "cvm-itr",
            fonte_raw: "cvm",
            prefixo_recurso: "itr/",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::novo(b';')),
        },
        // ── Novas fontes (raw → bronze) ────────────────────────────────
        // FRED: CSVs diários de índices de bolsa, câmbio e commodities.
        FonteDeRefino {
            nome: "bolsas-globais",
            fonte_raw: "bolsas-globais",
            prefixo_recurso: "",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("serie", b',', 0)),
        },
        // ANEEL: CSVs tabulares de tarifas, geração distribuída e empreendimentos.
        FonteDeRefino {
            nome: "energia-aneel",
            fonte_raw: "energia",
            prefixo_recurso: "aneel/",
            cria_decodificador: || Arc::new(DecodificadorCsvOuZip::novo("aneel", b',')),
        },
        // EPE: XLSX do Balanço Energético Nacional e consumo mensal.
        FonteDeRefino {
            nome: "energia-epe",
            fonte_raw: "energia",
            prefixo_recurso: "epe/",
            cria_decodificador: || Arc::new(DecodificadorXlsx::novo("epe")),
        },
        // ONS: CSVs de balanço de energia por subsistema.
        FonteDeRefino {
            nome: "energia-ons",
            fonte_raw: "energia",
            prefixo_recurso: "ons/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("ons", b',', 0)),
        },
        // FAOSTAT: bulk ZIPs com um CSV por domínio (produção, comércio, etc.).
        FonteDeRefino {
            nome: "fao",
            fonte_raw: "fao",
            prefixo_recurso: "dominio=",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::novo(b',')),
        },
        // Global Forest Watch: CSVs de perda de cobertura florestal.
        FonteDeRefino {
            nome: "gfw",
            fonte_raw: "gfw",
            prefixo_recurso: "tree-cover-loss",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("tree-cover-loss", b',', 0)),
        },
        // IBAMA auto-infração: misto de ZIP+CSV e CSV solto.
        FonteDeRefino {
            nome: "ibama-autos",
            fonte_raw: "ibama",
            prefixo_recurso: "auto-infracao/",
            cria_decodificador: || Arc::new(DecodificadorCsvOuZip::novo("auto-infracao", b';')),
        },
        // IBAMA embargos: CSVs tabulares.
        FonteDeRefino {
            nome: "ibama-embargos",
            fonte_raw: "ibama",
            prefixo_recurso: "embargo/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("embargo", b';', 0)),
        },
        // ICMBio CNUC: CSVs semestrais de unidades de conservação.
        FonteDeRefino {
            nome: "icmbio-cnuc",
            fonte_raw: "icmbio",
            prefixo_recurso: "cnuc/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("cnuc", b';', 0)),
        },
        // IMF World Economic Outlook: XLSX com projeções macroeconômicas.
        FonteDeRefino {
            nome: "macro_intl-imf",
            fonte_raw: "macro_intl",
            prefixo_recurso: "imf/",
            cria_decodificador: || Arc::new(DecodificadorXlsx::novo("weo")),
        },
        // OECD SDMX: CSVs de indicadores macroeconômicos.
        FonteDeRefino {
            nome: "macro_intl-oecd",
            fonte_raw: "macro_intl",
            prefixo_recurso: "oecd/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("oecd", b',', 0)),
        },
        // MapBiomas: XLSX de cobertura e uso do solo por bioma/estado.
        FonteDeRefino {
            nome: "mapbiomas",
            fonte_raw: "mapbiomas",
            prefixo_recurso: "",
            cria_decodificador: || Arc::new(DecodificadorXlsx::novo("uso-solo")),
        },
        // SEEG: XLSX de emissões nacionais e municipais (edição 14.0).
        FonteDeRefino {
            nome: "seeg",
            fonte_raw: "seeg",
            prefixo_recurso: "",
            cria_decodificador: || Arc::new(DecodificadorXlsx::novo("emissoes")),
        },
        // Atlas da Violência (Ipea): JSON OData com séries de homicídios.
        FonteDeRefino {
            nome: "seguranca-aviol",
            fonte_raw: "seguranca",
            prefixo_recurso: "atlas-violencia/",
            cria_decodificador: || {
                Arc::new(DecodificadorJson::com_caminho(
                    "atlas-violencia",
                    &["value"],
                ))
            },
        },
        // FBSP: XLSX do Anuário Brasileiro de Segurança Pública.
        FonteDeRefino {
            nome: "seguranca-fbsp",
            fonte_raw: "seguranca",
            prefixo_recurso: "anuario-fbsp/",
            cria_decodificador: || Arc::new(DecodificadorXlsx::novo("anuario-fbsp")),
        },
        // Turismo - chegadas internacionais: CSVs anuais do CKAN.
        FonteDeRefino {
            nome: "turismo-chegadas",
            fonte_raw: "turismo-chegadas",
            prefixo_recurso: "ano=",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("chegadas", b',', 0)),
        },
        // Turismo - empregos RAIS: ZIP com CSV por ano.
        FonteDeRefino {
            nome: "turismo-empregos",
            fonte_raw: "turismo-empregos",
            prefixo_recurso: "ano=",
            cria_decodificador: || Arc::new(DecodificadorZipCsv::novo(b',')),
        },
        // Turismo - meios de hospedagem: XLSX/XLS trimestrais.
        FonteDeRefino {
            nome: "turismo-hospedagem",
            fonte_raw: "turismo-hospedagem",
            prefixo_recurso: "ano=",
            cria_decodificador: || Arc::new(DecodificadorXlsx::novo("hospedagem")),
        },
        // Turismo - mapa do turismo: CSVs de classificação de municípios.
        FonteDeRefino {
            nome: "turismo-mapa",
            fonte_raw: "turismo-mapa",
            prefixo_recurso: "mapa/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("mapa", b',', 0)),
        },
        // Turismo - categorização de municípios turísticos.
        FonteDeRefino {
            nome: "turismo-mapa-categorizacao",
            fonte_raw: "turismo-mapa",
            prefixo_recurso: "categorizacao/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("categorizacao", b',', 0)),
        },
        // Turismo - índice de competitividade turística.
        FonteDeRefino {
            nome: "turismo-mapa-competitividade",
            fonte_raw: "turismo-mapa",
            prefixo_recurso: "competitividade/",
            cria_decodificador: || Arc::new(DecodificadorCsv::novo("competitividade", b',', 0)),
        },
    ]
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_catalogo_tem_a_camara_despesas_apontando_para_o_raw_camara() {
        let fonte = catalogo_refino()
            .into_iter()
            .find(|f| f.nome == "camara-despesas")
            .expect("camara-despesas no catálogo");
        assert_eq!(fonte.fonte_raw, "camara");
        assert_eq!(fonte.prefixo_recurso, "despesas/");
        let _ = fonte.decodificador();
    }

    #[test]
    fn nomes_do_catalogo_sao_unicos() {
        let catalogo = catalogo_refino();
        let mut nomes: Vec<&str> = catalogo.iter().map(|f| f.nome).collect();
        nomes.sort();
        let antes = nomes.len();
        nomes.dedup();
        assert_eq!(antes, nomes.len(), "nomes duplicados no catálogo de refino");
    }

    #[test]
    fn novas_fontes_apontam_para_o_raw_correto() {
        let catalogo = catalogo_refino();
        let casos = [
            ("undp", "undp", "indices-compostos"),
            ("remuneracao-estadual-mg", "remuneracao-estadual", "uf=MG/"),
            ("remuneracao-estadual-go", "remuneracao-estadual", "uf=GO/"),
            ("world-bank", "world-bank", "indicadores/"),
            (
                "remuneracao-municipal-tce-ce",
                "remuneracao-municipal-tce-ce",
                "folhas-pagamentos/",
            ),
            ("transparencia-beneficios", "transparencia", "beneficios/"),
            (
                "transparencia-servidores-ativos",
                "transparencia",
                "servidores-ativos/",
            ),
            ("ana", "ana", "estacoes-"),
            ("b3", "b3", "cotahist/"),
            ("emendas-cgu", "emendas", "cgu/"),
            ("emendas-tesouro", "emendas", "repasses/"),
        ];
        for (nome, raw, prefixo) in casos {
            let fonte = catalogo
                .iter()
                .find(|f| f.nome == nome)
                .unwrap_or_else(|| panic!("{nome} ausente no catálogo"));
            assert_eq!(fonte.fonte_raw, raw, "raw errado para {nome}");
            assert_eq!(fonte.prefixo_recurso, prefixo, "prefixo errado para {nome}");
            let _ = fonte.decodificador();
        }
    }
}
