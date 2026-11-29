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
