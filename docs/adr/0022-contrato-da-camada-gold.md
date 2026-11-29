# 0022. Contrato da camada Gold

- **Status:** Aceito
- **Data:** 2026-11-29

## Contexto

O [ADR 0015](0015-arquitetura-de-dados-em-medalhao.md) nomeou cinco camadas (raw → bronze → silver → gold → diamond) e definiu que a **gold** contém dados *agregados e modelados para análise e consumo*: cruzamentos por `município + ano`, indicadores derivados, prontos para o painel e as consultas analíticas. Com a silver completa (132 views cobrindo todas as 125 fontes bronze a partir da v0.142.0), é hora de materializar a gold e fixar suas regras.

## Decisão

### Grão padrão

Toda view gold municipal usa a chave `codigo_municipio_ibge` (Int32) + `ano` (Int16). Fontes internacionais usam `codigo_pais` (Utf8) + `ano` (Int16). Séries macroeconômicas nacionais usam `ano` (Int16) + `mes` (Int16). A chave do grão é a chave primária da view — sem duplicatas.

### Entrada e saída

A gold **lê da silver** (Parquets no bucket `silver`) e **escreve no bucket `gold`**. Nunca reescreve a silver, e nunca lê o bronze ou o raw diretamente — cada camada lê somente a anterior. A execução usa o mesmo motor SQL/DataFusion dos contratos silver, registrando as views silver como tabelas antes de executar o SQL de agregação.

### Unificação temporal

Tabelas silver particionadas por período (TSE por eleição, câmara por legislatura, BCB por série) são consolidadas via UNION ALL na gold, com `ano` como coluna explícita. A silver preserva a partição da origem; a gold elimina a fragmentação.

### Dimensões

Tabelas `gold_dim_*` (municípios, estados, regiões, auxiliares CNPJ) são materializadas como a primeira fase. Servem de JOIN para todas as agregações subsequentes e fornecem o crosswalk entre códigos (Receita Federal → IBGE, siconfi → IBGE).

### Linhagem

Cada view gold projeta `_tdoa_gold_regra` (Utf8) com a versão do contrato que a produziu (ex.: `gold-ibge-municipal-v1`). A referência à silver de entrada fica no manifesto de execução, não nas linhas — o volume de saída é menor e a rastreabilidade por manifesto é suficiente.

### Versionamento

Segue a convenção silver: `regra=<nome>-v<N>`. O reprocessamento ocorre quando a regra muda; a idempotência compara `versao_silver_entrada|regra=<gold>`.

### Publicação e manifesto

O resultado é publicado como Parquet no bucket `gold`, com ponteiro `_ultima_versao.json` e manifesto — mesma estrutura da silver. O motor de consulta (DuckDB) lê o `gold` da mesma forma que já lê `silver` e `bronze`.

## Consequências

- O motor de consulta (gerar_views.py) precisa varrer o bucket `gold` além de `bronze` e `silver`.
- O bucket `gold` é mais leve que o `silver` (dados agregados, menos linhas), mas contém JOINs cruzados que a silver não tem.
- A gold é **reprocessável**: pode ser recalculada inteiramente a partir da silver vigente, sem perda.
- O painel passa a consumir a gold em vez da silver para consultas analíticas; a silver permanece disponível para inspeção granular.

## Alternativas consideradas

- **Views materializadas no DuckDB em vez de Parquet no S3:** mais simples, mas não persiste entre reinícios do container e não segue o medalhão. Rejeitada.
- **Gold calculada em tempo real (views SQL sobre silver):** performance inaceitável para JOINs cruzados com centenas de milhões de linhas. Rejeitada.
