SELECT
    "Município" AS municipio,
    "UF" AS uf,
    TRY_CAST("Índice de Progresso Social" AS DOUBLE) AS ips,
    TRY_CAST("Necessidades Humanas Básicas" AS DOUBLE) AS dim_necessidades_basicas,
    TRY_CAST("Fundamentos do Bem-estar" AS DOUBLE) AS dim_fundamentos_bem_estar,
    TRY_CAST("Oportunidades" AS DOUBLE) AS dim_oportunidades,
    TRY_CAST("Nutrição e Cuidados Médicos Básicos" AS DOUBLE) AS comp_nutricao,
    TRY_CAST("Água e Saneamento" AS DOUBLE) AS comp_agua_saneamento,
    TRY_CAST("Moradia" AS DOUBLE) AS comp_moradia,
    TRY_CAST("Segurança Pessoal" AS DOUBLE) AS comp_seguranca,
    TRY_CAST("Acesso ao Conhecimento Básico" AS DOUBLE) AS comp_conhecimento,
    TRY_CAST("Acesso à Informação e Comunicação" AS DOUBLE) AS comp_informacao,
    TRY_CAST("Saúde e Bem-estar" AS DOUBLE) AS comp_saude,
    TRY_CAST("Qualidade do Meio Ambiente" AS DOUBLE) AS comp_meio_ambiente,
    TRY_CAST("Direitos Individuais" AS DOUBLE) AS comp_direitos,
    TRY_CAST("Liberdades Individuais e de Escolha" AS DOUBLE) AS comp_liberdades,
    TRY_CAST("Inclusão Social" AS DOUBLE) AS comp_inclusao,
    TRY_CAST("Acesso à Educação Superior" AS DOUBLE) AS comp_educacao_superior,
    TRY_CAST("ÁREA km²" AS DOUBLE) AS area_km2,
    TRY_CAST("POPULAÇÃO 2025" AS DOUBLE) AS populacao,
    TRY_CAST("PIB PER CAPITA" AS DOUBLE) AS pib_per_capita
FROM bronze
WHERE "Município" IS NOT NULL
