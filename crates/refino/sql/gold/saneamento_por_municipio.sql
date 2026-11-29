-- gold_saneamento_por_municipio: cobertura de água, esgoto e resíduos por município+ano.
-- O ano não está embutido no parquet (é partição hive); extraímos de _tdoa_origem_manifesto.
WITH agua AS (
    SELECT
        CAST("cod_IBGE" AS INT) AS codigo_municipio_ibge,
        CAST(split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1) AS SMALLINT) AS ano,
        SUM(TRY_CAST("GTA0005" AS BIGINT)) AS pop_atendida_agua,
        MAX(TRY_CAST("IAG0001" AS DOUBLE)) AS pct_cobertura_agua
    FROM snis_agua
    WHERE "cod_IBGE" IS NOT NULL
    GROUP BY "cod_IBGE", split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1)
),
esgoto AS (
    SELECT
        CAST("cod_IBGE" AS INT) AS codigo_municipio_ibge,
        CAST(split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1) AS SMALLINT) AS ano,
        SUM(TRY_CAST("GTE0006" AS BIGINT)) AS pop_atendida_esgoto,
        MAX(TRY_CAST("IES0001" AS DOUBLE)) AS pct_cobertura_esgoto
    FROM snis_esgoto
    WHERE "cod_IBGE" IS NOT NULL
    GROUP BY "cod_IBGE", split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1)
),
residuos AS (
    SELECT
        CAST("Cod_IBGE" AS INT) AS codigo_municipio_ibge,
        CAST(split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1) AS SMALLINT) AS ano,
        SUM(TRY_CAST("GTR0105" AS DOUBLE)) AS residuos_coletados_ton
    FROM snis_residuos
    WHERE "Cod_IBGE" IS NOT NULL
    GROUP BY "Cod_IBGE", split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1)
)
SELECT
    COALESCE(a.codigo_municipio_ibge, e.codigo_municipio_ibge,
             r.codigo_municipio_ibge) AS codigo_municipio_ibge,
    COALESCE(a.ano, e.ano, r.ano) AS ano,
    a.pop_atendida_agua,
    e.pop_atendida_esgoto,
    a.pct_cobertura_agua,
    e.pct_cobertura_esgoto,
    r.residuos_coletados_ton,
    'gold-saneamento-por-municipio-v1' AS _tdoa_gold_regra
FROM agua a
FULL OUTER JOIN esgoto e
    ON a.codigo_municipio_ibge = e.codigo_municipio_ibge AND a.ano = e.ano
FULL OUTER JOIN residuos r
    ON COALESCE(a.codigo_municipio_ibge, e.codigo_municipio_ibge) = r.codigo_municipio_ibge
    AND COALESCE(a.ano, e.ano) = r.ano
ORDER BY codigo_municipio_ibge, ano
