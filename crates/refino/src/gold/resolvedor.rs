//! Descoberta e download de parquets silver para o executor Gold.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use todeolho_nucleo::{
    ArmazenamentoRaw, ErroDeIngestao, LocalizacaoRaw, ManifestoRaw, UltimaVersao,
};

use super::executor::TabelaSilver;

/// Entrada silver com um único ponteiro (fonte/recurso exato).
pub struct EntradaSilver {
    /// Fonte no bucket silver (ex.: `"ibge"`, `"cnpj-cnaes"`).
    pub fonte: &'static str,
    /// Recurso exato no bucket silver (ex.: `"municipios"`).
    pub recurso: &'static str,
    /// Nome com que a tabela ficará visível no SQL Gold.
    pub nome_tabela: &'static str,
}

/// Entrada silver particionada (vários ponteiros sob um prefixo).
pub struct EntradaSilverParticionada {
    /// Fonte no bucket silver.
    pub fonte: &'static str,
    /// Prefixo do recurso; todos os ponteiros sob ele serão coletados.
    pub prefixo_recurso: &'static str,
    /// Nome com que a tabela ficará visível no SQL Gold.
    pub nome_tabela: &'static str,
}

/// Resolve uma lista de entradas silver em `TabelaSilver`s com caminhos locais.
pub async fn resolver_tabelas_silver(
    silver: &dyn ArmazenamentoRaw,
    entradas: &[EntradaSilver],
    diretorio: &Path,
) -> Result<(Vec<TabelaSilver>, String), ErroDeIngestao> {
    let mut tabelas = Vec::with_capacity(entradas.len());
    let mut hasher = Sha256::new();

    for entrada in entradas {
        let (arquivos, manifesto_chave) = resolver_ponteiro(
            silver,
            entrada.fonte,
            entrada.recurso,
            entrada.nome_tabela,
            diretorio,
        )
        .await?;
        hasher.update(manifesto_chave.as_bytes());
        tabelas.push(TabelaSilver {
            nome: entrada.nome_tabela.to_owned(),
            arquivos,
        });
    }

    let versao_combinada = hex::encode(hasher.finalize());
    Ok((tabelas, versao_combinada))
}

/// Resolve entradas simples e particionadas em `TabelaSilver`s com caminhos locais.
pub async fn resolver_tabelas_silver_misto(
    silver: &dyn ArmazenamentoRaw,
    simples: &[EntradaSilver],
    particionadas: &[EntradaSilverParticionada],
    diretorio: &Path,
) -> Result<(Vec<TabelaSilver>, String), ErroDeIngestao> {
    let mut tabelas = Vec::new();
    let mut hasher = Sha256::new();

    for entrada in simples {
        let (arquivos, manifesto_chave) = resolver_ponteiro(
            silver,
            entrada.fonte,
            entrada.recurso,
            entrada.nome_tabela,
            diretorio,
        )
        .await?;
        hasher.update(manifesto_chave.as_bytes());
        tabelas.push(TabelaSilver {
            nome: entrada.nome_tabela.to_owned(),
            arquivos,
        });
    }

    for entrada in particionadas {
        let prefixo = format!("{}/{}/", entrada.fonte, entrada.prefixo_recurso);
        let chaves = silver.listar_prefixo(&prefixo).await?;
        let ponteiros: Vec<&str> = chaves
            .iter()
            .filter(|c| c.ends_with("/_ultima_versao.json"))
            .map(String::as_str)
            .collect();

        let dir_tabela = diretorio.join(entrada.nome_tabela);
        std::fs::create_dir_all(&dir_tabela).map_err(|e| ErroDeIngestao::Manifesto {
            recurso: entrada.prefixo_recurso.into(),
            detalhe: format!("falha ao criar diretório temporário: {e}"),
        })?;

        let mut todos_arquivos = Vec::new();
        let mut indice = 0usize;
        for chave_ponteiro in &ponteiros {
            let Some(bytes) = silver.ler_controle(chave_ponteiro).await? else {
                continue;
            };
            let Ok(ponteiro) = serde_json::from_slice::<UltimaVersao>(&bytes) else {
                continue;
            };
            hasher.update(ponteiro.manifesto.as_bytes());

            let Some(bytes_manifesto) = silver.ler(&ponteiro.manifesto).await? else {
                continue;
            };
            let Ok(manifesto) = serde_json::from_slice::<ManifestoRaw>(&bytes_manifesto) else {
                continue;
            };

            for parte in &manifesto.partes {
                let destino = dir_tabela.join(format!("parte-{indice:05}.parquet"));
                baixar_parte(silver, &parte.chave, &destino).await?;
                todos_arquivos.push(destino.to_string_lossy().into_owned());
                indice += 1;
            }
        }

        if !todos_arquivos.is_empty() {
            tabelas.push(TabelaSilver {
                nome: entrada.nome_tabela.to_owned(),
                arquivos: todos_arquivos,
            });
        }
    }

    let versao_combinada = hex::encode(hasher.finalize());
    Ok((tabelas, versao_combinada))
}

