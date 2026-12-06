# 0023. Release automatizado com cargo-release

- **Status:** Aceito
- **Data:** 2026-12-05

## Contexto

O [ADR 0011](0011-versionamento-e-commits.md) definiu que a versão fica em
`workspace.package` e que cada versão vira uma tag `vX.Y.Z` e uma seção no `CHANGELOG.md`.
O processo era manual e saiu dos trilhos: o último commit `chore: release` é o da v0.151.0,
mas as tags `v0.152.0` a `v0.159.0` foram criadas sobre commits de funcionalidade sem bump,
deixando o `Cargo.toml` em 0.151.0 enquanto o repositório já estava na v0.159.0. O
`CHANGELOG.md` parou na 0.134.0.

## Decisão

Adotamos o [`cargo-release`](https://github.com/crate-ci/cargo-release) como única forma de
lançar versão, configurado em `[workspace.metadata.release]` no `Cargo.toml`:

- `shared-version = true`: os seis crates sobem juntos, como manda o ADR 0011;
- `consolidate-commits = true`: um único commit `chore: release vX.Y.Z`;
- `allow-branch = ["main"]`: release só a partir da `main`;
- `tag-name = "v{{version}}"` e `tag-message = "v{{version}}"`;
- `publish = false` e `verify = false`: os crates são internos e não vão ao crates.io;
- `pre-release-hook` chama `scripts/verifica-changelog.sh {{version}}`, que **falha** se o
  `CHANGELOG.md` não tiver a seção `## [X.Y.Z]` — assim a tag nunca sai sem a entrada.

O fluxo passa a ser:

```bash
# 1. escreva a seção da versão no CHANGELOG.md e COMMITE:
#    cargo-release recusa árvore suja antes de qualquer passo.
git add CHANGELOG.md
git commit -m "docs(changelog): 0.160.0"

# 2. veja o que vai acontecer (dry-run é o padrão).
#    Funcionalidade nova sobe y (minor); correção sobe z (patch), como no ADR 0011.
cargo release minor

# 3. execute: bump, hook, commit, tag e push
cargo release minor --execute

# 4. publique a GitHub Release: título = tag e corpo = a seção '## [X.Y.Z]' do
#    CHANGELOG (a tag sozinha não aparece em /releases). A versão vem da própria
#    tag, e o arquivo de notas é gerado na hora a partir do CHANGELOG.
versao="$(git describe --tags --abbrev=0)"
notas="$(mktemp)"
awk -v v="${versao#v}" '
  $0 ~ "^## \\[" v "\\]" { dentro = 1; next }
  dentro && /^## \[/ { exit }
  dentro
' CHANGELOG.md >"$notas"
gh release create "$versao" --title "$versao" --notes-file "$notas"
```

O hook roda com o diretório de trabalho de cada crate, por isso o caminho é resolvido com
`git rev-parse --show-toplevel`.

## Consequências

- Tag, `Cargo.toml` e `Cargo.lock` deixam de divergir; a versão da tag é a versão compilada.
- O `CHANGELOG.md` deixa de ser opcional na prática: a seção da versão precisa estar
  commitada antes do release, senão a árvore suja ou o hook abortam a operação.
- A versão do workspace foi alinhada uma única vez com a última tag existente (0.159.0).
  As tags antigas permanecem como estão; a próxima versão lançada será 0.160.0.
- Release continua local (não há `release.yml`); publicar binários/artefatos é decisão
  separada.
- Cada versão tem uma **GitHub Release** criada depois do push da tag, com título igual à tag e corpo
  igual à seção do `CHANGELOG.md`. Sem ela a versão aparece só como tag e não entra na página de
  releases nem no "Latest".
- O ADR 0011 continua válido; este ADR apenas troca a execução manual pela ferramenta.

## Alternativas consideradas

- **`release-plz`**: ótimo para gerar changelog a partir de Conventional Commits, mas o
  changelog daqui é escrito à mão e revisado; a automação de PR de release adicionaria um
  fluxo de CI que o projeto não tem hoje.
- **Script próprio no Makefile**: repetiria bump, commit, tag e push sem validação de
  configuração nem dry-run; o `cargo-release` já cobre isso e é auditável.
