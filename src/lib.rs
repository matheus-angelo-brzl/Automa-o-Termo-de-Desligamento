//! Lê um Termo de Voluntariado (.docx), extrai a qualificação do voluntário e
//! preenche o Termo de Encerramento. Tudo roda localmente (nativo ou WASM):
//! nenhum dado pessoal sai da máquina de quem usa.

mod extrair;
mod gerar;
pub mod certificado;

pub use extrair::extrair;
pub use gerar::{data_extenso, gerar};

use serde::{Deserialize, Serialize};

/// Campos que vão para o termo de encerramento. Datas no formato `dd/mm/aaaa`.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dados {
    pub nome: String,
    /// Ex.: "brasileiro, solteiro, estudante"
    pub qualificacao: String,
    pub cpf: String,
    pub rg: String,
    pub endereco: String,
    /// Nome da testemunha que assina o termo de encerramento (informado pelo usuário).
    pub nome_testemunha: String,
    /// Data do Termo de Voluntariado (início do período).
    pub data_inicio: String,
    /// Data de encerramento (fim do período). Informada pelo usuário.
    pub data_fim: String,
    /// Data de assinatura do termo de encerramento. Informada pelo usuário.
    pub data_assinatura: String,
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use wasm_bindgen::prelude::*;

    /// Recebe os bytes do .docx e devolve um JSON com os campos extraídos.
    #[wasm_bindgen]
    pub fn extrair(docx: &[u8]) -> Result<String, JsError> {
        let dados = crate::extrair(docx).map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&dados).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Recebe o JSON de `DadosCertificado` e devolve os bytes do certificado (.docx).
    #[wasm_bindgen]
    pub fn gerar_certificado(dados_json: &str) -> Result<Vec<u8>, JsError> {
        let d = serde_json::from_str(dados_json).map_err(|e| JsError::new(&e.to_string()))?;
        crate::certificado::gerar_certificado(&d).map_err(|e| JsError::new(&e))
    }

    /// Calcula as horas do período: devolve JSON `[semestres, meses, horas]`.
    #[wasm_bindgen]
    pub fn calcular_horas(inicio: &str, fim: &str) -> Result<String, JsError> {
        let r = crate::certificado::calcular_horas(inicio, fim).map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&r).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Recebe o JSON de `Dados` e devolve os bytes do termo de encerramento.
    #[wasm_bindgen]
    pub fn gerar(dados_json: &str) -> Result<Vec<u8>, JsError> {
        let dados = serde_json::from_str(dados_json).map_err(|e| JsError::new(&e.to_string()))?;
        crate::gerar(&dados).map_err(|e| JsError::new(&e))
    }
}
