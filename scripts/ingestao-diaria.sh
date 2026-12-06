#!/usr/bin/env bash
# Ingestão diária completa: Raw -> Bronze -> Silver -> Gold, em cadeia.
#
# Cada camada depende do resultado da anterior: disparar só uma delas, ou rodar
# fora de ordem, publica um retrato incoerente do dia. Por isso o script roda os
# quatro passos em sequência e **para no primeiro passo que falhar** — a Silver
# não roda sobre uma Bronze quebrada, nem a Gold sobre uma Silver incompleta.
#
# Uso:
#   scripts/ingestao-diaria.sh            # a cadeia inteira
#   scripts/ingestao-diaria.sh bronze     # só a partir de uma camada (ensaios)
#
# Estado e log, para auditoria e para a verificação periódica:
#   ${TODEOLHO_PIPELINE_ESTADO:-$HOME/.local/state/todeolho/pipeline}/
#     passos.tsv              uma linha por camada executada (execução, camada,
#                             início, fim e código de saída)
#     ingestao-<carimbo>.log  saída completa daquela execução
#
# O lock impede duas cadeias concorrentes: duas rodadas simultâneas disputariam
# memória (o refino já usa até 6 GB) e a segunda sobrescreveria o resultado da
# primeira.
set -Eeuo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ESTADO="${TODEOLHO_PIPELINE_ESTADO:-$HOME/.local/state/todeolho/pipeline}"
COMPOSE=(docker compose --project-directory "$RAIZ" -f "$RAIZ/docker-compose.yml")
CAMADAS=(raw bronze silver gold)

mkdir -p "$ESTADO"

exec 9>"$ESTADO/trava.lock"
if ! flock -n 9; then
    echo "já existe uma ingestão diária em andamento; nada a fazer" >&2
    exit 75
fi

comecar_em="${1:-raw}"
inicio_valido=false
for camada in "${CAMADAS[@]}"; do
    [[ "$camada" == "$comecar_em" ]] && inicio_valido=true
done
if [[ "$inicio_valido" != true ]]; then
    echo "camada inválida: $comecar_em (use raw, bronze, silver ou gold)" >&2
    exit 64
fi

id_execucao="$(date -u +%Y%m%dT%H%M%SZ)"
log="$ESTADO/ingestao-$id_execucao.log"
passos="$ESTADO/passos.tsv"

registrar() {
    printf '%s\t%s\t%s\t%s\t%s\n' "$id_execucao" "$1" "$2" "$3" "$4" >>"$passos"
}

argumentos_da_camada() {
    case "$1" in
    raw) echo "run --rm ingestao executar --todas --sim" ;;
    bronze) echo "run --rm refino refinar bronze --todas" ;;
    silver) echo "run --rm refino refinar silver --todas" ;;
    gold) echo "run --rm refino refinar gold --todas" ;;
    esac
}

iniciado=false
for camada in "${CAMADAS[@]}"; do
    [[ "$camada" == "$comecar_em" ]] && iniciado=true
    [[ "$iniciado" == true ]] || continue

    # shellcheck disable=SC2206 # argumentos fixos, sem espaços nos identificadores
    argumentos=($(argumentos_da_camada "$camada"))
    inicio="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf '\n=== %s: docker compose %s (%s) ===\n' \
        "$camada" "$(argumentos_da_camada "$camada")" "$inicio" >>"$log"

    codigo=0
    "${COMPOSE[@]}" "${argumentos[@]}" >>"$log" 2>&1 || codigo=$?

    fim="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    registrar "$camada" "$inicio" "$fim" "$codigo"

    if [[ "$codigo" -ne 0 ]]; then
        echo "falha em $camada (código $codigo); parando a cadeia. Log: $log" >&2
        tail -n 20 "$log" >&2
        exit "$codigo"
    fi
    echo "$camada: ok" >&2
done

echo "ingestão diária concluída ($id_execucao). Log: $log" >&2
