WITH unificado AS (
    SELECT "CNPJ_CIA", "DT_REFER", "CD_CONTA", "GRUPO_DFP", "VL_CONTA", "VERSAO", "ORDEM_EXERC", 'dfp' AS origem
    FROM cvm_dfp
    UNION ALL
    SELECT "CNPJ_CIA", "DT_REFER", "CD_CONTA", "GRUPO_DFP", "VL_CONTA", "VERSAO", "ORDEM_EXERC", 'itr' AS origem
    FROM cvm_itr
),
filtrado AS (
    SELECT
        "CNPJ_CIA" AS cnpj,
        CAST(split_part("DT_REFER", '-', 1) AS SMALLINT) AS ano,
        "CD_CONTA" AS conta,
        "GRUPO_DFP" AS grupo,
        TRY_CAST("VL_CONTA" AS DECIMAL(18,2)) AS valor,
        CAST("VERSAO" AS INT) AS versao,
        origem
    FROM unificado
    WHERE "ORDEM_EXERC" = 'ÚLTIMO'
      AND "CNPJ_CIA" IS NOT NULL
      AND "DT_REFER" IS NOT NULL
      AND "VL_CONTA" IS NOT NULL
      AND (
          ("GRUPO_DFP" LIKE '%Demonstração do Resultado%' AND "CD_CONTA" IN ('3.01', '3.11'))
          OR ("GRUPO_DFP" LIKE '%Balanço Patrimonial Passivo%' AND "CD_CONTA" = '2.03')
      )
),
priorizado AS (
    SELECT cnpj, ano, conta, grupo, valor, versao, origem,
           ROW_NUMBER() OVER (
               PARTITION BY cnpj, ano, conta, grupo
               ORDER BY CASE WHEN origem = 'dfp' THEN 0 ELSE 1 END, versao DESC
           ) AS rn
    FROM filtrado
)
SELECT
    cnpj,
    ano,
    MAX(CASE WHEN grupo LIKE '%Demonstração do Resultado%' AND conta = '3.01' THEN valor END) AS receita,
    MAX(CASE WHEN grupo LIKE '%Demonstração do Resultado%' AND conta = '3.11' THEN valor END) AS lucro,
    MAX(CASE WHEN grupo LIKE '%Balanço Patrimonial Passivo%' AND conta = '2.03' THEN valor END) AS patrimonio,
    'gold-cvm-por-empresa-v1' AS _tdoa_gold_regra
FROM priorizado
WHERE rn = 1
GROUP BY cnpj, ano
ORDER BY cnpj, ano
