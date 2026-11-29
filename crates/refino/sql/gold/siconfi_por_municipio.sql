-- gold_siconfi_por_municipio: indicadores fiscais por município+ano.
-- Extrai receita, despesa, dívida e pessoal da DCA e RGF.
WITH receita AS (
    SELECT
        CAST(cod_ibge AS INT) AS codigo_municipio_ibge,
        CAST(an_exercicio AS SMALLINT) AS ano,
        SUM(TRY_CAST(valor AS DECIMAL(20, 2))) AS receita_total
    FROM siconfi_dca
    WHERE coluna LIKE '%Receitas Realizadas%'
      AND conta LIKE 'Receita%'
    GROUP BY cod_ibge, an_exercicio
),
despesa AS (
    SELECT
        CAST(cod_ibge AS INT) AS codigo_municipio_ibge,
        CAST(an_exercicio AS SMALLINT) AS ano,
        SUM(TRY_CAST(valor AS DECIMAL(20, 2))) AS despesa_total
    FROM siconfi_dca
    WHERE coluna LIKE '%Despesas Empenhadas%'
      AND conta LIKE 'Despesa%'
    GROUP BY cod_ibge, an_exercicio
),
divida AS (
    SELECT
        CAST(cod_ibge AS INT) AS codigo_municipio_ibge,
        CAST(an_exercicio AS SMALLINT) AS ano,
        SUM(TRY_CAST(valor AS DECIMAL(20, 2))) AS divida_consolidada
    FROM siconfi_dca
    WHERE conta LIKE '%Dívida Consolidada%'
    GROUP BY cod_ibge, an_exercicio
),
rcl AS (
    SELECT
        CAST(cod_ibge AS INT) AS codigo_municipio_ibge,
        CAST(an_exercicio AS SMALLINT) AS ano,
        SUM(TRY_CAST(valor AS DECIMAL(20, 2))) AS rcl
    FROM siconfi_rreo
    WHERE conta LIKE '%Receita Corrente Líquida%'
    GROUP BY cod_ibge, an_exercicio
),
pessoal AS (
    SELECT
        CAST(cod_ibge AS INT) AS codigo_municipio_ibge,
        CAST(an_exercicio AS SMALLINT) AS ano,
        MAX(TRY_CAST(valor AS DOUBLE)) AS despesa_pessoal_pct_rcl
    FROM siconfi_rgf
    WHERE conta LIKE '%Despesa Total com Pessoal%'
      AND coluna LIKE '%sobre a RCL%'
    GROUP BY cod_ibge, an_exercicio
)
SELECT
    COALESCE(r.codigo_municipio_ibge, d.codigo_municipio_ibge,
             dv.codigo_municipio_ibge, rc.codigo_municipio_ibge,
             p.codigo_municipio_ibge) AS codigo_municipio_ibge,
    COALESCE(r.ano, d.ano, dv.ano, rc.ano, p.ano) AS ano,
    r.receita_total,
    d.despesa_total,
    dv.divida_consolidada,
    rc.rcl,
    p.despesa_pessoal_pct_rcl,
    'gold-siconfi-por-municipio-v1' AS _tdoa_gold_regra
FROM receita r
FULL OUTER JOIN despesa d
    ON r.codigo_municipio_ibge = d.codigo_municipio_ibge AND r.ano = d.ano
FULL OUTER JOIN divida dv
    ON COALESCE(r.codigo_municipio_ibge, d.codigo_municipio_ibge) = dv.codigo_municipio_ibge
    AND COALESCE(r.ano, d.ano) = dv.ano
FULL OUTER JOIN rcl rc
    ON COALESCE(r.codigo_municipio_ibge, d.codigo_municipio_ibge, dv.codigo_municipio_ibge) = rc.codigo_municipio_ibge
    AND COALESCE(r.ano, d.ano, dv.ano) = rc.ano
FULL OUTER JOIN pessoal p
    ON COALESCE(r.codigo_municipio_ibge, d.codigo_municipio_ibge, dv.codigo_municipio_ibge, rc.codigo_municipio_ibge) = p.codigo_municipio_ibge
    AND COALESCE(r.ano, d.ano, dv.ano, rc.ano) = p.ano
ORDER BY codigo_municipio_ibge, ano