async fn resolver_ponteiro(
    silver: &dyn ArmazenamentoRaw,
    fonte: &str,
    recurso: &str,
    nome_tabela: &str,
    diretorio: &Path,
) -> Result<(Vec<String>, String), ErroDeIngestao> {
    let chave_ponteiro = LocalizacaoRaw::ultima_versao(fonte, recurso);
    let bytes =
        silver
            .ler_controle(&chave_ponteiro)
            .await?
            .ok_or_else(|| ErroDeIngestao::Manifesto {
                recurso: recurso.into(),
                detalhe: format!("ponteiro silver ausente: {chave_ponteiro}"),
            })?;
    let ponteiro: UltimaVersao =
        serde_json::from_slice(&bytes).map_err(|e| ErroDeIngestao::Manifesto {
            recurso: recurso.into(),
            detalhe: format!("ponteiro silver inválido: {e}"),
        })?;

    let bytes_manifesto =
        silver
            .ler(&ponteiro.manifesto)
            .await?
            .ok_or_else(|| ErroDeIngestao::Manifesto {
                recurso: recurso.into(),
                detalhe: format!("manifesto silver ausente: {}", ponteiro.manifesto),
            })?;
    let manifesto: ManifestoRaw =
        serde_json::from_slice(&bytes_manifesto).map_err(|e| ErroDeIngestao::Manifesto {
            recurso: recurso.into(),
            detalhe: format!("manifesto silver inválido: {e}"),
        })?;

    let dir_tabela = diretorio.join(nome_tabela);
    std::fs::create_dir_all(&dir_tabela).map_err(|e| ErroDeIngestao::Manifesto {
        recurso: recurso.into(),
        detalhe: format!("falha ao criar diretório temporário: {e}"),
    })?;

    let mut arquivos = Vec::with_capacity(manifesto.partes.len());
    for (i, parte) in manifesto.partes.iter().enumerate() {
        let destino = dir_tabela.join(format!("parte-{i:05}.parquet"));
        baixar_parte(silver, &parte.chave, &destino).await?;
        arquivos.push(destino.to_string_lossy().into_owned());
    }

    Ok((arquivos, ponteiro.manifesto))
}

