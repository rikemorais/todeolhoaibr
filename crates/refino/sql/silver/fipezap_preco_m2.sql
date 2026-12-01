SELECT
    TRIM("cidade")       AS cidade,
    TRIM("uf")           AS uf,
    TRY_CAST("preco_m2"      AS DOUBLE) AS preco_m2,
    TRY_CAST("rental_yield"  AS DOUBLE) AS rental_yield,
    TRIM("referencia")   AS referencia,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
WHERE "cidade" IS NOT NULL
  AND "preco_m2" IS NOT NULL
