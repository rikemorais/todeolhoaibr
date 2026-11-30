WITH wb AS (
    SELECT
        iso3 AS codigo_pais,
        CAST(ano AS SMALLINT) AS ano,
        codigo_indicador,
        valor
    FROM wb_indicadores
    WHERE iso3 IS NOT NULL AND valor IS NOT NULL
),
undp_base AS (
    SELECT iso3 AS codigo_pais, hdi_2023 AS idh
    FROM undp_indices
    WHERE iso3 IS NOT NULL AND hdi_2023 IS NOT NULL
)
SELECT
    w.codigo_pais,
    w.ano,
    MAX(CASE WHEN w.codigo_indicador = 'NY.GDP.MKTP.CD' THEN w.valor END) AS pib,
    MAX(CASE WHEN w.codigo_indicador = 'NY.GDP.PCAP.CD' THEN w.valor END) AS pib_per_capita,
    MAX(CASE WHEN w.codigo_indicador = 'SP.POP.TOTL' THEN CAST(w.valor AS BIGINT) END) AS populacao,
    MAX(CASE WHEN w.codigo_indicador = 'SP.DYN.LE00.IN' THEN CAST(w.valor AS DOUBLE) END) AS expectativa_vida,
    MAX(CASE WHEN w.codigo_indicador = 'SI.POV.GINI' THEN CAST(w.valor AS DOUBLE) END) AS gini,
    MAX(CASE WHEN w.codigo_indicador = 'SL.UEM.TOTL.ZS' THEN CAST(w.valor AS DOUBLE) END) AS desemprego,
    MAX(CASE WHEN w.codigo_indicador = 'SI.POV.DDAY' THEN CAST(w.valor AS DOUBLE) END) AS pobreza_extrema,
    MAX(CASE WHEN w.codigo_indicador = 'SE.ADT.LITR.ZS' THEN CAST(w.valor AS DOUBLE) END) AS alfabetizacao,
    MAX(u.idh) AS idh,
    'gold-indicadores-internacionais-v1' AS _tdoa_gold_regra
FROM wb w
LEFT JOIN undp_base u ON w.codigo_pais = u.codigo_pais AND w.ano = 2023
GROUP BY w.codigo_pais, w.ano
ORDER BY w.codigo_pais, w.ano
