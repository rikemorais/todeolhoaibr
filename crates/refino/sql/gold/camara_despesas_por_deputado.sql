WITH desp AS (
    SELECT
        id_deputado,
        CAST(ano AS SMALLINT) AS ano,
        valor_liquido
    FROM camara_despesas
    WHERE id_deputado IS NOT NULL AND valor_liquido IS NOT NULL
),
dep AS (
    SELECT DISTINCT id, sigla_partido, sigla_uf
    FROM camara_deputados
    WHERE id IS NOT NULL
)
SELECT
    CAST(d.id_deputado AS BIGINT) AS deputado_id,
    d.ano,
    SUM(d.valor_liquido) AS total_despesas,
    CAST(COUNT(*) AS BIGINT) AS total_registros,
    MAX(p.sigla_partido) AS partido,
    MAX(p.sigla_uf) AS uf,
    'gold-camara-despesas-por-deputado-v1' AS _tdoa_gold_regra
FROM desp d
LEFT JOIN dep p ON d.id_deputado = p.id
GROUP BY d.id_deputado, d.ano
ORDER BY deputado_id, ano
