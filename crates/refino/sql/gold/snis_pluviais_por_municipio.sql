SELECT
    "Código IBGE" AS codigo_ibge,
    "UF" AS uf,
    "Nome" AS nome_municipio,
    "Faixa populacional" AS faixa_populacional,
    TRY_CAST("População Total" AS BIGINT) AS populacao_total,
    TRY_CAST("Parcela de vias públicas pavimentadas na área urbana" AS DOUBLE) AS vias_pavimentadas_pct,
    TRY_CAST("Parcela de vias públicas com redes de águas pluviais subterrâneas na área urbana" AS DOUBLE) AS vias_com_rede_pluvial_pct,
    TRY_CAST("Parcela de domicílios sujeitos a risco de inundação na área urbana" AS DOUBLE) AS domicilios_risco_inundacao_pct,
    TRY_CAST("Parcela da população impactada por eventos hidrológicos" AS DOUBLE) AS populacao_impactada_pct,
    TRY_CAST("Quantidade média de óbitos em decorrência de eventos hidrológicos" AS DOUBLE) AS obitos_eventos_hidrologicos,
    TRY_CAST("Despesa total média dos serviços de Drenagem e Manejo das Águas Pluviais Urbanas" AS DOUBLE) AS despesa_drenagem,
    TRY_CAST("Receita operacional total média dos serviços de Drenagem e Manejo das Águas Pluviais Urbanas" AS DOUBLE) AS receita_drenagem,
    'gold-snis-pluviais-por-municipio-v1' AS _tdoa_gold_regra
FROM snis_pluviais
WHERE "Código IBGE" IS NOT NULL
ORDER BY "Código IBGE"
