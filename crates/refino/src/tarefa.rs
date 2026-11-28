//! A `TarefaDeBronze`: lê um recurso do `raw`, decodifica e grava Parquet no `bronze`.
//!
//! Implementa o trait [`Tarefa`] do núcleo, então roda no mesmo executor de DAG e aparece
//! no mesmo painel da ingestão. Reaproveita os helpers de procedência do `raw` (manifesto,
//! ponteiro) contra o bucket `bronze` — o layout é o mesmo, só muda o bucket.
//!
//! Procedência: cada part do bronze registra, no manifesto, a tabela de origem e o
//! **ID do manifesto Raw** (`versao`) e, quando necessária, a versão da regra:
//! reexecutar só reprocessa quando uma nova captura ou regra for publicada.

use std::io::{BufReader, Read};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use sha2::{Digest, Sha256};
use todeolho_nucleo::{
    ArmazenamentoRaw, ContextoDeExecucao, ErroDeIngestao, LocalizacaoRaw, ManifestoRaw, ObjetoRaw,
    ParteRaw, ResumoDaTarefa, Tarefa, UltimaVersao, agendar_limpeza_snapshot, estado_na_raw,
    limpar_orfas_do_recurso, manifesto_vigente, marcar_execucao_ativa,
    publicar_ponteiro_bronze_se_raw_vigente,
};

use crate::decodificador::Decodificador;

/// `Content-Type` registrado para as partes em Parquet do bronze.
const TIPO_PARQUET: &str = "application/vnd.apache.parquet";
const LIMITE_JSON_DECODIFICADO: u64 = 256 * 1024 * 1024;

fn json_gzip_decodificado(
    caminho: &std::path::Path,
) -> std::io::Result<Option<tempfile::NamedTempFile>> {
    let mut entrada = std::fs::File::open(caminho)?;
    let mut assinatura = [0u8; 2];
    if entrada.read_exact(&mut assinatura).is_err() || assinatura != [0x1f, 0x8b] {
        return Ok(None);
    }
    let entrada = std::fs::File::open(caminho)?;
    let mut saida = tempfile::NamedTempFile::new()?;
    let mut decoder = flate2::read::MultiGzDecoder::new(entrada).take(LIMITE_JSON_DECODIFICADO + 1);
    let bytes = std::io::copy(&mut decoder, saida.as_file_mut())?;
    if bytes > LIMITE_JSON_DECODIFICADO {
        return Err(std::io::Error::other(
            "JSON gzip excede 256 MiB após decodificação",
        ));
    }
    Ok(Some(saida))
}

/// Decodifica um recurso do `raw` para o `bronze` (Parquet).
///
/// Lê do bucket `raw` pela porta `origem`; grava no bucket `bronze` pela porta
/// `contexto.armazenamento` injetada pelo executor.
pub struct TarefaDeBronze {
    origem: Arc<dyn ArmazenamentoRaw>,
    fonte: String,
    recurso: String,
    decodificador: Arc<dyn Decodificador>,
}

impl TarefaDeBronze {
    /// Cria a tarefa. `origem` é o armazenamento do `raw` (leitura); o `bronze` (escrita)
    /// vem no contexto do executor.
    pub fn nova(
        origem: Arc<dyn ArmazenamentoRaw>,
        fonte: impl Into<String>,
        recurso: impl Into<String>,
        decodificador: Arc<dyn Decodificador>,
    ) -> Self {
        Self {
            origem,
            fonte: fonte.into(),
            recurso: recurso.into(),
            decodificador,
        }
    }

    fn erro_manifesto(&self, detalhe: String) -> ErroDeIngestao {
        ErroDeIngestao::Manifesto {
            recurso: self.recurso.clone(),
            detalhe,
        }
    }

    /// Versão do bronze: id do manifesto Raw selecionado e versão de regra opcional.
    fn versao_de_origem(&self, manifesto_raw: &ManifestoRaw) -> String {
        let versao_raw = &manifesto_raw.id_execucao;
        match self.decodificador.versao_regra(&self.fonte, &self.recurso) {
            Some(regra) => format!("{versao_raw}|regra={regra}"),
            None => versao_raw.clone(),
        }
    }

