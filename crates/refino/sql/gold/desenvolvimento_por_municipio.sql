-- gold_desenvolvimento_por_municipio: indicadores de desenvolvimento (Ipeadata) por município+ano.
-- Séries censitárias (2000, 2010) pivotadas de long para wide.
WITH base AS (
    SELECT
        CAST(territorio AS INT) AS codigo_municipio_ibge,
        CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
        serie,
        valor
    FROM ipeadata_series
    WHERE territorio IS NOT NULL
      AND data IS NOT NULL
)
SELECT
    codigo_municipio_ibge,
    ano,
    MAX(CASE WHEN serie = 'ADH_IDHM' THEN CAST(valor AS DOUBLE) END) AS idhm,
    MAX(CASE WHEN serie = 'ADH_IDHM_E' THEN CAST(valor AS DOUBLE) END) AS idhm_educacao,
    MAX(CASE WHEN serie = 'ADH_IDHM_L' THEN CAST(valor AS DOUBLE) END) AS idhm_longevidade,
    MAX(CASE WHEN serie = 'ADH_IDHM_R' THEN CAST(valor AS DOUBLE) END) AS idhm_renda,
    MAX(CASE WHEN serie = 'ADH_GINI' THEN CAST(valor AS DOUBLE) END) AS gini,
    MAX(CASE WHEN serie = 'AVS_IVS' THEN CAST(valor AS DOUBLE) END) AS ivs,
    MAX(CASE WHEN serie = 'ADH_PIND' THEN CAST(valor AS DOUBLE) END) AS pct_extremamente_pobres,
    MAX(CASE WHEN serie = 'ADH_PMPOB' THEN CAST(valor AS DOUBLE) END) AS pct_pobres,
    'gold-desenvolvimento-por-municipio-v1' AS _tdoa_gold_regra
FROM base
GROUP BY codigo_municipio_ibge, ano
ORDER BY codigo_municipio_ibge, ano
