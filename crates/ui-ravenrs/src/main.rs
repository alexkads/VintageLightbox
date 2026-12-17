#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! 🧪 `vintagelightbox-raven`: o VintageLightbox com a interface RavenRS, em Beta
//! (alexkads/VintageLightbox#51, fase 0).
//!
//! O app de sempre (`ui-gpui`) é a casa, e a Beta é uma visita: ela abre no
//! lugar dele quando o operador pede ("Testar agora"), mostra a lista de
//! Sessões só para leitura, e volta a ele quando o operador quiser — pelo
//! botão, fechando a janela, abrindo o app pelo atalho ou caindo. O roteiro
//! das fases está em `docs/13-MIGRACAO-RAVENRS.md`.

mod balcao;
mod bot;
#[cfg(test)]
mod captura;
mod cliente;
mod dados;
mod e2e;
mod espaco;
mod periodo;
mod projecao;
mod relato;
mod sessao;
mod tela;
mod troca;

use std::sync::Arc;

use ravenrs::movie::RecentErrors;
use ravenrs::native::{AppIdentity, PlatformError, WindowOptions, run_as};
use ravenrs::prelude::*;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

/// A versão do app de sempre que trouxe esta Beta (`build.rs`).
pub const VERSAO: &str = env!("VLB_VERSAO");

/// 🧪 Só em depuração: força um pânico ao abrir, para provar a volta.
const VAR_PANICO_DE_TESTE: &str = "VLB_PANICO_DE_TESTE";

fn main() -> Result<(), PlatformError> {
    // A prova de vida que o script de preparação pede antes de pôr a Beta ao lado do app.
    if std::env::args().skip(1).any(|a| a == "--versao") {
        println!("{VERSAO}");
        return Ok(());
    }
    // 🧪 O canal de teste do Raven Test Studio: sessão e catálogo de teste, nada da pessoa.
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    if argumentos.iter().any(|a| a == ravenrs_e2e_wire::SERVE_FLAG) {
        if let Err(erro) = e2e::rodar(&argumentos) {
            eprintln!("o canal de teste parou: {erro}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let erros = RecentErrors::default();
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,wgpu=warn,naga=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .with(erros.clone())
        .init();

    let catalogo = dados::catalogo();
    // 🔒 Uma interface aberta por vez: o app de sempre está saindo quando a
    // Beta abre, e ela espera a trava. Presa por mais tempo, quem está aberto
    // é o app de sempre: ele é acordado e a Beta não abre.
    let trava = match troca::tomar(&catalogo, troca::ESPERA_DA_ABERTURA) {
        Ok(Some(trava)) => Some(trava),
        Ok(None) => {
            eprintln!("🔒 O VintageLightbox já está aberto: a janela dele vem para a frente.");
            troca::acordar(&catalogo);
            return Ok(());
        }
        Err(erro) => {
            tracing::warn!(%erro, "a trava do catálogo não abriu");
            None
        }
    };
    // 🧯 A Beta que cai devolve o operador ao app de sempre, e o pânico sobe
    // como ocorrência na próxima abertura da Beta.
    {
        let catalogo = catalogo.clone();
        let padrao = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let mensagem = info.to_string();
            let rastro = std::backtrace::Backtrace::force_capture().to_string();
            let _ = relato::enfileirar(
                &catalogo,
                &relato::ocorrencia_do_panico(mensagem, Some(rastro)),
            );
            padrao(info);
            let _ = troca::abrir_o_app_de_sempre();
            std::process::exit(101);
        }));
    }
    if cfg!(debug_assertions) && std::env::var_os(VAR_PANICO_DE_TESTE).is_some() {
        panic!("pânico de teste da Beta ({VAR_PANICO_DE_TESTE})");
    }
    if let Some(trava) = trava {
        troca::vigiar(trava);
    }

    let tokio = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(tokio) => tokio,
        Err(erro) => {
            tracing::error!(%erro, "o tokio não subiu: de volta ao app de sempre");
            troca::voltar_e_sair();
            return Ok(());
        }
    };
    let api = dados::cliente(&catalogo);
    let compartilhado = Arc::new(tela::Compartilhado::default());
    {
        let (api, catalogo, compartilhado) = (api.clone(), catalogo.clone(), compartilhado.clone());
        tokio.spawn(async move {
            let carga = dados::carregar(&api, &catalogo).await;
            compartilhado.entregar(carga);
        });
    }
    {
        let compartilhado = compartilhado.clone();
        std::thread::spawn(move || {
            let previas = infrastructure::cache::preview_manager::PreviewManager::new();
            let bytes = previas.get_stats().total_size_bytes;
            compartilhado.entregar_espaco(format!("{} nesta máquina", formatar_bytes(bytes)));
        });
    }
    relato::ligar_a_fila(api.clone(), catalogo.clone(), tokio.handle());

    let ao_relatar = {
        let (api, catalogo, tokio) = (api.clone(), catalogo.clone(), tokio.handle().clone());
        move |relato: ravenrs::movie::BugReport| -> String {
            if let Err(erro) = relato::guardar(&catalogo, &relato) {
                tracing::error!(%erro, "o relato não foi guardado");
                return "Não foi possível guardar o relato neste computador.".into();
            }
            let enviado = tokio.block_on(relato::enviar_a_fila(&api, &catalogo));
            match enviado {
                relato::Envio::Enviado => "Obrigado! Seu relato foi enviado à equipe".into(),
                relato::Envio::Guardado => {
                    "Seu relato foi guardado e será enviado quando houver internet".into()
                }
            }
        }
    };
    let janela = WindowOptions::new("VintageLightbox · Beta").size(1440.0, 900.0);
    let identidade = AppIdentity::new("vintagelightbox-raven").labels(Labels::pt_br());
    let porta = Arc::new(sessao::PortaDoSite {
        api: api.clone(),
        tokio: tokio.handle().clone(),
    });
    let resultado = run_as(
        tela::Beta::new(compartilhado, erros, ao_relatar)
            .com_porta(porta)
            .com_espaco(Arc::new(espaco::PortaDoDisco {
                tokio: tokio.handle().clone(),
                catalogo: catalogo.clone(),
            })),
        janela,
        identidade,
    );
    // Fechar a janela da Beta volta ao app de sempre: ela não fica na bandeja
    // nem roda escondida.
    troca::voltar_e_sair();
    resultado
}

/// Tamanho em bytes, como as Configurações do app (`configuracoes::formatar_bytes`):
/// vírgula decimal.
pub fn formatar_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    let texto = if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} bytes")
    };
    texto.replace('.', ",")
}
