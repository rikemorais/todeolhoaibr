-- gold_municipio_completo: visão consolidada de todos os indicadores por município.
-- View computada no DuckDB (JOIN das gold views existentes).
-- Uma linha por (codigo_municipio_ibge, ano).
WITH anos AS (
    SELECT DISTINCT ano FROM (
        SELECT ano FROM gold_ibge_por_municipio
        UNION SELECT ano FROM gold_saneamento_por_municipio
        UNION SELECT ano FROM gold_siconfi_por_municipio
        UNION SELECT ano FROM gold_emendas_por_municipio
        UNION SELECT ano FROM gold_seguranca_por_municipio
        UNION SELECT ano FROM gold_desenvolvimento_por_municipio
        UNION SELECT ano FROM gold_comex_balanca_municipio
        UNION SELECT ano FROM gold_agro_por_municipio
        UNION SELECT ano FROM gold_tse_votacao_por_municipio
    )
    WHERE ano IS NOT NULL
),
base AS (
    SELECT
        d.codigo_municipio_ibge,
        d.nome,
        d.uf,
        d.regiao,
        d.populacao_mais_recente,
        a.ano
    FROM gold_dim_municipios d
    CROSS JOIN anos a
)
SELECT
    b.codigo_municipio_ibge,
    b.nome,
    b.uf,
    b.regiao,
    b.ano,
    b.populacao_mais_recente,

    -- IBGE: PIB, população e renda
    ibge.populacao,
    ibge.pib,
    ibge.pib_per_capita,
    ibge.renda_per_capita,

    -- Desenvolvimento: IDH, Gini, IVS
    dev.idhm,
    dev.idhm_educacao,
    dev.idhm_longevidade,
    dev.idhm_renda,
    dev.gini,
    dev.ivs,
    dev.pct_extremamente_pobres,
    dev.pct_pobres,

    -- Saneamento
    san.pct_cobertura_agua,
    san.pct_cobertura_esgoto,
    san.pop_atendida_agua,
    san.pop_atendida_esgoto,
    san.residuos_coletados_ton,

    -- CNPJ: tecido empresarial (sem ano)
    cnpj.total_empresas,
    cnpj.total_estabelecimentos,
    cnpj.capital_social_total,
    cnpj.capital_social_medio,

    -- Siconfi: finanças públicas
    fisc.receita_total,
    fisc.despesa_total,
    fisc.divida_consolidada,
    fisc.rcl,
    fisc.despesa_pessoal_pct_rcl,

    -- Emendas parlamentares
    emd.total_emendas,
    emd.valor_empenhado AS emendas_empenhado,
    emd.valor_pago AS emendas_pago,

    -- Segurança: Atlas da Violência
    seg.homicidios,
    seg.taxa_homicidios,
    seg.suicidios,
    seg.taxa_suicidios,
    seg.acidentes_transito,
    seg.taxa_acidentes_transito,

    -- TSE: votação (1º turno, prefeito)
    tse.total_votos,
    tse.total_secoes,

    -- TSE: candidaturas
    cand.total_candidatos,
    cand.total_partidos,
    cand.total_bens_declarados,

    -- TSE: financiamento eleitoral
    fin.receita_total AS financiamento_receita,
    fin.despesa_total AS financiamento_despesa,
    fin.total_doadores,

    -- Comércio exterior
    comex.exportacao_usd,
    comex.importacao_usd,
    comex.saldo_comercial,

    -- Agropecuária
    agro.total_assentamentos,
    agro.total_empresas_agro,

    -- Mortalidade infantil
    mort.taxa_mortalidade_1ano,
    mort.taxa_mortalidade_5anos,

    -- Salário formal
    sal.pessoal_assalariado,
    sal.salarios_remuneracoes_mil,
    sal.salario_medio_mensal,

    -- ANAC: transporte aéreo (JOIN por nome+UF)
    anac.passageiros_pagos AS passageiros_aereos,
    anac.decolagens,

    -- IPS Brasil (sem ano)
    ips.ips AS ips_score,
    ips.dim_necessidades_basicas AS ips_necessidades,
    ips.dim_fundamentos_bem_estar AS ips_bem_estar,
    ips.dim_oportunidades AS ips_oportunidades,

    -- ANA: estações hidrológicas (sem ano)
    ana.total_estacoes AS estacoes_hidrologicas,
    ana.estacoes_operando AS estacoes_operando,

    -- FipeZAP: aluguel (sem ano)
    fzap.preco_m2 AS aluguel_m2,
    fzap.rental_yield

