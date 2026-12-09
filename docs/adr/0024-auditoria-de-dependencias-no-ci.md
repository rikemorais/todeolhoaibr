# 0024. Auditoria de dependências no CI com cargo-deny

- **Status:** Aceito
- **Data:** 2026-12-09

## Contexto

O CI cobria formatação, lint, testes, cobertura e documentação — tudo sobre o
código que escrevemos. Nada sobre o código que consumimos. O
[Dependabot](https://docs.github.com/code-security/dependabot) está configurado
para abrir PR de atualização toda semana, mas ele **avisa**; não reprova o
build. Uma advisory publicada numa dependência que ninguém tocou passaria em
todos os checks e só apareceria se alguém lesse o aviso do GitHub.

O projeto ingere arquivos públicos de terceiros (planilhas, microdados,
arquivos compactados) e roda num contêiner com acesso à rede e ao
armazenamento: uma dependência vulnerável aqui não é risco teórico de
biblioteca, é superfície de entrada de dado.

Quando a verificação rodou pela primeira vez sobre o `Cargo.lock` real, o
resultado foi concreto:

- **4 vulnerabilidades**: `calamine` 0.38.0 (RUSTSEC-2026-0628 — planilha
  forjada derruba o processo ou estoura a memória nas leituras `.xls`,
  `.xlsb` e `.ods`) e três em `serde_json` 1.0.154 (RUSTSEC-2026-0649,
  -0650 e -0659);
- **crates `yanked`** no lockfile (`pin-project-lite`, `serde`, `serde_core`);
- **1 advisory sem correção**: `chrono` está sem manutenção
  (RUSTSEC-2026-0543) e a própria advisory diz que não há upgrade seguro.

## Decisão

Adotamos o [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) como
gate de dependências, em workflow próprio (`.github/workflows/seguranca.yml`)
e com a política versionada em `deny.toml` na raiz:

- **Workflow separado, não um job do `ci.yml`**: advisory muda sem commit.
  O `seguranca` roda em PR, em push na `main` e **uma vez por semana** — o
  `ci.yml` é acionado por mudança de arquivo e não teria como cobrir a janela
  em que ninguém commita.
- **Action fixada por SHA** (`EmbarkStudios/cargo-deny-action@bb119f7…`,
  v2.1.5), como as demais ações do repositório.
- **`advisories = deny`**: advisory conhecido **e versão `yanked`** quebram o
  build — aceitar do lockfile uma versão que o publicador retirou é a mesma
  classe de risco. Exceção só entra em `ignore`, sempre com justificativa
  datada no próprio `deny.toml`.
- **`licenses`**: lista derivada das licenças realmente presentes no
  `Cargo.lock`. Só permissivas, mais `MPL-2.0`, que chega apenas
  transitivamente em `rust-s3 -> aws-creds -> attohttpc` (cadeia de
  credenciais), sem alteração de arquivo da crate.
- **`bans`**: `wildcards = "deny"` + `allow-wildcard-paths` para as
  dependências internas de workspace, e `multiple-versions = "warn"` enquanto
  houver duplicata transitiva fora do nosso controle — o log mantém a dívida
  visível (são 43 pares hoje) sem travar o time por árvore de terceiro.
- **`sources`**: somente crates.io e o próprio workspace; nada de git solto.

Para que a regra de wildcard valesse, os seis crates passaram a declarar
`publish = false`. Eles nunca foram ao crates.io e o
[ADR 0023](0023-release-com-cargo-release.md) já fixa `publish = false` no
release; a declaração no `Cargo.toml` torna a intenção explícita e verificável
por ferramenta.

## Consequências

- Advisory novo em qualquer dependência reprova a PR e avisa mesmo em semana
  sem commit.
- As 4 vulnerabilidades foram corrigidas na adoção: `serde_json` 1.0.154 →
  1.0.157, `calamine` 0.38.0 → 0.40.0 e os crates `yanked` atualizados
  (`pin-project-lite`, `serde`, `serde_core` e `sha2` 0.11.2 → 0.11.3).
- `chrono` fica em `ignore`, com a migração para `jiff` ou `time` como
  trabalho separado — desligar o check inteiro por uma advisory informativa
  seria trocar um problema por um pior.
- O `deny.toml` vira documento vivo: acrescentar licença e ignorar advisory
  exige mudança revisável em PR, não configuração em painel.
- A duplicação de versões continua visível no log, mas não bloqueia. Se um dia
  o número crescer, a promoção para `deny` é uma linha.

## Alternativas consideradas

- **`cargo-audit`**: cobre só advisories. O `cargo-deny` faz advisories,
  licenças, bans e fontes numa ferramenta e num arquivo de política.
- **Job dentro do `ci.yml`**: herdaria o filtro de arquivos alterados e não
  rodaria nas semanas sem commit, que é justamente quando a advisory aparece.
- **Só Dependabot e revisão manual**: é o estado anterior; o lockfile já
  carregava 4 vulnerabilidades, então confiar em aviso não funcionou.
