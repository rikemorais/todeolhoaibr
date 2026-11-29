-- gold_dim_regioes: uma linha por região geográfica do Brasil.
SELECT
    CAST(id AS INT) AS codigo_regiao,
    nome,
    'gold-dim-regioes-v1' AS _tdoa_gold_regra
FROM ibge_regioes
ORDER BY codigo_regiao
