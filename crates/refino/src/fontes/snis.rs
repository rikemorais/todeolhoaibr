//! Decodificador Bronze para ZIP/XLSX do SINISA (ex-SNIS).
//!
//! Cada ZIP do SINISA contém subpastas (Base Municipal, Consolidado UF,
//! Locais+Regionais). O decodificador processa qualquer XLSX que tenha
//! `cod_IBGE` no cabeçalho, e descomprime ZIPs aninhados (pluviais/resíduos).

use std::io::{Cursor, Read};

use calamine::{Data, Reader, open_workbook_auto_from_rs};

use crate::decodificador::{Decodificador, ParteBronze};
use crate::escritor::{ErroDeRefino, Tabela};

/// Decodifica ZIPs do SINISA: extrai XLSX de "Base Municipal" e converte em Parquet.
pub struct DecodificadorSnis;

impl Decodificador for DecodificadorSnis {
    fn decodificar(
        &self,
        bytes: &[u8],
        _tipo_de_conteudo: &str,
    ) -> Result<Vec<ParteBronze>, ErroDeRefino> {
        let mut partes = Vec::new();
        extrair_xlsx_recursivo(bytes, &mut partes)?;
        Ok(partes)
    }
}

fn extrair_xlsx_recursivo(bytes: &[u8], partes: &mut Vec<ParteBronze>) -> Result<(), ErroDeRefino> {
    let cursor = Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(cursor)
        .map_err(|erro| ErroDeRefino::Decodificacao(format!("ZIP inválido: {erro}")))?;

    let nomes: Vec<String> = (0..zip.len())
        .filter_map(|i| {
            zip.by_index(i)
                .ok()
                .and_then(|e| e.name().ok().map(|n| n.to_string()))
        })
        .collect();

    for nome in &nomes {
        let lower = nome.to_lowercase();
        let mut conteudo = Vec::new();
        zip.by_name(nome)
            .map_err(|erro| {
                ErroDeRefino::Decodificacao(format!("não foi possível ler {nome}: {erro}"))
            })?
            .read_to_end(&mut conteudo)?;

        if lower.ends_with(".zip") {
            extrair_xlsx_recursivo(&conteudo, partes)?;
        } else if lower.ends_with(".xlsx") {
            if !eh_xlsx_municipal(nome) {
                continue;
            }
            if let Some(p) = decodificar_xlsx(&conteudo, nome)? {
                partes.push(p);
            }
        }
    }

    Ok(())
}

fn eh_xlsx_municipal(nome: &str) -> bool {
    let lower = nome.to_lowercase();
    !lower.contains("consolidado") && !lower.contains("locais")
}

fn decodificar_xlsx(bytes: &[u8], nome_arquivo: &str) -> Result<Option<ParteBronze>, ErroDeRefino> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|erro| {
        ErroDeRefino::Decodificacao(format!("XLSX inválido ({nome_arquivo}): {erro}"))
    })?;

    let aba = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| ErroDeRefino::Decodificacao(format!("nenhuma aba em {nome_arquivo}")))?;

    let planilha = workbook.worksheet_range(&aba).map_err(|erro| {
        ErroDeRefino::Decodificacao(format!("aba inválida em {nome_arquivo}: {erro}"))
    })?;

    let linhas: Vec<Vec<Data>> = planilha.rows().map(|r| r.to_vec()).collect();

    let cabecalho_idx = match linhas
        .iter()
        .position(|l| {
            l.iter()
                .any(|c| c.to_string().to_lowercase().contains("cod_ibge"))
        })
        .or_else(|| {
            linhas.iter().position(|l| {
                l.iter()
                    .any(|c| c.to_string().to_lowercase().contains("digo ibge"))
            })
        }) {
        Some(idx) => idx,
        None => return Ok(None),
    };

    let col_offset = linhas[cabecalho_idx]
        .iter()
        .position(|c| c.to_string().to_lowercase().contains("cod_ibge"))
        .or_else(|| {
            linhas[cabecalho_idx]
                .iter()
                .position(|c| c.to_string().to_lowercase().contains("digo ibge"))
        })
        .unwrap_or(0);

    let colunas: Vec<String> = linhas[cabecalho_idx][col_offset..]
        .iter()
        .map(|c| celula_para_texto(c).unwrap_or_default())
        .collect();

    if colunas.is_empty() {
        return Ok(None);
    }

    let nome_parte = nome_de_parte(nome_arquivo);
    let colunas_com_planilha: Vec<String> = colunas
        .iter()
        .cloned()
        .chain(std::iter::once("_planilha".to_owned()))
        .collect();

    let mut tabela = Tabela::nova(colunas_com_planilha);

    for linha in &linhas[cabecalho_idx + 1..] {
        if linha.len() <= col_offset {
            continue;
        }
        let celula_ibge = &linha[col_offset];
        if matches!(celula_ibge, Data::Empty) || celula_ibge.to_string().trim().is_empty() {
            continue;
        }

        let mut valores: Vec<Option<String>> = colunas
            .iter()
            .enumerate()
            .map(|(i, _)| linha.get(col_offset + i).and_then(celula_para_texto))
            .collect();
        valores.push(Some(nome_parte.clone()));
        tabela = tabela.com_linha(valores);
    }

    Ok(Some(ParteBronze::de_tabela(&nome_parte, &tabela)?))
}

