#!/usr/bin/env python3
"""Verificação periódica da ingestão diária do todeolhoaibr.

Confere, em conjunto, as evidências de que o dia fechou certo:

1. a cadeia Raw -> Bronze -> Silver -> Gold foi disparada **nesta ordem**, sem
   passo faltando e sem código de saída diferente de zero (passos.tsv, escrito
   por scripts/ingestao-diaria.sh);
2. se a cadeia ainda está rodando, isso é dito — camada sem registro não vira
   falha; se o passo em curso passou de 8 h, é cadeia travada;
3. o painel de execuções não registrou execução com falha depois do início da
   cadeia (http://localhost:8080/api/execucoes), e a última cadeia começou há
   menos de 30 h;
4. painel, console de consulta e armazenamento respondem, nas portas
   configuradas no `.env` do projeto.

Alerta no Telegram apenas quando algo está errado, com deduplicação por
categoria (a mesma falha não se repete a cada rodada) e uma mensagem de
normalização quando tudo volta ao lugar.

Uso:
    scripts/verifica-ingestao.py            # verifica e alerta se preciso
    scripts/verifica-ingestao.py --texto    # só imprime o diagnóstico
"""

from __future__ import annotations

import html
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
PIPELINE = Path(os.environ.get("TODEOLHO_PIPELINE_ESTADO", Path.home() / ".local/state/todeolho/pipeline"))
ESTADO = PIPELINE
ESTADO.mkdir(parents=True, exist_ok=True)
ARQUIVO_ESTADO = ESTADO / "verificacao.json"

CAMADAS = ["raw", "bronze", "silver", "gold"]
# A cadeia roda uma vez por dia; acima disso o dia está sem ingestão.
IDADE_MAXIMA_H = 30.0
# Um passo em curso acima disso é cadeia travada, não cadeia em andamento.
IDADE_TRAVADA_H = 8.0
# O painel devolve no máximo 200 execuções recentes.
LIMITE_DO_PAINEL = 200
# Repete o mesmo alerta no máximo a cada 12 h (o problema persiste, mas não vira spam).
ESPERA_REPETICAO_S = 12 * 3600

AGORA = datetime.now(timezone.utc)


def ler_env() -> dict[str, str]:
    """Portas e ajustes locais vêm do `.env` do projeto (não versionado)."""
    valores: dict[str, str] = {}
    try:
        for linha in (RAIZ / ".env").read_text().splitlines():
            linha = linha.strip()
            if not linha or linha.startswith("#") or "=" not in linha:
                continue
            chave, valor = linha.split("=", 1)
            valores[chave.strip()] = valor.strip().strip("\"'")
    except OSError:
        pass
    return valores


AMBIENTE = ler_env()


def porta(variavel: str, padrao: str) -> str:
    return os.environ.get(variavel) or AMBIENTE.get(variavel) or padrao


PAINEL = f"http://localhost:{porta('TODEOLHO_PAINEL_PORTA', '8080')}"
SERVICOS = {
    "painel": f"{PAINEL}/",
    "consulta": f"http://localhost:{porta('TODEOLHO_CONSULTA_PORTA', '4213')}/",
    "armazenamento": f"http://localhost:{porta('TODEOLHO_ARQUIVOS_PORTA', '7071')}/",
}


