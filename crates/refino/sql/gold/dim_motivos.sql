-- gold_dim_motivos: tabela de dimensão da Receita Federal.
SELECT
    codigo,
    descricao,
    'gold-dim-motivos-v1' AS _tdoa_gold_regra
FROM cnpj_motivos
ORDER BY codigo