fn celula_para_texto(celula: &Data) -> Option<String> {
    match celula {
        Data::Empty => None,
        Data::Float(f) => Some(f.to_string()),
        Data::Int(i) => Some(i.to_string()),
        Data::Bool(b) => Some(b.to_string()),
        Data::String(s) if s.is_empty() => None,
        _ => Some(celula.to_string()),
    }
}

fn nome_de_parte(caminho_no_zip: &str) -> String {
    let nome = caminho_no_zip.rsplit('/').next().unwrap_or(caminho_no_zip);
    nome.strip_suffix(".xlsx")
        .or_else(|| nome.strip_suffix(".XLSX"))
        .unwrap_or(nome)
        .to_owned()
}

#[cfg(test)]
mod testes {
    use std::io::{Cursor, Write};

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::csv_zip::testes::ler_parte;

    fn xlsx_sinisa(municipios: &[(&str, &str, &str)]) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut bytes);
            let opcoes = SimpleFileOptions::default();

            let entradas = [
                (
                    "[Content_Types].xml",
                    r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
                ),
                (
                    "_rels/.rels",
                    r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
                ),
                (
                    "xl/workbook.xml",
                    r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Indicadores" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
                ),
            ];

            for (nome, conteudo) in entradas {
                zip.start_file(nome, opcoes).unwrap();
                zip.write_all(conteudo.as_bytes()).unwrap();
            }

            zip.start_file("xl/worksheets/sheet1.xml", opcoes).unwrap();
            let mut xml = String::from(
                r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
            );

            // Preâmbulo (linhas 1-10)
            for r in 1..=10 {
                xml.push_str(&format!(
                    r#"<row r="{r}"><c r="A{r}" t="inlineStr"><is><t>preambulo</t></is></c></row>"#
                ));
            }

            // Linha 11: cabeçalho com códigos máquina
            xml.push_str(r#"<row r="11">"#);
            xml.push_str(r#"<c r="A11" t="inlineStr"><is><t>cod_IBGE</t></is></c>"#);
            xml.push_str(r#"<c r="B11" t="inlineStr"><is><t>Município</t></is></c>"#);
            xml.push_str(r#"<c r="C11" t="inlineStr"><is><t>IAG0001</t></is></c>"#);
            xml.push_str("</row>");

            // Dados
            for (i, (cod, mun, ind)) in municipios.iter().enumerate() {
                let r = 12 + i;
                xml.push_str(&format!(r#"<row r="{r}">"#));
                xml.push_str(&format!(
                    r#"<c r="A{r}" t="inlineStr"><is><t>{cod}</t></is></c>"#
                ));
                xml.push_str(&format!(
                    r#"<c r="B{r}" t="inlineStr"><is><t>{mun}</t></is></c>"#
                ));
                xml.push_str(&format!(r#"<c r="C{r}"><v>{ind}</v></c>"#));
                xml.push_str("</row>");
            }

            xml.push_str("</sheetData></worksheet>");
            zip.write_all(xml.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        bytes.into_inner()
    }

    fn zip_com_xlsx(nome_no_zip: &str, municipios: &[(&str, &str, &str)]) -> Vec<u8> {
        let xlsx_bytes = xlsx_sinisa(municipios);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            zip.start_file(nome_no_zip, SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&xlsx_bytes).unwrap();
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn decodifica_xlsx_base_municipal_dentro_de_zip() {
        let zip_bytes = zip_com_xlsx(
            "Água - Base Municipal/indicadores.xlsx",
            &[
                ("1100015", "Alta Floresta D Oeste", "60.35"),
                ("1100023", "Ariquemes", "95.12"),
            ],
        );

        let partes = DecodificadorSnis
            .decodificar(&zip_bytes, "application/zip")
            .unwrap();

        assert_eq!(partes.len(), 1);
        let (colunas, linhas) = ler_parte(&partes[0]);
        assert_eq!(
            colunas,
            vec!["cod_IBGE", "Município", "IAG0001", "_planilha"]
        );
        assert_eq!(linhas.len(), 2);
        assert_eq!(linhas[0][0], Some("1100015".into()));
        assert_eq!(linhas[0][1], Some("Alta Floresta D Oeste".into()));
        assert_eq!(linhas[0][2], Some("60.35".into()));
        assert_eq!(linhas[0][3], Some("indicadores".into()));
    }

    #[test]
    fn ignora_consolidado_e_locais() {
        let xlsx_bytes = xlsx_sinisa(&[("1100015", "Teste", "1.0")]);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut buf);
            let opcoes = SimpleFileOptions::default();

            zip.start_file("Consolidado UF/resumo.xlsx", opcoes)
                .unwrap();
            zip.write_all(&xlsx_bytes).unwrap();

            zip.start_file("Locais e Regionais/dados.xlsx", opcoes)
                .unwrap();
            zip.write_all(&xlsx_bytes).unwrap();

            zip.start_file("Base Municipal/dados.xlsx", opcoes).unwrap();
            zip.write_all(&xlsx_bytes).unwrap();

            zip.finish().unwrap();
        }

        let partes = DecodificadorSnis
            .decodificar(&buf.into_inner(), "application/zip")
            .unwrap();

        assert_eq!(partes.len(), 1);
        let (_, linhas) = ler_parte(&partes[0]);
        assert_eq!(linhas.len(), 1);
    }

    #[test]
    fn descomprime_zips_aninhados() {
        let xlsx_bytes = xlsx_sinisa(&[("1100015", "Cidade", "7.5")]);
        let inner_zip = {
            let mut buf = Cursor::new(Vec::new());
            let mut zip = ZipWriter::new(&mut buf);
            zip.start_file("Indicadores.xlsx", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&xlsx_bytes).unwrap();
            zip.finish().unwrap();
            buf.into_inner()
        };
        let outer_zip = {
            let mut buf = Cursor::new(Vec::new());
            let mut zip = ZipWriter::new(&mut buf);
            zip.start_file(
                "SINISA_PLUVIAIS_Indicadores.zip",
                SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(&inner_zip).unwrap();
            zip.finish().unwrap();
            buf.into_inner()
        };

        let partes = DecodificadorSnis
            .decodificar(&outer_zip, "application/zip")
            .unwrap();

        assert_eq!(partes.len(), 1);
        let (_, linhas) = ler_parte(&partes[0]);
        assert_eq!(linhas.len(), 1);
    }

    #[test]
    fn pula_linhas_vazias() {
        let zip_bytes = zip_com_xlsx(
            "Água - Base Municipal/ind.xlsx",
            &[("1100015", "Cidade", "42.0")],
        );
        let partes = DecodificadorSnis
            .decodificar(&zip_bytes, "application/zip")
            .unwrap();
        let (_, linhas) = ler_parte(&partes[0]);
        assert_eq!(linhas.len(), 1);
    }

    #[test]
    fn eh_xlsx_municipal_filtra_consolidado_e_locais() {
        assert!(super::eh_xlsx_municipal("Água - Base Municipal/ind.xlsx"));
        assert!(super::eh_xlsx_municipal("Indicadores.xlsx"));
        assert!(!super::eh_xlsx_municipal("Consolidado UF/ind.xlsx"));
        assert!(!super::eh_xlsx_municipal("Locais e Regionais/ind.xlsx"));
    }
}
