WITH receitas AS (
    SELECT ano_eleicao, registro_original, valor_receita FROM rc_2018
    UNION ALL SELECT ano_eleicao, registro_original, valor_receita FROM rc_2020
    UNION ALL SELECT ano_eleicao, registro_original, valor_receita FROM rc_2022
    UNION ALL SELECT ano_eleicao, registro_original, valor_receita FROM rc_2024
),
despesas AS (
    SELECT ano_eleicao, registro_original, valor_contratado AS valor FROM dc_2018
    UNION ALL SELECT ano_eleicao, registro_original, valor_contratado AS valor FROM dc_2020
    UNION ALL SELECT ano_eleicao, registro_original, valor_contratado AS valor FROM dc_2022
    UNION ALL SELECT ano_eleicao, registro_original, valor_contratado AS valor FROM dc_2024
),
rec_base AS (
    SELECT
        CAST(ano_eleicao AS SMALLINT) AS ano,
        UPPER(TRIM(split_part(split_part(registro_original, '"NM_UE":"', 2), '"', 1))) AS nome_mun,
        split_part(split_part(registro_original, '"SG_UF":"', 2), '"', 1) AS uf,
        valor_receita AS valor,
        split_part(split_part(registro_original, '"NR_CPF_CNPJ_DOADOR":"', 2), '"', 1) AS doador_id,
        split_part(split_part(registro_original, '"SQ_CANDIDATO":"', 2), '"', 1) AS seq_candidato
    FROM receitas
    WHERE registro_original IS NOT NULL AND valor_receita IS NOT NULL
),
desp_base AS (
    SELECT
        CAST(ano_eleicao AS SMALLINT) AS ano,
        UPPER(TRIM(split_part(split_part(registro_original, '"NM_UE":"', 2), '"', 1))) AS nome_mun,
        split_part(split_part(registro_original, '"SG_UF":"', 2), '"', 1) AS uf,
        valor
    FROM despesas
    WHERE registro_original IS NOT NULL AND valor IS NOT NULL
),
muni AS (
    SELECT CAST(id AS INT) AS codigo_municipio_ibge, UPPER(TRIM(nome)) AS nome_mun, uf_sigla
    FROM ibge_municipios
    WHERE id IS NOT NULL
),
rec_agg AS (
    SELECT
        m.codigo_municipio_ibge,
        r.ano,
        SUM(r.valor) AS receita_total,
        CAST(COUNT(DISTINCT r.doador_id) AS BIGINT) AS total_doadores,
        CAST(COUNT(DISTINCT r.seq_candidato) AS BIGINT) AS total_candidatos
    FROM rec_base r
    INNER JOIN muni m ON r.nome_mun = m.nome_mun AND r.uf = m.uf_sigla
    GROUP BY m.codigo_municipio_ibge, r.ano
),
desp_agg AS (
    SELECT
        m.codigo_municipio_ibge,
        d.ano,
        SUM(d.valor) AS despesa_total
    FROM desp_base d
    INNER JOIN muni m ON d.nome_mun = m.nome_mun AND d.uf = m.uf_sigla
    GROUP BY m.codigo_municipio_ibge, d.ano
)
SELECT
    COALESCE(r.codigo_municipio_ibge, d.codigo_municipio_ibge) AS codigo_municipio_ibge,
    COALESCE(r.ano, d.ano) AS ano,
    r.receita_total,
    d.despesa_total,
    r.total_doadores,
    CASE WHEN r.total_candidatos > 0
         THEN r.receita_total / CAST(r.total_candidatos AS DECIMAL(18,2))
         ELSE NULL
    END AS receita_media_candidato,
    'gold-tse-financiamento-por-municipio-v1' AS _tdoa_gold_regra
FROM rec_agg r
FULL OUTER JOIN desp_agg d
    ON r.codigo_municipio_ibge = d.codigo_municipio_ibge AND r.ano = d.ano
ORDER BY codigo_municipio_ibge, ano
