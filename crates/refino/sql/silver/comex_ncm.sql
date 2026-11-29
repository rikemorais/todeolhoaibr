-- Contrato comex.ncm.comercio.v1.
-- Comércio exterior por NCM (Comex Stat / MDIC).
SELECT
    TRY_CAST("CO_ANO" AS INTEGER) AS ano,
    TRY_CAST("CO_MES" AS INTEGER) AS mes,
    NULLIF(TRIM("CO_NCM"), '') AS codigo_ncm,
    NULLIF(TRIM("CO_UNID"), '') AS codigo_unidade,
    NULLIF(TRIM("CO_PAIS"), '') AS codigo_pais,
    NULLIF(TRIM("SG_UF_NCM"), '') AS uf,
    NULLIF(TRIM("CO_VIA"), '') AS codigo_via,
    NULLIF(TRIM("CO_URF"), '') AS codigo_urf,
    TRY_CAST(NULLIF(TRIM("QT_ESTAT"), '') AS BIGINT) AS quantidade_estatistica,
    TRY_CAST(NULLIF(TRIM("KG_LIQUIDO"), '') AS BIGINT) AS kg_liquido,
    TRY_CAST(NULLIF(TRIM("VL_FOB"), '') AS BIGINT) AS valor_fob_dolar,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
