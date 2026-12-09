#!/usr/bin/env bash
# Ingestão diária completa: Raw -> Bronze -> Silver -> Gold, em cadeia.
#
# Cada camada depende do resultado da anterior: disparar só uma delas, ou rodar
# fora de ordem, publica um retrato incoerente do dia. Por isso o script roda os
# quatro passos em sequência e **para no primeiro passo que falhar** — a Silver
# não roda sobre uma Bronze quebrada, nem a Gold sobre uma Silver incompleta.
# Cada passo tem uma nova tentativa antes de derrubar o dia
# (TODEOLHO_TENTATIVAS, padrão 2; TODEOLHO_ESPERA_ENTRE_TENTATIVAS_SEG, padrão
# 1200): as APIs públicas alternam entre 200 e respostas anômalas por dezenas de
# minutos, e todas as camadas são idempotentes.
#
# Uso:
#   scripts/ingestao-diaria.sh            # a cadeia inteira
#   scripts/ingestao-diaria.sh bronze     # só a partir de uma camada (ensaios)
#
# Estado e log, para auditoria e para a verificação periódica:
#   ${TODEOLHO_PIPELINE_ESTADO:-$HOME/.local/state/todeolho/pipeline}/
#     passos.tsv              uma linha por camada concluída (execução, camada,
#                             início, fim e código de saída)
#     em-andamento.tsv        o passo em curso; some quando ele termina
#     ignoradas.tsv           rodadas que não começaram por já haver cadeia ativa
#     ingestao-<carimbo>.log  saída completa daquela execução
#
# A trava impede duas cadeias concorrentes: duas rodadas simultâneas disputariam
# memória (o refino já usa até 6 GB) e a segunda sobrescreveria a primeira.
set -Eeuo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ESTADO="${TODEOLHO_PIPELINE_ESTADO:-$HOME/.local/state/todeolho/pipeline}"
COMPOSE=(docker compose --project-directory "$RAIZ" -f "$RAIZ/docker-compose.yml")
CAMADAS=(raw bronze silver gold)
# Quanto esperar pela trava antes de desistir (padrão: 6 h).
ESPERA_PELA_TRAVA="${TODEOLHO_PIPELINE_ESPERA:-21600}"
# Tentativas por camada e espera entre elas (padrão: 2 tentativas, 20 min).
TENTATIVAS="${TODEOLHO_TENTATIVAS:-2}"
ESPERA_ENTRE_TENTATIVAS="${TODEOLHO_ESPERA_ENTRE_TENTATIVAS_SEG:-1200}"
# `10#` força base decimal: sem isso um valor como 08 seria lido como octal.
if ! [[ "$TENTATIVAS" =~ ^[0-9]+$ ]] || ((10#$TENTATIVAS < 1)); then
    echo "TODEOLHO_TENTATIVAS inválido: $TENTATIVAS" >&2
    exit 64
fi
if ! [[ "$ESPERA_ENTRE_TENTATIVAS" =~ ^[0-9]+$ ]]; then
    echo "TODEOLHO_ESPERA_ENTRE_TENTATIVAS_SEG inválido: $ESPERA_ENTRE_TENTATIVAS" >&2
    exit 64
fi

mkdir -p "$ESTADO"

exec 9>"$ESTADO/trava.lock"
if ! flock -w "$ESPERA_PELA_TRAVA" 9; then
    printf '%s\toutra cadeia ocupou a trava por %s s\n' \
        "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$ESPERA_PELA_TRAVA" >>"$ESTADO/ignoradas.tsv"
    echo "outra ingestão diária ainda está rodando; nada foi feito" >&2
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

# O sufixo com o PID evita que duas rodadas no mesmo segundo compartilhem o
# identificador — o que misturaria passos e logs de execuções diferentes.
id_execucao="$(date -u +%Y%m%dT%H%M%SZ)-$$"
log="$ESTADO/ingestao-$id_execucao.log"
passos="$ESTADO/passos.tsv"
andamento="$ESTADO/em-andamento.tsv"

registrar() {
    printf '%s\t%s\t%s\t%s\t%s\n' "$id_execucao" "$1" "$2" "$3" "$4" >>"$passos"
}

# Um `em-andamento.tsv` deixado por cadeia morta (SIGKILL, sessão encerrada) faria
# a verificação dizer "em andamento" por horas. O id guarda o PID: se ele não
# existe, o estado é lixo.
if [[ -f "$andamento" ]]; then
    pid_anterior="$(cut -f1 "$andamento" | sed 's/.*-//')"
    if [[ "$pid_anterior" =~ ^[0-9]+$ ]] && ! kill -0 "$pid_anterior" 2>/dev/null; then
        rm -f "$andamento"
        echo "estado em andamento de cadeia morta (pid $pid_anterior) removido" >&2
    fi
fi

# Marcador desde o começo: entre limpar o estado órfão e o primeiro passo há a
# pausa do agendador, e nessa janela a verificação veria cadeia ausente — com o
# marcador, ela sempre sabe que há cadeia viva.
printf '%s\t%s\t%s\n' "$id_execucao" "$comecar_em" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$andamento"

argumentos_da_camada() {
    case "$1" in
    raw) echo "run --rm ingestao executar --todas --sim" ;;
    bronze) echo "run --rm refino refinar bronze --todas" ;;
    silver) echo "run --rm refino refinar silver --todas" ;;
    gold) echo "run --rm refino refinar gold --todas" ;;
    esac
}

