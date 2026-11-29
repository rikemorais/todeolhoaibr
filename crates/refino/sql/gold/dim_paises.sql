-- gold_dim_paises: tabela de dimensão da Receita Federal.
SELECT
    codigo,
    descricao,
    'gold-dim-paises-v1' AS _tdoa_gold_regra
FROM cnpj_paises
ORDER BY codigo
