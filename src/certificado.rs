use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const GERAIS: &[u8] = include_bytes!("../templates/MODELO - Certificado de Horas Gerais.docx");
const ECT: &[u8] = include_bytes!("../templates/MODELO - Certificado de Horas para ECT.docx");
const COMPUTACAO: &[u8] = include_bytes!("../templates/MODELO - Certificado de Horas para Eng de Comp.docx");
const SOFTWARE: &[u8] = include_bytes!("../templates/MODELO - Certificado de Horas para Eng de Software.docx");
const MECATRONICA: &[u8] = include_bytes!("../templates/MODELO - Certificado de Horas para Eng Meca.docx");
const TI: &[u8] = include_bytes!("../templates/MODELO - Certificado de Horas para TI.docx");

const MESES: [&str; 12] = [
	"Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho",
	"Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro",
];

/// Campos do certificado. Datas no formato `dd/mm/aaaa`.
/// `nome`, `cpf` e `data_inicio` vêm do Termo de Voluntariado (ver `extrair_certificado`);
/// `cargo`, `data_fim` e `data_emissao` são informados pelo usuário.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DadosCertificado {
	pub modelo: String,
	pub nome: String,
	pub cpf: String,
	pub cargo: String,
	pub data_inicio: String,
	pub data_fim: String,
	pub data_emissao: String,
}

fn parse_data(s: &str) -> Option<(u32, u32, u32)> {
	let p: Vec<&str> = s.trim().split('/').collect();
	if p.len() != 3 {
		return None;
	}
	let d = p[0].parse().ok()?;
	let m = p[1].parse().ok()?;
	let a = p[2].parse().ok()?;
	(m >= 1 && m <= 12 && d >= 1 && d <= dias_no_mes(a, m)).then_some((d, m, a))
}

fn bissexto(ano: u32) -> bool {
	ano % 4 == 0 && (ano % 100 != 0 || ano % 400 == 0)
}

fn dias_no_mes(ano: u32, mes: u32) -> u32 {
	match mes {
		2 if bissexto(ano) => 29,
		2 => 28,
		4 | 6 | 9 | 11 => 30,
		_ => 31,
	}
}

fn antes_ou_igual(a: (u32, u32, u32), b: (u32, u32, u32)) -> bool {
	(a.2, a.1, a.0) <= (b.2, b.1, b.0)
}

fn primeiro_mes(ano: u32, mes: u32) -> (u32, u32, u32) {
	(1, mes, ano)
}

fn ultimo_mes(ano: u32, mes: u32) -> (u32, u32, u32) {
	(dias_no_mes(ano, mes), mes, ano)
}

fn proximo_mes(ano: u32, mes: u32) -> (u32, u32) {
	if mes == 12 { (ano + 1, 1) } else { (ano, mes + 1) }
}

fn meses_completos(inicio: (u32, u32, u32), fim: (u32, u32, u32)) -> u32 {
	let mut ano = inicio.2;
	let mut mes = inicio.1;
	let mut total = 0;
	loop {
		if antes_ou_igual(inicio, primeiro_mes(ano, mes))
			&& antes_ou_igual(ultimo_mes(ano, mes), fim)
		{
			total += 1;
		}
		if (ano, mes) == (fim.2, fim.1) {
			break;
		}
		(ano, mes) = proximo_mes(ano, mes);
	}
	total
}

fn semestres_completos(inicio: (u32, u32, u32), fim: (u32, u32, u32)) -> u32 {
	let mut total = 0;
	for ano in inicio.2..=fim.2 {
		for (primeiro, ultimo) in [(1, 6), (7, 12)] {
			if antes_ou_igual(inicio, primeiro_mes(ano, primeiro))
				&& antes_ou_igual(ultimo_mes(ano, ultimo), fim)
			{
				total += 1;
			}
		}
	}
	total
}

/// Retorna (semestres completos, meses completos fora dos semestres, horas totais).
pub fn calcular_horas(data_inicio: &str, data_fim: &str) -> Result<(u32, u32, u32), String> {
	let inicio = parse_data(data_inicio).ok_or("Data de início inválida (use dd/mm/aaaa).")?;
	let fim = parse_data(data_fim).ok_or("Data de encerramento inválida (use dd/mm/aaaa).")?;
	if !antes_ou_igual(inicio, fim) {
		return Err("A data de encerramento é anterior à data de início.".into());
	}
	let semestres = semestres_completos(inicio, fim);
	let meses = meses_completos(inicio, fim).saturating_sub(semestres * 6);
	let horas = semestres * 50 + meses * 10;
	Ok((semestres, meses, horas))
}