    /// Lê a procedência do `raw` e decide se o `bronze` precisa reprocessar.
    ///
    /// Devolve `None` quando não há recurso vigente no `raw` (nada a refinar) e, caso
    /// contrário, `(manifesto do raw, versão de origem, reaproveitar)` — `reaproveitar` é
    /// `true` quando o `bronze` já está íntegro e na mesma versão do `raw`.
    async fn avaliar(
        &self,
        bronze: &dyn ArmazenamentoRaw,
    ) -> Result<Option<(ManifestoRaw, String, bool)>, ErroDeIngestao> {
        let Some(manifesto_raw) =
            manifesto_vigente(self.origem.as_ref(), &self.fonte, &self.recurso).await?
        else {
            return Ok(None);
        };
        let versao_origem = self.versao_de_origem(&manifesto_raw);
        let reaproveitar = match estado_na_raw(bronze, &self.fonte, &self.recurso).await? {
            Some(estado) => {
                estado.completa
                    && estado.integra
                    && estado.versao.as_deref() == Some(versao_origem.as_str())
            }
            None => false,
        };
        Ok(Some((manifesto_raw, versao_origem, reaproveitar)))
    }

    /// Há trabalho a fazer? `true` quando o `raw` tem recurso vigente e o `bronze` ainda
    /// não está nessa versão. Usado pela reconciliação para pular passadas sem mudança.
    pub async fn pendente(&self, bronze: &dyn ArmazenamentoRaw) -> Result<bool, ErroDeIngestao> {
        Ok(matches!(self.avaliar(bronze).await?, Some((_, _, false))))
    }
}

