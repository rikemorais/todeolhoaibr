WITH base_selic AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_selic WHERE data IS NOT NULL
),
base_ipca AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_ipca WHERE data IS NOT NULL
),
base_igpm AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_igpm WHERE data IS NOT NULL
),
base_cdi AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_cdi WHERE data IS NOT NULL
),
base_cambio AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_cambio WHERE data IS NOT NULL
),
base_inpc AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_inpc WHERE data IS NOT NULL
),
base_ipca12 AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_ipca12 WHERE data IS NOT NULL
),
base_ibc AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_ibc WHERE data IS NOT NULL
),
base_credito AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_credito WHERE data IS NOT NULL
),
base_divida AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_divida WHERE data IS NOT NULL
),
base_inadimplencia AS (
    SELECT CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
           CAST(EXTRACT(MONTH FROM data) AS SMALLINT) AS mes,
           CAST(valor AS DOUBLE) AS v FROM bcb_inadimplencia WHERE data IS NOT NULL
),
grade AS (
    SELECT DISTINCT ano, mes FROM base_selic
    UNION SELECT DISTINCT ano, mes FROM base_ipca
    UNION SELECT DISTINCT ano, mes FROM base_igpm
    UNION SELECT DISTINCT ano, mes FROM base_cdi
    UNION SELECT DISTINCT ano, mes FROM base_cambio
    UNION SELECT DISTINCT ano, mes FROM base_inpc
    UNION SELECT DISTINCT ano, mes FROM base_ipca12
    UNION SELECT DISTINCT ano, mes FROM base_ibc
    UNION SELECT DISTINCT ano, mes FROM base_credito
    UNION SELECT DISTINCT ano, mes FROM base_divida
    UNION SELECT DISTINCT ano, mes FROM base_inadimplencia
)
SELECT
    g.ano,
    g.mes,
    s.v AS selic,
    i.v AS ipca,
    ig.v AS igpm,
    cd.v AS cdi,
    ca.v AS cambio_dolar,
    n.v AS inpc,
    i12.v AS ipca_12m,
    ib.v AS ibc_br,
    cr.v AS credito_pib,
    dv.v AS divida_pib,
    ind.v AS inadimplencia,
    'gold-bcb-macro-v1' AS _tdoa_gold_regra
FROM grade g
LEFT JOIN base_selic s ON g.ano = s.ano AND g.mes = s.mes
LEFT JOIN base_ipca i ON g.ano = i.ano AND g.mes = i.mes
LEFT JOIN base_igpm ig ON g.ano = ig.ano AND g.mes = ig.mes
LEFT JOIN base_cdi cd ON g.ano = cd.ano AND g.mes = cd.mes
LEFT JOIN base_cambio ca ON g.ano = ca.ano AND g.mes = ca.mes
LEFT JOIN base_inpc n ON g.ano = n.ano AND g.mes = n.mes
LEFT JOIN base_ipca12 i12 ON g.ano = i12.ano AND g.mes = i12.mes
LEFT JOIN base_ibc ib ON g.ano = ib.ano AND g.mes = ib.mes
LEFT JOIN base_credito cr ON g.ano = cr.ano AND g.mes = cr.mes
LEFT JOIN base_divida dv ON g.ano = dv.ano AND g.mes = dv.mes
LEFT JOIN base_inadimplencia ind ON g.ano = ind.ano AND g.mes = ind.mes
ORDER BY g.ano, g.mes
