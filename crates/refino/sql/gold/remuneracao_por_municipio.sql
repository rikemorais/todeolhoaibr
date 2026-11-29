-- gold_remuneracao_por_municipio: folha de pagamento municipal por município+ano.
-- TCE-CE (SIM): totais por folha/unidade. codigo_municipio é o código SIM (não IBGE).
SELECT
    TRY_CAST(codigo_municipio AS INT) AS codigo_municipio,
    CAST(TRY_CAST(exercicio_orcamento AS BIGINT) / 100 AS SMALLINT) AS ano,
    CAST(COUNT(*) AS BIGINT) AS total_folhas,
    SUM(TRY_CAST(valor_total_item_orc AS DECIMAL(20, 2))) AS folha_orcamentaria,
    SUM(TRY_CAST(valor_total_extra_orc AS DECIMAL(20, 2))) AS folha_extra_orcamentaria,
    SUM(TRY_CAST(valor_total_deducoes AS DECIMAL(20, 2))) AS total_deducoes,
    SUM(TRY_CAST(valor_subsidio_prefeito AS DECIMAL(20, 2))) AS subsidio_prefeito,
    'gold-remuneracao-por-municipio-v2' AS _tdoa_gold_regra
FROM tce_ce_folhas_pagamentos
WHERE codigo_municipio IS NOT NULL
GROUP BY 1, 2
ORDER BY codigo_municipio, ano
