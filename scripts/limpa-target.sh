#!/usr/bin/env bash
# Mantém target/ sob controle sem apagar o que ainda serve.
#
# O target/ deste workspace passa de 90 GB com facilidade: incremental (21 GB),
# exemplos compilados (11 GB) e a árvore do llvm-cov (11 GB) crescem a cada
# `cargo test`, `cargo llvm-cov` e `cargo build --examples`. Nada disso é fonte:
# tudo é regenerado pelo próximo build.
#
# Uso:
#   scripts/limpa-target.sh            # só age se passar do limite (30 GB)
#   scripts/limpa-target.sh --dry-run  # mostra o que faria
#   scripts/limpa-target.sh --tudo     # poda e, no fim, cargo clean
#   LIMITE_GB=50 scripts/limpa-target.sh
#
# O que é removido, em ordem, até voltar ao limite:
#   1. logs de QA (target/qa-*.log) e a árvore do llvm-cov
#   2. cache de compilação incremental (target/debug/incremental)
#   3. binários de exemplo (target/debug/examples)
#   4. target/debug inteiro (deps e build scripts; o release fica)
#   5. com --tudo, o target/ inteiro
set -euo pipefail

LIMITE_GB="${LIMITE_GB:-30}"
dry_run=0
tudo=0

for arg in "$@"; do
  case "$arg" in
    --dry-run) dry_run=1 ;;
    --tudo) tudo=1 ;;
    -h|--help)
      sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "argumento desconhecido: $arg (use --help)" >&2
      exit 2
      ;;
  esac
done

raiz="$(git rev-parse --show-toplevel)"
cd "$raiz"
alvo="$raiz/target"

if [ ! -d "$alvo" ]; then
  echo "target/ não existe em $raiz; nada a fazer."
  exit 0
fi

tamanho_gb() {
  du -sb "$1" 2>/dev/null | awk '{printf "%.1f", $1 / 1024 / 1024 / 1024}'
}

# Só remove caminhos que estão dentro de target/, para um erro de variável
# nunca escapar do diretório de build.
remover() {
  local caminho="$1" descricao="$2"
  case "$caminho" in
    "$alvo"/*) ;;
    *) echo "recusando remover fora de target/: $caminho" >&2; exit 1 ;;
  esac
  [ -e "$caminho" ] || return 0
  if [ "$dry_run" = 1 ]; then
    echo "[dry-run] removeria $descricao ($(tamanho_gb "$caminho") GB)"
  else
    rm -rf -- "$caminho"
    echo "removido: $descricao"
  fi
}

acima_do_limite() {
  local atual
  atual=$(tamanho_gb "$alvo")
  awk -v a="$atual" -v l="$LIMITE_GB" 'BEGIN { exit !(a > l) }'
}

inicio=$(tamanho_gb "$alvo")
echo "target/: ${inicio} GB (limite: ${LIMITE_GB} GB)"

if ! acima_do_limite && [ "$tudo" = 0 ]; then
  echo "abaixo do limite; nada a fazer."
  exit 0
fi

# 1. Artefatos de diagnóstico que ninguém consulta depois.
shopt -s nullglob
for log in "$alvo"/qa-*.log; do
  remover "$log" "log de QA $(basename "$log")"
done
shopt -u nullglob
remover "$alvo/llvm-cov-target" "árvore do llvm-cov"

# 2. Cache de compilação incremental: regenerado no próximo build, e é o que
#    mais cresce sem trazer ganho proporcional.
remover "$alvo/debug/incremental" "cache incremental de debug"

# 3. Exemplos compilados por `cargo build --examples`/`--all-targets`.
remover "$alvo/debug/examples" "binários de exemplo de debug"

# 4. Ainda acima do limite: descarta todo o perfil debug. O release (usado para
#    rodar o binário) é preservado; o próximo `cargo test` recompila.
if acima_do_limite; then
  remover "$alvo/debug" "perfil debug inteiro (deps e build scripts)"
fi

# 5. Pedido explícito de reset completo.
if [ "$tudo" = 1 ]; then
  if [ "$dry_run" = 1 ]; then
    echo "[dry-run] rodaria 'cargo clean'"
  else
    cargo clean
    echo "cargo clean concluído"
  fi
fi

if [ "$dry_run" = 1 ]; then
  echo "[dry-run] nenhum arquivo foi alterado"
  exit 0
fi

fim=$(tamanho_gb "$alvo")
echo "target/: ${inicio} GB → ${fim} GB (liberado: $(awk -v a="$inicio" -v b="$fim" 'BEGIN { printf "%.1f", a - b }') GB)"
