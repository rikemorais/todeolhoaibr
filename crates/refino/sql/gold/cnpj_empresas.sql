-- gold_cnpj_empresas: view unificada das 10 partições de empresas.
-- JOIN com naturezas e qualificações.
SELECT
    e.cnpj_basico,
    e.razao_social,
    e.natureza_juridica AS codigo_natureza_juridica,
    n.descricao AS natureza_juridica,
    e.qualificacao_responsavel AS codigo_qualificacao_responsavel,
    q.descricao AS qualificacao_responsavel,
    e.capital_social,
    e.porte_empresa,
    e.ente_federativo,
    'gold-cnpj-empresas-v1' AS _tdoa_gold_regra
FROM cnpj_empresas e
LEFT JOIN cnpj_naturezas n ON e.natureza_juridica = n.codigo
LEFT JOIN cnpj_qualificacoes q ON e.qualificacao_responsavel = q.codigo