#[async_trait]
impl Tarefa for TarefaDeBronze {
    fn nome(&self) -> &str {
        &self.recurso
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<ResumoDaTarefa, ErroDeIngestao> {
        let bronze = contexto.armazenamento.as_ref();
        let local = LocalizacaoRaw::nova(
            &self.fonte,
            &self.recurso,
            contexto.iniciada_em,
            &contexto.id_execucao,
        );
        marcar_execucao_ativa(bronze, &local.manifesto()).await?;
        if let Err(erro) = limpar_orfas_do_recurso(
            bronze,
            &format!("{}/{}/", self.fonte, self.recurso),
            &contexto.id_execucao,
        )
        .await
        {
            tracing::warn!(%erro, fonte = %self.fonte, recurso = %self.recurso, "falha ao varrer snapshots Bronze pendentes");
        }

        // 1-2. Procedência do raw + idempotência. Sem ingestão na origem não há o que
        // refinar; bronze íntegro e na mesma versão do raw é reaproveitado.
        let Some((manifesto_raw, versao_origem, reaproveitar)) = self.avaliar(bronze).await? else {
            return Err(ErroDeIngestao::NaoEncontrado {
                url: format!("raw/{}/{}", self.fonte, self.recurso),
            });
        };
        if reaproveitar {
            return Ok(ResumoDaTarefa {
                reaproveitada: true,
                ..ResumoDaTarefa::default()
            });
        }

        // 3. Baixa cada part para um arquivo temporário (em fluxo, sem carregar o part — que
        // pode ter vários GB — na memória) e decodifica a partir do disco. Os arquivos são
        // decodificados em bloco, para o decodificador poder agregar quando houver muitos.
        let mut arquivos = Vec::with_capacity(manifesto_raw.partes.len());
        let tipo_de_conteudo = manifesto_raw
            .partes
            .first()
            .map(|p| p.tipo_de_conteudo.clone())
            .unwrap_or_default();
        for parte in &manifesto_raw.partes {
            let arquivo = tempfile::NamedTempFile::new()
                .map_err(|erro| self.erro_manifesto(erro.to_string()))?;
            let mut escrita = tokio::fs::File::from_std(
                arquivo
                    .reopen()
                    .map_err(|erro| self.erro_manifesto(erro.to_string()))?,
            );
            let existe = self.origem.ler_fluxo(&parte.chave, &mut escrita).await?;
            tokio::io::AsyncWriteExt::flush(&mut escrita)
                .await
                .map_err(|erro| self.erro_manifesto(erro.to_string()))?;
            drop(escrita);
            if !existe {
                return Err(ErroDeIngestao::NaoEncontrado {
                    url: parte.chave.clone(),
                });
            }
            if tipo_de_conteudo.to_ascii_lowercase().contains("json") {
                match json_gzip_decodificado(arquivo.path())
                    .map_err(|erro| self.erro_manifesto(erro.to_string()))?
                {
                    Some(decodificado) => arquivos.push(decodificado.into_temp_path()),
                    None => arquivos.push(arquivo.into_temp_path()),
                }
            } else {
                arquivos.push(arquivo.into_temp_path());
            }
        }
        let caminhos: Vec<std::path::PathBuf> = arquivos.iter().map(|a| a.to_path_buf()).collect();
        let conteudos = self
            .decodificador
            .decodificar_arquivos(&caminhos, &tipo_de_conteudo)
            .map_err(|erro| self.erro_manifesto(erro.to_string()))?;

        // 4. Grava uma parte Parquet por tabela no bronze.
        let mut partes = Vec::with_capacity(conteudos.len());
        let mut total_bytes = 0u64;
        for (indice, conteudo) in conteudos.into_iter().enumerate() {
            let chave = local.parte(indice + 1, "parquet");
            let arquivo = std::fs::File::open(&conteudo.parquet)
                .map_err(|erro| self.erro_manifesto(erro.to_string()))?;
            let bytes = arquivo
                .metadata()
                .map_err(|erro| self.erro_manifesto(erro.to_string()))?
                .len();
            total_bytes += bytes;
            let mut digest = Sha256::new();
            let mut leitor = BufReader::new(arquivo);
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let lidos = leitor
                    .read(&mut buffer)
                    .map_err(|erro| self.erro_manifesto(erro.to_string()))?;
                if lidos == 0 {
                    break;
                }
                digest.update(&buffer[..lidos]);
            }
            let sha256 = hex::encode(digest.finalize());
            let mut fluxo = tokio::fs::File::open(&conteudo.parquet)
                .await
                .map_err(|erro| self.erro_manifesto(erro.to_string()))?;
            bronze
                .gravar_fluxo(&chave, TIPO_PARQUET, &mut fluxo)
                .await?;
            partes.push(ParteRaw {
                chave,
                url: conteudo.nome,
                bytes,
                sha256,
                tipo_de_conteudo: TIPO_PARQUET.to_owned(),
                versao: Some(versao_origem.clone()),
            });
        }

        // 4b. Se o decodificador não produziu nenhuma parte, não grava manifesto
        // nem ponteiro para evitar marcar a versão como processada (ADR 0021).
        if partes.is_empty() {
            return Ok(ResumoDaTarefa::default());
        }

        // 5. Manifesto do bronze (procedência aponta para o recurso do raw).
        let manifesto = ManifestoRaw {
            fonte: self.fonte.clone(),
            recurso: self.recurso.clone(),
            id_execucao: contexto.id_execucao.clone(),
            url_inicial: format!("raw/{}/{}", self.fonte, self.recurso),
            iniciada_em: contexto.iniciada_em,
            concluida_em: Utc::now(),
            partes: partes.clone(),
        };
        let conteudo = serde_json::to_vec_pretty(&manifesto)
            .map_err(|erro| self.erro_manifesto(erro.to_string()))?;
        bronze
            .gravar(ObjetoRaw {
                chave: local.manifesto(),
                conteudo,
                tipo_de_conteudo: "application/json".to_owned(),
            })
            .await?;

        // 6. Confere a geração Raw e publica Bronze sob a trava distribuída
        // compartilhada com os publicadores Raw do mesmo recurso.
        let ponteiro = UltimaVersao {
            versao: Some(versao_origem),
            manifesto: local.manifesto(),
            iniciada_em: Some(contexto.iniciada_em),
        };
        let resultado_publicacao = publicar_ponteiro_bronze_se_raw_vigente(
            Arc::clone(&self.origem),
            bronze,
            &self.fonte,
            &self.recurso,
            &manifesto_raw.id_execucao,
            &ponteiro,
        )
        .await;
        if matches!(&resultado_publicacao, Ok(true)) {
            return Ok(ResumoDaTarefa {
                partes: partes.len(),
                bytes: total_bytes,
                reaproveitada: false,
                motivo: None,
            });
        }

        let manifesto_bronze_atual = manifesto_vigente(bronze, &self.fonte, &self.recurso).await;
        if manifesto_bronze_atual.as_ref().is_ok_and(|manifesto| {
            manifesto
                .as_ref()
                .is_some_and(|vigente| vigente.id_execucao == contexto.id_execucao)
        }) {
            return Ok(ResumoDaTarefa {
                partes: partes.len(),
                bytes: total_bytes,
                reaproveitada: false,
                motivo: None,
            });
        }
        if let Err(erro) = &manifesto_bronze_atual {
            tracing::warn!(%erro, recurso = %self.recurso, "falha ao conferir se a publicação Bronze foi confirmada");
        }
        if let Err(erro) = agendar_limpeza_snapshot(bronze, &local.manifesto()).await {
            tracing::warn!(%erro, manifesto = %local.manifesto(), "não foi possível agendar a limpeza tardia do snapshot Bronze");
        }
        match resultado_publicacao {
            Err(erro) => Err(erro),
            Ok(false) => Err(self.erro_manifesto(
                "ponteiro Bronze mais recente preservado; esta execução não foi publicada".into(),
            )),
            Ok(true) => unreachable!("publicação bem-sucedida já retornou acima"),
        }
    }
}

