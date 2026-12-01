SELECT
    codigo_municipio,
    ano,
    MAX(CASE WHEN serie = 'ADH_MORT1' THEN valor END) AS taxa_mortalidade_1ano,
    MAX(CASE WHEN serie = 'ADH_MORT5' THEN valor END) AS taxa_mortalidade_5anos,
    'gold-mortalidade-infantil-por-municipio-v1' AS _tdoa_gold_regra
FROM mortalidade_infantil
WHERE ano IS NOT NULL
GROUP BY codigo_municipio, ano
ORDER BY codigo_municipio, ano
