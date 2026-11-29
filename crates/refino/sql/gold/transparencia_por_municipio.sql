-- gold_transparencia_por_municipio: benefícios sociais por município+ano.
SELECT
    CAST(municipio AS VARCHAR) AS municipio,
    CAST(TRY_CAST("dataMesReferencia" AS BIGINT) / 100 AS SMALLINT) AS ano,
    CAST(COUNT(*) AS BIGINT) AS total_beneficiarios,
    SUM(TRY_CAST("valorParcela" AS DECIMAL(20, 2))) AS valor_beneficios,
    'gold-transparencia-por-municipio-v1' AS _tdoa_gold_regra
FROM transparencia_beneficios
WHERE municipio IS NOT NULL
GROUP BY 1, 2
ORDER BY municipio, ano
