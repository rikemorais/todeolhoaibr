-- gold_ibge_macro: séries macroeconômicas nacionais (IPCA, INPC, PIB trimestral, desocupação).
-- Grão mensal (IPCA/INPC); PIB e PNAD são trimestrais e ficam no último mês do trimestre.
-- Usa aritmética inteira para extrair ano/mês de periodo (YYYYMM) pois DataFusion
-- não tem SUBSTRING habilitado.
WITH ipca AS (
    SELECT
        CAST(CAST(periodo AS BIGINT) / 100 AS SMALLINT) AS ano,
        CAST(CAST(periodo AS BIGINT) % 100 AS SMALLINT) AS mes,
        CAST(valor_decimal AS DOUBLE) AS ipca
    FROM ibge_ipca
    WHERE periodo IS NOT NULL AND valor_decimal IS NOT NULL
),
inpc AS (
    SELECT
        CAST(CAST(periodo AS BIGINT) / 100 AS SMALLINT) AS ano,
        CAST(CAST(periodo AS BIGINT) % 100 AS SMALLINT) AS mes,
        CAST(valor_decimal AS DOUBLE) AS inpc
    FROM ibge_inpc
    WHERE periodo IS NOT NULL AND valor_decimal IS NOT NULL
),
pib AS (
    SELECT
        CAST(CAST(periodo AS BIGINT) / 100 AS SMALLINT) AS ano,
        CAST((CAST(periodo AS BIGINT) % 100) * 3 AS SMALLINT) AS mes,
        valor_decimal AS pib_trimestral
    FROM ibge_pib_trimestral
    WHERE periodo IS NOT NULL AND valor_decimal IS NOT NULL
),
pnad AS (
    SELECT
        CAST(CAST(periodo AS BIGINT) / 100 AS SMALLINT) AS ano,
        CAST((CAST(periodo AS BIGINT) % 100) * 3 AS SMALLINT) AS mes,
        CAST(valor_decimal AS DOUBLE) AS taxa_desocupacao
    FROM ibge_pnad_desocupacao
    WHERE periodo IS NOT NULL AND valor_decimal IS NOT NULL
)
SELECT
    COALESCE(i.ano, n.ano) AS ano,
    COALESCE(i.mes, n.mes) AS mes,
    i.ipca,
    n.inpc,
    p.pib_trimestral,
    d.taxa_desocupacao,
    'gold-ibge-macro-v1' AS _tdoa_gold_regra
FROM ipca i
FULL OUTER JOIN inpc n ON i.ano = n.ano AND i.mes = n.mes
LEFT JOIN pib p ON COALESCE(i.ano, n.ano) = p.ano
    AND COALESCE(i.mes, n.mes) = p.mes
LEFT JOIN pnad d ON COALESCE(i.ano, n.ano) = d.ano
    AND COALESCE(i.mes, n.mes) = d.mes
ORDER BY ano, mes
