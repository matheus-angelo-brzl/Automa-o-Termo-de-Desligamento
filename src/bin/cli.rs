//! Uso: cli <termo-de-voluntariado.docx> --fim dd/mm/aaaa --nome-testemunha "Nome Completo" [--assinatura dd/mm/aaaa] [-o saida.docx]
use termo_encerramento::{extrair, gerar};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pega = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let (Some(entrada), Some(fim), Some(nome_testemunha)) = (a.first().filter(|x| !x.starts_with('-')), pega("--fim"), pega("--nome-testemunha")) else {
        eprintln!("Uso: cli <termo.docx> --fim dd/mm/aaaa --nome-testemunha \"Nome Completo\" [--assinatura dd/mm/aaaa] [-o saida.docx]");
        std::process::exit(2);
    };
    let bytes = std::fs::read(entrada).expect("não consegui ler o arquivo");
    let mut d = extrair(&bytes).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    d.data_assinatura = pega("--assinatura").unwrap_or_else(|| fim.clone());
    d.data_fim = fim;
    d.nome_testemunha = nome_testemunha;
    eprintln!("{}", serde_json::to_string_pretty(&d).unwrap());
    let out = gerar(&d).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let destino = pega("-o").unwrap_or_else(|| "encerramento.docx".into());
    std::fs::write(&destino, out).unwrap();
    eprintln!("Gerado: {destino}");
}
