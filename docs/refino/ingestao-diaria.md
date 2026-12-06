# Ingestão diária em cadeia

O medalhão só fecha o dia inteiro quando as quatro camadas rodam **na ordem** e **todas** terminam
sem erro: a Bronze decodifica a Raw, a Silver lê o manifesto Bronze vigente e a Gold agrega a Silver.
Rodar uma camada isolada — ou trocar a ordem — publica um retrato incoerente, com Silver apontando
para uma Raw antiga ou Gold agregando uma Silver parcial.

O script [`scripts/ingestao-diaria.sh`](https://github.com/rikemorais/todeolhoaibr/blob/main/scripts/ingestao-diaria.sh)
executa a cadeia completa e **para no primeiro passo que falhar**.

```bash
# Cadeia completa: Raw -> Bronze -> Silver -> Gold
scripts/ingestao-diaria.sh

# Começando de uma camada, para ensaios (não substitui a cadeia do dia)
scripts/ingestao-diaria.sh bronze
```

Os passos, exatamente como o script os executa:

| Ordem | Camada | Comando |
| --- | --- | --- |
| 1 | Raw | `docker compose run --rm ingestao executar --todas --sim` |
| 2 | Bronze | `docker compose run --rm refino refinar bronze --todas` |
| 3 | Silver | `docker compose run --rm refino refinar silver --todas` |
| 4 | Gold | `docker compose run --rm refino refinar gold --todas` |

`executar --todas` ingere o catálogo **exceto** as fontes marcadas como sob demanda — as de volume
alto (`car`, `cnpj`, `datasus`, `tse`, `inep`, `comex`, entre outras), que continuam sendo cargas
explícitas pelo nome. `silver --todas` também deixa de fora as famílias `tse-votacao-secao` e
`tse-prestacao-contas`, pelos mesmos motivos (dezenas de GB). Essas fontes entram na cadeia diária
quando a rotina passar a incluir carga semanal/mensal explícita.

Como a Raw faz pré-checagem idempotente ([ADR 0012](../adr/0012-pre-checagem-idempotente.md)) e o
Bronze reconcilia por versão ([ADR 0019](../adr/0019-disparo-do-bronze-por-reconciliacao.md)),
as passadas sem novidade são baratas: o custo diário é proporcional ao que mudou na origem.

## Estado e log

O script grava o resultado de cada passo em `~/.local/state/todeolho/pipeline/` (o caminho muda com
`TODEOLHO_PIPELINE_ESTADO`):

- `passos.tsv` — uma linha por camada executada: identificador da execução, camada, início, fim e
  código de saída. É a evidência de ordem e de sucesso usada pela verificação.
- `ingestao-<carimbo>.log` — saída completa daquela cadeia.
- `trava.lock` — `flock` que impede duas cadeias concorrentes (duas rodadas simultâneas disputariam
  memória e a segunda sobrescreveria o resultado da primeira).

## Agendamento diário

O agendamento fica no host, em um timer do `systemd --user`, porque a imagem da aplicação é
distroless e o laço diário encadeia quatro processos distintos ([ADR 0007](../adr/0007-docker-para-maquinas-modestas.md)).

```ini
# ~/.config/systemd/user/todeolho-ingestao.service
[Unit]
Description=Ingestão diária do Tô De Olho Aí (Raw -> Bronze -> Silver -> Gold)
After=network-online.target docker.service
Wants=network-online.target

[Service]
Type=oneshot
WorkingDirectory=%h/dev/todeolhoaibr
ExecStart=%h/dev/todeolhoaibr/scripts/ingestao-diaria.sh
# A cadeia baixa e refina por horas: o padrão de 90 s mataria o serviço.
TimeoutStartSec=infinity
Nice=10
IOSchedulingClass=idle
```

```ini
# ~/.config/systemd/user/todeolho-ingestao.timer
[Unit]
Description=Dispara a ingestão diária do Tô De Olho Aí

[Timer]
OnCalendar=*-*-* 03:15:00
Persistent=true
RandomizedDelaySec=300

[Install]
WantedBy=timers.target
```

```bash
systemctl --user daemon-reload
systemctl --user enable --now todeolho-ingestao.timer
systemctl --user list-timers todeolho-ingestao.timer
```

`Persistent=true` recupera a rodada perdida quando a máquina estava desligada no horário. O serviço
não alerta por si só: a verificação abaixo lê o resultado.

## Verificação periódica

A verificação cruza três evidências e alerta no Telegram **apenas quando há problema**:

1. a cadeia do dia começou na Raw, seguiu a ordem, não teve passo faltando e todos os passos saíram
   com código 0 (`passos.tsv`);
2. o [painel de execuções](http://localhost:8080) não registrou execução com falha ou interrompida
   depois do início da cadeia, e a última cadeia começou há menos de 30 h;
3. painel (`8080`), console de consulta (`4213`) e armazenamento (`7071`) respondem.

```bash
# Diagnóstico sem enviar nada
scripts/verifica-ingestao.py --texto
```

O alerta é deduplicado (a mesma falha não se repete a cada rodada) e uma mensagem de normalização é
enviada quando tudo volta ao lugar. O timer correspondente roda às 08:15 e às 20:15, fora da janela
de silêncio (22 h – 8 h).

## Conferindo à mão

```bash
# Últimas camadas executadas e o código de saída de cada uma
column -t ~/.local/state/todeolho/pipeline/passos.tsv | tail -n 8

# Painel: execuções de hoje por camada
curl -s 'http://localhost:8080/api/execucoes?por_pagina=100' |
  python3 -c 'import json,sys;[print(e["iniciada_em"], e["camada"], e["situacao"]) for e in json.load(sys.stdin)["dados"]]'
```