# O `agendador` do compose reconcilia o Bronze de hora em hora. Enquanto a cadeia
# roda, essa reconciliação concorreria com o passo de Bronze (e com o de Silver,
# que lê o Bronze) — dois processos de refino disputando memória. A cadeia cuida
# do Bronze; o agendador volta ao fim, inclusive quando a cadeia falha.
#
# Pausar pode pegar uma passada no meio de uma publicação: a trava distribuída
# daquele recurso só vence em 5 minutos, e o passo de Bronze falharia esperando
# por ela. Por isso a pausa acontece no começo da cadeia e a espera cobre o
# vencimento da trava antes do primeiro refino.
AGENDADOR_PAUSADO=false
finalizar() {
    local codigo=$?
    rm -f "$andamento"
    if [[ "$AGENDADOR_PAUSADO" == true ]]; then
        # Sem `|| true` mudo: deixar o agendador parado em silêncio interrompe a
        # reconciliação do Bronze sem ninguém saber.
        if ! "${COMPOSE[@]}" start agendador >>"$log" 2>&1; then
            echo "aviso: não consegui religar o agendador; rode 'docker compose start agendador' em $RAIZ" >&2
        fi
    fi
    exit "$codigo"
}
trap finalizar EXIT

"${COMPOSE[@]}" stop agendador >>"$log" 2>&1 || true
if [[ -n "$("${COMPOSE[@]}" ps --status running --services agendador 2>/dev/null)" ]]; then
    echo "não foi possível pausar o agendador; parando para não refinar em concorrência" >&2
    exit 70
fi
AGENDADOR_PAUSADO=true

espera_trava="${TODEOLHO_PAUSA_AGENDADOR_SEG:-300}"
# A trava de publicação vence em 5 minutos: esperar menos deixa o Bronze parando
# no "prazo excedido aguardando publicação concorrente".
if ((espera_trava < 300)); then
    espera_trava=300
fi
# O passo em curso aparece já na pausa: a verificação não pode ler a cadeia nova
# como "nenhuma camada rodou" enquanto ela só espera a trava vencer.
printf '%s\t%s\t%s\n' "$id_execucao" "${CAMADAS[0]}" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$andamento"
printf '\nagendador pausado; esperando %s s pela trava de publicação\n' "$espera_trava" >>"$log"
sleep "$espera_trava"

iniciado=false
for camada in "${CAMADAS[@]}"; do
    [[ "$camada" == "$comecar_em" ]] && iniciado=true
    [[ "$iniciado" == true ]] || continue

    # shellcheck disable=SC2206 # argumentos fixos, sem espaços nos identificadores
    argumentos=($(argumentos_da_camada "$camada"))
    inicio="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf '%s\t%s\t%s\n' "$id_execucao" "$camada" "$inicio" >"$andamento"
    printf '\n=== %s: docker compose %s (%s) ===\n' "$camada" "${argumentos[*]}" "$inicio" >>"$log"

    # Uma nova tentativa da mesma camada antes de derrubar o dia: APIs públicas
    # alternam entre 200 e respostas anômalas (a BCB devolve 304 sem corpo em
    # algumas séries por dezenas de minutos), e todas as camadas são idempotentes.
    # A ordem não muda — a camada seguinte só começa quando esta passar.
    tentativa=1
    while :; do
        codigo=0
        "${COMPOSE[@]}" "${argumentos[@]}" >>"$log" 2>&1 || codigo=$?
        [[ "$codigo" -eq 0 ]] && break
        if ((tentativa >= 10#$TENTATIVAS)); then
            break
        fi
        tentativa=$((tentativa + 1))
        printf '\n=== %s: falhou (código %s); tentativa %s/%s em %s s ===\n' \
            "$camada" "$codigo" "$tentativa" "$TENTATIVAS" "$ESPERA_ENTRE_TENTATIVAS" >>"$log"
        echo "$camada: falhou (código $codigo); nova tentativa em ${ESPERA_ENTRE_TENTATIVAS}s" >&2
        # A nova tentativa recomeça agora: sem isso a verificação poderia ler um
        # passo parado há mais de 8 h durante uma espera longa.
        printf '%s\t%s\t%s\n' "$id_execucao" "$camada" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$andamento"
        sleep "$ESPERA_ENTRE_TENTATIVAS"
    done

    fim="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    registrar "$camada" "$inicio" "$fim" "$codigo"
    rm -f "$andamento"

    if [[ "$codigo" -ne 0 ]]; then
        echo "falha em $camada (código $codigo) após $tentativa tentativa(s); parando a cadeia. Log: $log" >&2
        tail -n 20 "$log" >&2
        exit "$codigo"
    fi
    echo "$camada: ok" >&2
done

echo "ingestão diária concluída ($id_execucao). Log: $log" >&2
