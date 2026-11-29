-- gold_ibge_por_municipio: PIB, população e renda per capita por município+ano.
-- pib_municipios e populacao_municipios: formato IBGE Agregados (periodo = ano como string).
-- renda_per_capita: formato IBGE Sidra (municipio_id, censo como campo regular).
WITH pib AS (
    SELECT
        CAST(localidade_id AS INT) AS codigo_municipio_ibge,
        CAST(periodo AS SMALLINT) AS ano,
        SUM(valor_decimal) AS pib
    FROM ibge_pib_municipios
    WHERE localidade_id IS NOT NULL AND periodo IS NOT NULL
    GROUP BY localidade_id, periodo
),
pop AS (
    SELECT
        CAST(localidade_id AS INT) AS codigo_municipio_ibge,
        CAST(periodo AS SMALLINT) AS ano,
        SUM(valor_decimal) AS populacao
    FROM ibge_populacao_municipios
    WHERE localidade_id IS NOT NULL AND periodo IS NOT NULL
    GROUP BY localidade_id, periodo
),
renda AS (
    SELECT
        CAST(municipio_id AS INT) AS codigo_municipio_ibge,
        CAST(ano_censo AS SMALLINT) AS ano,
        SUM(valor_decimal) AS renda_per_capita
    FROM ibge_renda_per_capita
    WHERE municipio_id IS NOT NULL AND ano_censo IS NOT NULL
    GROUP BY municipio_id, ano_censo
)
SELECT
    COALESCE(pib.codigo_municipio_ibge, pop.codigo_municipio_ibge,
             renda.codigo_municipio_ibge) AS codigo_municipio_ibge,
    COALESCE(pib.ano, pop.ano, renda.ano) AS ano,
    CAST(pop.populacao AS BIGINT) AS populacao,
    pib.pib,
    CASE WHEN pop.populacao > 0
         THEN CAST(pib.pib / pop.populacao AS DECIMAL(20, 2))
         ELSE NULL END AS pib_per_capita,
    renda.renda_per_capita,
    'gold-ibge-por-municipio-v1' AS _tdoa_gold_regra
FROM pib
FULL OUTER JOIN pop
    ON pib.codigo_municipio_ibge = pop.codigo_municipio_ibge AND pib.ano = pop.ano
FULL OUTER JOIN renda
    ON COALESCE(pib.codigo_municipio_ibge, pop.codigo_municipio_ibge) = renda.codigo_municipio_ibge
    AND COALESCE(pib.ano, pop.ano) = renda.ano
ORDER BY codigo_municipio_ibge, ano