FROM base b

LEFT JOIN gold_ibge_por_municipio ibge
    ON b.codigo_municipio_ibge = ibge.codigo_municipio_ibge AND b.ano = ibge.ano

LEFT JOIN gold_desenvolvimento_por_municipio dev
    ON b.codigo_municipio_ibge = dev.codigo_municipio_ibge AND b.ano = dev.ano

LEFT JOIN gold_saneamento_por_municipio san
    ON b.codigo_municipio_ibge = san.codigo_municipio_ibge AND b.ano = san.ano

LEFT JOIN gold_cnpj_por_municipio cnpj
    ON b.codigo_municipio_ibge = cnpj.codigo_municipio_ibge

LEFT JOIN gold_siconfi_por_municipio fisc
    ON b.codigo_municipio_ibge = fisc.codigo_municipio_ibge AND b.ano = fisc.ano

LEFT JOIN gold_emendas_por_municipio emd
    ON b.codigo_municipio_ibge = emd.codigo_municipio_ibge AND b.ano = emd.ano

LEFT JOIN gold_seguranca_por_municipio seg
    ON CAST(b.codigo_municipio_ibge AS VARCHAR) = seg.codigo_municipio_ibge AND b.ano = seg.ano

LEFT JOIN (
    SELECT codigo_municipio_ibge, ano, total_votos, total_secoes
    FROM gold_tse_votacao_por_municipio
    WHERE turno = 1 AND cargo = 'Prefeito'
) tse ON b.codigo_municipio_ibge = tse.codigo_municipio_ibge AND b.ano = tse.ano

LEFT JOIN gold_tse_candidaturas_por_municipio cand
    ON b.codigo_municipio_ibge = cand.codigo_municipio_ibge AND b.ano = cand.ano

LEFT JOIN gold_tse_financiamento_por_municipio fin
    ON b.codigo_municipio_ibge = fin.codigo_municipio_ibge AND b.ano = fin.ano

LEFT JOIN gold_comex_balanca_municipio comex
    ON b.codigo_municipio_ibge = comex.codigo_municipio_ibge AND b.ano = comex.ano

LEFT JOIN gold_agro_por_municipio agro
    ON b.codigo_municipio_ibge = agro.codigo_municipio_ibge AND b.ano = agro.ano

LEFT JOIN gold_mortalidade_infantil_por_municipio mort
    ON CAST(b.codigo_municipio_ibge AS VARCHAR) = mort.codigo_municipio AND b.ano = mort.ano

LEFT JOIN gold_salario_formal_por_municipio sal
    ON CAST(b.codigo_municipio_ibge AS VARCHAR) = sal.codigo_municipio AND b.ano = sal.ano

LEFT JOIN gold_anac_por_municipio anac
    ON UPPER(TRIM(b.nome)) = UPPER(TRIM(anac.municipio))
    AND UPPER(TRIM(b.uf)) = UPPER(TRIM(anac.uf))
    AND b.ano = anac.ano

LEFT JOIN gold_ips_por_municipio ips
    ON UPPER(TRIM(b.nome)) = UPPER(TRIM(ips.municipio))
    AND UPPER(TRIM(b.uf)) = UPPER(TRIM(ips.uf))

LEFT JOIN gold_ana_estacoes_por_municipio ana
    ON b.codigo_municipio_ibge = ana.codigo_municipio

LEFT JOIN gold_fipezap_por_cidade fzap
    ON UPPER(TRIM(b.nome)) = UPPER(TRIM(fzap.cidade))
    AND UPPER(TRIM(b.uf)) = UPPER(TRIM(fzap.uf))

ORDER BY b.codigo_municipio_ibge, b.ano
