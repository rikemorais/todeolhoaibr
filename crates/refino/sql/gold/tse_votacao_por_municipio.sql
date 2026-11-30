WITH votacao AS (
    SELECT
        UPPER(TRIM(nome_municipio)) AS nome_mun,
        uf,
        CAST(ano_eleicao AS SMALLINT) AS ano,
        turno,
        descricao_cargo AS cargo,
        CAST(quantidade_votos AS BIGINT) AS votos,
        zona,
        secao,
        numero_votavel
    FROM tse_votacao_secao
    WHERE nome_municipio IS NOT NULL
),
muni AS (
    SELECT CAST(id AS INT) AS codigo_municipio_ibge, UPPER(TRIM(nome)) AS nome_mun, uf_sigla
    FROM ibge_municipios
    WHERE id IS NOT NULL
)
SELECT
    m.codigo_municipio_ibge,
    v.ano,
    v.turno,
    v.cargo,
    SUM(v.votos) AS total_votos,
    CAST(COUNT(DISTINCT v.zona || '-' || v.secao) AS BIGINT) AS total_secoes,
    CAST(COUNT(DISTINCT v.numero_votavel) AS BIGINT) AS total_votaveis,
    'gold-tse-votacao-por-municipio-v1' AS _tdoa_gold_regra
FROM votacao v
INNER JOIN muni m ON v.nome_mun = m.nome_mun AND v.uf = m.uf_sigla
GROUP BY m.codigo_municipio_ibge, v.ano, v.turno, v.cargo
ORDER BY m.codigo_municipio_ibge, v.ano, v.turno, v.cargo
