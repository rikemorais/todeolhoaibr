SELECT
    CAST(id AS SMALLINT) AS id,
    ano_eleicao,
    data_inicio,
    data_fim,
    'gold-dim-legislaturas-v1' AS _tdoa_gold_regra
FROM camara_legislaturas
ORDER BY id