#[cfg(test)]
mod testes {
    use std::collections::HashMap;
    use std::io::Write;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use chrono::{TimeZone, Utc};
    use todeolho_nucleo::{ClienteHttp, DownloadHttp, InformacoesDoArquivo, RespostaHttp};

    use super::*;
    use crate::decodificador::ParteBronze;
    use crate::escritor::{ErroDeRefino, Tabela};

    #[test]
    fn prepara_json_gzip_para_o_bronze_sem_alterar_arquivo_raw() {
        let original = br#"[{"id":1}]"#;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(original).unwrap();
        let comprimido = encoder.finish().unwrap();
        let mut arquivo = tempfile::NamedTempFile::new().unwrap();
        arquivo.write_all(&comprimido).unwrap();

        let decodificado = json_gzip_decodificado(arquivo.path()).unwrap().unwrap();

        assert_eq!(std::fs::read(decodificado.path()).unwrap(), original);
        assert_eq!(std::fs::read(arquivo.path()).unwrap(), comprimido);
    }

    type MutacaoRaw = Vec<(String, Vec<u8>)>;

    #[derive(Default)]
    struct RawEmMemoria {
        objetos: Mutex<HashMap<String, Vec<u8>>>,
        leituras_de_ponteiro: AtomicUsize,
        mutacao_na_segunda_leitura: Mutex<Option<MutacaoRaw>>,
    }

    #[async_trait]
    impl ArmazenamentoRaw for RawEmMemoria {
        async fn preparar(&self) -> Result<(), ErroDeIngestao> {
            Ok(())
        }
        async fn gravar(&self, objeto: ObjetoRaw) -> Result<(), ErroDeIngestao> {
            if objeto.chave.ends_with("/_execucao_ativa.json") {
                return Ok(());
            }
            self.objetos
                .lock()
                .unwrap()
                .insert(objeto.chave, objeto.conteudo);
            Ok(())
        }
        async fn gravar_fluxo(
            &self,
            chave: &str,
            tipo_de_conteudo: &str,
            fluxo: &mut (dyn tokio::io::AsyncRead + Send + Unpin),
        ) -> Result<(), ErroDeIngestao> {
            let mut conteudo = Vec::new();
            tokio::io::AsyncReadExt::read_to_end(fluxo, &mut conteudo)
                .await
                .map_err(|erro| ErroDeIngestao::Armazenamento {
                    chave: chave.to_owned(),
                    detalhe: erro.to_string(),
                })?;
            self.gravar(ObjetoRaw {
                chave: chave.to_owned(),
                conteudo,
                tipo_de_conteudo: tipo_de_conteudo.to_owned(),
            })
            .await
        }
        async fn ler(&self, chave: &str) -> Result<Option<Vec<u8>>, ErroDeIngestao> {
            if chave.ends_with("_ultima_versao.json")
                && self.leituras_de_ponteiro.fetch_add(1, Ordering::Relaxed) == 1
                && let Some(mutacoes) = self.mutacao_na_segunda_leitura.lock().unwrap().take()
            {
                let mut objetos = self.objetos.lock().unwrap();
                for (chave, conteudo) in mutacoes {
                    objetos.insert(chave, conteudo);
                }
            }
            Ok(self.objetos.lock().unwrap().get(chave).cloned())
        }

