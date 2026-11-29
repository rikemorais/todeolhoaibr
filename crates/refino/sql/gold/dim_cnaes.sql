-- gold_dim_cnaes: tabela de dimensão da Receita Federal.
SELECT
    codigo,
    descricao,
    'gold-dim-cnaes-v1' AS _tdoa_gold_regra
FROM cnpj_cnaes
ORDER BY codigo
