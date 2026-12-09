# Registros de Decisão de Arquitetura (ADRs)

Cada ADR registra uma decisão arquitetural: o contexto, o que foi decidido e o que
aceitamos como consequência. ADRs aceitos não são reescritos. Quando uma decisão muda,
criamos um novo ADR e marcamos o anterior como substituído.

Para registrar uma decisão, copie [`modelo.md`](modelo.md) com o próximo número.

| ADR | Decisão | Status |
| --- | --- | --- |
| [0001](0001-registrar-decisoes-com-adrs.md) | Registrar decisões com ADRs, em português do Brasil | Aceito |
| [0002](0002-monorepo-em-camadas.md) | Monorepo Cargo em camadas, aplicando SOLID e POO | Aceito |
| [0003](0003-dagron-core-com-executor-proprio.md) | `dagron-core` para o grafo, com executor próprio | Aceito |
| [0004](0004-factory-method-para-fontes.md) | Factory Method para adicionar fontes de dados | Aceito |
| [0005](0005-armazenamento-s3-com-versitygw.md) | API S3 servida pelo versitygw, em vez do LocalStack | Aceito |
| [0006](0006-layout-da-camada-raw.md) | Layout imutável da camada Raw, com manifesto | Aceito |
| [0007](0007-docker-para-maquinas-modestas.md) | Docker como única dependência, pensando em máquinas modestas | Aceito |
| [0008](0008-painel-de-execucoes.md) | Painel próprio de execuções, alimentado por um histórico no armazenamento | Aceito |
| [0009](0009-interface-de-arquivos.md) | Interface web do versitygw para navegar pelos arquivos | Aceito |
| [0010](0010-selecao-e-arquivos-grandes.md) | Seleção com aviso de espaço e ingestão de arquivos grandes | Aceito |
| [0011](0011-versionamento-e-commits.md) | Versionamento semântico e Conventional Commits | Aceito |
| [0012](0012-pre-checagem-idempotente.md) | Pré-checagem idempotente antes de ingerir | Aceito |
| [0013](0013-autenticacao-e-limite-de-taxa-no-cliente-http.md) | Autenticação e limite de taxa como preocupação de borda no cliente HTTP | Aceito |
| [0014](0014-raw-opaca-e-refino-em-estagio-separado.md) | Camada Raw opaca em bytes e refino em estágio separado | Proposto |
| [0015](0015-arquitetura-de-dados-em-medalhao.md) | Arquitetura de dados em medalhão (raw → bronze → silver → gold → diamond) | Proposto |
| [0016](0016-documentacao-com-material-for-mkdocs.md) | Documentação como site estático com Material for MkDocs no GitHub Pages | Aceito |
| [0017](0017-fontes-organizadas-por-pasta.md) | Fontes organizadas por pasta, uma por fonte, sem prefixo no nome dos arquivos | Aceito |
| [0018](0018-motor-de-consulta-duckdb.md) | DuckDB para consultar Parquet no armazenamento | Aceito |
| [0019](0019-disparo-do-bronze-por-reconciliacao.md) | Disparo do bronze por reconciliação agendada | Aceito |
| [0020](0020-contrato-da-camada-silver.md) | Contratos, publicação e execução SQL da camada silver | Aceito |
| [0021](0021-bronze-nao-publica-manifesto-vazio.md) | Bronze não publica manifesto vazio | Aceito |
| [0022](0022-contrato-da-camada-gold.md) | Contrato da camada Gold | Aceito |
| [0023](0023-release-com-cargo-release.md) | Release automatizado com cargo-release | Aceito |
| [0024](0024-auditoria-de-dependencias-no-ci.md) | Auditoria de dependências no CI com cargo-deny | Aceito |
