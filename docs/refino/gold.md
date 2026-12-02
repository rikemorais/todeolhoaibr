# Camada gold

O **gold** é o estágio final do refino ([ADR 0015](../adr/0015-arquitetura-de-dados-em-medalhao.md)): agrega e cruza tabelas silver em views analíticas prontas para consulta. Cada gold table tem um SQL versionado em `crates/refino/sql/gold/`, embutido no binário com `include_str!`. O comando `todeolho refinar gold --todas` processa os 51+ contratos em sequência.

## Como funciona

- Cada contrato declara fonte, recurso, regra (versão), SQL e as tabelas silver de entrada (simples ou particionadas).
- O executor resolve os Parquets silver vigentes, registra-os como tabelas no DataFusion e executa o SQL.
- O resultado é publicado como Parquet no bucket `gold` com manifesto e ponteiro.
- **Idempotência:** reexecutar só reprocessa quando os manifestos silver de entrada ou a regra mudaram.

## Catálogo de views gold

### Dimensões

| View | SQL | Descrição |
|------|-----|-----------|
| `gold_dim_regioes` | `dim_regioes.sql` | Regiões do Brasil |
| `gold_dim_estados` | `dim_estados.sql` | UFs com código e região |
| `gold_dim_municipios` | `dim_municipios.sql` | 5.570 municípios com UF, mesorregião, microrregião, população e código Receita Federal |
| `gold_dim_cnaes` | `dim_cnaes.sql` | Classificação Nacional de Atividades Econômicas |
| `gold_dim_motivos` | `dim_motivos.sql` | Motivos de situação cadastral (CNPJ) |
| `gold_dim_naturezas` | `dim_naturezas.sql` | Naturezas jurídicas |
| `gold_dim_paises` | `dim_paises.sql` | Países (referência CNPJ) |
| `gold_dim_qualificacoes` | `dim_qualificacoes.sql` | Qualificações de sócios |
| `gold_dim_partidos` | `dim_partidos.sql` | Partidos políticos (TSE) |
| `gold_dim_legislaturas` | `dim_legislaturas.sql` | Legislaturas federais |

### Por município (código IBGE + ano)

| View | SQL | Indicadores |
|------|-----|-------------|
| `gold_ibge_por_municipio` | `ibge_por_municipio.sql` | PIB, população, PIB per capita, renda per capita |
| `gold_desenvolvimento_por_municipio` | `desenvolvimento_por_municipio.sql` | IDHM (geral, educação, longevidade, renda), Gini, IVS, pobreza |
| `gold_saneamento_por_municipio` | `saneamento_por_municipio.sql` | Cobertura de água, esgoto, resíduos coletados |
| `gold_cnpj_por_municipio` | `cnpj_por_municipio.sql` | Empresas, estabelecimentos, capital social, Simples/MEI, porte e CNAE predominante |
| `gold_siconfi_por_municipio` | `siconfi_por_municipio.sql` | Receita, despesa, dívida, RCL, despesa de pessoal (% RCL) |
| `gold_emendas_por_municipio` | `emendas_por_municipio.sql` | Emendas parlamentares: total, empenhado, pago |
| `gold_seguranca_por_municipio` | `seguranca_por_municipio.sql` | Homicídios, suicídios, acidentes de trânsito (absoluto e taxa) |
| `gold_tse_votacao_por_municipio` | `tse_votacao_por_municipio.sql` | Votos, seções, votáveis por turno e cargo |
| `gold_tse_candidaturas_por_municipio` | `tse_candidaturas_por_municipio.sql` | Candidatos, partidos, bens declarados |
| `gold_tse_financiamento_por_municipio` | `tse_financiamento_por_municipio.sql` | Receita/despesa eleitoral, doadores |
| `gold_comex_balanca_municipio` | `comex_balanca_municipio.sql` | Exportação, importação (USD e kg), saldo comercial |
| `gold_agro_por_municipio` | `agro_por_municipio.sql` | Assentamentos INCRA, empresas agropecuárias MAPA |
| `gold_mortalidade_infantil_por_municipio` | `mortalidade_infantil_por_municipio.sql` | Taxa de mortalidade <1 ano e <5 anos |
| `gold_salario_formal_por_municipio` | `salario_formal_por_municipio.sql` | Pessoal assalariado, massa salarial, salário médio mensal |
| `gold_transparencia_por_municipio` | `transparencia_por_municipio.sql` | Beneficiários e valor de programas sociais |
| `gold_remuneracao_por_municipio` | `remuneracao_por_municipio.sql` | Folha de pagamento municipal (TCE-CE) |
| `gold_snis_pluviais_por_municipio` | `snis_pluviais_por_municipio.sql` | Drenagem urbana: vias pavimentadas, rede pluvial, inundações |

### Por município (nome textual + UF)

