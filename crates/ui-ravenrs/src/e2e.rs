//! 🧪 A Beta no canal de teste do Raven Test Studio (RTS): `vintagelightbox-raven --e2e-serve`.
//!
//! Nada da pessoa é aberto: nem o catálogo, nem o Chaveiro, nem o site. A sessão roda sobre
//! **duas sessões de teste** de hoje ("Ensaio de teste" e "Casamento de teste") e um **catálogo
//! temporário** com fotos inventadas delas, criado a cada abertura e apagado ao sair. A Projeção
//! junta fotos das duas num vídeo só, com o motor de vídeo de verdade (`ravenrs-effects`).
//!
//! Com `--e2e-window` (`--headed` no RTS), a janela de verdade abre e o teste a dirige: dá para
//! assistir à Projeção montar a prévia e começar a gerar o vídeo.
//!
//!   raven-test-studio --project crates/ui-ravenrs --run-all --headed --keep-open always

use std::path::Path;
use std::sync::Arc;

use biblioteca_core::local::LocalDaSessao;
use biblioteca_core::sessoes::{ContagemDeFotos, PagoNoCaixa, SessaoFotografica, Totais};
use ravenrs::movie::RecentErrors;
use ravenrs::prelude::*;

use crate::dados::{Carga, Conta, Lista};
use crate::tela::{Beta, Compartilhado, dia_de_hoje};

/// O nome no canal, o que o `open` dos cenários usa.
pub const APP: &str = "VintageLightbox Beta";
/// Os cenários que a Beta traz, um por arquivo de `tests/e2e/`.
pub const SCENARIOS: [&str; 1] = [include_str!("../tests/e2e/projecao.raventest")];
/// As sessões de teste: id, título, prefixo dos arquivos e quantas fotos.
const SESSOES: [(&str, &str, &str, u32); 2] = [
    ("e2e-ensaio", "Ensaio de teste", "IMG_10", 6),
    ("e2e-casamento", "Casamento de teste", "DSC_20", 4),
];
const JANELA: Size = Size::new(1440.0, 900.0);

