WITH base AS (
    SELECT
        territorio AS codigo_municipio_ibge,
        CAST(extract(year FROM data) AS SMALLINT) AS ano,
        serie,
        valor
    FROM seguranca_aviol
    WHERE nivel = 'Municípios'
      AND data IS NOT NULL
      AND valor IS NOT NULL
      AND territorio IS NOT NULL
)
SELECT
    codigo_municipio_ibge,
    ano,
    MAX(CASE WHEN serie = 'AVIOL12_HOMIC' THEN CAST(valor AS DOUBLE) END) AS homicidios,
    MAX(CASE WHEN serie = 'AVIOL12_THOMIC' THEN CAST(valor AS DOUBLE) END) AS taxa_homicidios,
    MAX(CASE WHEN serie = 'AVIOL12_HOMICF' THEN CAST(valor AS DOUBLE) END) AS homicidios_feminino,
    MAX(CASE WHEN serie = 'AVIOL12_HOMICJ' THEN CAST(valor AS DOUBLE) END) AS homicidios_jovens,
    MAX(CASE WHEN serie = 'AVIOL12_HOMICM' THEN CAST(valor AS DOUBLE) END) AS homicidios_masculino,
    MAX(CASE WHEN serie = 'AVIOL12_SUICID' THEN CAST(valor AS DOUBLE) END) AS suicidios,
    MAX(CASE WHEN serie = 'AVIOL12_TSUICID' THEN CAST(valor AS DOUBLE) END) AS taxa_suicidios,
    MAX(CASE WHEN serie = 'AVIOL12_ACIDT' THEN CAST(valor AS DOUBLE) END) AS acidentes_transito,
    MAX(CASE WHEN serie = 'AVIOL12_TACIDT' THEN CAST(valor AS DOUBLE) END) AS taxa_acidentes_transito,
    MAX(CASE WHEN serie = 'AVIOL12_VIOLPOP' THEN CAST(valor AS DOUBLE) END) AS populacao,
    'gold-seguranca-por-municipio-v1' AS _tdoa_gold_regra
FROM base
GROUP BY codigo_municipio_ibge, ano
ORDER BY codigo_municipio_ibge, ano
