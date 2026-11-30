SELECT
    CAST(ano AS SMALLINT) AS ano,
    sigla_orgao,
    CAST(COUNT(*) AS BIGINT) AS total_tramitacoes,
    CAST(COUNT(DISTINCT numero) AS BIGINT) AS total_proposicoes,
    'gold-camara-tramitacoes-por-ano-v1' AS _tdoa_gold_regra
FROM camara_tramitacoes
WHERE ano IS NOT NULL AND sigla_orgao IS NOT NULL
GROUP BY ano, sigla_orgao
ORDER BY ano, sigla_orgao
