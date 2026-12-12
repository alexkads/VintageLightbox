//! 🐞 "Relatar problema": o `BugReporter` do RavenRS e a rota que já existe.
//!
//! # Nada novo na API (regra 0 da #51)
//!
//! - **O relato inteiro**, com o filme se a pessoa o incluiu, fica no balcão:
//!   `relatos-beta/<id>.ravenbug`, ao lado do catálogo. O dono o abre no
//!   `raven-movie-editor`. Arquivos com mais de 30 dias saem.
//! - **O texto** vai pela rota de ocorrências do app desktop
//!   (`POST /app-desktop/ocorrencias`), com o contrato de hoje: `tipo` `erro`
//!   (o único que cabe além de `panico`), e a `origem`
//!   `ravenrs-beta/relato/<tipo>` separa o relato do erro de verdade no painel.
//! - **Sem internet**, a ocorrência espera em `relatos-beta/fila/<id>.json` e
//!   sobe na próxima abertura da Beta e a cada 15 minutos com ela aberta. O
//!   `id` é o do arquivo: reenviar não duplica. A fila é da Beta; a do app de
//!   sempre (`telemetria/deposito.rs`) não é tocada.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use domain::services::pos_venda::PosVendaApi;
use ravenrs::movie::BugReport;
use serde::{Deserialize, Serialize};

/// De quanto em quanto a fila tenta de novo, com a Beta aberta.
pub const INTERVALO_DA_FILA: Duration = Duration::from_secs(15 * 60);
/// Quanto um `.ravenbug` fica no balcão.
const DIAS_GUARDADOS: u64 = 30;
/// A rota que o app de sempre já usa (`telemetria`).
pub const ROTA: &str = "/app-desktop/ocorrencias";

/// Uma ocorrência como o backend a conhece (`domain::app_desktop::Ocorrencia`,
/// a mesma do `telemetria/deposito.rs` do app de sempre).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ocorrencia {
    pub id: String,
    pub maquina_id: String,
    /// `panico` ou `erro`.
    pub tipo: String,
    pub versao: String,
    pub sistema: String,
    pub origem: String,
    pub mensagem: String,
    pub rastro: Option<String>,
    pub contexto: serde_json::Value,
    /// RFC 3339.
    pub ocorrida_em: String,
}

/// A pasta dos relatos da Beta, ao lado do catálogo.
pub fn pasta(catalogo: &Path) -> PathBuf {
    catalogo.join("relatos-beta")
}

fn fila(catalogo: &Path) -> PathBuf {
    pasta(catalogo).join("fila")
}

/// O id da máquina que o app de sempre gravou (`telemetria/maquina.rs`, em
/// `~/.vintagelightbox/maquina.json`), lido sem mudar aquele arquivo.
pub fn maquina_id() -> String {
    #[derive(Deserialize)]
    struct Arquivo {
        id: String,
    }
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(|h| {
            PathBuf::from(h)
                .join(".vintagelightbox")
                .join("maquina.json")
        })
        .and_then(|a| std::fs::read(a).ok())
        .and_then(|b| serde_json::from_slice::<Arquivo>(&b).ok())
        .map(|a| a.id)
        .unwrap_or_else(|| "desconhecida".into())
}

/// `macos`, `windows` ou `linux`, como a telemetria do app de sempre.
pub fn sistema() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        _ => "linux",
    }
}

/// O tipo do relato como vai na origem: "Algo está errado" → `algo-errado`.
pub fn tipo_na_origem(tipo: &str) -> &'static str {
    let t = tipo.to_lowercase();
    if t.contains("confuso") {
        "confuso"
    } else if t.contains("sugest") {
        "sugestao"
    } else {
        "algo-errado"
    }
}

/// A ocorrência de um relato. O `arquivo` é o `.ravenbug` guardado.
pub fn ocorrencia_do_relato(relato: &BugReport, id: &str, arquivo: &str) -> Ocorrencia {
    let detalhes: serde_json::Map<String, serde_json::Value> = relato
        .details
        .iter()
        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
        .collect();
    Ocorrencia {
        id: id.to_string(),
        maquina_id: maquina_id(),
        tipo: "erro".into(),
        versao: crate::VERSAO.into(),
        sistema: sistema().into(),
        origem: format!("ravenrs-beta/relato/{}", tipo_na_origem(&relato.kind)),
        mensagem: format!("[{}] {}", relato.kind, relato.description.trim()),
        rastro: (!relato.errors.is_empty()).then(|| relato.errors.join("\n")),
        contexto: serde_json::json!({
            "elements": relato.elements,
            "area": relato.area.as_ref().map(|a| format!("{a:?}")),
            "details": detalhes,
            "tem_filme": relato.film.is_some(),
            "arquivo": arquivo,
        }),
        ocorrida_em: chrono::Utc::now().to_rfc3339(),
    }
}

/// A ocorrência de um pânico da Beta, guardada para a próxima abertura.
pub fn ocorrencia_do_panico(mensagem: String, rastro: Option<String>) -> Ocorrencia {
    Ocorrencia {
        id: uuid::Uuid::new_v4().to_string(),
        maquina_id: maquina_id(),
        tipo: "panico".into(),
        versao: crate::VERSAO.into(),
        sistema: sistema().into(),
        origem: "ravenrs-beta".into(),
        mensagem,
        rastro,
        contexto: serde_json::json!({ "interface": "ravenrs-beta" }),
        ocorrida_em: chrono::Utc::now().to_rfc3339(),
    }
}

