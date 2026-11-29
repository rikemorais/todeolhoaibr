-- gold_dim_naturezas: tabela de dimensão da Receita Federal.
SELECT
    codigo,
    descricao,
    'gold-dim-naturezas-v1' AS _tdoa_gold_regra
FROM cnpj_naturezas
ORDER BY codigo