/// Abre a Beta no canal de teste, com ou sem janela, até o RTS dizer tchau.
pub fn rodar(args: &[String]) -> Result<(), String> {
    let catalogo = tempfile::Builder::new()
        .prefix("vlb-beta-e2e-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    // O catálogo da sessão de teste vale para tudo o que a Beta abrir daqui em diante
    // (`dados::catalogo`, a Projeção): o da pessoa nunca é tocado.
    // SAFETY: ainda não há outra thread; ninguém lê o ambiente ao mesmo tempo.
    unsafe { std::env::set_var("VLB_CATALOG", catalogo.path()) };
    semear(catalogo.path())?;
    let hello = ravenrs_e2e_wire::Hello::of(APP).scenarios(SCENARIOS);
    let resultado = if args.iter().any(|a| a == ravenrs_e2e_wire::WINDOW_FLAG) {
        let piloto =
            ravenrs_e2e_wire::Headed::new(hello).filmed(ravenrs::movie::ChannelFilm::default());
        let janela = ravenrs::native::WindowOptions::new(format!("{APP} — teste"))
            .size(JANELA.width, JANELA.height);
        ravenrs::native::run_driven(beta(), janela, piloto).map_err(|e| e.to_string())
    } else {
        let sessao = ravenrs_e2e::E2e::new(beta(), Theme::default()).viewport(JANELA, 1.0);
        ravenrs_e2e_wire::serve_filmed(hello, sessao, ravenrs::movie::ChannelFilm::default())
            .map_err(|e| e.to_string())
    };
    drop(catalogo);
    resultado
}

/// A Beta com a sessão de teste já carregada (sem site nem Chaveiro).
fn beta() -> Beta {
    let compartilhado = Arc::new(Compartilhado::default());
    compartilhado.entregar(Carga::Pronta(Box::new(Lista {
        sessoes: SESSOES
            .iter()
            .map(|&(id, titulo, _, fotos)| sessao(id, titulo, fotos))
            .collect(),
        conta: Some(Conta {
            nome: Some("Balcão de teste".into()),
            email: "balcao@exemplo.com".into(),
            acesso: None,
        }),
        estudio: None,
    })));
    compartilhado.entregar_espaco("dados de teste".into());
    Beta::new(compartilhado, RecentErrors::default(), |_| {
        "Relato guardado (teste: nada foi enviado).".into()
    })
}

fn sessao(id: &str, titulo: &str, fotos: u32) -> SessaoFotografica {
    SessaoFotografica {
        id: id.into(),
        titulo: titulo.into(),
        email: Some("cliente@exemplo.com".into()),
        whatsapp: None,
        criada_em_iso: format!("{}T13:00:00Z", dia_de_hoje()),
        expira_em: None,
        user_id: None,
        fotos: ContagemDeFotos {
            levadas_no_balcao: fotos,
            disponiveis: fotos,
            compradas: 0,
            apagadas: 0,
        },
        totais: Some(Totais {
            balcao: 0,
            pos_venda: 0,
        }),
        caixa: Some(PagoNoCaixa::default()),
        fotolivro: None,
        sem_estudio: false,
        local: LocalDaSessao::Estudio,
        como_conheceu: None,
        parceiro: None,
    }
}

/// O catálogo de teste: o banco com as migrations do app e as fotos inventadas das sessões.
fn semear(catalogo: &Path) -> Result<(), String> {
    use domain::repositories::PhotoRepository;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let banco = catalogo.join("vintage_lightbox.db");
        let pool = infrastructure::create_pool(&format!("sqlite:{}?mode=rwc", banco.display()))
            .await
            .map_err(|e| e.to_string())?;
        infrastructure::run_migrations(&pool)
            .await
            .map_err(|e| e.to_string())?;
        let repositorio = infrastructure::PhotoRepositoryImpl::new(pool);
        for (s, &(id, titulo, prefixo, fotos)) in SESSOES.iter().enumerate() {
            let originais = catalogo.join("Ensaios").join(titulo);
            std::fs::create_dir_all(&originais).map_err(|e| e.to_string())?;
            for i in 0..fotos {
                let caminho = originais.join(format!("{prefixo}{:02}.jpg", i + 1));
                paisagem(i + 3 * s as u32)
                    .save(&caminho)
                    .map_err(|e| e.to_string())?;
                let caminho = domain::value_objects::FilePath::try_from(caminho)
                    .map_err(|e| e.to_string())?;
                let mut foto = domain::entities::Photo::new(caminho);
                foto.definir_sessao(Some(id.into()));
                repositorio.save(&foto).await.map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
}

/// Uma paisagem inventada: céu em degradê, sol e duas serras, cada foto num tom.
fn paisagem(i: u32) -> image::RgbImage {
    let (w, h) = if i % 3 == 2 {
        (1000, 1500)
    } else {
        (1500, 1000)
    };
    let tom = (i % 9) as f32 / 9.0;
    let sol = (w as f32 * (0.3 + 0.4 * tom), h as f32 * 0.35);
    image::RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let serra1 = 0.62 + 0.06 * (fx * 9.0 + tom * 3.0).sin();
        let serra2 = 0.74 + 0.05 * (fx * 5.0 + 1.0 + tom).cos();
        let ceu = [
            0.95 - 0.5 * fy + 0.2 * tom,
            0.55 + 0.3 * fy - 0.2 * tom,
            0.35 + 0.5 * fy,
        ];
        let distancia = ((x as f32 - sol.0).powi(2) + (y as f32 - sol.1).powi(2)).sqrt() / h as f32;
        let mut cor = if fy > serra2 {
            [0.18, 0.32 + 0.1 * tom, 0.16]
        } else if fy > serra1 {
            [0.28, 0.42, 0.30 + 0.1 * tom]
        } else if distancia < 0.07 {
            [1.0, 0.92, 0.6]
        } else {
            ceu
        };
        for c in &mut cor {
            *c = c.clamp(0.0, 1.0);
        }
        image::Rgb([
            (cor[0] * 255.0) as u8,
            (cor[1] * 255.0) as u8,
            (cor[2] * 255.0) as u8,
        ])
    })
}