| View | SQL | Indicadores |
|------|-----|-------------|
| `gold_ips_por_municipio` | `ips_por_municipio.sql` | IPS Brasil: score geral e 3 dimensões + 12 componentes |
| `gold_anac_por_municipio` | `anac_por_municipio.sql` | Passageiros, decolagens, ASK, RPK por aeródromo+ano |
| `gold_fipezap_por_cidade` | `fipezap_por_cidade.sql` | Aluguel R$/m², rental yield |
| `gold_ana_estacoes_por_municipio` | `ana_estacoes_por_municipio.sql` | Estações hidrológicas: fluviométricas, pluviométricas, operando |

### Agregados nacionais e setoriais

| View | SQL | Descrição |
|------|-----|-----------|
| `gold_ibge_macro` | `ibge_macro.sql` | Indicadores macroeconômicos IBGE |
| `gold_bcb_macro` | `bcb_macro.sql` | Séries do Banco Central (Selic, câmbio, etc.) |
| `gold_b3_por_ano` | `b3_por_ano.sql` | Cotações B3 agregadas por ano |
| `gold_conab_safras` | `conab_safras.sql` | Safras agrícolas CONAB |
| `gold_internacional_indicadores` | `indicadores_internacionais.sql` | World Bank + UNDP por país |
| `gold_cnpj_empresas` | `cnpj_empresas.sql` | Empresas da base CNPJ |
| `gold_cnpj_estabelecimentos` | `cnpj_estabelecimentos.sql` | Estabelecimentos CNPJ |
| `gold_cnpj_socios` | `cnpj_socios.sql` | Sócios CNPJ |
| `gold_cvm_por_empresa` | `cvm_por_empresa.sql` | Demonstrações financeiras CVM |
| `gold_comex_balanca_ncm` | `comex_balanca_ncm.sql` | Comércio exterior por NCM |
| `gold_demografia_empresas_por_uf` | `demografia_empresas_por_uf.sql` | Abertura/fechamento de empresas por UF |
| `gold_emendas_cgu_por_ano` | `emendas_cgu_por_ano.sql` | Emendas CGU por ano |
| `gold_remuneracao_estadual` | `remuneracao_estadual.sql` | Remuneração de servidores estaduais |
| `gold_transparencia_servidores_por_orgao` | `transparencia_servidores_por_orgao.sql` | Servidores federais por órgão |

### Legislativo

| View | SQL | Descrição |
|------|-----|-----------|
| `gold_camara_despesas_por_deputado` | `camara_despesas_por_deputado.sql` | CEAP por deputado |
| `gold_camara_tramitacoes_por_ano` | `camara_tramitacoes_por_ano.sql` | Proposições por ano |
| `gold_senado_despesas_por_parlamentar` | `senado_despesas_por_parlamentar.sql` | CEAPS por senador |
| `gold_senado_processos_por_ano` | `senado_processos_por_ano.sql` | Matérias por ano |
| `gold_legislativo_votacoes` | `legislativo_votacoes.sql` | Votações nominais Câmara + Senado |

### Scorecard e visão consolidada

| View | SQL | Descrição |
|------|-----|-----------|
| `gold_scorecard_cidades` | `scorecard_cidades.sql` | Índice de habitabilidade: Qualidade de Vida (60%) + Alcance Salarial (40%) para 36 cidades |
| `gold_municipio_completo` | `municipio_completo.sql` | View master: JOIN de todas as gold por município. Uma linha por `(codigo_municipio_ibge, ano)` com todos os indicadores |

## Linhagem silver → gold

```
raw → bronze → silver ──┐
                         ├──→ gold_dim_* (dimensões)
                         ├──→ gold_*_por_municipio (fatos por município)
                         ├──→ gold_*_macro / _por_ano (fatos nacionais)
                         └──→ gold_scorecard_cidades (scorecard)
                                    │
gold_*_por_municipio ──────────────→ gold_municipio_completo (view computada DuckDB)
```

A view `gold_municipio_completo` é a única que depende de outras gold — é uma view computada no DuckDB que faz JOIN das gold materialized views, não um contrato do pipeline Rust.

## Uso no DuckDB

Todas as views gold ficam disponíveis no console analítico (`docker compose up consulta`). O `gerar_views.py` descobre automaticamente os Parquets gold vigentes e cria as views.

```sql
-- Consultar indicadores de um município
SELECT * FROM gold_municipio_completo
WHERE codigo_municipio_ibge = 3550308 AND ano = 2022;

-- Comparar dois municípios
SELECT nome, ano, pib_per_capita, idhm, taxa_homicidios
FROM gold_municipio_completo
WHERE codigo_municipio_ibge IN (3550308, 3304557)
ORDER BY nome, ano DESC;

-- Scorecard de habitabilidade
SELECT cidade, uf, ips_score, m2_por_salario
FROM gold_scorecard_cidades
ORDER BY m2_por_salario DESC NULLS LAST;
```
