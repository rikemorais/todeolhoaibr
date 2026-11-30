WITH todas AS (
    SELECT codigo_municipio, nome_municipio, nome_estado, codigo_estado, nome_bacia, operando, 'fluviometrica' AS tipo
    FROM ana_fluvio
    WHERE codigo_municipio IS NOT NULL
    UNION ALL
    SELECT codigo_municipio, nome_municipio, nome_estado, codigo_estado, nome_bacia, operando, 'pluviometrica' AS tipo
    FROM ana_pluvio
    WHERE codigo_municipio IS NOT NULL
)
SELECT
    CAST(codigo_municipio AS INT) AS codigo_municipio,
    MAX(nome_municipio) AS nome_municipio,
    MAX(nome_estado) AS uf,
    CAST(COUNT(*) AS BIGINT) AS total_estacoes,
    CAST(SUM(CASE WHEN tipo = 'fluviometrica' THEN 1 ELSE 0 END) AS BIGINT) AS estacoes_fluviometricas,
    CAST(SUM(CASE WHEN tipo = 'pluviometrica' THEN 1 ELSE 0 END) AS BIGINT) AS estacoes_pluviometricas,
    CAST(SUM(CASE WHEN operando = 1 THEN 1 ELSE 0 END) AS BIGINT) AS estacoes_operando,
    CAST(COUNT(DISTINCT nome_bacia) AS BIGINT) AS total_bacias,
    'gold-ana-estacoes-por-municipio-v1' AS _tdoa_gold_regra
FROM todas
GROUP BY codigo_municipio
ORDER BY codigo_municipio