        async fn gravar_condicional(
            &self,
            objeto: ObjetoRaw,
            conteudo_vigente: Option<&[u8]>,
        ) -> Result<bool, ErroDeIngestao> {
            let mut objetos = self.objetos.lock().unwrap();
            if objetos.get(&objeto.chave).map(Vec::as_slice) != conteudo_vigente {
                return Ok(false);
            }
            objetos.insert(objeto.chave, objeto.conteudo);
            Ok(true)
        }

        async fn remover(&self, chave: &str) -> Result<(), ErroDeIngestao> {
            self.objetos.lock().unwrap().remove(chave);
            Ok(())
        }
    }

    struct HttpInerte;

    #[async_trait]
    impl ClienteHttp for HttpInerte {
        async fn obter(&self, _: &str, _: &str) -> Result<RespostaHttp, ErroDeIngestao> {
            unimplemented!("o bronze não usa HTTP")
        }
        async fn informacoes(&self, _: &str) -> Result<InformacoesDoArquivo, ErroDeIngestao> {
            unimplemented!("o bronze não usa HTTP")
        }
        async fn baixar(&self, _: &str) -> Result<DownloadHttp, ErroDeIngestao> {
            unimplemented!("o bronze não usa HTTP")
        }
    }

    /// Decodificador de teste: ignora os bytes e devolve uma tabela fixa.
    struct DecodificadorFixo;
    impl Decodificador for DecodificadorFixo {
        fn decodificar(&self, _: &[u8], _: &str) -> Result<Vec<ParteBronze>, ErroDeRefino> {
            let tabela = Tabela::nova(["id", "valor"])
                .com_linha([Some("1".into()), Some("10,00".into())])
                .com_linha([Some("2".into()), None]);
            Ok(vec![ParteBronze::de_tabela("despesas", &tabela)?])
        }
    }

    struct DecodificadorComRegraNova;
    impl Decodificador for DecodificadorComRegraNova {
        fn versao_regra(&self, _: &str, _: &str) -> Option<&'static str> {
            Some("v2")
        }

