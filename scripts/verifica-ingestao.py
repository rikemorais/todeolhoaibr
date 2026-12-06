#!/usr/bin/env python3
"""Verificação periódica da ingestão diária do todeolhoaibr.

Confere, em conjunto, as três evidências de que o dia fechou certo:

1. a cadeia Raw -> Bronze -> Silver -> Gold foi disparada **nesta ordem**, sem
   passo faltando e sem código de saída diferente de zero (passos.tsv, escrito
   por scripts/ingestao-diaria.sh);
2. o painel de execuções não registrou execução com falha ou interrompida
   depois do início da cadeia (http://localhost:8080/api/execucoes);
3. os três serviços de apoio respondem (8080 painel, 4213 consulta, 7071
   armazenamento).

Alerta no Telegram apenas quando algo está errado, com deduplicação: a mesma
falha não é repetida a cada rodada, e uma mensagem de normalização é enviada
quando tudo volta ao lugar.

Uso:
    scripts/verifica-ingestao.py            # verifica e alerta se preciso
    scripts/verifica-ingestao.py --texto    # só imprime o diagnóstico
"""

from __future__ import annotations

import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

PIPELINE = Path(os.environ.get("TODEOLHO_PIPELINE_ESTADO", Path.home() / ".local/state/todeolho/pipeline"))
ESTADO = PIPELINE
ESTADO.mkdir(parents=True, exist_ok=True)
ARQUIVO_ESTADO = ESTADO / "verificacao.json"

PAINEL = "http://localhost:8080"
SERVICOS = {
    "painel": "http://localhost:8080/",
    "consulta": "http://localhost:4213/",
    "armazenamento": "http://localhost:7071/",
}
CAMADAS = ["raw", "bronze", "silver", "gold"]
# A cadeia roda uma vez por dia; acima disso o dia está sem ingestão.
IDADE_MAXIMA_H = 30.0
# Repete o mesmo alerta no máximo a cada 12 h (o problema persiste, mas não vira spam).
ESPERA_REPETICAO_S = 12 * 3600

AGORA = datetime.now(timezone.utc)


def ler_cadeias() -> dict[str, list[dict]]:
    """passos.tsv -> {id_da_execucao: [passo, ...]} na ordem em que foram escritos."""
    caminho = PIPELINE / "passos.tsv"
    cadeias: dict[str, list[dict]] = {}
    if not caminho.exists():
        return cadeias
    for linha in caminho.read_text().splitlines():
        if not linha.strip() or linha.startswith("#"):
            continue
        partes = linha.split("\t")
        if len(partes) != 5:
            continue
        execucao, camada, inicio, fim, codigo = partes
        cadeias.setdefault(execucao, []).append(
            {"camada": camada, "inicio": inicio, "fim": fim, "codigo": int(codigo)}
        )
    return cadeias


