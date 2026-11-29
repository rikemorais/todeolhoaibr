-- gold_cnpj_por_municipio: agregado empresarial por município IBGE.
WITH estab_mun AS (
    SELECT
        est.cnpj_basico,
        est.cnpj_ordem,
        est.cnae_principal,
        est.municipio AS codigo_municipio_rf,
        mun.codigo_municipio_ibge
    FROM cnpj_estabelecimentos est
    INNER JOIN (
        SELECT
            rf.codigo AS codigo_rf,
            CAST(m.id AS INT) AS codigo_municipio_ibge
        FROM cnpj_municipios rf
        INNER JOIN ibge_municipios m ON UPPER(TRIM(rf.descricao)) = UPPER(TRIM(m.nome))
    ) mun ON est.municipio = mun.codigo_rf
    WHERE est.situacao_cadastral = '02'
),
empresas_por_mun AS (
    SELECT
        em.codigo_municipio_ibge,
        COUNT(DISTINCT em.cnpj_basico) AS total_empresas,
        COUNT(*) AS total_estabelecimentos,
        SUM(e.capital_social) AS capital_social_total,
        AVG(e.capital_social) AS capital_social_medio
    FROM estab_mun em
    LEFT JOIN cnpj_empresas e ON em.cnpj_basico = e.cnpj_basico
    GROUP BY em.codigo_municipio_ibge
),
simples_por_mun AS (
    SELECT
        em.codigo_municipio_ibge,
        COUNT(DISTINCT CASE WHEN s.opcao_simples = 'S' THEN s.cnpj_basico END) AS total_simples,
        COUNT(DISTINCT CASE WHEN s.opcao_mei = 'S' THEN s.cnpj_basico END) AS total_mei
    FROM estab_mun em
    LEFT JOIN cnpj_simples s ON em.cnpj_basico = s.cnpj_basico
    GROUP BY em.codigo_municipio_ibge
),
porte_moda AS (
    SELECT codigo_municipio_ibge, porte_empresa AS porte_predominante
    FROM (
        SELECT
            em.codigo_municipio_ibge,
            e.porte_empresa,
            ROW_NUMBER() OVER (
                PARTITION BY em.codigo_municipio_ibge
                ORDER BY COUNT(*) DESC
            ) AS rn
        FROM estab_mun em
        LEFT JOIN cnpj_empresas e ON em.cnpj_basico = e.cnpj_basico
        WHERE e.porte_empresa IS NOT NULL
        GROUP BY em.codigo_municipio_ibge, e.porte_empresa
    )
    WHERE rn = 1
),
cnae_moda AS (
    SELECT codigo_municipio_ibge, cnae_principal AS cnae_predominante
    FROM (
        SELECT
            em.codigo_municipio_ibge,
            em.cnae_principal,
            ROW_NUMBER() OVER (
                PARTITION BY em.codigo_municipio_ibge
                ORDER BY COUNT(*) DESC
            ) AS rn
        FROM estab_mun em
        WHERE em.cnae_principal IS NOT NULL
        GROUP BY em.codigo_municipio_ibge, em.cnae_principal
    )
    WHERE rn = 1
)
SELECT
    ep.codigo_municipio_ibge,
    ep.total_empresas,
    ep.total_estabelecimentos,
    ep.capital_social_total,
    ep.capital_social_medio,
    COALESCE(sp.total_simples, 0) AS total_simples,
    COALESCE(sp.total_mei, 0) AS total_mei,
    CASE WHEN ep.total_empresas > 0
         THEN CAST(COALESCE(sp.total_simples, 0) AS DOUBLE) / CAST(ep.total_empresas AS DOUBLE)
         ELSE 0.0 END AS pct_simples,
    CASE WHEN ep.total_empresas > 0
         THEN CAST(COALESCE(sp.total_mei, 0) AS DOUBLE) / CAST(ep.total_empresas AS DOUBLE)
         ELSE 0.0 END AS pct_mei,
    pm.porte_predominante,
    cm.cnae_predominante,
    'gold-cnpj-por-municipio-v1' AS _tdoa_gold_regra
FROM empresas_por_mun ep
LEFT JOIN simples_por_mun sp ON ep.codigo_municipio_ibge = sp.codigo_municipio_ibge
LEFT JOIN porte_moda pm ON ep.codigo_municipio_ibge = pm.codigo_municipio_ibge
LEFT JOIN cnae_moda cm ON ep.codigo_municipio_ibge = cm.codigo_municipio_ibge
ORDER BY ep.codigo_municipio_ibge
