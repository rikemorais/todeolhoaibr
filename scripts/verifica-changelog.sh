#!/usr/bin/env bash
# Pre-release hook do cargo-release: garante que o CHANGELOG tem a seção da
# versão que está sendo lançada (ADR 0011 e ADR 0023).
set -euo pipefail

versao="${1:?uso: verifica-changelog.sh <versao>}"
cd "$(git rev-parse --show-toplevel)"

if ! grep -qE "^## \[${versao//./\\.}\]([[:space:]]|$)" CHANGELOG.md; then
  echo "erro: CHANGELOG.md não tem a seção '## [${versao}]'." >&2
  echo "Adicione a entrada da versão antes de rodar 'cargo release --execute'." >&2
  exit 1
fi
