-- gold_cnpj_estabelecimentos: view unificada das 10 partições de estabelecimentos.
-- JOIN com município IBGE (crosswalk) e CNAE.
SELECT
    est.cnpj_basico,
    est.cnpj_ordem,
    est.cnpj_dv,
    CONCAT(est.cnpj_basico, est.cnpj_ordem, est.cnpj_dv) AS cnpj_completo,
    est.matriz_filial,
    est.nome_fantasia,
    est.situacao_cadastral,
    est.data_situacao,
    est.motivo_situacao,
    est.cnae_principal AS codigo_cnae_principal,
    c.descricao AS cnae_principal,
    est.municipio AS codigo_municipio_rf,
    mun.codigo_municipio_ibge,
    est.uf,
    est.data_inicio,
    est.logradouro,
    est.numero,
    est.complemento,
    est.cep,
    est.email,
    'gold-cnpj-estabelecimentos-v1' AS _tdoa_gold_regra
FROM cnpj_estabelecimentos est
LEFT JOIN cnpj_cnaes c ON est.cnae_principal = c.codigo
LEFT JOIN (
    SELECT
        rf.codigo AS codigo_rf,
        CAST(m.id AS INT) AS codigo_municipio_ibge
    FROM cnpj_municipios rf
    INNER JOIN ibge_municipios m ON UPPER(TRIM(rf.descricao)) = UPPER(TRIM(m.nome))
) mun ON est.municipio = mun.codigo_rf
