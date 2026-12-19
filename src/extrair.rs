use crate::Dados;
use regex_lite::Regex;
use std::io::{Cursor, Read};

/// Texto de cada parágrafo do documento (os trechos `<w:t>` de cada `<w:p>`
/// concatenados — o Word costuma quebrar uma frase em vários trechos).
fn paragrafos(docx: &[u8]) -> Result<Vec<String>, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(docx))
        .map_err(|_| "O arquivo não parece ser um .docx válido.".to_string())?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .map_err(|_| "O .docx não contém word/document.xml.".to_string())?
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;

    let par = Regex::new(r"(?s)<w:p(?: [^>]*)?>.*?</w:p>").unwrap();
    let txt = Regex::new(r"<w:t(?: [^>]*)?>([^<]*)</w:t>|<w:tab/>").unwrap();
    Ok(par
        .find_iter(&xml)
        .map(|p| {
            let mut s = String::new();
            for c in txt.captures_iter(p.as_str()) {
                match c.get(1) {
                    Some(t) => s.push_str(&desescapar(t.as_str())),
                    None => s.push(' '),
                }
            }
            s
        })
        .filter(|s| !s.trim().is_empty())
        .collect())
}

fn desescapar(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn limpar(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
        .trim_matches(|c: char| c == ',' || c == ';' || c == ':' || c.is_whitespace())
        .to_string()
}

fn formatar_cpf(s: &str) -> String {
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() == 11 {
        format!("{}.{}.{}-{}", &d[0..3], &d[3..6], &d[6..9], &d[9..11])
    } else {
        s.to_string()
    }
}

fn mes(nome: &str) -> Option<u32> {
    const M: [&str; 12] = [
        "janeiro", "fevereiro", "março", "abril", "maio", "junho",
        "julho", "agosto", "setembro", "outubro", "novembro", "dezembro",
    ];
    let n = nome.to_lowercase().replace("marco", "março");
    M.iter().position(|m| *m == n).map(|i| i as u32 + 1)
}

/// Extrai os dados do voluntário de um Termo de Voluntariado. Funciona com os
/// dois modelos em uso (o antigo, "TERMO DE VOLUNTARIADO", e o novo, "TERMO DE
/// ADESÃO AO VOLUNTARIADO"): ambos têm um parágrafo de qualificação terminando
/// em "doravante denominado(a) simplesmente ...". Campos não encontrados ficam
/// vazios para o usuário completar na revisão.
pub fn extrair(docx: &[u8]) -> Result<Dados, String> {
    let pars = paragrafos(docx)?;

    let marca = Regex::new(r"(?i)doravante\s+denominad[oa]\s*\(a\)\s+simplesmente").unwrap();
    let bloco = pars
        .iter()
        .find(|p| marca.is_match(p) && p.contains("CPF"))
        .ok_or("Não encontrei o parágrafo de qualificação do voluntário (\"... doravante denominado(a) simplesmente ...\").")?;

    let prefixo = Regex::new(r"(?i)^\s*VOLUNT[ÁáAa]RIO\s*\(A\)\s*:\s*").unwrap();
    let t = prefixo.replace(bloco, "").to_string();

    let (nome, resto) = t.split_once(',').unwrap_or((&t, ""));

    let qual = Regex::new(r"(?i)^(.*?),?\s*(?:matr[íi]cula|portador|CPF)\b").unwrap();
    let qualificacao = qual
        .captures(resto)
        .map(|c| limpar(&c[1]))
        .unwrap_or_default();

    let cpf = Regex::new(r"(?i)CPF\s*(?:n[ºo°.]*)?\s*:?\s*(\d{3}\.?\d{3}\.?\d{3}-?\d{2})")
        .unwrap()
        .captures(&t)
        .map(|c| formatar_cpf(&c[1]))
        .unwrap_or_default();

    let rg = Regex::new(r"(?i)\bRG\s*(?:n[ºo°.]*)?\s*:?\s*([0-9][0-9.\-]*[0-9Xx]?)")
        .unwrap()
        .captures(&t)
        .map(|c| c[1].trim_end_matches(['.', '-']).to_string())
        .unwrap_or_default();

    let endereco = Regex::new(r"(?is)situad[oa]\s+[àáa]\s*(.*?),?\s*doravante")
        .unwrap()
        .captures(&t)
        .map(|c| limpar(&c[1]))
        .unwrap_or_default();

    let data = Regex::new(r"(?i)Natal,\s*Rio\s+Grande\s+do\s+Norte,\s*(\d{1,2})\s+de\s+(\S+)\s+de\s+(\d{4})")
        .unwrap();
    let data_inicio = pars
        .iter()
        .find_map(|p| data.captures(p))
        .and_then(|c| {
            let m = mes(&c[2])?;
            Some(format!("{:02}/{:02}/{}", c[1].parse::<u32>().ok()?, m, &c[3]))
        })
        .unwrap_or_default();

    Ok(Dados {
        nome: limpar(nome),
        qualificacao,
        cpf,
        rg,
        endereco,
        data_inicio,
        ..Dados::default()
    })
}
