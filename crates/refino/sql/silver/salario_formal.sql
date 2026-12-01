SELECT
    TRIM("localidade") AS codigo_municipio,
    regexp_replace("res", '^\{"([0-9]{4})":.*$', '$1') AS ano,
    TRY_CAST(
        regexp_replace("res", '^\{"[0-9]{4}":"?([0-9]+)"?\}$', '$1')
        AS BIGINT
    ) AS valor,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
WHERE "localidade" IS NOT NULL
  AND "res" IS NOT NULL
  AND "res" <> '{}'
