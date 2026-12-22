use crate::Dados;
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

/// Modelo de encerramento com marcadores `{{campo}}` (ver templates/).
const TEMPLATE: &[u8] = include_bytes!("../templates/encerramento.docx");

const MESES: [&str; 12] = [
    "Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho",
    "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro",
];

fn parse_data(s: &str) -> Option<(u32, u32, u32)> {
    let p: Vec<&str> = s.trim().split('/').collect();
    if p.len() != 3 {
        return None;
    }
    let (d, m, a) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    ((1..=31).contains(&d) && (1..=12).contains(&m) && (1000..=9999).contains(&a))
        .then_some((d, m, a))
}

/// "17/12/2026" -> "17 de Dezembro de 2026"
pub fn data_extenso(s: &str) -> Option<String> {
    let (d, m, a) = parse_data(s)?;
    Some(format!("{} de {} de {}", d, MESES[m as usize - 1], a))
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn validar(d: &Dados) -> Result<(), String> {
    let campos = [
        ("nome", &d.nome), ("nome de quem gerou o termo", &d.nome_gerador),
        ("nome completo da testemunha", &d.nome_testemunha),
        ("qualificação", &d.qualificacao), ("CPF", &d.cpf),
        ("RG", &d.rg), ("endereço", &d.endereco), ("data de início", &d.data_inicio),
        ("data de encerramento", &d.data_fim), ("data de assinatura", &d.data_assinatura),
    ];
    let faltam: Vec<&str> = campos.iter().filter(|(_, v)| v.trim().is_empty()).map(|(n, _)| *n).collect();
    if !faltam.is_empty() {
        return Err(format!("Preencha: {}.", faltam.join(", ")));
    }
    let ini = parse_data(&d.data_inicio).ok_or("Data de início inválida (use dd/mm/aaaa).")?;
    let fim = parse_data(&d.data_fim).ok_or("Data de encerramento inválida (use dd/mm/aaaa).")?;
    parse_data(&d.data_assinatura).ok_or("Data de assinatura inválida (use dd/mm/aaaa).")?;
    if (fim.2, fim.1, fim.0) < (ini.2, ini.1, ini.0) {
        return Err("A data de encerramento é anterior à data de início.".into());
    }
    Ok(())
}

fn inserir_nome_assinatura(xml: &str, nome: &str) -> String {
    let mut inicio = 0;
    while let Some(offset) = xml[inicio..].find("<w:p") {
        let inicio_paragrafo = inicio + offset;
        let Some(fim_relativo) = xml[inicio_paragrafo..].find("</w:p>") else {
            break;
        };
        let fim_paragrafo = inicio_paragrafo + fim_relativo + "</w:p>".len();
        let paragrafo = &xml[inicio_paragrafo..fim_paragrafo];
        if paragrafo.contains("Assinatura do Voluntário") {
            let nome_paragrafo = format!(
                "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:rPr><w:b/><w:bCs/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                escapar(nome)
            );
            return format!(
                "{}{}{}",
                &xml[..inicio_paragrafo],
                nome_paragrafo,
                &xml[inicio_paragrafo..]
            );
        }
        inicio = fim_paragrafo;
    }
    xml.to_string()
}

/// Preenche o termo de encerramento e devolve os bytes do .docx.
pub fn gerar(d: &Dados) -> Result<Vec<u8>, String> {
    validar(d)?;
    let valores = [
        ("nome", d.nome.trim().to_string()),
        ("nome_gerador", d.nome_gerador.trim().to_string()),
        ("nome_testemunha", d.nome_testemunha.trim().to_string()),
        ("qualificacao", d.qualificacao.trim().to_string()),
        ("cpf", d.cpf.trim().to_string()),
        ("rg", d.rg.trim().to_string()),
        ("endereco", d.endereco.trim().to_string()),
        ("data_inicio", d.data_inicio.trim().to_string()),
        ("data_fim", d.data_fim.trim().to_string()),
        ("data_assinatura", data_extenso(&d.data_assinatura).unwrap()),
    ];

    let err = |e: &dyn std::fmt::Display| format!("Erro ao montar o documento: {e}");
    let mut arq = ZipArchive::new(Cursor::new(TEMPLATE)).map_err(|e| err(&e))?;
    let mut saida = ZipWriter::new(Cursor::new(Vec::new()));

    for i in 0..arq.len() {
        let nome = arq.by_index_raw(i).map_err(|e| err(&e))?.name().to_string();
        if nome == "word/document.xml" {
            let mut xml = String::new();
            arq.by_name(&nome).map_err(|e| err(&e))?.read_to_string(&mut xml).map_err(|e| err(&e))?;
            for (k, v) in &valores {
                xml = xml.replace(&format!("{{{{{k}}}}}"), &escapar(v));
            }
            xml = xml.replace("TESTEMUNHA", &escapar(d.nome_gerador.trim()));
            xml = inserir_nome_assinatura(&xml, d.nome.trim());
            if xml.contains("{{") {
                return Err("O template tem marcadores sem valor.".into());
            }
            let opc = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            saida.start_file(&nome, opc).map_err(|e| err(&e))?;
            saida.write_all(xml.as_bytes()).map_err(|e| err(&e))?;
        } else {
            let f = arq.by_index_raw(i).map_err(|e| err(&e))?;
            saida.raw_copy_file(f).map_err(|e| err(&e))?;
        }
    }
    Ok(saida.finish().map_err(|e| err(&e))?.into_inner())
}
