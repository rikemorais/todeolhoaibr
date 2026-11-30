WITH cam AS (
    SELECT
        'câmara' AS casa,
        CAST(split_part(split_part(data, '-', 1), 'T', 1) AS SMALLINT) AS ano,
        1 AS votacao,
        CAST(COALESCE(TRY_CAST("votosSim" AS BIGINT), 0)
           + COALESCE(TRY_CAST("votosNao" AS BIGINT), 0)
           + COALESCE(TRY_CAST("votosOutros" AS BIGINT), 0) AS BIGINT) AS votos
    FROM camara_votacoes
    WHERE data IS NOT NULL
),
sen AS (
    SELECT
        'senado' AS casa,
        CAST(ano AS SMALLINT) AS ano,
        1 AS votacao,
        CAST(COALESCE(TRY_CAST("totalVotosSim" AS BIGINT), 0)
           + COALESCE(TRY_CAST("totalVotosNao" AS BIGINT), 0)
           + COALESCE(TRY_CAST("totalVotosAbstencao" AS BIGINT), 0) AS BIGINT) AS votos
    FROM senado_votacoes
    WHERE ano IS NOT NULL
),
unificado AS (
    SELECT casa, ano, votacao, votos FROM cam
    UNION ALL
    SELECT casa, ano, votacao, votos FROM sen
)
SELECT
    casa,
    ano,
    CAST(SUM(votacao) AS BIGINT) AS total_votacoes,
    SUM(votos) AS total_votos,
    'gold-legislativo-votacoes-v1' AS _tdoa_gold_regra
FROM unificado
GROUP BY casa, ano
ORDER BY casa, ano
