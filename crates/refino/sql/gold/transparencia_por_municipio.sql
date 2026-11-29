-- gold_transparencia_por_municipio: benefícios e servidores por município+ano.
-- Campos dependem do schema dinâmico do bronze (SELECT * FROM bronze).
-- Requer validação com dados reais para ajustar nomes de colunas.
WITH beneficios AS (
    SELECT
        CAST(TRY_CAST("codigoIBGE" AS INT) AS INT) AS codigo_municipio_ibge,
        CAST(TRY_CAST("mesReferencia" AS INT) / 100 AS SMALLINT) AS ano,
        COUNT(*) AS qtd,
        SUM(TRY_CAST("valor" AS DECIMAL(20, 2))) AS valor_total
    FROM transparencia_beneficios
    WHERE "codigoIBGE" IS NOT NULL
    GROUP BY 1, 2
),
servidores AS (
    SELECT
        CAST(TRY_CAST("COD_ORG_EXERCICIO" AS INT) AS INT) AS codigo_municipio_ibge,
        CAST(TRY_CAST("ANO" AS INT) AS SMALLINT) AS ano,
        COUNT(DISTINCT "CPF") AS qtd
    FROM transparencia_servidores_ativos
    WHERE "COD_ORG_EXERCICIO" IS NOT NULL
    GROUP BY 1, 2
)
SELECT
    COALESCE(b.codigo_municipio_ibge, s.codigo_municipio_ibge) AS codigo_municipio_ibge,
    COALESCE(b.ano, s.ano) AS ano,
    COALESCE(CAST(b.qtd AS BIGINT), 0) AS total_beneficiarios,
    COALESCE(b.valor_total, CAST(0 AS DECIMAL(20, 2))) AS valor_beneficios,
    COALESCE(CAST(s.qtd AS BIGINT), 0) AS total_servidores,
    'gold-transparencia-por-municipio-v1' AS _tdoa_gold_regra
FROM beneficios b
FULL OUTER JOIN servidores s
    ON b.codigo_municipio_ibge = s.codigo_municipio_ibge AND b.ano = s.ano
WHERE COALESCE(b.codigo_municipio_ibge, s.codigo_municipio_ibge) IS NOT NULL
ORDER BY codigo_municipio_ibge, ano
