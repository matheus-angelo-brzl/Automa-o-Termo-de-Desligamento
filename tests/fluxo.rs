//! Testes com documentos sintéticos (dados fictícios) nos dois formatos de termo.
use std::io::{Cursor, Read, Write};
use termo_encerramento::{data_extenso, extrair, gerar, Dados};

/// Monta um .docx mínimo; cada item de `pars` é um parágrafo, e cada `¦` quebra
/// o parágrafo em vários trechos (como o Word faz).
fn docx(pars: &[&str]) -> Vec<u8> {
    let corpo: String = pars
        .iter()
        .map(|p| {
            let runs: String = p
                .split('¦')
                .map(|t| format!("<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>"))
                .collect();
            format!("<w:p><w:pPr><w:jc w:val=\"both\"/></w:pPr>{runs}</w:p>")
        })
        .collect();
    let xml = format!("<?xml version=\"1.0\"?><w:document><w:body>{corpo}</w:body></w:document>");
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(xml.as_bytes()).unwrap();
    z.finish().unwrap().into_inner()
}

fn texto_do_docx(bytes: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn formato_novo_adesao() {
    let d = docx(&[
        "TERMO DE ADESÃO AO VOLUNTARIADO DA INCLUDE ENGENHARIA",
        "INCLUDE ENGENHARIA¦, neste ato doravante denominada de “¦INCLUDE ENGENHARIA¦”, CPF 000.000.000-00",
        "Maria da Silva¦, brasileira, solteira, estudante, CPF nº: ¦111.222.333-44¦, RG n¦º¦:¦ 123456-7¦ e ¦com endereço pessoal situado à ¦Rua A, 10¦, doravante denominado(a) simplesmente “¦Voluntário(a)¦”;",
        "Natal, Rio Grande do Norte, ¦ ¦5 de Março de 2026",
    ]);
    let r = extrair(&d).unwrap();
    assert_eq!(r.nome, "Maria da Silva");
    assert_eq!(r.qualificacao, "brasileira, solteira, estudante");
    assert_eq!(r.cpf, "111.222.333-44");
    assert_eq!(r.rg, "123456-7");
    assert_eq!(r.endereco, "Rua A, 10");
    assert_eq!(r.data_inicio, "05/03/2026");
}

#[test]
fn formato_antigo() {
    let d = docx(&[
        "TERMO DE VOLUNTARIADO",
        "CONTRATANTE: INCLUDE ENGENHARIA, CPF n.º 000.000.000-00, neste ato doravante denominada Include Engenharia.",
        "VOLUNTÁRIO (A): João & Cia Souza, brasileiro, casado, estudante, matrícula 2023000000, portador do CPF nº 11122233344 e RG nº. 003.111.222, com endereço pessoal situado à Rua B, 20, Bairro, Natal/RN, CEP: 59000-000 doravante denominado(a) simplesmente VOLUNTÁRIO(A).",
        "Natal, Rio Grande do Norte, 17 de Setembro de 2024",
    ]);
    let r = extrair(&d).unwrap();
    assert_eq!(r.nome, "João & Cia Souza");
    assert_eq!(r.qualificacao, "brasileiro, casado, estudante");
    assert_eq!(r.cpf, "111.222.333-44"); // normalizado
    assert_eq!(r.rg, "003.111.222");
    assert_eq!(r.endereco, "Rua B, 20, Bairro, Natal/RN, CEP: 59000-000");
    assert_eq!(r.data_inicio, "17/09/2024");
}

#[test]
fn sem_bloco_de_qualificacao_da_erro() {
    assert!(extrair(&docx(&["Outro documento qualquer"])).is_err());
    assert!(extrair(b"isto nao e um zip").is_err());
}

fn dados() -> Dados {
    Dados {
        nome: "Maria & <Silva>".into(),
        qualificacao: "brasileira, solteira, estudante".into(),
        cpf: "111.222.333-44".into(),
        rg: "123456-7".into(),
        endereco: "Rua A, 10".into(),
        nome_testemunha: "José Testemunha".into(),
        data_inicio: "05/03/2026".into(),
        data_fim: "17/12/2026".into(),
        data_assinatura: "18/12/2026".into(),
    }
}

#[test]
fn gera_termo_preenchido_e_escapado() {
    let xml = texto_do_docx(&gerar(&dados()).unwrap());
    assert!(!xml.contains("{{"));
    assert!(xml.contains("Maria &amp; &lt;Silva&gt;"));
    assert!(xml.contains("111.222.333-44"));
    assert!(xml.contains("José Testemunha"));
    assert!(xml.contains("18 de Dezembro de 2026"));
    assert_eq!(xml.matches("17/12/2026").count(), 2); // período + cláusula 2ª
    assert_eq!(xml.matches("05/03/2026").count(), 2); // cláusula 1ª + período
}

#[test]
fn valida_campos_e_datas() {
    let mut d = dados();
    d.cpf.clear();
    assert!(gerar(&d).unwrap_err().contains("CPF"));
    let mut d = dados();
    d.data_fim = "01/01/2020".into();
    assert!(gerar(&d).unwrap_err().contains("anterior"));
    let mut d = dados();
    d.data_assinatura = "31-12-2026".into();
    assert!(gerar(&d).is_err());
}

#[test]
fn data_por_extenso() {
    assert_eq!(data_extenso("01/02/2027").unwrap(), "1 de Fevereiro de 2027");
    assert!(data_extenso("32/01/2027").is_none());
}

#[test]
fn certificado_a_partir_do_termo() {
    use termo_encerramento::certificado::{extrair_certificado, gerar_certificado};
    let termo = docx(&[
        "Maria da Silva¦, brasileira, solteira, estudante, CPF nº: ¦111.222.333-44¦, RG nº: 1 e com endereço pessoal situado à Rua A, 10¦, doravante denominado(a) simplesmente “Voluntário(a)”;",
        "Natal, Rio Grande do Norte, 5 de Março de 2026",
    ]);
    let mut c = extrair_certificado(&termo, "gerais").unwrap();
    assert_eq!((c.nome.as_str(), c.cpf.as_str(), c.data_inicio.as_str()), ("Maria da Silva", "111.222.333-44", "05/03/2026"));
    assert!(gerar_certificado(&c).is_err()); // falta cargo/datas
    c.cargo = "Voluntária".into();
    c.data_fim = "31/08/2026".into();
    c.data_emissao = "01/09/2026".into();
    let xml = texto_do_docx(&gerar_certificado(&c).unwrap());
    assert!(xml.contains("Maria da Silva") && xml.contains("5 de Março de 2026"));
    assert!(xml.contains("31 de Agosto de 2026") && xml.contains("1 de Setembro de 2026"));
}
