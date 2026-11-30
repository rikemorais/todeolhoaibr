SELECT
    id,
    sigla,
    nome,
    'gold-dim-partidos-v1' AS _tdoa_gold_regra
FROM camara_partidos
ORDER BY sigla
