-- gold_dim_estados: uma linha por unidade federativa.
SELECT
    CAST(e.id AS INT) AS codigo_uf,
    e.sigla,
    e.nome,
    e.regiao_nome AS regiao,
    CAST(e.regiao_id AS INT) AS codigo_regiao,
    'gold-dim-estados-v1' AS _tdoa_gold_regra
FROM ibge_estados e
ORDER BY codigo_uf
