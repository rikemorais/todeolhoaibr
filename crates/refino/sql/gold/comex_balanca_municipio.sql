WITH base AS (
    SELECT
        CAST(codigo_municipio AS INT) AS codigo_municipio_ibge,
        uf,
        CAST(ano AS SMALLINT) AS ano,
        valor_fob_dolar,
        kg_liquido,
        split_part(split_part(_tdoa_origem_manifesto, 'fluxo=', 2), '/', 1) AS fluxo
    FROM comex_mun
    WHERE codigo_municipio IS NOT NULL AND uf IS NOT NULL
),
agg AS (
    SELECT
        codigo_municipio_ibge,
        uf,
        ano,
        SUM(CASE WHEN fluxo = 'exp' THEN valor_fob_dolar ELSE 0 END) AS exportacao_usd,
        SUM(CASE WHEN fluxo = 'imp' THEN valor_fob_dolar ELSE 0 END) AS importacao_usd,
        SUM(CASE WHEN fluxo = 'exp' THEN kg_liquido ELSE 0 END) AS exportacao_kg,
        SUM(CASE WHEN fluxo = 'imp' THEN kg_liquido ELSE 0 END) AS importacao_kg,
        CAST(COUNT(*) AS BIGINT) AS total_operacoes
    FROM base
    GROUP BY codigo_municipio_ibge, uf, ano
)
SELECT
    codigo_municipio_ibge,
    uf,
    ano,
    exportacao_usd,
    importacao_usd,
    exportacao_usd - importacao_usd AS saldo_comercial,
    exportacao_kg,
    importacao_kg,
    total_operacoes,
    'gold-comex-balanca-municipio-v2' AS _tdoa_gold_regra
FROM agg
ORDER BY uf, codigo_municipio_ibge, ano
