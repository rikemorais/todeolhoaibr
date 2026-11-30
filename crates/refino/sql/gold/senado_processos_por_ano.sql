SELECT
    CAST(ano AS SMALLINT) AS ano,
    split_part(split_part(processo_original, '"tipoDocumento":"', 2), '"', 1) AS tipo_documento,
    split_part(split_part(processo_original, '"situacaoAtual":"', 2), '"', 1) AS situacao,
    CAST(COUNT(*) AS BIGINT) AS total_processos,
    CAST(SUM(CASE WHEN processo_original LIKE '%"tramitando":"Sim"%' THEN 1 ELSE 0 END) AS BIGINT) AS tramitando,
    'gold-senado-processos-por-ano-v1' AS _tdoa_gold_regra
FROM senado_processos
WHERE ano IS NOT NULL AND processo_original IS NOT NULL
GROUP BY ano, tipo_documento, situacao
ORDER BY ano, tipo_documento, situacao
