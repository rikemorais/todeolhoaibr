WITH cadastro AS (
    SELECT DISTINCT
        "Id_SERVIDOR_PORTAL" AS id_servidor,
        "ORG_EXERCICIO" AS orgao,
        "UF_EXERCICIO" AS uf
    FROM servidores_ativos
    WHERE "_tdoa_origem_url" LIKE '%Cadastro%'
      AND "ORG_EXERCICIO" IS NOT NULL
),
remuneracao AS (
    SELECT
        "Id_SERVIDOR_PORTAL" AS id_servidor,
        "ANO" AS ano,
        "REMUNERAÇÃO BÁSICA BRUTA (R$)" AS rem_bruta,
        "REMUNERAÇÃO APÓS DEDUÇÕES OBRIGATÓRIAS (R$)" AS rem_liquida
    FROM servidores_ativos
    WHERE "_tdoa_origem_url" LIKE '%Remuneracao%'
      AND "ANO" IS NOT NULL
)
SELECT
    CAST(r.ano AS SMALLINT) AS ano,
    c.orgao,
    c.uf,
    CAST(COUNT(*) AS BIGINT) AS total_vinculos,
    CAST(COUNT(DISTINCT r.id_servidor) AS BIGINT) AS total_servidores,
    SUM(TRY_CAST(replace(replace(r.rem_bruta, '.', ''), ',', '.') AS DOUBLE)) AS total_remuneracao_bruta,
    AVG(TRY_CAST(replace(replace(r.rem_bruta, '.', ''), ',', '.') AS DOUBLE)) AS media_remuneracao_bruta,
    SUM(TRY_CAST(replace(replace(r.rem_liquida, '.', ''), ',', '.') AS DOUBLE)) AS total_remuneracao_liquida,
    'gold-transparencia-servidores-por-orgao-v1' AS _tdoa_gold_regra
FROM remuneracao r
JOIN cadastro c ON r.id_servidor = c.id_servidor
GROUP BY r.ano, c.orgao, c.uf
ORDER BY ano, orgao