/// Grava o relato: o `.ravenbug` e a ocorrência na fila. Devolve o id.
pub fn guardar(catalogo: &Path, relato: &BugReport) -> std::io::Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let arquivo = format!("{id}.ravenbug");
    std::fs::create_dir_all(pasta(catalogo))?;
    std::fs::write(pasta(catalogo).join(&arquivo), relato.to_bytes())?;
    enfileirar(catalogo, &ocorrencia_do_relato(relato, &id, &arquivo))?;
    Ok(id)
}

/// Põe uma ocorrência na fila. O nome do arquivo é o id: a mesma não entra duas vezes.
pub fn enfileirar(catalogo: &Path, ocorrencia: &Ocorrencia) -> std::io::Result<()> {
    std::fs::create_dir_all(fila(catalogo))?;
    let texto = serde_json::to_vec_pretty(ocorrencia).map_err(std::io::Error::other)?;
    std::fs::write(
        fila(catalogo).join(format!("{}.json", ocorrencia.id)),
        texto,
    )
}

/// As ocorrências que esperam, com o arquivo de cada uma.
pub fn pendentes(catalogo: &Path) -> Vec<(PathBuf, Ocorrencia)> {
    let Ok(entradas) = std::fs::read_dir(fila(catalogo)) else {
        return Vec::new();
    };
    let mut lista: Vec<_> = entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| {
            let ocorrencia = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
            Some((p, ocorrencia))
        })
        .collect();
    lista.sort_by(|a, b| a.0.cmp(&b.0));
    lista
}

/// O que o envio da fila conseguiu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Envio {
    /// Tudo subiu (ou não havia nada).
    Enviado,
    /// Ficou na fila: sem sessão ou sem rede.
    Guardado,
}

/// Sobe o que espera. Sem sessão ou sem rede, fica para a próxima.
pub async fn enviar_a_fila(api: &infrastructure::PosVendaApiHttp, catalogo: &Path) -> Envio {
    let pendentes = pendentes(catalogo);
    if pendentes.is_empty() {
        return Envio::Enviado;
    }
    let Ok(Some(sessao)) = api.retomar_sessao().await else {
        return Envio::Guardado;
    };
    let corpo = serde_json::json!({
        "ocorrencias": pendentes.iter().map(|(_, o)| o).collect::<Vec<_>>()
    });
    match api.pedir_json(&sessao, "POST", ROTA, Some(corpo)).await {
        Ok(_) => {
            for (arquivo, _) in pendentes {
                let _ = std::fs::remove_file(arquivo);
            }
            Envio::Enviado
        }
        Err(erro) => {
            tracing::warn!(%erro, "os relatos da Beta ficaram na fila");
            Envio::Guardado
        }
    }
}

/// Tira os `.ravenbug` com mais de 30 dias.
pub fn faxina(catalogo: &Path) {
    let Ok(entradas) = std::fs::read_dir(pasta(catalogo)) else {
        return;
    };
    let limite = Duration::from_secs(DIAS_GUARDADOS * 24 * 60 * 60);
    for entrada in entradas.flatten() {
        let caminho = entrada.path();
        let velho = entrada
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|idade| idade > limite);
        if velho && caminho.extension().is_some_and(|e| e == "ravenbug") {
            let _ = std::fs::remove_file(caminho);
        }
    }
}

/// Liga o envio da fila: agora e a cada [`INTERVALO_DA_FILA`].
pub fn ligar_a_fila(
    api: Arc<infrastructure::PosVendaApiHttp>,
    catalogo: PathBuf,
    tokio: &tokio::runtime::Handle,
) {
    faxina(&catalogo);
    tokio.spawn(async move {
        loop {
            enviar_a_fila(&api, &catalogo).await;
            tokio::time::sleep(INTERVALO_DA_FILA).await;
        }
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    fn relato(tipo: &str) -> BugReport {
        BugReport {
            kind: tipo.into(),
            description: " A lista ficou vazia ".into(),
            area: None,
            elements: vec!["Sessões".into()],
            errors: vec!["erro 1".into()],
            film: None,
            details: vec![("tela".into(), "Sessões".into())],
        }
    }

    #[test]
    fn a_origem_separa_o_relato_do_erro() {
        let o = ocorrencia_do_relato(&relato("Está confuso"), "x", "x.ravenbug");
        assert_eq!(o.tipo, "erro");
        assert_eq!(o.origem, "ravenrs-beta/relato/confuso");
        assert_eq!(o.mensagem, "[Está confuso] A lista ficou vazia");
        assert_eq!(o.contexto["tem_filme"], false);
        assert_eq!(tipo_na_origem("Uma sugestão"), "sugestao");
        assert_eq!(tipo_na_origem("Algo está errado"), "algo-errado");
    }

    /// Sem rede o relato não se perde, e o mesmo id não entra duas vezes.
    #[test]
    fn a_fila_guarda_e_nao_duplica() {
        let pasta = tempfile::tempdir().unwrap();
        let id = guardar(pasta.path(), &relato("Algo está errado")).unwrap();
        assert!(
            super::pasta(pasta.path())
                .join(format!("{id}.ravenbug"))
                .exists()
        );
        let lista = pendentes(pasta.path());
        assert_eq!(lista.len(), 1);
        enfileirar(pasta.path(), &lista[0].1).unwrap();
        assert_eq!(pendentes(pasta.path()).len(), 1);
    }
}
