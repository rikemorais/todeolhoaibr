SELECT
    ano,
    tipo_emenda,
    CAST(COUNT(DISTINCT codigo_emenda) AS BIGINT) AS total_emendas,
    CAST(COUNT(DISTINCT codigo_autor) AS BIGINT) AS total_autores,
    SUM(valor_empenhado) AS valor_empenhado,
    SUM(valor_liquidado) AS valor_liquidado,
    SUM(valor_pago) AS valor_pago,
    SUM(restos_pagar_inscritos) AS restos_pagar_inscritos,
    'gold-emendas-cgu-por-ano-v1' AS _tdoa_gold_regra
FROM emendas_cgu
WHERE ano IS NOT NULL
GROUP BY ano, tipo_emenda
ORDER BY ano, tipo_emenda