fn data_extenso(s: &str) -> Result<String, String> {
	let (dia, mes, ano) = parse_data(s).ok_or("Data inválida (use dd/mm/aaaa).")?;
	Ok(format!("{} de {} de {}", dia, MESES[mes as usize - 1], ano))
}

fn escapar(s: &str) -> String {
	s.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
		.replace('"', "&quot;")
		.replace('\'', "&apos;")
}

fn por_extenso(n: u32) -> String {
	const UNIDADES: [&str; 20] = [
		"zero", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove",
		"dez", "onze", "doze", "treze", "quatorze", "quinze", "dezesseis", "dezessete", "dezoito", "dezenove",
	];
	const DEZENAS: [&str; 10] = ["", "", "vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
	if n >= 1000 {
		return n.to_string();
	}
	if n < 20 {
		return UNIDADES[n as usize].into();
	}
	if n < 100 {
		return if n % 10 == 0 { DEZENAS[(n / 10) as usize].into() } else { format!("{} e {}", DEZENAS[(n / 10) as usize], UNIDADES[(n % 10) as usize]) };
	}
	if n < 200 {
		return if n == 100 { "cem".into() } else { format!("cento e {}", por_extenso(n - 100)) };
	}
	let centenas = ["", "", "duzentos", "trezentos", "quatrocentos", "quinhentos", "seiscentos", "setecentos", "oitocentos", "novecentos"];
	if n % 100 == 0 { centenas[(n / 100) as usize].into() } else { format!("{} e {}", centenas[(n / 100) as usize], por_extenso(n % 100)) }
}

fn substituir_primeiro(texto: String, antigo: &str, novo: &str) -> String {
	if let Some(pos) = texto.find(antigo) {
		format!("{}{}{}", &texto[..pos], novo, &texto[pos + antigo.len()..])
	} else {
		texto
	}
}

const MARCADORES: [&str; 6] = ["[NOME]", "XXX.XXX.XXX-XX", "[CARGO]", "XX de XXXX de 20XX", "40 (cinquenta)", "XX (xxxx)"];

/// Nos modelos, os campos a preencher estão em vermelho ou com fundo colorido. Tira essa marcação
/// dos trechos que têm um marcador, para o texto preenchido sair com a formatação normal.
fn limpar_destaques(xml: &str) -> String {
	let trecho = regex_lite::Regex::new(r"(?s)<w:r(?: [^>]*)?>.*?</w:r>").unwrap();
	let marcas = regex_lite::Regex::new(r"<w:(?:color|shd) [^>]*/>").unwrap();
	trecho
		.replace_all(xml, |c: &regex_lite::Captures| {
			let t = &c[0];
			if MARCADORES.iter().any(|m| t.contains(m)) { marcas.replace_all(t, "").into_owned() } else { t.to_string() }
		})
		.into_owned()
}

fn template(modelo: &str) -> Option<&'static [u8]> {
	match modelo {
		"gerais" => Some(GERAIS),
		"ect" => Some(ECT),
		"computacao" => Some(COMPUTACAO),
		"software" => Some(SOFTWARE),
		"mecatronica" => Some(MECATRONICA),
		"ti" => Some(TI),
		_ => None,
	}
}

/// Lê o Termo de Voluntariado (.docx, modelo antigo ou novo) e devolve os dados do certificado
/// com nome, CPF e data de início já preenchidos. `cargo`, `data_fim` e `data_emissao` ficam
/// vazios para o usuário completar.
pub fn extrair_certificado(docx: &[u8], modelo: &str) -> Result<DadosCertificado, String> {
	let t = crate::extrair(docx)?;
	Ok(DadosCertificado {
		modelo: modelo.to_string(),
		nome: t.nome,
		cpf: t.cpf,
		data_inicio: t.data_inicio,
		..DadosCertificado::default()
	})
}