def instante(texto: str) -> datetime | None:
    try:
        return datetime.strptime(texto, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    except ValueError:
        return None


def execucoes_do_painel() -> tuple[list[dict], str | None]:
    """Todas as execuções recentes; devolve (execuções, erro)."""
    todas: list[dict] = []
    pagina = 1
    while pagina <= 3:
        url = f"{PAINEL}/api/execucoes?por_pagina=100&pagina={pagina}"
        try:
            with urllib.request.urlopen(url, timeout=15) as resposta:
                dados = json.loads(resposta.read().decode("utf-8", "replace"))
        except (urllib.error.URLError, OSError, ValueError) as exc:
            return todas, f"painel indisponível ({exc})"
        todas.extend(dados.get("dados", []))
        if pagina >= dados.get("total_paginas", 1):
            break
        pagina += 1
    return todas, None


def fora_do_ar() -> list[str]:
    caidos = []
    for nome, url in SERVICOS.items():
        try:
            with urllib.request.urlopen(url, timeout=5) as resposta:
                if resposta.status != 200:
                    caidos.append(f"{nome} ({resposta.status})")
        except (urllib.error.URLError, OSError):
            caidos.append(nome)
    return caidos


def falhas_no_painel(execucoes: list[dict], desde: datetime) -> list[str]:
    problemas: list[str] = []
    for execucao in execucoes:
        if execucao.get("situacao") not in {"com_falhas", "interrompida", "cancelada"}:
            continue
        iniciada = instante(execucao.get("iniciada_em", "")[:19] + "Z")
        if iniciada is None or iniciada < desde:
            continue
        rotulo = f"{execucao['camada']} {execucao.get('situacao')}"
        detalhe = ""
        for fonte in execucao.get("fontes", []):
            for tarefa in fonte.get("tarefas", []):
                if tarefa.get("estado") == "falhou" and tarefa.get("detalhe"):
                    detalhe = f"{fonte['nome']}: " + " ".join(tarefa["detalhe"].split())[:120]
                    break
            if detalhe:
                break
        problemas.append(f"{rotulo}" + (f" — {detalhe}" if detalhe else ""))
    return problemas


def verificar() -> tuple[bool, str]:
    problemas: list[str] = []
    detalhes: list[str] = []

    # A camada mais antiga da cadeia é a raw: só uma cadeia que começa nela
    # garante a ordem completa. Uma rodada avulsa (`ingestao-diaria.sh bronze`)
    # é legítima e não substitui a cadeia do dia.
    cadeias = ler_cadeias()
    completas = [
        (identificador, passos)
        for identificador, passos in cadeias.items()
        if passos and passos[0]["camada"] == "raw"
    ]
    completas.sort(key=lambda item: item[0])

    if not completas:
        if cadeias:
            ultima = sorted(cadeias)[-1]
            ordem = " -> ".join(passo["camada"] for passo in cadeias[ultima])
            problemas.append(f"a cadeia mais recente não começa pela raw ({ordem})")
        else:
            problemas.append("nenhuma cadeia Raw->Gold registrada em passos.tsv")
        inicio_cadeia = None
    else:
        identificador, passos = completas[-1]
        inicio_cadeia = instante(passos[0]["inicio"])
        idade_h = (AGORA - inicio_cadeia).total_seconds() / 3600 if inicio_cadeia else 999
        detalhes.append(f"cadeia {identificador} iniciada há {idade_h:.1f} h")

        if idade_h > IDADE_MAXIMA_H:
            problemas.append(f"última cadeia completa começou há {idade_h:.0f} h (limite {IDADE_MAXIMA_H:.0f} h)")

        vistos = [passo["camada"] for passo in passos]
        if vistos != CAMADAS[: len(vistos)]:
            problemas.append(f"ordem fora do esperado: {' -> '.join(vistos)}")
        faltando = [camada for camada in CAMADAS if camada not in vistos]
        if faltando:
            problemas.append(f"não chegaram a rodar: {', '.join(faltando)}")

        for anterior, seguinte in zip(passos, passos[1:]):
            if anterior["codigo"] != 0:
                problemas.append(
                    f"{anterior['camada']} saiu com código {anterior['codigo']} "
                    f"(log em {PIPELINE}/ingestao-{identificador}.log)"
                )
                break
            fim_anterior, inicio_seguinte = instante(anterior["fim"]), instante(seguinte["inicio"])
            if fim_anterior and inicio_seguinte and inicio_seguinte < fim_anterior:
                problemas.append(f"{seguinte['camada']} começou antes de {anterior['camada']} terminar")
        if passos and passos[-1]["codigo"] != 0:
            problemas.append(f"{passos[-1]['camada']} saiu com código {passos[-1]['codigo']}")

    caidos = fora_do_ar()
    if caidos:
        problemas.append("serviço fora do ar: " + ", ".join(caidos))

    execucoes, erro_painel = execucoes_do_painel()
    if erro_painel:
        if "painel" not in " ".join(caidos):
            problemas.append(erro_painel)
    elif inicio_cadeia is not None:
        for falha in falhas_no_painel(execucoes, inicio_cadeia)[:3]:
            problemas.append("painel: " + falha)
        detalhes.append(f"{len(execucoes)} execuções lidas no painel")

    if problemas:
        return False, "ingestão diária: " + "; ".join(problemas)
    resumo = "ingestão diária ok (raw → bronze → silver → gold, sem falhas)"
    return True, resumo + (" — " + "; ".join(detalhes) if detalhes else "")


def telegram_credenciais() -> tuple[str, str]:
    """Token e destino do alerta: variáveis de ambiente primeiro, depois os arquivos locais."""
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        try:
            for linha in (Path.home() / ".hermes/.env").read_text().splitlines():
                if linha.strip().startswith("TELEGRAM_BOT_TOKEN="):
                    token = linha.split("=", 1)[1].strip().strip("\"'")
                    break
        except OSError:
            pass
    chat = os.environ.get("TELEGRAM_CHAT_ID", "")
    if not chat:
        config = Path.home() / "dev/hostwatch/config.json"
        try:
            chat = str(json.loads(config.read_text()).get("telegram", {}).get("chat_id", ""))
        except (OSError, ValueError):
            pass
    return token, chat


def enviar(texto: str) -> bool:
    token, chat = telegram_credenciais()
    if not token or not chat:
        print("telegram não configurado", file=sys.stderr)
        return False
    dados = urllib.parse.urlencode(
        {"chat_id": chat, "text": texto, "parse_mode": "HTML", "disable_web_page_preview": "true"}
    ).encode()
    for tentativa in range(3):
        try:
            with urllib.request.urlopen(
                urllib.request.Request(f"https://api.telegram.org/bot{token}/sendMessage", data=dados),
                timeout=20,
            ) as resposta:
                if resposta.status == 200:
                    return True
        except (urllib.error.URLError, OSError):
            pass
        time.sleep(2 * (tentativa + 1))
    return False


def main() -> int:
    ok, mensagem = verificar()
    if "--texto" in sys.argv:
        print(mensagem)
        return 0 if ok else 1

    estado = {"ultimo_alerta": None, "em_alerta": False, "assinatura": ""}
    try:
        estado.update(json.loads(ARQUIVO_ESTADO.read_text()))
    except (OSError, ValueError):
        pass

    agora_epoch = AGORA.timestamp()
    if ok:
        if estado.get("em_alerta"):
            enviar(f"✅ <b>todeolhoaibr</b> · normalizado\n{mensagem[:300]}")
            estado.update(em_alerta=False, assinatura="", ultimo_alerta=None)
            ARQUIVO_ESTADO.write_text(json.dumps(estado, ensure_ascii=False))
        return 0

    assinatura = mensagem[:160]
    repetido = assinatura == estado.get("assinatura")
    recente = (agora_epoch - (estado.get("ultimo_alerta") or 0)) < ESPERA_REPETICAO_S
    if repetido and recente:
        print(mensagem)
        return 1

    enviar(f"⚠️ <b>todeolhoaibr</b> · {mensagem[:600]}")
    estado.update(em_alerta=True, assinatura=assinatura, ultimo_alerta=agora_epoch)
    ARQUIVO_ESTADO.write_text(json.dumps(estado, ensure_ascii=False))
    print(mensagem)
    return 1


if __name__ == "__main__":
    sys.exit(main())