async fn baixar_parte(
    armazenamento: &dyn ArmazenamentoRaw,
    chave: &str,
    destino: &PathBuf,
) -> Result<(), ErroDeIngestao> {
    let mut arquivo =
        tokio::fs::File::create(destino)
            .await
            .map_err(|e| ErroDeIngestao::Manifesto {
                recurso: chave.into(),
                detalhe: format!("falha ao criar arquivo temporário: {e}"),
            })?;
    let existe = armazenamento.ler_fluxo(chave, &mut arquivo).await?;
    tokio::io::AsyncWriteExt::flush(&mut arquivo)
        .await
        .map_err(|e| ErroDeIngestao::Manifesto {
            recurso: chave.into(),
            detalhe: format!("falha ao gravar arquivo temporário: {e}"),
        })?;
    if !existe {
        return Err(ErroDeIngestao::Manifesto {
            recurso: chave.into(),
            detalhe: "parte silver não encontrada no bucket".into(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use std::collections::BTreeMap;
    use std::time::Duration;

    use async_trait::async_trait;
    use chrono::{TimeZone, Utc};
    use todeolho_nucleo::{
        ErroDeIngestao, FalhaDeRemocao, LocalizacaoRaw, ManifestoRaw, ObjetoRaw, ParteRaw,
        UltimaVersao,
    };
    use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};

    use super::*;

    struct ArmazenamentoFalso {
        objetos: BTreeMap<String, Vec<u8>>,
    }

    #[async_trait]
    impl ArmazenamentoRaw for ArmazenamentoFalso {
        async fn preparar(&self) -> Result<(), ErroDeIngestao> {
            Ok(())
        }
        async fn gravar(&self, _: ObjetoRaw) -> Result<(), ErroDeIngestao> {
            unreachable!()
        }
        async fn gravar_fluxo(
            &self,
            _: &str,
            _: &str,
            _: &mut (dyn AsyncRead + Send + Unpin),
        ) -> Result<(), ErroDeIngestao> {
            unreachable!()
        }
        async fn ler(&self, chave: &str) -> Result<Option<Vec<u8>>, ErroDeIngestao> {
            Ok(self.objetos.get(chave).cloned())
        }
        async fn ler_controle(&self, chave: &str) -> Result<Option<Vec<u8>>, ErroDeIngestao> {
            self.ler(chave).await
        }
        async fn ler_fluxo(
            &self,
            chave: &str,
            escrita: &mut (dyn AsyncWrite + Send + Unpin),
        ) -> Result<bool, ErroDeIngestao> {
            let Some(bytes) = self.objetos.get(chave) else {
                return Ok(false);
            };
            escrita
                .write_all(bytes)
                .await
                .map_err(|e| ErroDeIngestao::Armazenamento {
                    chave: chave.to_owned(),
                    detalhe: e.to_string(),
                })?;
            Ok(true)
        }
        async fn listar_prefixo(&self, prefixo: &str) -> Result<Vec<String>, ErroDeIngestao> {
            Ok(self
                .objetos
                .keys()
                .filter(|k| k.starts_with(prefixo))
                .cloned()
                .collect())
        }
        async fn remover(&self, _: &str) -> Result<(), ErroDeIngestao> {
            unreachable!()
        }
        async fn remover_lote(&self, _: &[String], _: usize, _: Duration) -> Vec<FalhaDeRemocao> {
            unreachable!()
        }
    }

    fn fixture_simples() -> ArmazenamentoFalso {
        let instante = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let parquet = b"FAKE_PARQUET_DATA".to_vec();
        let parte_chave = "ibge/regioes/exec=abc/parte-00001.parquet";
        let manifesto_chave = "ibge/regioes/exec=abc/_manifesto.json";
        let manifesto = ManifestoRaw {
            fonte: "ibge".into(),
            recurso: "regioes".into(),
            id_execucao: "abc".into(),
            url_inicial: "raw/ibge/regioes".into(),
            iniciada_em: instante,
            concluida_em: instante,
            partes: vec![ParteRaw {
                chave: parte_chave.into(),
                url: "regioes".into(),
                bytes: parquet.len() as u64,
                sha256: String::new(),
                tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                versao: None,
            }],
        };
        let ponteiro = UltimaVersao {
            versao: None,
            manifesto: manifesto_chave.into(),
            iniciada_em: Some(instante),
        };
        let objetos = BTreeMap::from([
            (
                LocalizacaoRaw::ultima_versao("ibge", "regioes"),
                serde_json::to_vec(&ponteiro).unwrap(),
            ),
            (
                manifesto_chave.into(),
                serde_json::to_vec(&manifesto).unwrap(),
            ),
            (parte_chave.into(), parquet),
        ]);
        ArmazenamentoFalso { objetos }
    }

    fn fixture_particionada() -> ArmazenamentoFalso {
        let instante = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let parquet = b"FAKE_PARQUET_DATA".to_vec();
        let mut objetos = BTreeMap::new();
        for ano in [2024, 2025] {
            let parte_chave =
                format!("ibge/populacao-municipios/ano={ano}/exec=x/parte-00001.parquet");
            let manifesto_chave =
                format!("ibge/populacao-municipios/ano={ano}/exec=x/_manifesto.json");
            let manifesto = ManifestoRaw {
                fonte: "ibge".into(),
                recurso: format!("populacao-municipios/ano={ano}"),
                id_execucao: "x".into(),
                url_inicial: format!("raw/ibge/populacao-municipios/ano={ano}"),
                iniciada_em: instante,
                concluida_em: instante,
                partes: vec![ParteRaw {
                    chave: parte_chave.clone(),
                    url: format!("populacao-{ano}"),
                    bytes: parquet.len() as u64,
                    sha256: String::new(),
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                    versao: None,
                }],
            };
            let ponteiro = UltimaVersao {
                versao: None,
                manifesto: manifesto_chave.clone(),
                iniciada_em: Some(instante),
            };
            let chave_ponteiro = format!("ibge/populacao-municipios/ano={ano}/_ultima_versao.json");
            objetos.insert(chave_ponteiro, serde_json::to_vec(&ponteiro).unwrap());
            objetos.insert(manifesto_chave, serde_json::to_vec(&manifesto).unwrap());
            objetos.insert(parte_chave, parquet.clone());
        }
        ArmazenamentoFalso { objetos }
    }

    #[tokio::test]
    async fn resolve_entrada_simples() {
        let arm = fixture_simples();
        let dir = tempfile::tempdir().unwrap();
        let entradas = [EntradaSilver {
            fonte: "ibge",
            recurso: "regioes",
            nome_tabela: "ibge_regioes",
        }];
        let (tabelas, versao) = resolver_tabelas_silver(&arm, &entradas, dir.path())
            .await
            .unwrap();
        assert_eq!(tabelas.len(), 1);
        assert_eq!(tabelas[0].nome, "ibge_regioes");
        assert_eq!(tabelas[0].arquivos.len(), 1);
        assert!(!versao.is_empty());
        assert!(std::path::Path::new(&tabelas[0].arquivos[0]).exists());
    }

    #[tokio::test]
    async fn resolve_entrada_particionada() {
        let arm = fixture_particionada();
        let dir = tempfile::tempdir().unwrap();
        let (tabelas, versao) = resolver_tabelas_silver_misto(
            &arm,
            &[],
            &[EntradaSilverParticionada {
                fonte: "ibge",
                prefixo_recurso: "populacao-municipios",
                nome_tabela: "ibge_pop",
            }],
            dir.path(),
        )
        .await
        .unwrap();
        assert_eq!(tabelas.len(), 1);
        assert_eq!(tabelas[0].nome, "ibge_pop");
        assert_eq!(tabelas[0].arquivos.len(), 2);
        assert!(!versao.is_empty());
    }

    #[tokio::test]
    async fn resolve_misto() {
        let mut arm = fixture_simples();
        let instante = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let parquet = b"FAKE_PARQUET_DATA".to_vec();
        for ano in [2024, 2025] {
            let parte_chave =
                format!("ibge/populacao-municipios/ano={ano}/exec=x/parte-00001.parquet");
            let manifesto_chave =
                format!("ibge/populacao-municipios/ano={ano}/exec=x/_manifesto.json");
            let manifesto = ManifestoRaw {
                fonte: "ibge".into(),
                recurso: format!("populacao-municipios/ano={ano}"),
                id_execucao: "x".into(),
                url_inicial: format!("raw/ibge/populacao-municipios/ano={ano}"),
                iniciada_em: instante,
                concluida_em: instante,
                partes: vec![ParteRaw {
                    chave: parte_chave.clone(),
                    url: format!("populacao-{ano}"),
                    bytes: parquet.len() as u64,
                    sha256: String::new(),
                    tipo_de_conteudo: "application/vnd.apache.parquet".into(),
                    versao: None,
                }],
            };
            let ponteiro = UltimaVersao {
                versao: None,
                manifesto: manifesto_chave.clone(),
                iniciada_em: Some(instante),
            };
            let chave_ponteiro = format!("ibge/populacao-municipios/ano={ano}/_ultima_versao.json");
            arm.objetos
                .insert(chave_ponteiro, serde_json::to_vec(&ponteiro).unwrap());
            arm.objetos
                .insert(manifesto_chave, serde_json::to_vec(&manifesto).unwrap());
            arm.objetos.insert(parte_chave, parquet.clone());
        }

        let dir = tempfile::tempdir().unwrap();
        let (tabelas, _) = resolver_tabelas_silver_misto(
            &arm,
            &[EntradaSilver {
                fonte: "ibge",
                recurso: "regioes",
                nome_tabela: "ibge_regioes",
            }],
            &[EntradaSilverParticionada {
                fonte: "ibge",
                prefixo_recurso: "populacao-municipios",
                nome_tabela: "ibge_pop",
            }],
            dir.path(),
        )
        .await
        .unwrap();
        assert_eq!(tabelas.len(), 2);
        assert_eq!(tabelas[0].nome, "ibge_regioes");
        assert_eq!(tabelas[1].nome, "ibge_pop");
    }

    #[tokio::test]
    async fn ponteiro_ausente_retorna_erro() {
        let arm = ArmazenamentoFalso {
            objetos: BTreeMap::new(),
        };
        let dir = tempfile::tempdir().unwrap();
        let resultado = resolver_tabelas_silver(
            &arm,
            &[EntradaSilver {
                fonte: "ibge",
                recurso: "regioes",
                nome_tabela: "t",
            }],
            dir.path(),
        )
        .await;
        assert!(resultado.is_err());
    }

    #[tokio::test]
    async fn versao_deterministica() {
        let arm = fixture_simples();
        let dir1 = tempfile::tempdir().unwrap();
        let dir2 = tempfile::tempdir().unwrap();
        let entradas = [EntradaSilver {
            fonte: "ibge",
            recurso: "regioes",
            nome_tabela: "t",
        }];
        let (_, v1) = resolver_tabelas_silver(&arm, &entradas, dir1.path())
            .await
            .unwrap();
        let (_, v2) = resolver_tabelas_silver(&arm, &entradas, dir2.path())
            .await
            .unwrap();
        assert_eq!(v1, v2);
    }
}
