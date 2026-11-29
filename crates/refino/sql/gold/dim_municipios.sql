-- gold_dim_municipios: uma linha por município do Brasil.
-- JOIN com estados (região), população e crosswalk Receita Federal.
SELECT
    CAST(m.id AS INT) AS codigo_municipio_ibge,
    m.nome,
    m.uf_sigla AS uf,
    CAST(m.uf_id AS INT) AS codigo_uf,
    e.regiao_nome AS regiao,
    CAST(e.regiao_id AS INT) AS codigo_regiao,
    CAST(m.mesorregiao_id AS INT) AS codigo_mesorregiao,
    m.mesorregiao_nome AS mesorregiao,
    CAST(m.microrregiao_id AS INT) AS codigo_microrregiao,
    m.microrregiao_nome AS microrregiao,
    p.populacao_mais_recente,
    rf.codigo AS codigo_receita_federal,
    'gold-dim-municipios-v1' AS _tdoa_gold_regra
FROM ibge_municipios m
LEFT JOIN ibge_estados e ON m.uf_id = e.id
LEFT JOIN (
    SELECT
        localidade_id,
        CAST(valor_decimal AS BIGINT) AS populacao_mais_recente
    FROM (
        SELECT
            localidade_id,
            valor_decimal,
            ROW_NUMBER() OVER (PARTITION BY localidade_id ORDER BY periodo DESC) AS rn
        FROM ibge_populacao_municipios
        WHERE valor_decimal IS NOT NULL
    )
    WHERE rn = 1
) p ON m.id = p.localidade_id
LEFT JOIN cnpj_municipios rf ON UPPER(TRIM(rf.descricao)) = UPPER(TRIM(m.nome))
ORDER BY codigo_municipio_ibge
