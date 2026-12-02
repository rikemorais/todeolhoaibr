SELECT
    TRIM("SERCODIGO") AS serie,
    TRIM("TERCODIGO") AS codigo_municipio,
    CASE
        WHEN regexp_like(TRIM("VALDATA"), '^[0-9]{4}-[0-9]{2}-[0-9]{2}T')
            THEN CAST(regexp_replace(
                TRIM("VALDATA"), '^([0-9]{4})-.*$', '$1') AS SMALLINT)
    END AS ano,
    TRIM("NIVNOME") AS nivel,
    TRY_CAST(TRIM("VALVALOR") AS DOUBLE) AS valor,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
WHERE TRIM("NIVNOME") = 'Municípios'
  AND "SERCODIGO" IS NOT NULL
  AND "VALVALOR" IS NOT NULL
