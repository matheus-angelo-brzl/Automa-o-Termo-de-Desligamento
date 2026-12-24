//! Termo de encerramento:
//!   cli <termo.docx> --fim dd/mm/aaaa --testemunha "Nome" [--assinatura dd/mm/aaaa] [-o saida.docx]
//! Certificado de horas (nome, CPF e início vêm do termo):
//!   cli <termo.docx> --certificado <gerais|ect|computacao|software|mecatronica|ti> --cargo "Cargo"
//!       --fim dd/mm/aaaa [--emissao dd/mm/aaaa] [-o saida.docx]
use termo_encerramento::{certificado, extrair, gerar};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pega = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let (Some(entrada), Some(fim)) = (a.first().filter(|x| !x.starts_with('-')), pega("--fim")) else {
        eprintln!("Uso: cli <termo.docx> --fim dd/mm/aaaa [--assinatura dd/mm/aaaa] [-o saida.docx]\n     cli <termo.docx> --certificado <modelo> --cargo \"Cargo\" --fim dd/mm/aaaa [--emissao dd/mm/aaaa] [-o saida.docx]");
        std::process::exit(2);
    };
    let falha = |e: String| -> ! { eprintln!("{e}"); std::process::exit(1) };
    let bytes = std::fs::read(entrada).unwrap_or_else(|e| falha(format!("não consegui ler o arquivo: {e}")));

    let (out, padrao) = if let Some(modelo) = pega("--certificado") {
        let mut d = certificado::extrair_certificado(&bytes, &modelo).unwrap_or_else(|e| falha(e));
        d.cargo = pega("--cargo").unwrap_or_else(|| falha("informe --cargo".into()));
        d.data_emissao = pega("--emissao").unwrap_or_else(|| fim.clone());
        d.data_fim = fim;
        eprintln!("{}", serde_json::to_string_pretty(&d).unwrap());
        (certificado::gerar_certificado(&d).unwrap_or_else(|e| falha(e)), "certificado.docx")
    } else {
        let mut d = extrair(&bytes).unwrap_or_else(|e| falha(e));
        d.nome_testemunha = pega("--testemunha").unwrap_or_else(|| falha("informe --testemunha".into()));
        d.data_assinatura = pega("--assinatura").unwrap_or_else(|| fim.clone());
        d.data_fim = fim;
        eprintln!("{}", serde_json::to_string_pretty(&d).unwrap());
        (gerar(&d).unwrap_or_else(|e| falha(e)), "encerramento.docx")
    };
    let destino = pega("-o").unwrap_or_else(|| padrao.into());
    std::fs::write(&destino, out).unwrap();
    eprintln!("Gerado: {destino}");
}
