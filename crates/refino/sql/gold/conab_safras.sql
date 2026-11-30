SELECT
    safra,
    produto,
    SUM(area_mil_ha) AS area_mil_ha,
    SUM(producao_mil_t) AS producao_mil_t,
    SUM(produtividade_kg_ha) AS produtividade_kg_ha,
    'gold-conab-safras-v1' AS _tdoa_gold_regra
FROM conab_safras
WHERE safra IS NOT NULL AND produto IS NOT NULL
GROUP BY safra, produto
ORDER BY safra, produto
