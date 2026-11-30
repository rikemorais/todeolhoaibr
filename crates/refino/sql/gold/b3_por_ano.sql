SELECT
    CAST(EXTRACT(YEAR FROM data_pregao) AS SMALLINT) AS ano,
    SUM(total_negocios) AS total_negocios,
    SUM(volume_total) AS volume_total,
    CAST(COUNT(DISTINCT codigo_negociacao) AS BIGINT) AS total_ativos,
    'gold-b3-por-ano-v1' AS _tdoa_gold_regra
FROM b3_cotahist
WHERE data_pregao IS NOT NULL
GROUP BY EXTRACT(YEAR FROM data_pregao)
ORDER BY ano
