WITH cand AS (
    SELECT
        ano_eleicao,
        UPPER(TRIM(split_part(split_part(registro_original, '"NM_UE":"', 2), '"', 1))) AS nome_mun,
        split_part(split_part(registro_original, '"SG_UF":"', 2), '"', 1) AS uf,
        sequencia_candidato,
        split_part(split_part(registro_original, '"SG_PARTIDO":"', 2), '"', 1) AS partido
    FROM tse_candidaturas
    WHERE registro_original IS NOT NULL
),
bens_agg AS (
    SELECT
        ano_eleicao,
        sequencia_candidato,
        SUM(valor_bem) AS total_bens
    FROM tse_bens
    WHERE sequencia_candidato IS NOT NULL
    GROUP BY ano_eleicao, sequencia_candidato
),
muni AS (
    SELECT CAST(id AS INT) AS codigo_municipio_ibge, UPPER(TRIM(nome)) AS nome_mun, uf_sigla
    FROM ibge_municipios
    WHERE id IS NOT NULL
)
SELECT
    m.codigo_municipio_ibge,
    CAST(c.ano_eleicao AS SMALLINT) AS ano,
    CAST(COUNT(DISTINCT c.sequencia_candidato) AS BIGINT) AS total_candidatos,
    CAST(COUNT(DISTINCT c.partido) AS BIGINT) AS total_partidos,
    COALESCE(SUM(b.total_bens), CAST(0 AS DECIMAL(18,2))) AS total_bens_declarados,
    'gold-tse-candidaturas-por-municipio-v1' AS _tdoa_gold_regra
FROM cand c
INNER JOIN muni m ON c.nome_mun = m.nome_mun AND c.uf = m.uf_sigla
LEFT JOIN bens_agg b ON c.ano_eleicao = b.ano_eleicao
    AND c.sequencia_candidato = b.sequencia_candidato
GROUP BY m.codigo_municipio_ibge, c.ano_eleicao
ORDER BY m.codigo_municipio_ibge, ano
