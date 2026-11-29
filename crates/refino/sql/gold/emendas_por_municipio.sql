-- gold_emendas_por_municipio: emendas parlamentares agregadas por município+ano.
-- Unifica Siga Brasil, Tesouro e Transferegov (fontes com código IBGE).
-- CGU omitida pois não fornece código IBGE geocodificável.
WITH siga AS (
    SELECT
        CAST(codigo_municipio_ibge AS INT) AS codigo_municipio_ibge,
        ano_emenda AS ano,
        1 AS qtd,
        CAST(0 AS DECIMAL(20, 2)) AS valor_empenhado,
        valor_pago_mais_resto_a_pagar AS valor_pago
    FROM emendas_siga_brasil
    WHERE codigo_municipio_ibge IS NOT NULL
),
tesouro AS (
    SELECT
        CAST(codigo_ibge AS INT) AS codigo_municipio_ibge,
        ano,
        1 AS qtd,
        CAST(0 AS DECIMAL(20, 2)) AS valor_empenhado,
        valor AS valor_pago
    FROM emendas_tesouro
    WHERE codigo_ibge IS NOT NULL
),
transferegov AS (
    SELECT
        CAST(codigo_municipio_ibge AS INT) AS codigo_municipio_ibge,
        ano,
        1 AS qtd,
        valor_total_emenda AS valor_empenhado,
        CAST(0 AS DECIMAL(20, 2)) AS valor_pago
    FROM emendas_transferegov
    WHERE codigo_municipio_ibge IS NOT NULL
),
unificado AS (
    SELECT * FROM siga
    UNION ALL
    SELECT * FROM tesouro
    UNION ALL
    SELECT * FROM transferegov
)
SELECT
    codigo_municipio_ibge,
    CAST(ano AS SMALLINT) AS ano,
    CAST(SUM(qtd) AS BIGINT) AS total_emendas,
    SUM(valor_empenhado) AS valor_empenhado,
    SUM(valor_pago) AS valor_pago,
    'gold-emendas-por-municipio-v1' AS _tdoa_gold_regra
FROM unificado
WHERE codigo_municipio_ibge IS NOT NULL AND ano IS NOT NULL
GROUP BY codigo_municipio_ibge, ano
ORDER BY codigo_municipio_ibge, ano
