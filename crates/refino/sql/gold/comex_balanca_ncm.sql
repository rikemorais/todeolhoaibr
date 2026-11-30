WITH base AS (
    SELECT
        codigo_ncm,
        uf,
        CAST(ano AS SMALLINT) AS ano,
        valor_fob_dolar,
        kg_liquido,
        split_part(split_part(_tdoa_origem_manifesto, 'fluxo=', 2), '/', 1) AS fluxo
    FROM comex_ncm
    WHERE codigo_ncm IS NOT NULL
),
agg AS (
    SELECT
        codigo_ncm,
        uf,
        ano,
        SUM(CASE WHEN fluxo = 'exp' THEN valor_fob_dolar ELSE 0 END) AS exportacao_fob_dolar,
        SUM(CASE WHEN fluxo = 'imp' THEN valor_fob_dolar ELSE 0 END) AS importacao_fob_dolar,
        SUM(CASE WHEN fluxo = 'exp' THEN kg_liquido ELSE 0 END) AS exportacao_kg,
        SUM(CASE WHEN fluxo = 'imp' THEN kg_liquido ELSE 0 END) AS importacao_kg
    FROM base
    GROUP BY codigo_ncm, uf, ano
)
SELECT
    codigo_ncm,
    uf,
    ano,
    exportacao_fob_dolar,
    importacao_fob_dolar,
    exportacao_fob_dolar - importacao_fob_dolar AS saldo_fob_dolar,
    exportacao_kg,
    importacao_kg,
    'gold-comex-balanca-ncm-v1' AS _tdoa_gold_regra
FROM agg
ORDER BY codigo_ncm, uf, ano