pub fn gerar_certificado(d: &DadosCertificado) -> Result<Vec<u8>, String> {
	if d.nome.trim().is_empty() || d.cpf.trim().is_empty() || d.cargo.trim().is_empty() {
		return Err("Preencha nome, CPF e cargo.".into());
	}
	let inicio = data_extenso(&d.data_inicio)?;
	let fim = data_extenso(&d.data_fim)?;
	let emissao = data_extenso(&d.data_emissao)?;
	let (_, _, horas) = calcular_horas(&d.data_inicio, &d.data_fim)?;
	let modelo = template(&d.modelo).ok_or("Selecione um modelo de certificado válido.")?;
	let mut arq = ZipArchive::new(Cursor::new(modelo)).map_err(|e| e.to_string())?;
	let mut saida = ZipWriter::new(Cursor::new(Vec::new()));

	for i in 0..arq.len() {
		let nome_arquivo = arq.by_index_raw(i).map_err(|e| e.to_string())?.name().to_string();
		if nome_arquivo == "word/document.xml" {
			let mut xml = String::new();
			arq.by_name(&nome_arquivo).map_err(|e| e.to_string())?.read_to_string(&mut xml).map_err(|e| e.to_string())?;
			xml = limpar_destaques(&xml);
			xml = xml.replace("[NOME]", &escapar(d.nome.trim()));
			xml = xml.replace("XXX.XXX.XXX-XX", &escapar(d.cpf.trim()));
			xml = xml.replace("[CARGO]", &escapar(d.cargo.trim()));
			xml = substituir_primeiro(xml, "XX de XXXX de 20XX", &escapar(&inicio));
			xml = substituir_primeiro(xml, "XX de XXXX de 20XX", &escapar(&fim));
			// O 3º marcador ("Natal/RN, " + "XX de XXXX de 20XX.") está em trechos separados no Word,
			// por isso não dá para procurar "Natal/RN, XX..." de uma vez: troca-se só a data.
			xml = substituir_primeiro(xml, "XX de XXXX de 20XX", &escapar(&emissao));
			xml = xml.replace("PAULO COSTA BRAGA", "Miguel");
			xml = xml.replace("IAGO RAFAEL RAMOS CANTUÁRIA MOREIRA", "João Vitor");
			xml = xml.replace("40 (cinquenta)", "50 (cinquenta)");
			xml = xml.replace("XX (xxxx)", &format!("{} ({})", horas, por_extenso(horas)));
			for sobra in ["[NOME]", "[CARGO]", "XXX.XXX.XXX-XX", "XX de XXXX", "XX (xxxx)"] {
				if xml.contains(sobra) {
					return Err(format!("O modelo \"{}\" ficou com o marcador \"{sobra}\" sem preencher.", d.modelo));
				}
			}
			let opc = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
			saida.start_file(&nome_arquivo, opc).map_err(|e| e.to_string())?;
			saida.write_all(xml.as_bytes()).map_err(|e| e.to_string())?;
		} else {
			let f = arq.by_index_raw(i).map_err(|e| e.to_string())?;
			saida.raw_copy_file(f).map_err(|e| e.to_string())?;
		}
	}
	Ok(saida.finish().map_err(|e| e.to_string())?.into_inner())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn calcula_horas_por_semestres_e_meses_completos() {
		assert_eq!(calcular_horas("01/01/2024", "30/06/2024").unwrap(), (1, 0, 50));
		assert_eq!(calcular_horas("01/01/2024", "31/07/2024").unwrap(), (1, 1, 60));
		assert_eq!(calcular_horas("01/01/2024", "31/12/2024").unwrap(), (2, 0, 100));
	}

	#[test]
	fn por_extenso_nao_entra_em_panico() {
		assert_eq!(por_extenso(150), "cento e cinquenta");
		assert_eq!(por_extenso(2000), "2000");
	}

	#[test]
	fn rejeita_datas_invalidas_e_periodo_invertido() {
		assert!(calcular_horas("29/02/2023", "01/03/2023").is_err());
		assert!(calcular_horas("02/01/2024", "01/01/2024").is_err());
	}

	#[test]
	fn gera_certificado_com_dados_informados() {
		let dados = DadosCertificado {
			modelo: "gerais".into(),
			nome: "Maria & Silva".into(),
			cpf: "111.222.333-44".into(),
			cargo: "Voluntária".into(),
			data_inicio: "01/01/2024".into(),
			data_fim: "30/06/2024".into(),
			data_emissao: "01/07/2024".into(),
		};
		let bytes = gerar_certificado(&dados).unwrap();
		let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
		let mut xml = String::new();
		zip.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
		assert!(xml.contains("Maria &amp; Silva"));
		assert!(xml.contains("111.222.333-44"));
		assert!(xml.contains("50 (cinquenta)"));
		assert!(!xml.contains("XX (xxxx)"));
		assert!(!xml.contains("XX de XXXX"));
		assert!(xml.contains("1 de Julho de 2024"));
	}
}