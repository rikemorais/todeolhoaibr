SELECT
    cidade,
    uf,
    preco_m2,
    rental_yield,
    referencia,
    'gold-fipezap-por-cidade-v1' AS _tdoa_gold_regra
FROM fipezap
WHERE preco_m2 IS NOT NULL
ORDER BY preco_m2 DESC
