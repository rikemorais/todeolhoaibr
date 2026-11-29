-- Contrato cnpj.motivos.v1.
-- Tabela de dimensão: motivos de situação cadastral (Receita Federal).
SELECT
    NULLIF(TRIM(codigo), '')    AS codigo,
    NULLIF(TRIM(descricao), '') AS descricao,
    _tdoa_origem_manifesto,
    _tdoa_origem_parte,
    _tdoa_origem_ordinal
FROM bronze
WHERE tdoa_assert_true_named(
        NULLIF(TRIM(codigo), '') IS NOT NULL,
        'codigo_obrigatorio')
ORDER BY _tdoa_origem_manifesto, _tdoa_origem_parte, _tdoa_origem_ordinal
