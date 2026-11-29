-- gold_agro_por_municipio: assentamentos INCRA e empresas agropecuárias MAPA por município+ano.
-- INCRA: municipio_sede (nome, sem código IBGE) + data_criacao (DD/MM/YYYY).
-- MAPA: codigo_ibge + data_referencia.
WITH incra AS (
    SELECT
        UPPER(TRIM(municipio_sede)) AS municipio_nome,
        CAST(EXTRACT(YEAR FROM TRY_CAST(data_criacao AS DATE)) AS SMALLINT) AS ano,
        COUNT(*) AS total_assentamentos
    FROM incra_assentamentos
    WHERE municipio_sede IS NOT NULL
      AND data_criacao IS NOT NULL
    GROUP BY UPPER(TRIM(municipio_sede)),
             EXTRACT(YEAR FROM TRY_CAST(data_criacao AS DATE))
),
mapa AS (
    SELECT
        CAST(codigo_ibge AS INT) AS codigo_municipio_ibge,
        CAST(EXTRACT(YEAR FROM data_referencia) AS SMALLINT) AS ano,
        SUM(empresas_ativas) AS total_empresas_agro
    FROM mapa_empresas
    WHERE codigo_ibge IS NOT NULL
    GROUP BY codigo_ibge, EXTRACT(YEAR FROM data_referencia)
),
muni_lookup AS (
    SELECT
        CAST(id AS INT) AS codigo_municipio_ibge,
        UPPER(TRIM(nome)) AS municipio_nome
    FROM ibge_municipios
    WHERE id IS NOT NULL
),
incra_com_codigo AS (
    SELECT
        ml.codigo_municipio_ibge,
        i.ano,
        i.total_assentamentos
    FROM incra i
    INNER JOIN muni_lookup ml ON i.municipio_nome = ml.municipio_nome
)
SELECT
    COALESCE(ic.codigo_municipio_ibge, m.codigo_municipio_ibge) AS codigo_municipio_ibge,
    COALESCE(ic.ano, m.ano) AS ano,
    CAST(ic.total_assentamentos AS BIGINT) AS total_assentamentos,
    CAST(m.total_empresas_agro AS BIGINT) AS total_empresas_agro,
    'gold-agro-por-municipio-v1' AS _tdoa_gold_regra
FROM incra_com_codigo ic
FULL OUTER JOIN mapa m
    ON ic.codigo_municipio_ibge = m.codigo_municipio_ibge AND ic.ano = m.ano
ORDER BY codigo_municipio_ibge, ano
