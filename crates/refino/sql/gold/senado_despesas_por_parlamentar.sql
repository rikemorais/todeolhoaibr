WITH desp AS (
    SELECT
        UPPER(TRIM(senador)) AS nome_senador,
        CAST(ano AS SMALLINT) AS ano,
        valor_reembolsado
    FROM senado_despesas
    WHERE senador IS NOT NULL AND valor_reembolsado IS NOT NULL
),
parl AS (
    SELECT DISTINCT
        CAST(codigo_parlamentar AS BIGINT) AS parlamentar_id,
        UPPER(TRIM(split_part(split_part(identificacao_original, '"NomeParlamentar":"', 2), '"', 1))) AS nome_parl
    FROM senado_parlamentares
    WHERE codigo_parlamentar IS NOT NULL AND identificacao_original IS NOT NULL
),
votos_info AS (
    SELECT DISTINCT
        CAST(codigo_parlamentar AS BIGINT) AS parlamentar_id,
        sigla_partido,
        uf
    FROM senado_votos
    WHERE codigo_parlamentar IS NOT NULL AND sigla_partido IS NOT NULL
)
SELECT
    COALESCE(p.parlamentar_id, 0) AS parlamentar_id,
    d.ano,
    SUM(d.valor_reembolsado) AS total_despesas,
    CAST(COUNT(*) AS BIGINT) AS total_registros,
    MAX(vi.sigla_partido) AS partido,
    MAX(vi.uf) AS uf,
    'gold-senado-despesas-por-parlamentar-v1' AS _tdoa_gold_regra
FROM desp d
LEFT JOIN parl p ON d.nome_senador = p.nome_parl
LEFT JOIN votos_info vi ON p.parlamentar_id = vi.parlamentar_id
GROUP BY COALESCE(p.parlamentar_id, 0), d.ano
ORDER BY parlamentar_id, ano
