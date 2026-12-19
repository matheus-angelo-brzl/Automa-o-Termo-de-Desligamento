# Termo de Encerramento de Voluntariado

Lê um Termo de Voluntariado (.docx) — modelo antigo ("TERMO DE VOLUNTARIADO") ou novo
("TERMO DE ADESÃO AO VOLUNTARIADO") —, extrai nome, qualificação, CPF, RG, endereço e data
de início, e preenche o Termo de Encerramento. Roda 100% no navegador (Rust → WebAssembly),
então nenhum dado pessoal sai do computador de quem usa.

## Estrutura
- `src/extrair.rs` – extração por regex a partir do parágrafo "… doravante denominado(a) simplesmente …"
- `src/gerar.rs` – preenche `templates/encerramento.docx` (marcadores `{{campo}}`) e valida os campos
- `src/lib.rs` – tipos + bindings `wasm-bindgen`
- `src/bin/cli.rs` – uso local: `cargo run --release --bin cli -- termo.docx --fim 17/12/2026 -o saida.docx`
- `web/index.html` – upload, revisão dos campos e download
- `.github/workflows/pages.yml` – testa, compila para WASM e publica no Pages

## Publicar
1. Suba o repositório no GitHub (branch `main`).
2. Settings → Pages → Source: **GitHub Actions**.
3. Cada push em `main` publica a página.

## Rodar localmente
```
cargo test
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
cargo build --release --lib --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/termo_encerramento.wasm --target web --no-typescript --out-dir web/pkg
python3 -m http.server -d web 8000   # abrir http://localhost:8000
```

## Alterar o texto do termo
Edite `templates/encerramento.docx` no Word mantendo os marcadores intactos e digitados de uma só vez
(`{{nome}}`, `{{qualificacao}}`, `{{cpf}}`, `{{rg}}`, `{{endereco}}`, `{{data_inicio}}`, `{{data_fim}}`,
`{{data_assinatura}}`). Se o Word dividir um marcador em trechos de formatação diferentes, a troca falha
(o gerador avisa); nesse caso, apague e digite o marcador de novo.

## Dados pessoais
Não versione termos reais (`.gitignore` bloqueia `*.docx`, exceto o template). Os testes usam dados fictícios.
