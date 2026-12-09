# Histórico de mudanças

Todas as mudanças relevantes do projeto ficam registradas aqui.

O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/), e o projeto segue o
[Versionamento Semântico](https://semver.org/lang/pt-BR/). Veja o [ADR 0011](docs/adr/0011-versionamento-e-commits.md).

## [0.160.4] - 2026-12-09

### Corrigido

- Ingestão diária: cadeia interrompida não passa mais por "em andamento". A verificação confere o PID e o comando do estado em curso, distingue execução órfã (container ainda rodando sem o script), e a cadeia limpa o `em-andamento.tsv` de cadeia morta ao começar. O aviso de religar o `agendador` passa a dizer em qual diretório rodar.

## [0.160.3] - 2026-12-06

### Corrigido

- Fontes: a série `ipca-12-meses` (13522) do BCB passa a ser pedida com `dataInicial` explícito, porque a URL limpa ficou presa em cache de borda devolvendo `304` sem corpo — mesmo em GET incondicional — e derrubava a etapa Raw da ingestão diária. O conteúdo continua o JSON completo da série; formato, manifesto e contrato da Silver não mudam.

## [0.160.2] - 2026-12-06

### Adicionado

- Ingestão diária: cada passo tem nova tentativa antes de derrubar o dia — `TODEOLHO_TENTATIVAS` (padrão 2) e `TODEOLHO_ESPERA_ENTRE_TENTATIVAS_SEG` (padrão 1200 s). A ordem é preservada: a camada seguinte só começa quando a anterior passar, e o `passos.tsv` segue com uma linha por camada.

### Corrigido

- Ingestão diária: o laço de nova tentativa usava variáveis inexistentes (`tentativas`) e abortava a cadeia no primeiro erro com `set -u`; a comparação numérica passou a usar base decimal, o passo em curso é atualizado antes da espera e a verificação não aponta mais a execução que falhou antes de a camada passar na repetição.

## [0.160.1] - 2026-12-05

### Corrigido

- Ingestão diária: a pausa do `agendador` passa para o início da cadeia, com espera de `TODEOLHO_PAUSA_AGENDADOR_SEG` (piso de 300 s) antes do primeiro refino — parar o agendador no meio de uma publicação deixava a trava distribuída válida por 5 min e o passo de Bronze falhava por prazo. Se a pausa não surtir efeito, a cadeia para (código 70) em vez de refinar em concorrência.
- Verificação: passa a publicar o passo em curso antes da espera (para não ler a cadeia nova como "camada não rodou") e a alertar quando o `agendador` está parado sem cadeia em andamento.

## [0.160.0] - 2026-12-05

### Adicionado

- Ingestão diária em cadeia: `scripts/ingestao-diaria.sh` roda Raw, Bronze, Silver e Gold na ordem do medalhão e para no primeiro passo que falhar, com `flock` contra cadeias concorrentes, pausa do `agendador` enquanto refina e registro de cada passo em `passos.tsv` (`docs/refino/ingestao-diaria.md`).
- Verificação periódica da cadeia: `scripts/verifica-ingestao.py` confere ordem, códigos de saída, falhas no painel e os três serviços, alertando no Telegram só quando há problema, com deduplicação por categoria e aviso de normalização.

### Corrigido

- Fontes: uma resposta `304` sem ter havido requisição condicional (CDN, proxy ou API que ignora a condição, e parte anterior sem versão) não derruba mais a execução com panic nem publica o corpo antigo como se estivesse em dia; a página é rebaixada com um GET incondicional e o caso fica registrado em log.

## [0.159.2] - 2026-12-05

### Corrigido

- Refino: a chave de procedência que decide se uma tabela Silver está em dia passa a incluir a identidade do motor SQL (`snapshot|motor|regra`), resolvida no build a partir do `Cargo.lock`. Resultados produzidos pelo motor anterior deixam de ser tratados como atuais; a primeira execução após o merge reprocessa Silver e Gold uma vez.

## [0.159.1] - 2026-12-05

### Alterado

- Dependências: DataFusion 56.0.0 com Arrow e Parquet 60.2.0, alinhados em versão única no lockfile (ADR 0020), eliminando o conflito de tipos que impedia o bump isolado. MSRV do workspace em Rust 1.95.

### Corrigido

- Documentação: a nota de pesquisa da Fase 0 passa a se declarar histórica e a página de Silver deixou de fixar a versão do motor, apontando para o manifesto como fonte da verdade.

## [0.134.0] - 2026-11-27

### Adicionado

- Painel: filtro por situação (Sucesso, Com falhas, Em andamento, Interrompida) e paginação da lista de execuções.
- Painel: envelope paginado na API (`/api/execucoes?situacao=&pagina=&por_pagina=`) com campo `ha_andamento` para controle de polling.
- Painel: validação de filtro — valores inválidos de `situacao` retornam 400 Bad Request.

### Corrigido

- Consulta analítica: views com mais de 10.000 arquivos Parquet (ex.: `bronze_transparencia_beneficios` com 93.369) são omitidas com aviso, evitando OOM do DuckDB. Configurável via `TODEOLHO_MAX_PARQUETS_POR_VIEW`.
- Consulta analítica: `mem_limit` do container aumentado de 512 MB para 1 GB.
- Painel: botões de paginação ficavam sempre desabilitados (`setAttribute("disabled", undefined)` criava o atributo).
- Painel: troca rápida de filtro/página podia sobrescrever resultados com resposta obsoleta (adicionado contador de geração).
- Painel: polling usava intervalo lento quando execução em andamento estava fora da página filtrada.

## [0.133.1] - 2026-11-27

### Corrigido

- Painel: `mem_limit` aumentado de 64 MB para 512 MB — com 6.966 tarefas por execução (per-UF), o container excedia 64 MB e entrava em crash loop por OOM.
- Fontes do Portal da Transparência: TLS nativo (`usar_tls_nativo`) habilitado em emendas, CPGF, servidores e inativos, além de benefícios.
- Fonte `transparencia-beneficios`: HTTP 400 do Portal (limite de ~1.600 páginas) tratado como fim de paginação — a tarefa prossegue para o próximo município em vez de falhar.

## [0.133.0] - 2026-11-26

### Adicionado

- Fonte `transparencia-beneficios`: tarefas divididas por UF — cada subtarefa cobre ~200 municípios (~2 min) em vez de 5.570 (~62 min), permitindo progresso visível no painel e retomada granular após interrupções. Total: 6.966 tarefas (258 competências × 27 UFs).
- `PORTAL_TRANSPARENCIA_TOKEN` adicionado ao serviço `agendador` no `docker-compose.yml`.

## [0.132.9] - 2026-11-26

### Corrigido

- Fonte `trabalho`: omitidas todas as tarefas comprovadamente ausentes no FTP — TO < 1990, MA 1985, PA 1986, ESTB < 2007 e CAGED de meses ainda não publicados (10-11/2026). Elimina as 17 falhas restantes.

## [0.132.8] - 2026-11-26

### Corrigido

- Fonte `trabalho`: omitidas tarefas RAIS NI para anos < 2022 — o FTP do MTE só publica `RAIS_VINC_PUB_NI.7z` a partir de 2022.

## [0.132.7] - 2026-11-26

### Corrigido

- Fonte `macro_intl`: user-agent customizado (`curl/8.0`) para contornar bloqueio do Akamai WAF em data.imf.org que rejeita o user-agent padrão do projeto com HTTP 403.

## [0.132.6] - 2026-11-26

### Corrigido

- Omitidas 4 tarefas CAGED inexistentes (EXC 2020-01..03 e FOR 2020-01) que falhavam com 404 quando já existia Raw prévio — `aceitar_ausencia` não tolerava 404 nesse cenário.

## [0.132.5] - 2026-11-25

### Corrigido

- Corrigidas 71 falhas 404 na fonte `trabalho`: a RAIS 2018-2019 migrou de per-UF para per-região no FTP do MTE (`ANO_CORTE_RAIS` baixado de 2020 para 2018); ESTB < 2007, MA 1985 e PA 1986 marcados como ausência tolerada; CAGED EXC < 2020-04 e FOR < 2020-02 idem (tipos não publicados nos meses iniciais).

## [0.132.4] - 2026-11-25

### Corrigido

- O GeoPortal do INCRA leva ~160 s de processamento antes de enviar o primeiro byte do shapefile SIGEF privado de MG (WFS GetFeature). O `read_timeout` padrão de 120 s matava a conexão. O INCRA agora usa 300 s via o novo método `tempo_sem_dados()` do trait `FonteDeDados`.

## [0.132.3] - 2026-11-25

### Corrigido

- Os CSVs do BACEN na fonte `transparencia-servidores-ativos` (competências 2024-09 e 2024-10) contêm bytes Latin-1 esparsos que enganavam a auto-detecção de encoding por amostra de 16 KB. O decodificador agora força Windows-1252 para essa fonte.
- Removidas as edições 2017, 2019 e 2021 do IDEB na fonte INEP — o INEP retirou esses arquivos do ar (HTTP 404). Restam 2023 e 2025.

## [0.132.2] - 2026-11-24

### Corrigido

- A fonte INEP aceita o certificado do servidor `download.inep.gov.br`, que não envia o intermediário da RNP ICPEdu (GlobalSign) na cadeia TLS. O TLS nativo (v0.132.1) não bastou porque o intermediário está ausente de ambos os trust stores.

## [0.132.1] - 2026-11-24

### Corrigido

- A fonte INEP passa a usar TLS nativo do sistema, resolvendo a falha de verificação SSL causada pela cadeia incompleta do certificado da RNP ICPEdu no servidor `download.inep.gov.br`.

## [0.132.0] - 2026-11-22

### Adicionado

- Fonte `turismo-chegadas`: chegadas de turistas internacionais ao Brasil (38 CSVs anuais, 2001–2026, Ministério do Turismo via CKAN). Issue #501.
- Fonte `turismo-hospedagem`: meios de hospedagem cadastrados no Cadastur (52 recursos trimestrais/anuais, 2006–2026). Issue #502.
- Fonte `turismo-mapa`: Mapa do Turismo Brasileiro, Categorização e Índice de Competitividade (17 recursos CKAN). Issue #503.
- Fonte `turismo-empregos`: empregos formais no turismo via RAIS/MTE (2 ZIPs). Issue #504.

## [0.131.2] - 2026-11-22

### Corrigido

- A ingestão das 15 séries de bolsas globais pelo FRED volta a concluir ao usar uma identificação HTTP aceita pelo servidor. Os exemplos de filtros da fonte também usam a sintaxe atual da CLI.

## [0.131.1] - 2026-11-21

### Corrigido

- O build da imagem Docker com `--locked` volta a funcionar após sincronizar as versões dos crates locais no `Cargo.lock`.

## [0.131.0] - 2026-11-21

### Removido

- Estimativa de tamanho por tarefa que travava o menu (>10 s) e a seleção de todas as fontes (vários minutos). O menu exibe a lista instantaneamente e a execução inicia após a confirmação (issue #492).

## [0.130.1] - 2026-11-21

### Alterado

- Atualiza pins de DataFusion para 55.3.0 e Arrow/Parquet para 59.3.3 (issue #259).

## [0.130.0] - 2026-11-21

### Adicionado

- Manifestos Silver `qualidade` v2 contam conversões opcionais por motivo e cópias removidas quando contratos SQL as declaram; o console de consulta agrega as métricas dos manifestos vigentes sem mostrar totais parciais (issue #483).

## [0.129.0] - 2026-11-21

### Adicionado

- Contratos Silver SQL podem declarar limites absolutos de rejeição por motivo; o publicador separa as linhas rejeitadas em quarentena com referência Bronze e preserva o ponteiro anterior em falhas (issue #483).

## [0.128.0] - 2026-11-21

### Adicionado

- Manifestos Silver SQL registram a contagem de linhas Bronze preparadas e Silver publicadas, com a política de rejeição vigente e referência ao manifesto de origem (issue #483).

## [0.127.0] - 2026-11-21

### Adicionado

- Ingestão de transações do cartão de pagamento do governo federal (CPGF/CPCC/CPDC) via API v2 do Portal da Transparência, particionada por competência mensal desde 2014-01, com autenticação por token e rate limit compartilhados (issue #27).

## [0.126.0] - 2026-11-21

### Adicionado

- Ingestão de dados de saneamento por município do SINISA (ex-SNIS): abastecimento de água (`snis-agua`), esgotamento sanitário (`snis-esgoto`), resíduos sólidos (`snis-residuos`) e águas pluviais (`snis-pluviais`), com decodificador Bronze para ZIP/XLSX de Base Municipal (issue #49).

## [0.125.1] - 2026-11-21

### Corrigido

- DATASUS DOFET usa os arquivos nacionais anuais realmente publicados no FTP, com ano de dois dígitos e extensão correspondente, eliminando 404 para tarefas por UF inexistentes.

## [0.125.0] - 2026-11-21

### Adicionado

- Ingestão de dados fiscais de estados e municípios via API SICONFI do Tesouro Nacional: cadastro de entes (`siconfi-entes`), Declaração de Contas Anuais (`siconfi-dca`), Relatório de Execução Orçamentária (`siconfi-rreo`) e Relatório de Gestão Fiscal (`siconfi-rgf`), com paginação por entidade e decodificador Bronze para o envelope ORDS (issue #55).

## [0.124.4] - 2026-11-20

### Corrigido

- Downloads com GET `chunked` completo não falham quando o tamanho informado anteriormente pelo HEAD diverge, como nos ZIPs gerados sob demanda pelo WFS do CAR.

## [0.124.3] - 2026-11-20

### Corrigido

- A limpeza de snapshots preserva execuções ativas sem registrar o aviso falso de estado incerto; avisos continuam para controles realmente ilegíveis ou indisponíveis.

## [0.124.2] - 2026-11-20

### Corrigido

- Silver do Mapa de Empresas deriva o período do manifesto Bronze, permitindo publicar os quatro meses quando o Parquet não contém uma coluna física `periodo`.

## [0.124.1] - 2026-11-20

### Corrigido

- Bronze CNPJ reconhece os nomes internos dos ZIPs da Receita e decodifica o CSV integralmente como Windows-1252.
- Bronze Mapa de Empresas extrai a UF de `Estado` nas planilhas de maio a julho de 2026.
- Publicação Bronze transfere Parquet em fluxo, evitando carregar partes grandes do CNPJ inteiras na memória.

## [0.124.0] - 2026-11-20

### Adicionado

- Silver CNPJ: tabela de eventos — diff entre snapshots Bronze consecutivos da tabela de empresas. Detecta aberturas, fechamentos e alterações campo a campo via `SnapshotBronze::anterior` + `executar_sql_duplo` (issue #431).

## [0.123.0] - 2026-11-20

### Corrigido

- O CAR consulta a contagem de imóveis no WFS e baixa todas as páginas, inclusive a última parcial. O layout Raw passa a ser `car/imoveis/{UF}/pagina={NNNN}` para evitar os ZIPs truncados em 10 mil feições por UF.

## [0.122.0] - 2026-11-19

### Adicionado

- Ingestão de bolsas globais via FRED: 15 séries diárias — S&P 500, DJIA, NASDAQ, Nikkei 225, câmbio (USD/EUR, JPY, BRL, CNY, CAD, CHF, MXN, índice ponderado), VIX, petróleo WTI e Brent (issue #68).

## [0.121.0] - 2026-11-19

### Adicionado

- Ingestão FAOSTAT: 11 domínios de agropecuária global da FAO em bulk CSV/ZIP — produção, valor da produção, índices, comércio, balanço alimentar (atual e histórico), uso do solo, fertilizantes, preços, emissões e população (issue #66).

## [0.120.0] - 2026-11-19

### Adicionado

- Ingestão de remuneração estadual de Santa Catarina: CSVs mensais de ativos e inativos via catálogo CKAN de Dados Abertos SC, desde Abr/2022, 2 tarefas sob demanda (issue #75).

## [0.119.0] - 2026-11-19

### Adicionado

- Ingestão de remuneração estadual de Mato Grosso do Sul: CSV mensal via catálogo CKAN de Dados Abertos MS, desde Jan/2018, 1 tarefa sob demanda (issue #75).

## [0.118.0] - 2026-11-19

### Adicionado

- Ingestão de macro internacional comparado: IMF (WEO Oct/2026 completo e arquivo histórico em XLSX) e OECD (Economic Outlook 119, GDP anual, CPI, desemprego mensal e balanço de pagamentos via SDMX REST em CSV), 7 tarefas sob demanda (issue #65).

## [0.117.0] - 2026-11-19

### Adicionado

- Ingestão de dados de energia: ANEEL (tarifas homologadas, SIGA empreendimentos de geração, geração distribuída), EPE (consumo mensal por classe/UF, BEN capítulos 1–3 e 8 e Anexo I) e ONS (balanço de energia por subsistema horário, 2000–2026 — carga, geração hídrica/térmica/eólica/solar e intercâmbio), 36 tarefas sob demanda (issue #62).

## [0.116.1] - 2026-11-19

### Corrigido

- A fonte CAR usa TLS nativo para negociar a suíte aceita pelo GeoServer do SICAR, preservando a validação do certificado.

## [0.116.0] - 2026-11-19

### Adicionado

- Ingestão de segurança pública: 11 séries do Atlas da Violência (IPEA) via OData do Ipeadata — homicídios (total, feminino, jovens, masculino), taxa de homicídios, suicídios, taxa de suicídios, acidentes de trânsito (total e jovens), taxa de acidentes e população — e 5 edições do Anuário Brasileiro de Segurança Pública (FBSP) em XLSX, 2022–2026, 16 tarefas sob demanda (issue #61).

## [0.115.1] - 2026-11-19

### Corrigido

- A limpeza de uploads multipart no S3 preserva transferências recentes de outras execuções e descarta somente uploads com mais de 24 horas.

## [0.115.0] - 2026-11-19

### Adicionado

- Ingestão de inativos, pensionistas civis e militares, reserva e reforma do Portal da Transparência: 6 tipos de planilha mensal — aposentados (SIAPE/BACEN), pensionistas civis (SIAPE/BACEN), pensionistas militares (Defesa) e reserva/reforma, série desde jan/2020 (issue #51).

## [0.114.1] - 2026-11-19

### Corrigido

- Ajusta os links de nove levantamentos CONAB aos arquivos XLSX publicados no boletim oficial, eliminando erros HTTP 404 na ingestão Raw.

## [0.114.0] - 2026-11-19

### Adicionado

- Ingestão de Unidades de Conservação do SNUC (ICMBio/CNUC via MMA): 22 tarefas sob demanda — 16 CSVs semestrais de UCs ativas (2018–2026), 4 SHPs de polígonos dos limites (2024–2025) e 2 dicionários de dados, publicados em dados.mma.gov.br (issue #47).

## [0.113.0] - 2026-11-19

### Adicionado

- Ingestão do Cadastro Ambiental Rural (CAR/SICAR) via WFS público do GeoServer: 27 tarefas sob demanda (uma por UF) em SHAPE-ZIP, ~8,5 milhões de imóveis rurais com geometria SIRGAS 2000, sem captcha (issue #41).

## [0.112.0] - 2026-11-19

### Adicionado

- Ingestão de desmatamento global (Global Forest Watch via Our World in Data): 2 tarefas sob demanda — tree cover loss e tree cover loss from wildfires, todos os países de 2001 a 2024, formato CSV (issue #67).

## [0.111.0] - 2026-11-19

### Adicionado

- Ingestão de indicadores de saúde do DATASUS via FTP: 14 094 tarefas sob demanda para SIM DORES e DOFET (1996–2023, 1 512 DBC), SINASC DN (1996–2023, 756 DBC), SIH RD (2008-01 a 2024-12, 5 508 DBC) e CNES ST (2005-08 a 2025-01, 6 318 DBC), todos por UF em formato DBC (issue #60).

## [0.110.0] - 2026-11-19

### Adicionado

- Ingestão de indicadores educacionais do INEP: 107 tarefas sob demanda para Censo Escolar (1995–2025, 31 ZIP), ENEM microdados (1998–2025, 28 ZIP) + competências da redação (2019–2024, 6 ZIP) e IDEB (2017–2025 bienal, 42 XLSX/ZIP por escola, município, UF e Brasil, incluindo ensino médio integrado 2025) (issue #59).

## [0.109.0] - 2026-11-18

### Adicionado

- Ingestão de benefícios previdenciários do RGPS/INSS: 201 tarefas para concedidos (XLSX), emitidos (ZIP/CSV) e mantidos por status (ativos, cessados, suspensos), de Jun/2023 a Out/2026, via S3 do Portal de Dados Abertos do INSS (issue #50).

## [0.108.0] - 2026-11-18

### Adicionado

- Suporte a FTP na infraestrutura: `ClienteFtp` assíncrono (suppaftp v13), `ClienteDespacho` que roteia por esquema de URL e limitador de taxa compartilhado HTTP/FTP.
- Ingestão de emprego formal do PDET/MTE: ~1 277 tarefas para RAIS (1985–2025) e Novo CAGED (2020–2026) via FTP anônimo (issue #54).

## [0.107.0] - 2026-11-18

### Alterado

- Migra as 54 tarefas SIGEF do INCRA para o WFS público do Geoportal, filtrando por UF e natureza.
- Adiciona 27 tarefas para parcelas SIGEF classificadas como assentamento.
- Retira do catálogo as 24 tarefas SNCI e a tarefa de perímetros geográficos de assentamentos: o serviço legado do Acervo Fundiário passou a exigir login gov.br e seu antigo host não resolve em DNS. O CSV tabular de assentamentos continua disponível.
- Valida o certificado TLS do Geoportal e limita as requisições ao host atual.

## [0.106.0] - 2026-11-18

### Adicionado

- Ingestão de emissões de gases de efeito estufa do SEEG (Observatório do Clima): 2 arquivos XLSX da edição 14.0, dados nacionais e municipais em CO2e (issue #45).

## [0.105.1] - 2026-11-17

### Corrigido

- Corrige a URL de download dos XLSX da CONAB e permite baixar arquivos quando o portal recusa a pré-checagem `HEAD` com HTTP 403.

## [0.105.0] - 2026-11-17

### Adicionado

- Ingestão de desmatamento e focos de calor do INPE: 32 tarefas (PRODES por bioma via WFS, DETER Amazônia/Cerrado via WFS, Queimadas anuais 2003–2025 do satélite de referência) com documentação (issue #43).

## [0.104.1] - 2026-11-16

### Corrigido

- Atualiza o endpoint de download dos arquivos CNPJ para a pasta pública atual da Receita Federal.
- Reingere arquivos quando a URL de origem muda, mesmo se o novo host reutilizar o mesmo ETag opaco.
- Torna condicional e atômica a publicação do ponteiro Raw no backend S3, confirma commits com resposta ambígua e mantém adaptadores legados serializados dentro do processo.
- Reavalia conflitos CAS (limite de 64 tentativas/30 s, com erro repetível ao esgotar), agenda limpeza de snapshots perdedores com janela de segurança de 24 h e usa timeout curto ao ler ponteiros Bronze.
- Identifica a procedência Bronze pelo ID do manifesto Raw selecionado, evitando reaproveitar ETags repetidos e leituras de ponteiro inconsistentes.

## [0.104.0] - 2026-11-16

### Adicionado

- Ingestão de imóveis rurais e assentamentos do INCRA: 80 tarefas (SIGEF público/privado por UF, SNCI, assentamentos geo e CSV tabular SIPRA), com decodificador Bronze para o CSV de assentamentos e documentação (issue #42).

## [0.103.0] - 2026-11-16

### Adicionado

- Ingestão de safras de grãos da CONAB: até 36 levantamentos (safras 2024/25 a 2026/27) em XLSX, com decodificador Bronze via calamine e documentação (issue #39).

## [0.102.0] - 2026-11-15

### Adicionado

- Ingestão da Demografia das Empresas (IBGE/SIDRA): natalidade, mortalidade e sobrevivência de empresas empregadoras em 4 tabelas (9925, 9950, 9924, 9949) por UF e por porte, com catálogo Bronze e documentação (issue #36).

## [0.101.0] - 2026-11-15

### Adicionado

- Contratos SQL Silver do CNPJ para empresas, estabelecimentos, sócios e simples, com tipagem de datas (Date32), decimais (Decimal128) e identificadores (UInt8) e validação de campos obrigatórios (issue #415).

## [0.100.0] - 2026-11-15

### Adicionado

- Ingestão de demonstrações financeiras da CVM (DFP anual e ITR trimestral) das companhias abertas, com 33 recursos (2010–2026), catálogo Bronze e documentação (issue #37).

## [0.99.0] - 2026-11-15

### Adicionado

- Mapeamento municipal IBGE parcial na Silver do SIGA Brasil, mantendo nulos os casos ambíguos ou não reconhecidos (PR #433).

## [0.98.0] - 2026-11-15

### Adicionado

- Captura pública do SIGA Brasil com contratos Bronze e Silver independentes; a Silver omite CPF/CNPJ e preserva a semântica da fonte (issue #33).

## [0.97.0] - 2026-11-15

### Melhorado

- Acrescenta ao contrato Silver Transferegov o código municipal IBGE via crosswalk versionado por UF, preservando a localidade original e os aliases usados.

## [0.96.0] - 2026-11-15

### Adicionado

- Contrato Silver do Transferegov para beneficiários de emendas por programa, com filtros por ano e UF e valores preservados conforme a semântica da API (issue #33).

## [0.95.0] - 2026-11-15

### Adicionado

- Fonte pública do Transferegov para beneficiários de emendas parlamentares por ano, preservando o vínculo com programa e beneficiário (issue #33).

## [0.94.0] - 2026-11-15

### Adicionado

- Fonte sob demanda `cnpj`: cadastro completo de CNPJ da Receita Federal com 37 ZIPs por snapshot mensal — empresas, estabelecimentos, sócios, Simples/MEI e 6 tabelas de apoio (issue #34).

## [0.93.1] - 2026-11-15

### Corrigido

- Permite estimar e ingerir os repasses públicos do Tesouro sem token da CGU, bloqueando redirecionamentos HTTP para evitar acesso a hosts privados (issue #33).
- Normaliza os meses em português na Silver e preserva o tipo `TINYINT` da coluna `mes`.

## [0.93.0] - 2026-11-14

### Adicionado

- Contratos Silver separados para autoria/localidade textual da CGU e pagamentos municipais do Tesouro, com filtros por ano e, no Tesouro, por UF (issue #33).
- Recortes Silver publicados em recursos próprios, preservando a relação integral e a linhagem das linhas de origem.
- Comandos de refino Bronze e Silver para as duas relações de emendas.

## [0.92.0] - 2026-11-14

### Adicionado

- Fonte sob demanda `emendas`: repasses municipais mensais do Tesouro e consultas anuais de autoria, localidade e valores da CGU na Raw (issue #33, filtro de UF e associação entre os conjuntos pendentes).

## [0.91.0] - 2026-11-14

### Adicionado

- Contrato SQL tipado e publicação Silver das estatísticas mensais do Mapa de Empresas por UF, com datas e métricas normalizadas, saldo derivado e validação da chave período/UF.

## [0.90.0] - 2026-11-14

### Adicionado

- Fonte `mapa_empresas` com snapshots mensais do MEMP preservados na Raw e tabela Bronze agregada por UF, com filtro por período (issue #35).

### Melhorado

- Console DuckDB lista perfis de qualidade das tabelas Silver vigentes, com linhas, nulos por coluna, linhagem e métricas de chaves candidatas (issue #190).

## [0.88.0] - 2026-11-14

### Adicionado

- Contratos Silver para ANA, B3, remunerações estaduais de MG e GO, TCE-CE, Transparência, UNDP e World Bank; execução genérica reconciliável e runbook operacional (issue #190).
- Decodificação streaming dos arquivos COTAHIST da B3 e suporte explícito a CSV Windows-1252 da UNDP.

## [0.87.2] - 2026-11-13

### Corrigido

- Evita consultas `HEAD` à origem ao abrir o menu de ingestão; arquivos sem cópia íntegra na Raw ficam com estimativa desconhecida até a seleção.

## [0.87.1] - 2026-11-13

### Corrigido

- Atualiza a descoberta da remuneração estadual de MG para reconhecer os nomes e links atuais dos CSVs mensais do catálogo CKAN.

## [0.87.0] - 2026-11-13

### Adicionado

- Silver para as 4 famílias de prestação de contas do TSE em 2014 que estavam faltando: despesas de candidatos, despesas de partidos, receitas de candidatos e receitas de partidos. Com isso, todas as 6 famílias de 2014 (+ comitês) têm contrato Silver (issue #189).

### Melhorado

- Cache da CI aquecido automaticamente ao mergear dependências na main.

## [0.86.1] - 2026-11-13

### Melhorado

- Acelera builds incrementais da imagem Docker em desenvolvimento com cache persistente do Cargo via BuildKit e perfil Rust `dev`.

## [0.86.0] - 2026-11-13

### Adicionado

- Bronze para as duas últimas fontes pendentes: `ana` (XML DataSet .NET via `DecodificadorXmlDataset`) e `b3` (COTAHIST fixed-width de 245 bytes via `DecodificadorCotahist`, que extrai o TXT do ZIP e converte decimais implícitos V99/V06). Com isso, todas as 28 fontes da ingestão têm decodificador bronze.

## [0.85.0] - 2026-11-13

### Adicionado

- Bronze para 7 fontes que estavam só na Raw: `undp` (CSV), `remuneracao-estadual-mg` (CSV `;`), `remuneracao-estadual-go` (CSV `;`), `world-bank` (JSON), `remuneracao-municipal-tce-ce` (JSON), `transparencia-beneficios` (JSON) e `transparencia-servidores-ativos` (ZIP/CSV). O `DecodificadorJson` agora suporta índice numérico no caminho para arrays (World Bank).

## [0.84.1] - 2026-11-13

### Corrigido

- User-Agent de navegador no `PerfilHttp` para portais que bloqueiam bots: CGU (`dadosabertos-download.cgu.gov.br`, 405 WAF), MG (`dados.mg.gov.br`, 403) e GO (`dadosabertos.go.gov.br`, "Acesso Negado"). Novo campo `agente` em `PerfilHttp` permite sobrescrever o User-Agent por fonte.

## [0.84.0] - 2026-11-13

### Adicionado

- Nova fonte `ana` com inventário completo de estações hidrológicas do SNIRH/ANA — estações fluviométricas (vazão/nível, ~61 MB) e pluviométricas (chuva, ~76 MB) via ServiceANA/HidroInventario, sob demanda (~137 MB), com recorte municipal e estadual direto (issue #48).

## [0.83.0] - 2026-11-13

### Adicionado

- Nova fonte `b3` com 41 arquivos ZIP anuais do COTAHIST (cotações históricas diárias da bolsa, 1986-2026), sob demanda (~1,5 GB), com ETag e retomada de download (issue #53).

## [0.82.0] - 2026-11-13

### Adicionado

- Nova fonte `undp` com IDH global e índices compostos do Human Development Report 2025 (HDI, GDI, GII, PHDI, MPI e componentes), por país e ano (1990-2023), sem autenticação — camada de comparação internacional complementar ao World Bank (issue #64).

## [0.81.0] - 2026-11-12

### Adicionado

- Nova fonte `world-bank` com oito indicadores de desenvolvimento por país via API v2 do Banco Mundial (PIB, Gini, pobreza, população, expectativa de vida, alfabetização e desemprego), sem autenticação, para comparação internacional (issue #63).

## [0.80.0] - 2026-11-12

### Adicionado

- Contrato Silver para despesas de comitês do TSE em 2014, preservando as 54.970 ocorrências do consolidado nacional e a linhagem Bronze (issue #189).

## [0.79.0] - 2026-11-12

### Adicionado

- Contrato Silver para receitas de comitês do TSE em 2014, preservando as 9.173 ocorrências do consolidado nacional e a linhagem Bronze (issue #189).

## [0.78.0] - 2026-11-12

### Adicionado

- Ingestão do IDHM municipal do Atlas do Desenvolvimento Humano (PNUD/IPEA/FJP) via API OData4 do Ipeadata: séries ADH_IDHM, ADH_IDHM_E (educação), ADH_IDHM_L (longevidade) e ADH_IDHM_R (renda), cobrindo 5.592 municípios × 3 anos censitários (1991, 2000 e 2010) (issue #31).

## [0.77.2] - 2026-11-12

### Corrigido

- Corrige os três contratos Silver restantes de prestação de contas do TSE em 2016: conversão de datas de candidatos e partidos e tipo do ano eleitoral no DataFusion (issue #189).

## [0.77.1] - 2026-11-12

### Corrigido

- Remove classificação `c287/95253` inexistente na tabela SIDRA 10295 (Censo 2022), que causava erro 400 na API (issue #29).

## [0.77.0] - 2026-11-12

### Adicionado

- Ingestão de renda domiciliar per capita dos municípios (IBGE/Censo via API SIDRA), Fase 1: Censos 2010 (tabela 3578) e 2022 (tabela 10295), camadas Raw→Bronze→Silver com contrato `ibge-renda-per-capita-v1` (issue #29).

## [0.76.1] - 2026-11-12

### Corrigido

- Corrige a conversão de datas no contrato Silver de despesas partidárias de 2016 para o DataFusion em uso e cobre cópias exatas, formatos monetários históricos e exclusão do recorte estadual (issue #189).

## [0.76.0] - 2026-11-12

### Adicionado

- Contratos Silver para despesas e receitas de partidos do TSE em 2016, completando as 4 famílias Bronze de 2016 na Silver: despesas de candidatos, receitas de candidatos, despesas de partidos e receitas de partidos (issue #189).

## [0.75.0] - 2026-11-11

### Adicionado

- Contrato Silver para receitas de candidatos do TSE em 2016, segundo contrato com layout histórico pré-2018: mesmas peculiaridades de cabeçalhos acentuados, data colada ao horário e valores inteiros ou com vírgula (issue #189).

## [0.74.0] - 2026-11-11

### Adicionado

- Contrato Silver para despesas de candidatos do TSE em 2016, primeiro contrato com layout histórico pré-2018: cabeçalhos acentuados, data colada ao horário e valores inteiros ou com vírgula (issue #189).

## [0.73.0] - 2026-11-11

### Adicionado

- Contrato Silver para receitas de doador originário do TSE em 2018, preservando ocorrências e linhagem Bronze (issue #189); smoke integral publicou 151.448 linhas.
- Contrato Silver para receitas de candidatos do TSE em 2018, preservando ocorrências e linhagem Bronze (issue #189); smoke integral publicou 329.683 linhas.

## [0.72.0] - 2026-11-11

### Adicionado

- Contrato Silver para despesas pagas do TSE em 2018, preservando ocorrências e linhagem Bronze (issue #189); smoke integral publicou 1.653.375 linhas.

## [0.71.0] - 2026-11-11

### Adicionado

- Contrato Silver para despesas contratadas do TSE em 2018, preservando ocorrências e linhagem Bronze (issue #189); smoke integral publicou 1.724.053 linhas.

## [0.70.0] - 2026-11-11

### Adicionado

- Contrato Silver para receitas de doador originário do TSE em 2020, preservando ocorrências e linhagem Bronze (issue #189); smoke integral publicou 662.577 linhas.

## [0.69.0] - 2026-11-11

### Adicionado

- Contrato Silver para receitas de candidatos do TSE em 2020, preservando ocorrências e linhagem Bronze (issue #189); smoke integral publicou 2.339.073 linhas.

## [0.68.0] - 2026-11-11

### Adicionado

- Contrato Silver para despesas pagas do TSE em 2020, preservando ocorrências com linhagem Bronze (issue #189); smoke integral publicou 3.086.924 linhas.

## [0.67.0] - 2026-11-11

### Adicionado

- Contrato Silver para despesas contratadas do TSE em 2020, preservando ocorrências repetidas com linhagem Bronze (issue #189); smoke integral publicou 4.107.531 linhas.

## [0.66.0] - 2026-11-11

### Adicionado

- Contrato Silver para despesas pagas do TSE em 2022, preservando ocorrências com linhagem Bronze (issue #189); smoke integral publicou 2.411.963 linhas.

## [0.65.0] - 2026-11-10

### Adicionado

- Contrato Silver para despesas contratadas do TSE em 2022, preservando variantes e ocorrências repetidas com linhagem Bronze (issue #189); smoke integral publicou 2.209.835 linhas.

## [0.64.0] - 2026-11-10

### Adicionado

- Contrato Silver para receitas de candidatos do TSE em 2022, preservando ocorrências repetidas, tipando valores e datas e registrando linhagem Bronze (issue #189); smoke integral publicou 674.944 linhas.

## [0.63.0] - 2026-11-10

### Adicionado

- Contrato Silver para receitas de doador originário do TSE em 2022, preservando variantes, documento como texto e linhagem Bronze (issue #189); smoke integral publicou 199.241 linhas.

## [0.62.0] - 2026-11-10

### Adicionado

- Contrato Silver para receitas de doador originário do TSE em 2024, preservando variantes, documento como texto e linhagem Bronze (issue #189); smoke integral publicou 534.344 linhas.

## [0.61.0] - 2026-11-10

### Adicionado

- Contrato Silver para despesas contratadas do TSE em 2024, preservando variantes com linhagem Bronze (issue #189); smoke integral publicou 4.452.310 linhas.

## [0.60.0] - 2026-11-10

### Adicionado

- Contrato Silver de receitas de candidatos do TSE em 2024, preservando variantes e tipando sequência, data e valor com linhagem da origem (issue #189); smoke integral publicou 2.041.059 linhas.
- Corrige a projeção de linhagem na consulta de despesas pagas do TSE e preserva datas ausentes de receitas como nulas; smoke integral publicado junto com despesas pagas (3.719.650 linhas).

## [0.59.0] - 2026-11-10

### Adicionado

- Fonte `remuneracao-estadual-go` para ingestão sob demanda do CSV mensal mais recente listado no catálogo de Goiás, preservado em fluxo na Raw (issue #75, PR #326). A cobertura de outras UFs e do subsídio do governador permanece pendente.

## [0.58.0] - 2026-11-10

### Adicionado

- Fonte `remuneracao-estadual-mg` para ingestão sob demanda do CSV mensal mais recente de remuneração do Executivo de Minas Gerais, preservado em fluxo na Raw (issue #75, PR #324). A cobertura do subsídio do governador e das demais UFs continua pendente.

## [0.57.0] - 2026-11-10

### Adicionado

- Fonte `transparencia-servidores-ativos` para ingestão mensal sob demanda de arquivos SIAPE e BACEN de remuneração de servidores civis ativos do Executivo Federal, preservados na Raw (issue #74, PR #320).

## [0.56.0] - 2026-11-10

### Adicionado

- Fonte `transparencia-beneficios` para ingestão sob demanda de Bolsa Família, Auxílio Brasil, Novo Bolsa Família e BPC/LOAS por município e competência, preservada na Raw (issue #52, PR #316).

## [0.55.0] - 2026-11-10

### Adicionado

- Fonte `remuneracao-municipal-tce-ce` para ingestão sob demanda dos totais agregados das folhas do TCE-CE, particionados por município na competência 2025-12 (issue #76, PR #314).

## [0.54.0] - 2026-11-10

### Adicionado

- Contratos SQL Silver para IBGE localidades: `ibge_regioes` (5 regiões), `ibge_estados` (27 UFs com região aninhada), `ibge_municipios` (5.571 municípios com hierarquia completa) (issue #187, PR #311).
- Contrato SQL Silver para Ipeadata: parsing de data ISO/BR, valor decimal(38,9) com original preservado, chave (serie, territorio, data_texto) (issue #187, PR #311).
- Esquemas Arrow tipados e adaptadores `TarefaDeSilverIbgeLocalidades` e `TarefaDeSilverIpeadata` com testes de publicação e idempotência (issue #187, PR #311).
- Subcomandos CLI `ibge-regioes`, `ibge-estados`, `ibge-municipios` e `ipeadata` integrados ao `--todas` (issue #187, PR #311).

## [0.53.2] - 2026-11-10

### Refatoração

- Move as 8 transformações Arrow manuais restantes para `#[cfg(test)]`; o binário de produção executa somente SQL/DataFusion (issue #244, PR #306).

### Testes

- Teste de inventário SQL bidirecional: todo `.sql` em `sql/silver/` tem `include_str!` correspondente e vice-versa (issue #244, PR #307).

### Documentação

- Documenta convenções SQL, tipos/sentinelas, placeholders, UDFs, versionamento da regra, fixtures, execução local, processo de revisão e inventário dos 24 contratos (issue #244, PR #308).

## [0.53.1] - 2026-11-10

### Corrigido

- Serializa por recurso a conferência final do Bronze e a publicação Silver no processo; preserva o primeiro ponteiro datado quando os instantes empatam (issue #185, PR #298).
- Reporta recusa de ponteiro como falha em Raw, Bronze e Silver; distingue tarefas Silver irmãs pelo destino e registra sessões e votos do Senado separadamente na CLI (issue #185, PR #298).
- Alinha o `Cargo.lock` à versão 0.53.0 dos crates locais, restaurando os checks com `--locked` após a release anterior (PR #298).

### Documentação

- Especifica tipos, nulos, normalização, duplicatas e tabelas internas das 26 entradas Bronze; define limiares de qualidade e falha parcial no ADR Silver (issue #185, PRs #297 e #299).
- Registra o limite atual de concorrência entre processos e da consulta Silver diante de uma nova versão Bronze na issue #300 (PR #297).

## [0.53.0] - 2026-11-10

### Adicionado

- Contrato de escrita condicional no trait `ArmazenamentoRaw` via `gravar_condicional`; o adaptador S3 ainda usa a implementação padrão sem atomicidade entre processos (issue #300, PR #304).
- Validação de vigência do Bronze antes de publicar Silver via `SnapshotBronze::ainda_vigente()` (issue #300, PR #304).
- Testes de duplicatas Bronze, mudança do ponteiro durante a transformação e linhagem na tarefa SQL (issue #300, PR #304).

## [0.52.0] - 2026-11-09

### Adicionado

- Projeta colunas de linhagem Bronze (`_tdoa_origem_manifesto`, `_tdoa_origem_parte`, `_tdoa_origem_ordinal`) em toda saída Silver — 24 contratos SQL, 17 schemas e validação no publisher (issue #300, PR #303).

## [0.51.4] - 2026-11-09

### Documentação

- Mede completude e colisões das chaves candidatas de receitas e despesas partidárias do TSE 2016 no snapshot Bronze (issue #185, PR #295).

## [0.51.3] - 2026-11-09

### Documentação

- Identifica a cobertura adicional `BR` e `DF` dos lançamentos partidários TSE 2016 e alinha a orientação de fonte Silver para o snapshot validado (issue #185, PR #293).

## [0.51.2] - 2026-11-09

### Documentação

- Valida schemas, contagens e conteúdo dos recortes TSE de 2016 a 2022 e registra as divergências de partidos em 2016 (issue #185, PR #291).

## [0.51.1] - 2026-11-09

### Documentação

- Mede chaves candidatas para as seis famílias regulares do TSE 2014 e documenta a semântica não definida dos arquivos `_sup` (issue #185, PR #289).

## [0.51.0] - 2026-11-09

### Adicionado

- Organiza o catálogo do console SQL em grupos recolhíveis por camada Bronze/Silver e por fonte, preservando os nomes SQL das views (issue #286, PR #287).

### Documentação

- Registra a validação das prestações de contas TSE de 2014 e as pendências de conteúdo, chaves e tabelas suplementares (issue #185, PR #285).

## [0.50.2] - 2026-11-09

### Documentação

- Validados schemas e contagens de linhas das prestações de contas TSE de 2014; separadas as pendências de conteúdo, chaves e tabelas suplementares (#185, PR #283).

## [0.50.1] - 2026-11-09

### Corrigido

- Sincronizadas as versões dos crates locais no `Cargo.lock` com a release v0.50.0, restaurando os checks com `--locked` (PR #281).

### Documentação

- Inventário rastreável dos manifestos Bronze de prestação de contas do TSE de 2014 a 2022, como avanço dos contratos Silver da issue #185 (PR #280).

## [0.50.0] - 2026-11-09

### Adicionado

- Decodificação bronze 100% em fluxo: CSV e ZIP-CSV são lidos em streaming sem carregar o arquivo inteiro em memória (issue #164).
- `LeitorAutoEncoding`: auto-detecção de encoding por amostragem dos primeiros 16 KB — UTF-8 passa direto, Latin-1 é transcodificado via `encoding_rs_io`.
- `partes_de_csv_em_fluxo`: caminho streaming para CSV "solto" (ex.: CEAPS do Senado).
- `DecodificadorCsv::decodificar_arquivo`: lê do disco em fluxo em vez de carregar em memória.
- `descartar_uma_linha`: descarte de preâmbulo com buffer fixo (sem alocar a linha descartada).

### Alterado

- `DecodificadorZipCsv` unificado: `novo()` e `em_fluxo()` produzem o mesmo decodificador (sempre streaming).
- `partes_de_zip_csv` agora delega para `partes_de_zip_csv_em_fluxo`.

## [0.49.0] - 2026-11-09

### Adicionado

- Módulo `nucleo::orfas` para recuperação de partes Raw órfãs após cancelamento ou erro ambíguo (issue #269).
- `verificar_manifesto_ou_limpar` verifica se o manifesto realmente foi persistido antes de decidir o rollback, devolvendo `ResultadoVerificacao` com três estados (confirmado, ausente, ilegível).
- `limpar_orfas_do_recurso` varre prefixo e remove partes desprotegidas, excluindo a execução corrente e protegendo execuções com manifesto ilegível.
- `listar_prefixo` na porta `ArmazenamentoRaw` (default vazio) e implementado no adapter S3.
- Varredura pré-execução de órfãs em `ingestao_http`.

### Corrigido

- Erro na verificação de manifesto após escrita ambígua agora é logado (antes era silenciado com `.ok()`).

## [0.48.0] - 2026-11-09

### Adicionado

- Método `remover_lote` na porta `ArmazenamentoRaw` com concorrência limitada, deadline global e coleta de falhas individuais via `FalhaDeRemocao` (issue #270).

### Corrigido

- `remover()` no adapter S3 agora retenta falhas transitórias com backoff exponencial (4 tentativas).
- Rollback de partes HTTP usa `remover_lote` (4 paralelos, 30s deadline) em vez de loop sequencial.
- Chaves removidas com sucesso não são mais reportadas como falha quando o deadline expira.
- Logs de retry identificam a operação (PUT, DELETE, POST) em vez de "gravação" genérica.

## [0.47.4] - 2026-11-09

### Corrigido

- Valida respostas JSON gzip após decodificação limitada, preserva os bytes HTTP originais na Raw e decodifica gzip em fluxo antes do Bronze; rejeita codificações não suportadas ou truncadas (issue #264).

## [0.47.3] - 2026-11-09

### Corrigido

- Faz até três tentativas totais para baixar uma resposta JSON sintaticamente válida, sem publicar tentativas incompletas (issue #263).

## [0.47.2] - 2026-11-09

### Corrigido

- Remove partes novas sem manifesto quando uma execução paginada falha, preservando partes reutilizadas (issue #262).

## [0.47.1] - 2026-11-09

### Corrigido

- Rejeita arquivos HTTP sem tamanho declarado quando o EOF não tem framing verificável; valida JSON grande em fluxo antes de publicar manifesto (issue #261).

## [0.47.0] - 2026-11-08

### Alterado

- Migra candidaturas, bens, votação por seção e despesas pagas do TSE para contratos SQL/DataFusion, preservando schemas, validação de chaves, aliases históricos, filtros e a deduplicação exata das despesas pagas (issue #243).
- Valida unicidade de candidaturas e bens por agregação escalar das chaves, evitando a janela global sobre linhas completas e reduzindo o pico de RSS nos smokes TSE.
- Compacta a validação da chave da votação por seção em uma chave escalar com prefixos de tamanho e limita o executor por recurso a 256 MiB de memória e 8 GiB de spill.
- Ajusta despesas pagas TSE para pool DataFusion de 256 MiB e spill de 8 GiB, com medição em cgroup Docker de 2 GiB.

### Corrigido

- Rejeita respostas JSON HTTP truncadas antes de publicar manifestos Raw e recupera partes inválidas referenciadas por 304 (issue #146).

## [0.46.0] - 2026-11-07

### Adicionado

- Adiciona executor SQL/DataFusion em fluxo e tarefa reutilizável para contratos Silver, com limites de recursos e linhagem explícita (issue #238).

### Alterado

- Registra a arquitetura para SQL versionado executado por Apache DataFusion nas transformações Silver; executor e migração dos contratos serão implementados gradualmente (ADR 0020, épico #236).
- Migra os contratos BCB/SGS e agregados IBGE para SQL/DataFusion, mantém a paridade e o schema publicados, e reprocessa uma vez os dados existentes com regras v2 (issue #239).
- Migra deputados, partidos e legislaturas da Câmara e os processos e detalhes do Senado para SQL/DataFusion, preservando schemas, campos JSON dinâmicos e validação de chaves com regras v2 (issue #240).
- Migra despesas CEAP, tramitações anuais e os sete conjuntos de votações da Câmara para SQL/DataFusion, preservando registros, schema de origem e validação de chaves (issue #241).
- Migra despesas CEAPS, parlamentares, sessões e votos nominais do Senado para SQL/DataFusion; adiciona UDFs genéricas de leitura JSON para o DataFusion 55.2, expande envelopes atuais e legados com `UNNEST` e mantém paridade com as transformações anteriores (issue #242).

## [0.45.0] - 2026-11-06

### Adicionado

- Publica despesas pagas do consolidado BRASIL do TSE em 2024 na Silver, removendo apenas cópias integrais e rejeitando conflitos de chave (issue #189).

## [0.44.0] - 2026-11-06

### Adicionado

- Publica votação por seção do TSE na Silver com chave composta validada, filtros por ano/UF e registro original preservado. Recursos com cabeçalho Bronze incompatível ficam documentados e excluídos (issue #189).

## [0.43.0] - 2026-11-06

### Adicionado

- Publica os bens declarados nacionais do TSE na Silver com chave do candidato e ordem do bem validadas, datas e valores tipados e campos originais preservados (issue #189).

## [0.42.0] - 2026-11-06

### Adicionado

- Publica os registros nacionais de candidaturas do TSE na Silver, com chave composta validada, datas e idade tipadas e preservação dos campos originais (issue #189).

## [0.41.0] - 2026-11-06

### Adicionado

- Publica despesas anuais CEAPS do Senado na Silver com mês, data e valor tipados, validação do código de documento e preservação de registros incompletos ou afetados por CSV malformado (issue #188).

## [0.40.0] - 2026-11-06

### Adicionado

- Publica o histórico anual de tramitações da Câmara na Silver, preservando linhas repetidas quando não há chave de negócio única comprovada (issue #188).

## [0.39.0] - 2026-11-06

### Adicionado

- Publica despesas anuais da CEAP da Câmara na Silver com valores e datas tipados, preservação dos campos originais e sem deduplicação por ID não único (issue #188).

## [0.38.1] - 2026-11-06

### Corrigido

- Reprocessa uma vez as listagens anuais de processos do Senado para substituir Parquets vazios sem colunas por manifestos sem partes, que o DuckDB consegue ignorar.

## [0.38.0] - 2026-11-06

### Adicionado

- Publica o catálogo anual de processos do Senado na Silver, tipando ID e ano e preservando o registro de origem em JSON (parte da issue #188).
- Lê Parquets Bronze legados sem colunas e sem linhas como recursos vazios, usando o schema declarado pelo contrato Silver.

## [0.37.0] - 2026-11-06

### Adicionado

- Publica detalhes de processos do Senado na Silver com ID textual, ano tipado, payload integral preservado e validação de unicidade por recurso anual (parte da issue #188).
- Trata manifestos Bronze válidos sem partes como recursos sem dados, permitindo que reconciliações Silver pulem anos vazios sem confundi-los com corrupção.

## [0.36.1] - 2026-11-06

### Corrigido

- Limita a reconciliação IBGE Silver às fontes agregadas que possuem contrato e preserva votos da Câmara com chave candidata incompleta, reprocessando-os pela regra v2 (issue #188).

## [0.36.0] - 2026-11-06

### Adicionado

- Publica os votos nominais individuais do Senado como relação Silver `votos/ano=AAAA`, preservando a relação de sessões e cada registro de origem (parte da issue #188).

## [0.35.0] - 2026-11-06

### Adicionado

- Adiciona o contrato Silver das votações anuais do Senado, com validação de `codigoSessaoVotacao` e preservação integral da lista de votos aninhada; integra a CLI e a reconciliação periódica (parte da issue #188).

## [0.34.0] - 2026-11-06

### Adicionado

- Adiciona validação de chaves e publicação Silver preservando os registros dos sete conjuntos anuais de votações da Câmara; integra a fonte à CLI e à reconciliação periódica (parte da issue #188).

## [0.33.0] - 2026-11-06

### Adicionado

- Adiciona o contrato Silver da fotografia vigente de deputados em exercício da Câmara, com validação de IDs e integração à CLI/reconciliação ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.32.0] - 2026-11-06

### Adicionado

- Adiciona o contrato Silver de legislaturas da Câmara, com IDs sequenciais, períodos tipados e ano eleitoral; integra `camara-legislaturas` à CLI e à reconciliação Silver ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.31.0] - 2026-11-06

### Adicionado

- Adiciona o contrato Silver do cadastro de partidos da Câmara, valida IDs únicos por recurso e integra a fonte à execução individual, `--todas` e reconciliação periódica ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.30.0] - 2026-11-06

### Adicionado

- Adiciona o contrato Silver de parlamentares por legislatura e integra a publicação ao comando `refinar silver` ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

### Alterado

- Compartilha o fluxo de publicação Silver tipada entre BCB, IBGE e Senado.

### Alterado

- Compartilha o fluxo de publicação Silver tipada entre BCB, IBGE e Senado.

## [0.29.0] - 2026-11-06

### Adicionado

- Publica agregados IBGE na Silver e permite reconciliá-los pela CLI, individualmente ou junto das demais fontes Silver suportadas ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.28.0] - 2026-11-06

### Adicionado

- Adiciona o contrato de transformação Silver para agregados IBGE, preservando o valor original e expondo conversão decimal opcional ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.27.0] - 2026-11-06

### Adicionado

- Gera views `silver_*` no console DuckDB usando somente os manifestos Silver apontados como vigentes, ao lado das views Bronze ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.26.0] - 2026-11-06

### Adicionado

- Registra execuções Silver BCB no painel e adiciona `--todas` e `--intervalo` com pré-checagem para não registrar passadas vazias ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.25.0] - 2026-11-06

### Adicionado

- Publica a primeira tabela Silver BCB/SGS via `refinar silver bcb`, com idempotência por versão/regra, Parquet tipado, manifesto e ponteiro; aborta se o snapshot Bronze mudar durante a transformação ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.24.0] - 2026-11-06

### Adicionado

- Define o primeiro transformador Silver BCB/SGS, com data `Date32` e valor `Decimal128(18,6)`, conversão decimal exata e erro explícito para registros inválidos ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.23.0] - 2026-11-06

### Adicionado

- Escritor Parquet em lotes com schema Arrow tipado para os futuros contratos Silver; valida schema exato por lote e preserva datas, decimais e nulos em arquivo, sem converter para texto ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.22.5] - 2026-11-05

### Documentação

- Confere as 168 partes de prestação de contas TSE 2010 contra os membros do ZIP e reconcilia receitas e despesas de comitês de 2012 entre UFs e `_brasil`. Registra linhas exclusivas, formatos de data e colisões da chave candidata para orientar os contratos Silver ([issue #208](https://github.com/rikemorais/todeolhoaibr/issues/208)).

## [0.22.4] - 2026-11-05

### Documentação

- Inventaria as seis famílias de prestação de contas TSE em 2010 e 2012 nas versões Bronze vigentes, com volumes, diferenças entre partes estaduais e consolidadas e formatos de data por conjunto. Mantém pendentes a chave de lançamento e o leiaute posicional de receitas partidárias de 2012 ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.22.3] - 2026-11-05

### Documentação

- Define o contrato candidato dos quatro conjuntos de contas TSE 2008 e exclui o TXT `leiaute-2008` do catálogo tabular Silver; mede linhas, campos vazios e conversões e registra divergências entre o leiaute do ZIP e os cabeçalhos físicos ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.22.2] - 2026-11-05

### Documentação

- Valida os oito conjuntos de prestação de contas TSE 2004/2006 do Bronze vigente, medindo schemas, duplicatas exatas, datas e valores vazios e conversibilidade. Registra contratos candidatos por ano e tabela sem presumir equivalência entre cabeçalhos distintos ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.22.1] - 2026-11-05

### Documentação

- Valida separadamente os quatro conjuntos de prestação de contas TSE 2002 no Bronze vigente: schemas, grãos candidatos, tipos, nulos e duplicatas. Registra a política candidata de preservar cada linha com linhagem técnica até que a chave de negócio seja comprovada ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.22.0] - 2026-11-05

### Adicionado

- Snapshot de leitura da versão Bronze vigente: valida ponteiro, manifesto, fonte e recurso; baixa apenas partes listadas em fluxo e confere tamanho e SHA-256 antes de entregar lotes à Silver ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.21.0] - 2026-11-05

### Adicionado

- Leitor em lotes das partes Bronze com referência técnica por manifesto, parte, tabela e ordinal da linha. Preserva variantes e duplicatas do TSE para os futuros contratos Silver, sem reprocessar o Bronze ([issue #186](https://github.com/rikemorais/todeolhoaibr/issues/186)).

## [0.20.6] - 2026-11-05

### Documentação

- Define a política candidata das contas TSE 2024: remover apenas 79 cópias exatas em despesas pagas, preservar variantes nos demais conjuntos e rastrear a linha de origem; corrige que o documento, e não a data, eleva a cardinalidade de doador originário ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.20.5] - 2026-11-05

### Documentação

- Rejeita as chaves sequenciais simples dos quatro conjuntos de prestação de contas do TSE em 2024 após validar colisões nos consolidados locais; documenta variantes de atributos e a necessidade de contratos por conjunto e ano ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.20.4] - 2026-11-05

### Documentação

- Valida a chave candidata da votação por seção do TSE em AC e RO nos 15 anos locais e em SP/2024, mantendo explícita a necessidade de conferir as demais UFs e versões ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.20.3] - 2026-11-05

### Documentação

- Valida chaves candidatas das candidaturas e dos bens do TSE em consolidados históricos, identifica colisões das chaves curtas e linhas divergentes nas partes por UF de 2000; registra a pesquisa oficial que mantém pendente o leiaute das receitas partidárias de 2012 ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.20.2] - 2026-11-05

### Documentação

- Valida a chave candidata (`recurso`, `data`) nas 11 séries BCB disponíveis no bronze local e registra o bloqueio de leiaute oficial para as colunas posicionais de receitas partidárias de 2012 do TSE ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.20.1] - 2026-11-05

### Corrigido

- Os 27 TXT de `receitas_partidos_2012_<sigla>` sem cabeçalho preservam a primeira linha como dado no bronze e recebem colunas posicionais. O recurso de prestação de contas de 2012 ganha um marcador de regra para ser reprocessado uma vez pelo agendador, mesmo sem mudança na Raw ([issue #194](https://github.com/rikemorais/todeolhoaibr/issues/194)).

## [0.20.0] - 2026-11-05

### Adicionado

- Selos de camada no painel com cores próprias: Bronze marrom médio, Silver azul, Gold amarelo sol e Diamond roxo; Raw permanece cinza. Os nomes e estilos das camadas futuras ficam prontos para aparecer quando as respectivas execuções forem implementadas.

## [0.19.3] - 2026-11-05

### Documentação

- Registra a validação local de chaves candidatas da silver para séries, território, fontes legislativas e recortes do TSE; identifica chaves não únicas e um cabeçalho antigo do TSE que exige investigação antes da materialização ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.19.2] - 2026-11-05

### Documentação

- Esclarece como processar o bronze em uma instalação nova e após atualizar uma instalação que já tem Raw, incluindo o agendador automático, a passada manual e a conferência dos Parquets.

## [0.19.1] - 2026-11-05

### Documentação

- Início do contrato da camada silver: ADR 0020 proposto, glossário do refino e matriz das 26 entradas bronze com grão e chaves candidatas, evidências das amostras locais e validações pendentes ([issue #185](https://github.com/rikemorais/todeolhoaibr/issues/185)).

## [0.19.0] - 2026-11-05

### Adicionado

- Bronze para fontes em **JSON de API**, via um `DecodificadorJson` genérico (array de registros no topo ou sob uma chave; campos viram colunas de texto, aninhados viram JSON compacto): `bcb`, `ipeadata`, `camara-tramitacoes`, `camara-deputados`, `camara-partidos`, `camara-legislaturas`, `ibge-estados`, `ibge-regioes`, `ibge-municipios`, `senado-processos` e `senado-votacoes` ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- Bronze para os **agregados do IBGE** (API v3, JSON aninhado): `ibge-ipca`, `ibge-inpc`, `ibge-pib-municipios`, `ibge-pib-trimestral`, `ibge-pnad-desocupacao` e `ibge-populacao-municipios`. Um `DecodificadorIbgeAgregados` explode a série aninhada em uma linha por (variável, localidade, período) ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- Bronze para `senado-parlamentares` (array aninhado fundo no JSON do Senado); o `DecodificadorJson` passou a aceitar um **caminho** de chaves até o array ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- Bronze para `senado-processos-detalhes` (um JSON por processo, ~163k arquivos): um decodificador **agrega** todos os processos de um ano em uma tabela (uma linha por processo), em vez de gerar um Parquet por arquivo. A `TarefaDeBronze` passou a decodificar as partes de um recurso em bloco, permitindo essa agregação ([issue #177](https://github.com/rikemorais/todeolhoaibr/issues/177)).
- O decodificador ZIP passou a aceitar também arquivos `.txt` (os anos antigos do TSE usam `.txt` no lugar de `.csv`, mesmo formato `;`/Latin-1) ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- **Refino em fluxo de ponta a ponta** para arquivos grandes ([issue #171](https://github.com/rikemorais/todeolhoaibr/issues/171)): o part do raw é baixado do S3 **direto para um arquivo temporário** (novo `ArmazenamentoRaw::ler_fluxo`), o ZIP é lido do disco, cada CSV é decodificado em fluxo (Latin-1→UTF-8 on the fly) e o Parquet é escrito direto em arquivo — sem carregar o ZIP (de >1 GB), o CSV nem o Parquet inteiros na memória. Com isso entram no bronze **`tse-prestacao-contas`** e **`tse-votacao-secao`** (CSVs consolidados de vários GB), e `tse-candidaturas`/`tse-bens` usam o mesmo caminho.

### Corrigido

- O console SQL lista **todas** as tabelas, recriando as views a cada carregamento (fontes refinadas depois que o serviço subiu passam a aparecer sem reiniciar) e tolerando a view de uma fonte sem dados num período.

## [0.18.0] - 2026-11-04

### Adicionado

- **Console SQL web** próprio e self-hosted para o bronze, no serviço `consulta` (`docker compose up -d consulta` → `http://localhost:4213`): editor SQL + lista de tabelas, rodando DuckDB nativo sobre as views do bronze, sem depender da nuvem MotherDuck (que derrubava a UI oficial — [issue #167](https://github.com/rikemorais/todeolhoaibr/issues/167)). A Local UI oficial segue disponível em `docker compose run --rm --service-ports consulta ui`, e o CLI offline em `consulta sql`.
- O painel distingue a **camada** de cada execução com um selo **Raw** (ingestão) ou **Bronze** (refino), no cartão e no detalhe. Registros antigos, sem o campo, aparecem como `raw` ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- Bronze para os pacotes do **TSE** (ZIP com vários CSVs por UF, `;`, Latin-1): `tse-candidaturas` e `tse-bens`. Um `DecodificadorZipCsv` parametrizável passa a atender tanto a CEAP da Câmara quanto o TSE (o decodificador específico da Câmara foi removido). `tse-prestacao-contas` ficou de fora por ora (CSVs consolidados de vários GB e anos antigos em `.txt` aninhado — [issue #171](https://github.com/rikemorais/todeolhoaibr/issues/171)) ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).

### Corrigido

- Refino não estoura mais a memória em ZIPs com muitas tabelas (ex.: um CSV por UF no TSE): cada Parquet decodificado vai para um **arquivo temporário em disco** assim que é gerado, e o envio ao bronze lê uma parte por vez, em vez de manter todas em memória ([issue #164](https://github.com/rikemorais/todeolhoaibr/issues/164)).

## [0.17.0] - 2026-11-04

### Adicionado

- Bronze para mais fontes (CSV solto): `senado-despesas` (CEAPS, `;`, Latin-1, com linha de preâmbulo) e `camara-votacoes` (`;`, UTF-8 com BOM). Reusa o escritor Parquet em lotes; novo `DecodificadorCsv` parametrizável (separador, linhas de preâmbulo) e remoção de BOM ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- Disparo automático do bronze por **reconciliação agendada** ([ADR 0019](docs/adr/0019-disparo-do-bronze-por-reconciliacao.md)): o comando `refinar bronze` ganhou `--todas` (refina todas as fontes do catálogo) e `--intervalo <segundos>` (repete a reconciliação); e o serviço `agendador` no compose roda isso em laço (padrão 1h, via `TODEOLHO_REFINO_INTERVALO`), subindo junto com o stack. Como o bronze é idempotente, passadas sem mudança são quase instantâneas e não registram execução no painel ([issue #168](https://github.com/rikemorais/todeolhoaibr/issues/168)).
- Serviço `consulta` com **DuckDB** como "Athena local" ([ADR 0018](docs/adr/0018-motor-de-consulta-duckdb.md)): consulta o `bronze` em Parquet **somente-leitura**, lendo no lugar (filesystem e `s3://` via `httpfs`), sem mover os dados. Cria uma view por tabela (`bronze_<fonte>_<recurso>`) a partir da versão vigente de cada partição. A **Local UI** abre em `http://localhost:4213` (`docker compose up -d consulta`) e há um caminho **SQL offline** (`docker compose run --rm consulta sql`). Documentado no README e em `docs/refino/bronze.md` ([issue #158](https://github.com/rikemorais/todeolhoaibr/issues/158)).

## [0.16.0] - 2026-11-04

### Adicionado

- Camada **bronze** do medalhão: o novo crate `refino` decodifica a camada `raw` (descompacta ZIP, reencoda para UTF-8, parseia CSV/JSON) e grava **Parquet** no bucket `bronze`, 1:1 com a origem e sem regra de negócio. O comando `todeolho refinar bronze <fonte>` descobre os recursos ingeridos, roda no mesmo executor e painel da ingestão, e é idempotente (só reprocessa quando o `raw` muda). Primeira fonte: `camara-despesas`. As tabelas são consultadas com DuckDB ([ADR 0018](docs/adr/0018-motor-de-consulta-duckdb.md)) ([issue #151](https://github.com/rikemorais/todeolhoaibr/issues/151)).

## [0.15.0] - 2026-11-03

### Adicionado

- Fonte `ipeadata` com séries socioeconômicas regionais do Ipeadata (IPEA): renda per capita, índice de Gini, proporção de pobres e de extremamente pobres (Atlas do Desenvolvimento Humano, por município) e o IVS (Índice de Vulnerabilidade Social). Uma requisição por série traz todos os valores em JSON OData, guardados opacos em `raw/ipeadata/series/`, filtrável por `serie` ([issue #32](https://github.com/rikemorais/todeolhoaibr/issues/32)).
- Fonte sob demanda `tse-candidaturas` com o registro de candidaturas (desde 1994) e os bens declarados dos candidatos (desde 2006) do TSE, um arquivo por eleição, nacional, filtrável por `ano` e `tipo` e guardado opaco em `raw/tse/` ([issue #58](https://github.com/rikemorais/todeolhoaibr/issues/58)).
- Fonte sob demanda `ibge-pib-municipios` com o PIB dos Municípios (agregado 5938) e a população residente estimada (agregado 6579) do IBGE, por ano e por município (`N6`), desde 2001/2002. Cada ano é uma tarefa (a API dá erro ao pedir todos os municípios de vários períodos de uma vez), guardada opaca em `raw/ibge/`; o PIB per capita é derivado no refino a partir de PIB ÷ população. Filtrável por `ano` e `indicador` ([issue #30](https://github.com/rikemorais/todeolhoaibr/issues/30)).

## [0.14.0] - 2026-11-03

### Adicionado

- Fonte `bcb` com séries macroeconômicas do SGS (Sistema Gerenciador de Séries Temporais) do Banco Central: juros (SELIC, CDI), câmbio (dólar), inflação (IPCA, IPCA 12m, INPC, IGP-M), atividade (IBC-Br), crédito (inadimplência, crédito/PIB) e fiscal (dívida líquida/PIB). Uma requisição por série traz a história completa em JSON, guardada opaca em `raw/bcb/series/`, filtrável por `serie` ([issue #56](https://github.com/rikemorais/todeolhoaibr/issues/56)).

## [0.13.0] - 2026-11-03

### Adicionado

- Fonte sob demanda `tse-prestacao-contas` com a prestação de contas de campanha do TSE (receitas e despesas dos candidatos): um arquivo ZIP por eleição, nacional, desde 2002, filtrável por `ano` e guardado opaco em `raw/tse/prestacao-contas/`. A convenção de nome do arquivo varia por era eleitoral e é resolvida pela fonte ([issue #28](https://github.com/rikemorais/todeolhoaibr/issues/28)).

## [0.12.0] - 2026-11-03

### Adicionado

- Fonte sob demanda `senado-despesas` com as despesas da CEAPS (Cota para o Exercício da Atividade Parlamentar dos Senadores): um arquivo CSV por ano, nacional, desde 2008, filtrável por `ano` e guardado opaco em `raw/senado/despesas/` ([issue #26](https://github.com/rikemorais/todeolhoaibr/issues/26)).

## [0.11.0] - 2026-11-03

### Mudado

- O menu carrega muito mais rápido no passo "Consultando o tamanho dos dados...": a estimativa ganha dois modos (`PrecisaoDaEstimativa`). O menu usa o modo rápido, em que uma cópia completa e íntegra na Raw vale zero sem consultar a origem (o mesmo atalho que as fontes de API já usavam), evitando um `HEAD` por arquivo num host limitado (a Câmara serve 5 req/s e `camara-votacoes` tem centenas de arquivos); a checagem de espaço em disco antes de executar mantém o modo exato (confere a origem), só nas tarefas escolhidas. As fontes passam a ser estimadas em paralelo. A idempotência não muda: a rodada real continua fazendo a pré-checagem condicional por arquivo ([issue #137](https://github.com/rikemorais/todeolhoaibr/issues/137)).

## [0.10.1] - 2026-11-03

### Corrigido

- Menu de fontes alinha a coluna `Falta baixar` uma coluna depois do nome de fonte mais longo: a largura da coluna de nomes passa a ser calculada em tempo de execução, então nomes longos (`senado-processos-detalhes`, `camara-tramitacoes`) não empurram mais os valores para a direita ([issue #134](https://github.com/rikemorais/todeolhoaibr/issues/134)).

## [0.10.0] - 2026-11-02

### Adicionado

- Indicadores macro do IBGE na fonte `ibge`: IPCA e INPC (inflação mensal), PIB trimestral e PNAD Contínua (desocupação por UF), baixando a série completa do SIDRA (agregados v3) e gravando a resposta opaca na Raw para o refino ([issue #57](https://github.com/rikemorais/todeolhoaibr/issues/57)).
- Percentual de progresso por tarefa em tempo real no painel: tarefas que baixam arquivo reportam bytes baixados e total durante a execução, e o painel mostra a porcentagem, uma barra e `baixado de total` enquanto a tarefa roda ([issue #128](https://github.com/rikemorais/todeolhoaibr/issues/128)).

### Mudado

- `camara-tramitacoes` passa a baixar os arquivos anuais em lote dos Dados Abertos (um por ano) em vez de percorrer a API proposição a proposição, trocando centenas de milhares de requisições por ~26 downloads e tornando a rodada incremental: o ano sem mudança responde `304` (`If-None-Match`) e é pulado ([issue #127](https://github.com/rikemorais/todeolhoaibr/issues/127)).

### Corrigido

- Painel volta a mostrar `-` (em vez de `0 B`) no volume das tarefas de API em execução, que não baixam arquivo e não têm tamanho total conhecido ([issue #131](https://github.com/rikemorais/todeolhoaibr/issues/131)).

## [0.9.0] - 2026-11-02

### Adicionado

- Fonte sob demanda `camara-tramitacoes` preserva os históricos oficiais das proposições por ano, incluindo órgão, data, situação e descrição dos passos ([issue #113](https://github.com/rikemorais/todeolhoaibr/issues/113)).

## [0.8.0] - 2026-11-02

### Adicionado

- Fonte sob demanda `senado-processos-detalhes` preserva detalhes, informes e movimentações por processo para registrar o histórico de tramitação e os eventos de arquivamento publicados pela API ([issue #112](https://github.com/rikemorais/todeolhoaibr/issues/112)).

## [0.7.0] - 2026-11-02

### Adicionado

- Fontes sob demanda `senado-processos` (matérias desde 1826) e `senado-parlamentares` (composição por legislatura desde 1991), com respostas preservadas na Raw para o refino ([issue #94](https://github.com/rikemorais/todeolhoaibr/issues/94)).

## [0.6.0] - 2026-11-02

### Adicionado

- Gravações S3 de objetos, início e conclusão multipart repetem falhas de rede e respostas transitórias com tentativas limitadas, backoff e jitter; erros permanentes falham imediatamente (issue #90).

### Corrigido

- Remove da Raw o objeto da parte quando a transferência falha na validação final de tamanho (issue #97).

## [0.5.1] - 2026-11-02

### Corrigido

- As fontes anuais da Câmara passam a incluir o ano corrente automaticamente; um arquivo do ano corrente ainda não publicado é ignorado sem ocultar a ausência de arquivos históricos (issue #95).

## [0.5.0] - 2026-11-02

### Adicionado

- O menu mostra quanto falta baixar por fonte e um total conhecido, sinalizando valores parciais; após a escolha, exibe a estimativa das tarefas selecionadas (issue #96).
- Enter no primeiro prompt do menu seleciona todas as fontes; `q` sai sem executar (issue #96).
- Perfil HTTP opcional por fonte, com credencial por variável de ambiente e limite de requisições compartilhado por host (issue #70).

### Corrigido

- O menu deixa de consultar metadados de todas as fontes `sob_demanda` ao abrir e mostra um erro específico para combinações de filtros sem tarefas (issue #89).
- Respostas HTTP 401/403 agora falham claramente também nas consultas de metadados de arquivos, sem serem tratadas como tamanho desconhecido.

## [0.4.0] - 2026-11-02

### Adicionado

- Site de documentação no GitHub Pages com Material for MkDocs, versionado com `mike`, incluindo a referência de API (`rustdoc`) sob `/api` ([issue #83](https://github.com/rikemorais/todeolhoaibr/issues/83)).
- Fonte `camara-despesas` (sob demanda) com as despesas da CEAP (Cota para o Exercício da Atividade Parlamentar): um arquivo anual, desde 2008, filtrável por `ano` e guardado em `raw/camara/despesas/` ([issue #25](https://github.com/rikemorais/todeolhoaibr/issues/25)).
- Fonte `camara-votacoes` (sob demanda) com proposições e votações nominais da Câmara ("quem votou em quê"): arquivos anuais em lote de 7 conjuntos (incluindo `votacoesVotos`, o voto de cada deputado), desde 2001, filtráveis por `ano` e `conjunto`, guardados em `raw/camara/votacoes/` ([issue #86](https://github.com/rikemorais/todeolhoaibr/issues/86)).
- Fonte `senado-votacoes` (sob demanda) com matérias e votações nominais do Senado ("quem votou em quê"): uma consulta por ano ao serviço `votacao` (com o voto de cada senador embutido), desde 1991, filtrável por `ano` e guardada em `raw/senado/votacoes/` ([issue #87](https://github.com/rikemorais/todeolhoaibr/issues/87)).

### Corrigido

- Download de arquivos grandes resiliente a quedas de conexão: ao cair no meio, a `TarefaDeArquivo` **retoma** do byte exato já recebido via HTTP `Range` (com `If-Range` para garantir o mesmo arquivo), em vez de recomeçar do zero. Resolve as falhas dos CSVs grandes da Câmara (30–56 MB), que a origem derruba no meio, sem perder nem duplicar byte ([issue #92](https://github.com/rikemorais/todeolhoaibr/issues/92)).

## [0.3.0] - 2026-11-01

### Adicionado

- Publicação do ponteiro `_ultima_versao.json` resistente a sobrescrita por uma rodada mais antiga, comparando o início da execução ([issue #16](https://github.com/rikemorais/todeolhoaibr/issues/16)).
- Gate de cobertura de documentação no CI (`cargo doc` com `-D warnings`) e `#![warn(missing_docs)]` nas bibliotecas, para a documentação não regredir ([issue #20](https://github.com/rikemorais/todeolhoaibr/issues/20)).
- Gate de formatação e lint no CI (`cargo fmt --check` e `cargo clippy -D warnings`), barrando PRs fora do padrão ([issue #4](https://github.com/rikemorais/todeolhoaibr/issues/4)).
- Diagramas de arquitetura e de fluxo da ingestão (Archify), em `docs/diagramas`, com prévia no README ([issue #7](https://github.com/rikemorais/todeolhoaibr/issues/7)).

## [0.2.1] - 2026-10-31

### Adicionado

- Documentação completa (100%) da API pública das bibliotecas (`nucleo`, `infraestrutura`, `fontes`, `painel`) e os primeiros doctests verificados pelo `cargo test` ([issue #6](https://github.com/rikemorais/todeolhoaibr/issues/6)).

## [0.2.0] - 2026-10-31

Pré-checagem idempotente: rodar o processo de novo não rebaixa nem duplica o que já está na camada Raw.

### Adicionado

- Pré-checagem idempotente na ingestão: antes de buscar, confere a Raw (manifesto de procedência com SHA-256 e o tamanho de cada parte) e só (re)ingere o que está **ausente, menor, desatualizado ou incompleto** ([issue #13](https://github.com/rikemorais/todeolhoaibr/issues/13)). A integridade das partes é por tamanho (detecta ausência e truncamento), barata em memória; ver [ADR 0012](docs/adr/0012-pre-checagem-idempotente.md).
- Requisição condicional (`If-None-Match`) por página nas APIs paginadas: 304 reaproveita a página guardada, 200 reingere; páginas inalteradas não são reescritas.
- O painel mostra, por tarefa, se foi reaproveitada ou reingerida e o motivo.

### Alterado

- O porto `ClienteHttp` ganha requisição condicional e `ArmazenamentoRaw` ganha a consulta de `tamanho` (HEAD), usada na verificação de integridade sem baixar o arquivo. Ver [ADR 0012](docs/adr/0012-pre-checagem-idempotente.md).

## [0.1.0] - 2026-10-31

Primeira versão, com a ingestão de dados públicos para a camada Raw.

### Adicionado

- Fontes de dados `ibge` (regiões, estados e municípios), `camara` (legislaturas, partidos e deputados em exercício) e `tse` (votos por seção eleitoral, de 1998 a 2026).
- Menu de terminal para escolher o que ingerir, com o tamanho de cada fonte, ano e UF.
- Filtros por etiqueta na linha de comando, como `--filtro ano=2024 --filtro uf=AC`.
- Verificação de espaço em disco antes de cada execução, recusando o que não cabe.
- Camada Raw imutável, compatível com S3, com manifesto de procedência e SHA-256 de cada arquivo.
- Transferência de arquivos grandes sem carregá-los na memória, com novas tentativas e limpeza de transferências interrompidas.
- Retomada de cargas interrompidas, sem baixar de novo o que não mudou na origem.
- Painel web de execuções em `http://localhost:8080`, com histórico, DAG e erros de cada tarefa.
- Navegador de arquivos em `http://localhost:7071`.
- Ambiente completo em Docker, sem necessidade de conta ou token.
- Registros de decisão de arquitetura em `docs/adr`.
- Integração contínua que roda os testes do workspace (`cargo test`) em cada pull request.
- Dependabot para `cargo`, `github-actions` e `docker`, com atualizações semanais.
- Licença dual MIT OR Apache-2.0.
