SELECT
    municipio,
    uf,
    CAST(ips AS DOUBLE) AS ips,
    CAST(dim_necessidades_basicas AS DOUBLE) AS dim_necessidades_basicas,
    CAST(dim_fundamentos_bem_estar AS DOUBLE) AS dim_fundamentos_bem_estar,
    CAST(dim_oportunidades AS DOUBLE) AS dim_oportunidades,
    CAST(comp_nutricao AS DOUBLE) AS comp_nutricao,
    CAST(comp_agua_saneamento AS DOUBLE) AS comp_agua_saneamento,
    CAST(comp_moradia AS DOUBLE) AS comp_moradia,
    CAST(comp_seguranca AS DOUBLE) AS comp_seguranca,
    CAST(comp_conhecimento AS DOUBLE) AS comp_conhecimento,
    CAST(comp_informacao AS DOUBLE) AS comp_informacao,
    CAST(comp_saude AS DOUBLE) AS comp_saude,
    CAST(comp_meio_ambiente AS DOUBLE) AS comp_meio_ambiente,
    CAST(comp_direitos AS DOUBLE) AS comp_direitos,
    CAST(comp_liberdades AS DOUBLE) AS comp_liberdades,
    CAST(comp_inclusao AS DOUBLE) AS comp_inclusao,
    CAST(comp_educacao_superior AS DOUBLE) AS comp_educacao_superior,
    'gold-ips-por-municipio-v1' AS _tdoa_gold_regra
FROM ips_brasil
WHERE ips IS NOT NULL
ORDER BY municipio
