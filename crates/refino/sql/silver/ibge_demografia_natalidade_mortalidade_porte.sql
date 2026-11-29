-- Contrato ibge.demografia.natalidade-mortalidade-porte.v1.
-- Natalidade e mortalidade de empresas por porte (IBGE / SIDRA).
SELECT
    NULLIF(TRIM("D1C"), '') AS ano_codigo,
    NULLIF(TRIM("D1N"), '') AS ano,
    NULLIF(TRIM("D2C"), '') AS faixa_pessoal_codigo,
    NULLIF(TRIM("D2N"), '') AS faixa_pessoal,
    NULLIF(TRIM("D3C"), '') AS secao_cnae_codigo,
    NULLIF(TRIM("D3N"), '') AS secao_cnae,
    NULLIF(TRIM("D4C"), '') AS classificacao_codigo,
    NULLIF(TRIM("D4N"), '') AS classificacao,
    NULLIF(TRIM("D5C"), '') AS situacao_codigo,
    NULLIF(TRIM("D5N"), '') AS situacao,
    NULLIF(TRIM("D6C"), '') AS variavel_codigo,
    NULLIF(TRIM("D6N"), '') AS variavel,
    NULLIF(TRIM("MC"), '') AS medida_codigo,
    NULLIF(TRIM("MN"), '') AS medida,
    NULLIF(TRIM("NC"), '') AS nivel_codigo,
    NULLIF(TRIM("NN"), '') AS nivel,
    TRY_CAST(NULLIF(TRIM("V"), '') AS DOUBLE) AS valor,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
