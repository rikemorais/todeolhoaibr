WITH go_base AS (
    SELECT
        'GO' AS uf,
        TRY_CAST(TRY_CAST("ANOMES" AS BIGINT) / 100 AS SMALLINT) AS ano,
        "ORGAO" AS orgao,
        TRY_CAST(replace(replace("VALORLIQUIDO", '.', ''), ',', '.') AS DOUBLE) AS remuneracao_liquida
    FROM rem_go
    WHERE "ANOMES" IS NOT NULL AND "ORGAO" IS NOT NULL
),
mg_base AS (
    SELECT
        'MG' AS uf,
        TRY_CAST(TRY_CAST(mes_ano AS BIGINT) % 10000 AS SMALLINT) AS ano,
        orgao_exercicio AS orgao,
        TRY_CAST(replace(replace(remuneracao_liquida, '.', ''), ',', '.') AS DOUBLE) AS remuneracao_liquida
    FROM rem_mg
    WHERE mes_ano IS NOT NULL AND orgao_exercicio IS NOT NULL
),
unificado AS (
    SELECT uf, ano, orgao, remuneracao_liquida FROM go_base WHERE ano IS NOT NULL AND remuneracao_liquida IS NOT NULL
    UNION ALL
    SELECT uf, ano, orgao, remuneracao_liquida FROM mg_base WHERE ano IS NOT NULL AND remuneracao_liquida IS NOT NULL
)
SELECT
    uf,
    ano,
    orgao,
    CAST(COUNT(*) AS BIGINT) AS total_servidores,
    SUM(remuneracao_liquida) AS total_remuneracao_liquida,
    AVG(remuneracao_liquida) AS media_remuneracao_liquida,
    'gold-remuneracao-estadual-v1' AS _tdoa_gold_regra
FROM unificado
GROUP BY uf, ano, orgao
ORDER BY uf, ano, orgao