def instante(texto: str) -> datetime | None:
    try:
        return datetime.strptime(texto, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    except ValueError:
        return None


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


def processo_vivo(execucao: str) -> bool | None:
    """O id da cadeia termina com o PID do script; ele ainda existe?

    Sem isso, uma cadeia que morre sem passar pelo `trap` (SIGKILL, sessão
    encerrada) deixa o `em-andamento.tsv` para trás e a verificação passa a
    dizer "em andamento" por horas a fio.
    """
    sufixo = execucao.rsplit("-", 1)[-1]
    if not sufixo.isdigit():
        return None
    pid = int(sufixo)
    # O PID pode ter sido reaproveitado por outro processo; o marcador só vale se o
    # dono do PID ainda for a cadeia. Ler `/proc` antes do `kill` também cobre o PID
    # de outro usuário, onde o `kill` responderia EPERM e pareceria vivo.
    try:
        comando = Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\0", b" ")
    except OSError:
        comando = None
    if comando is not None:
        return b"ingestao-diaria.sh" in comando
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def ler_em_andamento() -> dict | None:
    """Passo iniciado e ainda não registrado como concluído em passos.tsv."""
    try:
        execucao, camada, inicio = (PIPELINE / "em-andamento.tsv").read_text().strip().split("\t")
    except (OSError, ValueError):
        return None
    instante_inicio = instante(inicio)
    if instante_inicio is None:
        return None
    return {
        "execucao": execucao,
        "camada": camada,
        "inicio": instante_inicio,
        "horas": (AGORA - instante_inicio).total_seconds() / 3600,
        "vivo": processo_vivo(execucao),
    }


def execucoes_do_painel() -> tuple[list[dict], str | None]:
    """Execuções recentes do painel; devolve (execuções, erro)."""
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


def fora_do_ar() -> list[tuple[str, str]]:
    problemas = []
    for nome, url in SERVICOS.items():
        try:
            with urllib.request.urlopen(url, timeout=5) as resposta:
                if resposta.status != 200:
                    problemas.append((f"servico:{nome}", f"{nome} respondeu {resposta.status}"))
        except (urllib.error.URLError, OSError):
            problemas.append((f"servico:{nome}", f"{nome} fora do ar"))
    return problemas


def servicos_rodando(*nomes: str) -> set[str] | None:
    """Serviços do compose em execução dentre `nomes`; None quando não dá para saber."""
    try:
        saida = subprocess.run(
            [
                "docker",
                "compose",
                "--project-directory",
                str(RAIZ),
                "-f",
                str(RAIZ / "docker-compose.yml"),
                "ps",
                "--status",
                "running",
                "--services",
                *nomes,
            ],
            capture_output=True,
            text=True,
            timeout=20,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    if saida.returncode != 0:
        return None
    return set(saida.stdout.split())


def agendador_parado() -> bool | None:
    """Diz se o `agendador` do compose está fora do ar; None quando não dá para saber.

    Um host que caiu no meio da cadeia deixa o agendador parado, porque o `trap`
    que o reinicia não chega a rodar. Sem esta checagem o Bronze ficaria sem
    reconciliação horária até alguém notar.
    """
    rodando = servicos_rodando("agendador")
    return None if rodando is None else "agendador" not in rodando


def falhas_no_painel(
    execucoes: list[dict], desde: datetime, camadas_ok: set[str] | None = None
) -> list[tuple[str, str]]:
    """Falhas registradas no painel desde o início da cadeia.

    Uma camada que terminou com código 0 no `passos.tsv` já foi repetida com
    sucesso (a nova tentativa do script); a execução que falhou antes da
    repetição não é problema pendente.
    """
    camadas_ok = camadas_ok or set()
    problemas = []
    for execucao in execucoes:
        if execucao.get("situacao") not in {"com_falhas", "interrompida", "cancelada"}:
            continue
        if execucao.get("camada") in camadas_ok:
            continue
        iniciada = instante(execucao.get("iniciada_em", "")[:19] + "Z")
        if iniciada is None or iniciada < desde:
            continue
        detalhe = ""
        for fonte in execucao.get("fontes", []):
            for tarefa in fonte.get("tarefas", []):
                if tarefa.get("estado") == "falhou" and tarefa.get("detalhe"):
                    detalhe = f"{fonte['nome']}: " + " ".join(tarefa["detalhe"].split())[:120]
                    break
            if detalhe:
                break
        rotulo = f"{execucao['camada']} {execucao.get('situacao')}"
        problemas.append((f"painel:{execucao['camada']}", rotulo + (f" — {detalhe}" if detalhe else "")))
    return problemas


def _texto(mensagem: str, problemas: list[tuple[str, str]]) -> str:
    if not problemas:
        return mensagem
    return "ingestão diária: " + "; ".join(texto for _, texto in problemas)


def verificar() -> tuple[bool, str, list[str]]:
    """Devolve (ok, mensagem, categorias estáveis dos problemas)."""
    problemas: list[tuple[str, str]] = []
    detalhes: list[str] = []

    problemas.extend(fora_do_ar())

    andamento = ler_em_andamento()
    if andamento and andamento["vivo"] is False:
        # A cadeia morreu sem passar pelo trap: o processo não existe mais, então
        # isso não é "em andamento" nem "travada" — é cadeia interrompida. Se um
        # container de ingestão/refino continuou rodando, a execução ficou órfã.
        containers = servicos_rodando("ingestao", "refino") or set()
        if containers:
            problemas.append(
                (
                    "cadeia:orfa",
                    f"a cadeia {andamento['execucao']} perdeu o processo mas o container "
                    f"{', '.join(sorted(containers))} segue rodando (órfão)",
                )
            )
        else:
            problemas.append(
                (
                    "cadeia:interrompida",
                    f"a cadeia {andamento['execucao']} morreu durante a {andamento['camada']} "
                    f"(iniciada em {andamento['inicio'].strftime('%d/%m %H:%M UTC')}) e deixou o estado em andamento",
                )
            )
        andamento = None
    if andamento and andamento["horas"] <= IDADE_TRAVADA_H:
        # Cadeia viva: as camadas seguintes não terem registro ainda é o esperado.
        mensagem = (
            f"ingestão diária em andamento — {andamento['camada']} desde "
            f"{andamento['inicio'].strftime('%d/%m %H:%M UTC')} ({andamento['horas']:.1f} h)"
        )
        return not problemas, _texto(mensagem, problemas), [c for c, _ in problemas]
    if andamento:
        problemas.append(
            (f"travada:{andamento['camada']}", f"{andamento['camada']} roda há {andamento['horas']:.1f} h sem terminar")
        )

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

    inicio_cadeia = None
    passos: list[dict] = []
    if not completas:
        if cadeias:
            ultima = sorted(cadeias)[-1]
            ordem = " -> ".join(passo["camada"] for passo in cadeias[ultima])
            problemas.append(("cadeia:nao-comeca-na-raw", f"a cadeia mais recente não começa pela raw ({ordem})"))
        else:
            problemas.append(("cadeia:ausente", "nenhuma cadeia Raw->Gold registrada"))
    else:
        identificador, passos = completas[-1]
        inicio_cadeia = instante(passos[0]["inicio"])
        idade_h = (AGORA - inicio_cadeia).total_seconds() / 3600 if inicio_cadeia else 999.0
        detalhes.append(f"cadeia {identificador} iniciada há {idade_h:.1f} h")

        if idade_h > IDADE_MAXIMA_H:
            problemas.append(
                ("cadeia:prazo", f"a última cadeia começou há {idade_h:.0f} h (limite {IDADE_MAXIMA_H:.0f} h)")
            )

        vistos = [passo["camada"] for passo in passos]
        if vistos != CAMADAS[: len(vistos)]:
            problemas.append(("cadeia:ordem", f"ordem fora do esperado: {' -> '.join(vistos)}"))
        for camada in CAMADAS:
            if camada not in vistos:
                problemas.append((f"cadeia:falta:{camada}", f"{camada} não chegou a rodar"))

        for anterior, seguinte in zip(passos, passos[1:]):
            fim_anterior = instante(anterior["fim"])
            inicio_seguinte = instante(seguinte["inicio"])
            if fim_anterior and inicio_seguinte and inicio_seguinte < fim_anterior:
                problemas.append(
                    (
                        f"cadeia:sobreposicao:{seguinte['camada']}",
                        f"{seguinte['camada']} começou antes de {anterior['camada']} terminar",
                    )
                )
        for passo in passos:
            if passo["codigo"] != 0:
                problemas.append(
                    (
                        f"cadeia:codigo:{passo['camada']}",
                        f"{passo['camada']} saiu com código {passo['codigo']} "
                        f"(log em {PIPELINE}/ingestao-{identificador}.log)",
                    )
                )

    execucoes, erro_painel = execucoes_do_painel()
    if erro_painel:
        problemas.append(("painel:inacessivel", erro_painel))
    elif inicio_cadeia is not None:
        camadas_ok = {passo["camada"] for passo in passos if passo["codigo"] == 0}
        problemas.extend(falhas_no_painel(execucoes, inicio_cadeia, camadas_ok))
        detalhes.append(f"{len(execucoes)} execuções lidas no painel")
        # O código de saída de cada passo é a evidência autoritativa; a lista do
        # painel só acrescenta o detalhe por fonte e pode ficar incompleta.
        if len(execucoes) >= LIMITE_DO_PAINEL:
            detalhes.append("painel no limite de 200 execuções recentes")

    mensagem = "ingestão diária ok (raw → bronze → silver → gold, sem falhas)"
    if detalhes:
        mensagem += " — " + "; ".join(detalhes)

    # Cadeia parada é o único momento em que o agendador precisa estar de pé: com
    # a cadeia em andamento ele é pausado de propósito.
    if agendador_parado():
        problemas.append(
            ("agendador:parado", "agendador do Bronze parado sem cadeia em andamento (cadeia interrompida?)")
        )

    return not problemas, _texto(mensagem, problemas), [c for c, _ in problemas]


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
        try:
            config = json.loads((Path.home() / "dev/hostwatch/config.json").read_text())
            chat = str(config.get("telegram", {}).get("chat_id", ""))
        except (OSError, ValueError):
            pass
    return token, chat


def enviar(texto: str) -> bool:
    token, chat = telegram_credenciais()
    if not token or not chat:
        print("telegram não configurado", file=sys.stderr)
        return False
    dados = urllib.parse.urlencode(
        {
            "chat_id": chat,
            # O texto carrega nome de fonte, erro do painel e URL: escapar evita que
            # o Telegram rejeite a mensagem ou renderize marcação vinda dos dados.
            "text": html.escape(texto, quote=False),
            "parse_mode": "HTML",
            "disable_web_page_preview": "true",
        }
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
    ok, mensagem, categorias = verificar()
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
        # Só limpa a memória do alerta se a normalização de fato chegou ao destino.
        if estado.get("em_alerta") and enviar(f"✅ todeolhoaibr · normalizado\n{mensagem[:300]}"):
            estado.update(em_alerta=False, assinatura="", ultimo_alerta=None)
            ARQUIVO_ESTADO.write_text(json.dumps(estado, ensure_ascii=False))
        return 0

    # A assinatura sai das categorias, que não mudam enquanto o defeito for o mesmo
    # (a idade da cadeia, por exemplo, muda a cada rodada e não pode entrar aqui).
    assinatura = ",".join(sorted(set(categorias)))
    repetido = assinatura == estado.get("assinatura")
    recente = (agora_epoch - (estado.get("ultimo_alerta") or 0)) < ESPERA_REPETICAO_S
    if repetido and recente:
        print(mensagem)
        return 1

    if enviar(f"⚠️ todeolhoaibr · {mensagem[:600]}"):
        estado.update(em_alerta=True, assinatura=assinatura, ultimo_alerta=agora_epoch)
        ARQUIVO_ESTADO.write_text(json.dumps(estado, ensure_ascii=False))
    print(mensagem)
    return 1


if __name__ == "__main__":
    sys.exit(main())
