-- gold_demografia_empresas_por_uf: natalidade, mortalidade e sobrevivência de empresas por UF+ano.
-- natalidade-mortalidade-uf: variavel_codigo 73120=nascimento, 73121=morte; ano_codigo=UF, classificacao_codigo=ano.
-- sobrevivencia-uf: secao_cnae='Taxa de 1 ano de sobrevivência'; ano_codigo=UF, situacao_codigo=ano.
WITH natal AS (
    SELECT
        ano AS uf,
        CAST(ano_codigo AS VARCHAR) AS uf_codigo,
        CAST(classificacao_codigo AS SMALLINT) AS ano,
        MAX(CASE WHEN variavel_codigo = '73120' THEN CAST(valor AS BIGINT) END) AS natalidade,
        MAX(CASE WHEN variavel_codigo = '73121' THEN CAST(valor AS BIGINT) END) AS mortalidade
    FROM demog_natalidade_mortalidade_uf
    WHERE situacao = 'Total'
      AND secao_cnae LIKE 'Número de unidades%'
      AND ano_codigo IS NOT NULL
      AND classificacao_codigo IS NOT NULL
      AND TRY_CAST(classificacao_codigo AS INT) IS NOT NULL
    GROUP BY ano, ano_codigo, classificacao_codigo
),
sobrev AS (
    SELECT
        ano AS uf,
        CAST(ano_codigo AS VARCHAR) AS uf_codigo,
        CAST(situacao_codigo AS SMALLINT) AS ano,
        MAX(CAST(valor AS DOUBLE)) AS taxa_sobrevivencia
    FROM demog_sobrevivencia_uf
    WHERE variavel = 'Total'
      AND secao_cnae LIKE 'Taxa de 1%'
      AND ano_codigo IS NOT NULL
      AND situacao_codigo IS NOT NULL
      AND TRY_CAST(situacao_codigo AS INT) IS NOT NULL
    GROUP BY ano, ano_codigo, situacao_codigo
)
SELECT
    COALESCE(n.uf, s.uf) AS uf,
    COALESCE(n.ano, s.ano) AS ano,
    n.natalidade,
    n.mortalidade,
    s.taxa_sobrevivencia,
    'gold-demografia-empresas-por-uf-v1' AS _tdoa_gold_regra
FROM natal n
FULL OUTER JOIN sobrev s
    ON n.uf_codigo = s.uf_codigo AND n.ano = s.ano
ORDER BY uf, ano