        fn decodificar(&self, bytes: &[u8], tipo: &str) -> Result<Vec<ParteBronze>, ErroDeRefino> {
            DecodificadorFixo.decodificar(bytes, tipo)
        }
    }

    const FONTE: &str = "camara";
    const RECURSO: &str = "despesas/ano=2024";

    /// Semeia o raw com ponteiro + manifesto + uma parte, como se já tivesse sido ingerido.
    fn semear_raw(raw: &RawEmMemoria, versao: &str) {
        semear_raw_com_execucao(raw, versao, &format!("RAW-{versao}"));
    }

    fn semear_raw_com_execucao(raw: &RawEmMemoria, versao: &str, id_execucao: &str) {
        let dt = Utc.with_ymd_and_hms(2026, 11, 3, 10, 0, 0).unwrap();
        let local = LocalizacaoRaw::nova(FONTE, RECURSO, dt, id_execucao);
        let chave_parte = local.parte(1, "zip");
        {
            let mut o = raw.objetos.lock().unwrap();
            o.insert(chave_parte.clone(), b"zip-bytes".to_vec());
        }
        let manifesto = ManifestoRaw {
            fonte: FONTE.into(),
            recurso: RECURSO.into(),
            id_execucao: id_execucao.into(),
            url_inicial: "https://origem/despesas".into(),
            iniciada_em: dt,
            concluida_em: dt,
            partes: vec![ParteRaw {
                chave: chave_parte,
                url: "https://origem/despesas".into(),
                bytes: 9,
                sha256: "x".into(),
                tipo_de_conteudo: "application/zip".into(),
                versao: Some(versao.into()),
            }],
        };
        let ponteiro = UltimaVersao {
            versao: Some(versao.into()),
            manifesto: local.manifesto(),
            iniciada_em: Some(dt),
        };
        let mut o = raw.objetos.lock().unwrap();
        o.insert(local.manifesto(), serde_json::to_vec(&manifesto).unwrap());
        o.insert(
            LocalizacaoRaw::ultima_versao(FONTE, RECURSO),
            serde_json::to_vec(&ponteiro).unwrap(),
        );
    }

    fn agendar_avanco_raw(raw: &RawEmMemoria, id_execucao: &str) {
        let dt = Utc.with_ymd_and_hms(2026, 11, 3, 11, 0, 0).unwrap();
        let local = LocalizacaoRaw::nova(FONTE, RECURSO, dt, id_execucao);
        let manifesto = ManifestoRaw {
            fonte: FONTE.into(),
            recurso: RECURSO.into(),
            id_execucao: id_execucao.into(),
            url_inicial: "https://origem/despesas".into(),
            iniciada_em: dt,
            concluida_em: dt,
            partes: vec![ParteRaw {
                chave: "raw/concorrente.csv".into(),
                url: "https://origem/despesas".into(),
                bytes: 9,
                sha256: "x".into(),
                tipo_de_conteudo: "text/csv".into(),
                versao: Some("etag-reutilizado".into()),
            }],
        };
        let ponteiro = UltimaVersao {
            versao: Some("etag-reutilizado".into()),
            manifesto: local.manifesto(),
            iniciada_em: Some(dt),
        };
        *raw.mutacao_na_segunda_leitura.lock().unwrap() = Some(vec![
            (local.manifesto(), serde_json::to_vec(&manifesto).unwrap()),
            (
                LocalizacaoRaw::ultima_versao(FONTE, RECURSO),
                serde_json::to_vec(&ponteiro).unwrap(),
            ),
        ]);
    }

    fn contexto(bronze: Arc<dyn ArmazenamentoRaw>, id: &str) -> ContextoDeExecucao {
        let ordem = id.trim_start_matches("BR").parse::<i64>().unwrap_or(0);
        ContextoDeExecucao {
            id_execucao: id.into(),
            iniciada_em: Utc.with_ymd_and_hms(2026, 11, 3, 12, 0, 0).unwrap()
                + chrono::TimeDelta::seconds(ordem),
            armazenamento: bronze,
            http: Arc::new(HttpInerte),
            progresso: None,
        }
    }

    fn tarefa(raw: Arc<dyn ArmazenamentoRaw>) -> TarefaDeBronze {
        TarefaDeBronze::nova(raw, FONTE, RECURSO, Arc::new(DecodificadorFixo))
    }

    #[tokio::test]
    async fn decodifica_o_raw_e_grava_parquet_no_bronze() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw(&raw, "etag-1");
        let bronze = Arc::new(RawEmMemoria::default());

        let resumo = tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap();

        assert!(!resumo.reaproveitada);
        assert_eq!(resumo.partes, 1);
        assert!(resumo.bytes > 0);

        let objetos = bronze.objetos.lock().unwrap();
        assert!(
            objetos.keys().any(|c| c.ends_with("parte-00001.parquet")),
            "faltou a parte parquet: {:?}",
            objetos.keys().collect::<Vec<_>>()
        );
        let manifesto = objetos
            .iter()
            .find(|(chave, _)| chave.ends_with("/_manifesto.json"))
            .map(|(_, bytes)| serde_json::from_slice::<ManifestoRaw>(bytes).unwrap())
            .unwrap();
        let parte = &manifesto.partes[0];
        let parquet = objetos.get(&parte.chave).unwrap();
        assert_eq!(parte.bytes, parquet.len() as u64);
        assert_eq!(parte.sha256, hex::encode(Sha256::digest(parquet)));
        assert!(objetos.contains_key(&LocalizacaoRaw::ultima_versao(FONTE, RECURSO)));
    }

    #[tokio::test]
    async fn reaproveita_quando_o_bronze_ja_esta_na_versao_do_raw() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw(&raw, "etag-1");
        let bronze = Arc::new(RawEmMemoria::default());

        tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap();
        let segunda = tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR2"))
            .await
            .unwrap();

        assert!(
            segunda.reaproveitada,
            "deveria reaproveitar o bronze íntegro"
        );
        assert_eq!(segunda.partes, 0);
    }

    #[tokio::test]
    async fn reprocessa_quando_o_raw_muda_de_versao() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw(&raw, "etag-1");
        let bronze = Arc::new(RawEmMemoria::default());
        tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap();

        // O raw é reingerido com um validador novo.
        semear_raw(&raw, "etag-2");
        let depois = tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR3"))
            .await
            .unwrap();

        assert!(!depois.reaproveitada, "raw mudou: deveria reprocessar");
        assert_eq!(depois.partes, 1);
    }

    #[tokio::test]
    async fn reprocessa_quando_etag_repete_em_nova_execucao_raw() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw_com_execucao(&raw, "etag-reutilizado", "RAWEXEC1");
        let bronze = Arc::new(RawEmMemoria::default());
        tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap();

        semear_raw_com_execucao(&raw, "etag-reutilizado", "RAWEXEC2");
        assert!(
            tarefa(raw).pendente(bronze.as_ref()).await.unwrap(),
            "um manifesto novo deve invalidar o bronze mesmo com ETag repetido"
        );
    }

    #[tokio::test]
    async fn agenda_limpeza_quando_raw_avanca_durante_o_refino() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw_com_execucao(&raw, "etag-reutilizado", "RAWEXEC1");
        agendar_avanco_raw(&raw, "RAWEXEC2");
        let bronze = Arc::new(RawEmMemoria::default());

        let erro = tarefa(raw)
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap_err();

        assert!(erro.to_string().contains("ponteiro Bronze"));
        let objetos = bronze.objetos.lock().unwrap();
        assert!(
            objetos
                .keys()
                .any(|chave| chave.ends_with("parte-00001.parquet"))
        );
        assert!(
            objetos
                .keys()
                .any(|chave| chave.ends_with("_manifesto.json"))
        );
        assert!(
            objetos
                .keys()
                .any(|chave| chave.ends_with("_limpeza_pendente.json"))
        );
        assert!(
            !objetos
                .keys()
                .any(|chave| chave.ends_with("_ultima_versao.json"))
        );
    }

    #[tokio::test]
    async fn reprocessa_uma_vez_quando_a_regra_muda_sem_mudar_o_raw() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw(&raw, "etag-1");
        let bronze = Arc::new(RawEmMemoria::default());
        tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap();

        let nova = TarefaDeBronze::nova(raw, FONTE, RECURSO, Arc::new(DecodificadorComRegraNova));
        assert!(nova.pendente(bronze.as_ref()).await.unwrap());
        let resultado = nova
            .executar(&contexto(bronze.clone(), "BR2"))
            .await
            .unwrap();
        assert!(!resultado.reaproveitada);
        assert!(!nova.pendente(bronze.as_ref()).await.unwrap());
    }

    #[tokio::test]
    async fn pendente_reflete_se_ha_trabalho() {
        let raw = Arc::new(RawEmMemoria::default());
        semear_raw(&raw, "etag-1");
        let bronze = Arc::new(RawEmMemoria::default());

        // Antes de refinar há trabalho; depois fica em dia; se o raw muda, volta a pender.
        assert!(tarefa(raw.clone()).pendente(bronze.as_ref()).await.unwrap());
        tarefa(raw.clone())
            .executar(&contexto(bronze.clone(), "BR1"))
            .await
            .unwrap();
        assert!(!tarefa(raw.clone()).pendente(bronze.as_ref()).await.unwrap());

        semear_raw(&raw, "etag-2");
        assert!(tarefa(raw.clone()).pendente(bronze.as_ref()).await.unwrap());
    }

    #[tokio::test]
    async fn nao_pende_sem_recurso_no_raw() {
        let raw = Arc::new(RawEmMemoria::default());
        let bronze = Arc::new(RawEmMemoria::default());
        assert!(!tarefa(raw).pendente(bronze.as_ref()).await.unwrap());
    }

    #[tokio::test]
    async fn falha_quando_nao_ha_recurso_no_raw() {
        let raw = Arc::new(RawEmMemoria::default());
        let bronze = Arc::new(RawEmMemoria::default());
        let erro = tarefa(raw)
            .executar(&contexto(bronze, "BR1"))
            .await
            .unwrap_err();
        assert!(
            matches!(erro, ErroDeIngestao::NaoEncontrado { .. }),
            "{erro:?}"
        );
    }
}
