use crate::Dados;
use regex_lite::Regex;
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

/// O Word/Google Docs costuma quebrar um marcador em vários trechos de formatação, por exemplo
/// `{{` + `nome` + `}}` em três `<w:r>`. Junta o marcador de volta num trecho só (o texto fica
/// com a formatação do trecho onde o `{{` começa).
fn juntar_marcadores(xml: &str) -> String {
    let marcador = Regex::new(r"\{\{(?:[^{}<]|<[^>]*>)*\}\}").unwrap();
    let tags = Regex::new(r"<[^>]*>").unwrap();
    marcador
        .replace_all(xml, |c: &regex_lite::Captures| {
            let m = &c[0];
            format!("{{{{{}}}}}", tags.replace_all(&m[2..m.len() - 2], "").trim())
        })
        .into_owned()
}

fn validar(d: &Dados) -> Result<(), String> {
    let campos = [
        ("nome", &d.nome), ("qualificação", &d.qualificacao), ("CPF", &d.cpf),
        ("RG", &d.rg), ("endereço", &d.endereco), ("nome da testemunha", &d.nome_testemunha), ("data de início", &d.data_inicio),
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

/// Preenche o termo de encerramento e devolve os bytes do .docx.
pub fn gerar(d: &Dados) -> Result<Vec<u8>, String> {
    validar(d)?;
    let valores = [
        ("nome", d.nome.trim().to_string()),
        ("qualificacao", d.qualificacao.trim().to_string()),
        ("cpf", d.cpf.trim().to_string()),
        ("rg", d.rg.trim().to_string()),
        ("endereco", d.endereco.trim().to_string()),
        ("nome_testemunha", d.nome_testemunha.trim().to_string()),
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
            xml = juntar_marcadores(&xml);
            for (k, v) in &valores {
                xml = xml.replace(&format!("{{{{{k}}}}}"), &escapar(v));
            }
            if let Some(pos) = xml.find("{{") {
                let trecho: String = xml[pos..].chars().take(40).collect();
                return Err(format!("O template tem um marcador desconhecido ou quebrado: \"{trecho}\""));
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

#[cfg(test)]
mod tests {
    use super::juntar_marcadores;

    #[test]
    fn junta_marcador_quebrado_em_varios_trechos() {
        let xml = "<w:r><w:t>Nome: {{</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>no</w:t></w:r><w:r><w:t>me}}, ok</w:t></w:r>";
        assert_eq!(juntar_marcadores(xml), "<w:r><w:t>Nome: {{nome}}, ok</w:t></w:r>");
        let inteiro = "<w:t>{{cpf}} e {{rg}}</w:t>";
        assert_eq!(juntar_marcadores(inteiro), inteiro);
    }
}
