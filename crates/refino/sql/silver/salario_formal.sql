SELECT
    TRIM("localidade") AS codigo_municipio,
    json_keys(CAST("res" AS JSON))[1] AS ano,
    TRY_CAST(
        json_extract_string(
            CAST("res" AS JSON),
            '$.' || json_keys(CAST("res" AS JSON))[1]
        ) AS BIGINT
    ) AS valor
FROM bronze
WHERE "localidade" IS NOT NULL
  AND "res" IS NOT NULL
  AND "res" <> '{}'
