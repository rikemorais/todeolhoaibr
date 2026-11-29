-- gold_cnpj_socios: view unificada das 10 partições de sócios.
-- JOIN com qualificações.
SELECT
    s.cnpj_basico,
    s.identificador_socio,
    s.nome_socio,
    s.cnpj_cpf_socio,
    s.qualificacao AS codigo_qualificacao,
    q.descricao AS qualificacao,
    s.data_entrada,
    s.pais AS codigo_pais,
    p.descricao AS pais,
    s.representante_legal,
    s.nome_representante,
    s.qualificacao_representante AS codigo_qualificacao_representante,
    qr.descricao AS qualificacao_representante,
    s.faixa_etaria,
    'gold-cnpj-socios-v1' AS _tdoa_gold_regra
FROM cnpj_socios s
LEFT JOIN cnpj_qualificacoes q ON s.qualificacao = q.codigo
LEFT JOIN cnpj_paises p ON s.pais = p.codigo
LEFT JOIN cnpj_qualificacoes qr ON s.qualificacao_representante = qr.codigo
