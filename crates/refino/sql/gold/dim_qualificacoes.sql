-- gold_dim_qualificacoes: tabela de dimensão da Receita Federal.
SELECT
    codigo,
    descricao,
    'gold-dim-qualificacoes-v1' AS _tdoa_gold_regra
FROM cnpj_qualificacoes
ORDER BY codigo
