-- gold_dim_municipios: uma linha por município do Brasil.
-- JOIN com a população mais recente disponível na silver.
SELECT
    CAST(m.id AS INT) AS codigo_municipio_ibge,
    m.nome,
    m.uf_sigla AS uf,
    CAST(m.uf_id AS INT) AS codigo_uf,
    CAST(m.mesorregiao_id AS INT) AS codigo_mesorregiao,
    m.mesorregiao_nome AS mesorregiao,
    CAST(m.microrregiao_id AS INT) AS codigo_microrregiao,
    m.microrregiao_nome AS microrregiao,
    p.populacao_mais_recente,
    'gold-dim-municipios-v1' AS _tdoa_gold_regra
FROM ibge_municipios m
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
ORDER BY codigo_municipio_ibge
