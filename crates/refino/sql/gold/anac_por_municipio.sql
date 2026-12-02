WITH origens AS (
    SELECT
        aerodromo_origem AS municipio,
        uf_origem AS uf,
        ano,
        SUM(passageiros_pagos) AS passageiros_pagos,
        SUM(passageiros_gratis) AS passageiros_gratis,
        SUM(decolagens) AS decolagens,
        SUM(ask) AS ask,
        SUM(rpk) AS rpk
    FROM anac
    WHERE natureza = 'DOMÉSTICA'
      AND aerodromo_origem IS NOT NULL
      AND ano IS NOT NULL
    GROUP BY aerodromo_origem, uf_origem, ano
),
destinos AS (
    SELECT
        aerodromo_destino AS municipio,
        uf_destino AS uf,
        ano,
        SUM(passageiros_pagos) AS passageiros_pagos,
        SUM(passageiros_gratis) AS passageiros_gratis,
        0 AS decolagens,
        0.0 AS ask,
        0.0 AS rpk
    FROM anac
    WHERE natureza = 'DOMÉSTICA'
      AND aerodromo_destino IS NOT NULL
      AND ano IS NOT NULL
    GROUP BY aerodromo_destino, uf_destino, ano
),
uniao AS (
    SELECT * FROM origens
    UNION ALL
    SELECT * FROM destinos
)
SELECT
    municipio,
    uf,
    CAST(ano AS SMALLINT) AS ano,
    CAST(SUM(passageiros_pagos) AS INTEGER) AS passageiros_pagos,
    CAST(SUM(passageiros_gratis) AS INTEGER) AS passageiros_gratis,
    CAST(SUM(decolagens) AS INTEGER) AS decolagens,
    SUM(ask) AS ask,
    SUM(rpk) AS rpk,
    'gold-anac-por-municipio-v1' AS _tdoa_gold_regra
FROM uniao
GROUP BY municipio, uf, ano
ORDER BY municipio, ano
