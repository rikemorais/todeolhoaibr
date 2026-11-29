-- gold_remuneracao_por_municipio: folha de pagamento municipal por município+ano+mês.
-- Baseado no TCE-CE (SIM). Campos dependem do schema dinâmico do bronze.
-- Requer validação com dados reais para ajustar nomes de colunas.
SELECT
    CAST(TRY_CAST("codigoIbge" AS INT) AS INT) AS codigo_municipio_ibge,
    CAST(TRY_CAST("ano" AS INT) AS SMALLINT) AS ano,
    CAST(TRY_CAST("mes" AS INT) AS SMALLINT) AS mes,
    CAST(COUNT(DISTINCT "cpf") AS BIGINT) AS total_servidores,
    SUM(TRY_CAST("remuneracaoBruta" AS DECIMAL(20, 2))) AS folha_bruta,
    SUM(TRY_CAST("remuneracaoLiquida" AS DECIMAL(20, 2))) AS folha_liquida,
    'gold-remuneracao-por-municipio-v1' AS _tdoa_gold_regra
FROM tce_ce_folhas_pagamentos
WHERE "codigoIbge" IS NOT NULL
GROUP BY 1, 2, 3
ORDER BY codigo_municipio_ibge, ano, mes
