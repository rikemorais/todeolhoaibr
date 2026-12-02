-- Scorecard "Brazil's Most Livable Cities"
-- Qualidade de Vida (60%) + Alcance Salarial (40%)
WITH dim AS (
    SELECT
        CAST(m.id AS INT) AS codigo_municipio_ibge,
        m.nome,
        m.uf_sigla AS uf
    FROM ibge_municipios m
),
-- IPS Brasil: JOIN por nome+UF
ips AS (
    SELECT
        UPPER(TRIM(municipio)) AS municipio_upper,
        UPPER(TRIM(uf)) AS uf_upper,
        ips,
        dim_necessidades_basicas,
        dim_fundamentos_bem_estar,
        dim_oportunidades
    FROM ips_brasil
    WHERE ips IS NOT NULL
),
-- Segurança: ano mais recente por município
seg AS (
    SELECT codigo_municipio_ibge, ano, taxa_homicidios
    FROM (
        SELECT
            CAST(territorio AS INT) AS codigo_municipio_ibge,
            CAST(EXTRACT(YEAR FROM data) AS SMALLINT) AS ano,
            CAST(valor AS DOUBLE) AS taxa_homicidios,
            ROW_NUMBER() OVER (
                PARTITION BY territorio ORDER BY data DESC
            ) AS rn
        FROM seguranca_aviol
        WHERE serie = 'AVIOL12_THOMIC'
          AND nivel = 'Municípios'
          AND valor IS NOT NULL
    )
    WHERE rn = 1
),
-- IBGE: renda per capita (censo mais recente)
renda AS (
    SELECT
        CAST(municipio_id AS INT) AS codigo_municipio_ibge,
        SUM(valor_decimal) AS renda_per_capita
    FROM ibge_renda_per_capita
    WHERE municipio_id IS NOT NULL AND ano_censo IS NOT NULL
    GROUP BY municipio_id
),
-- ANAC: total passageiros (ano mais recente)
anac_agg AS (
    SELECT
        UPPER(TRIM(aerodromo_origem)) AS municipio_upper,
        UPPER(TRIM(uf_origem)) AS uf_upper,
        ano,
        SUM(passageiros_pagos) AS passageiros_pagos
    FROM anac
    WHERE natureza = 'DOMÉSTICA'
      AND aerodromo_origem IS NOT NULL
      AND ano IS NOT NULL
    GROUP BY aerodromo_origem, uf_origem, ano
),
anac_recente AS (
    SELECT municipio_upper, uf_upper, passageiros_pagos
    FROM (
        SELECT
            municipio_upper, uf_upper, passageiros_pagos,
            ROW_NUMBER() OVER (
                PARTITION BY municipio_upper, uf_upper ORDER BY ano DESC
            ) AS rn
        FROM anac_agg
    )
    WHERE rn = 1
),
-- Mortalidade infantil: ano mais recente
mort AS (
    SELECT codigo_municipio, taxa_mortalidade_1ano
    FROM (
        SELECT
            codigo_municipio,
            CAST(valor AS DOUBLE) AS taxa_mortalidade_1ano,
            ROW_NUMBER() OVER (
                PARTITION BY codigo_municipio ORDER BY ano DESC
            ) AS rn
        FROM mortalidade_infantil
        WHERE serie = 'ADH_MORT1' AND valor IS NOT NULL
    )
    WHERE rn = 1
),
-- Saneamento: ano mais recente
san AS (
    SELECT a.codigo_municipio_ibge, pct_cobertura_agua, pct_cobertura_esgoto
    FROM (
        SELECT
            CAST("cod_IBGE" AS INT) AS codigo_municipio_ibge,
            MAX(TRY_CAST("IAG0001" AS DOUBLE)) AS pct_cobertura_agua,
            CAST(split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1) AS SMALLINT) AS ano
        FROM snis_agua
        WHERE "cod_IBGE" IS NOT NULL
        GROUP BY "cod_IBGE", split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1)
    ) a
    INNER JOIN (
        SELECT codigo_municipio_ibge, MAX(ano) AS max_ano
        FROM (
            SELECT
                CAST("cod_IBGE" AS INT) AS codigo_municipio_ibge,
                CAST(split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1) AS SMALLINT) AS ano
            FROM snis_agua
            WHERE "cod_IBGE" IS NOT NULL
        )
        GROUP BY codigo_municipio_ibge
    ) ma ON a.codigo_municipio_ibge = ma.codigo_municipio_ibge AND a.ano = ma.max_ano
    LEFT JOIN (
        SELECT
            CAST("cod_IBGE" AS INT) AS codigo_municipio_ibge,
            MAX(TRY_CAST("IES0001" AS DOUBLE)) AS pct_cobertura_esgoto,
            CAST(split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1) AS SMALLINT) AS ano
        FROM snis_esgoto
        WHERE "cod_IBGE" IS NOT NULL
        GROUP BY "cod_IBGE", split_part(split_part(_tdoa_origem_manifesto, 'ano=', 2), '/', 1)
    ) e ON a.codigo_municipio_ibge = e.codigo_municipio_ibge AND a.ano = e.ano
),
-- Salário formal: ano mais recente
sal AS (
    SELECT codigo_municipio, salario_medio_mensal
    FROM (
        SELECT
            p.codigo_municipio,
            CASE
                WHEN p.valor IS NOT NULL AND p.valor > 0 AND s.valor IS NOT NULL
                    THEN ROUND(CAST(s.valor AS DOUBLE) * 1000.0 / CAST(p.valor AS DOUBLE) / 12.0, 2)
            END AS salario_medio_mensal,
            ROW_NUMBER() OVER (
                PARTITION BY p.codigo_municipio ORDER BY p.ano DESC
            ) AS rn
        FROM pessoal_assalariado p
        JOIN salarios_remuneracoes s
            ON p.codigo_municipio = s.codigo_municipio AND p.ano = s.ano
        WHERE p.valor IS NOT NULL AND p.valor > 0
    )
    WHERE rn = 1
),
-- FipeZAP: preço m² por cidade+UF
fzap AS (
    SELECT
        UPPER(TRIM(cidade)) AS cidade_upper,
        UPPER(TRIM(uf)) AS uf_upper,
        preco_m2,
        rental_yield
    FROM fipezap
    WHERE preco_m2 IS NOT NULL
),
-- Base: municípios que o FipeZAP cobre (36 cidades)
base AS (
    SELECT
        d.codigo_municipio_ibge,
        d.nome,
        d.uf,
        fzap.preco_m2,
        fzap.rental_yield
    FROM dim d
    INNER JOIN fzap
        ON UPPER(TRIM(d.nome)) = fzap.cidade_upper
        AND UPPER(TRIM(d.uf)) = fzap.uf_upper
)
SELECT
    b.codigo_municipio_ibge,
    b.nome AS cidade,
    b.uf,

    -- Qualidade de Vida (60%)
    ips.ips                          AS ips_score,
    ips.dim_necessidades_basicas,
    ips.dim_fundamentos_bem_estar,
    ips.dim_oportunidades,
    seg.taxa_homicidios,
    seg.ano                          AS seguranca_ano,
    renda.renda_per_capita,
    anac_recente.passageiros_pagos   AS passageiros_aereos,
    mort.taxa_mortalidade_1ano       AS mortalidade_infantil,
    san.pct_cobertura_agua,
    san.pct_cobertura_esgoto,
    CASE
        WHEN san.pct_cobertura_agua IS NOT NULL AND san.pct_cobertura_esgoto IS NOT NULL
            THEN ROUND((san.pct_cobertura_agua + san.pct_cobertura_esgoto) / 2.0, 2)
    END                              AS saneamento_medio,

    -- Alcance Salarial (40%)
    sal.salario_medio_mensal,
    b.preco_m2                       AS aluguel_m2,
    b.rental_yield,
    CASE
        WHEN sal.salario_medio_mensal IS NOT NULL AND b.preco_m2 > 0
            THEN ROUND(sal.salario_medio_mensal / b.preco_m2, 1)
    END                              AS m2_por_salario,

    'gold-scorecard-cidades-v1' AS _tdoa_gold_regra
FROM base b
LEFT JOIN ips
    ON UPPER(TRIM(b.nome)) = ips.municipio_upper
    AND UPPER(TRIM(b.uf)) = ips.uf_upper
LEFT JOIN seg
    ON b.codigo_municipio_ibge = seg.codigo_municipio_ibge
LEFT JOIN renda
    ON b.codigo_municipio_ibge = renda.codigo_municipio_ibge
LEFT JOIN anac_recente
    ON UPPER(TRIM(b.nome)) = anac_recente.municipio_upper
    AND UPPER(TRIM(b.uf)) = anac_recente.uf_upper
LEFT JOIN mort
    ON CAST(b.codigo_municipio_ibge AS VARCHAR) = mort.codigo_municipio
LEFT JOIN san
    ON b.codigo_municipio_ibge = san.codigo_municipio_ibge
LEFT JOIN sal
    ON CAST(b.codigo_municipio_ibge AS VARCHAR) = sal.codigo_municipio
ORDER BY m2_por_salario DESC NULLS LAST
