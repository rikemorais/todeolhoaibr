-- Contrato comex.municipio.comercio.v1.
-- Comércio exterior por município/SH4 (Comex Stat / MDIC).
SELECT
    TRY_CAST("CO_ANO" AS INTEGER) AS ano,
    TRY_CAST("CO_MES" AS INTEGER) AS mes,
    NULLIF(TRIM("SH4"), '') AS sh4,
    NULLIF(TRIM("CO_PAIS"), '') AS codigo_pais,
    NULLIF(TRIM("SG_UF_MUN"), '') AS uf,
    NULLIF(TRIM("CO_MUN"), '') AS codigo_municipio,
    TRY_CAST(NULLIF(TRIM("KG_LIQUIDO"), '') AS BIGINT) AS kg_liquido,
    TRY_CAST(NULLIF(TRIM("VL_FOB"), '') AS BIGINT) AS valor_fob_dolar,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
