SELECT
    p.codigo_municipio,
    p.ano,
    p.valor AS pessoal_assalariado,
    s.valor AS salarios_remuneracoes_mil,
    CASE
        WHEN p.valor IS NOT NULL AND p.valor > 0 AND s.valor IS NOT NULL
            THEN ROUND(CAST(s.valor AS DOUBLE) * 1000.0 / CAST(p.valor AS DOUBLE) / 12.0, 2)
    END AS salario_medio_mensal,
    'gold-salario-formal-por-municipio-v1' AS _tdoa_gold_regra
FROM pessoal_assalariado p
JOIN salarios_remuneracoes s
    ON p.codigo_municipio = s.codigo_municipio
    AND p.ano = s.ano
WHERE p.valor IS NOT NULL
ORDER BY p.codigo_municipio, p.ano
