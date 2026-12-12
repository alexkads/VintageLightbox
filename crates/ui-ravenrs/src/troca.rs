//! 🔁 A ida e a volta entre a Beta e o VintageLightbox de sempre.
//!
//! # Uma interface aberta por vez, pela mesma trava
//!
//! As duas interfaces usam o **mesmo arquivo** e a **mesma chamada** da trava
//! do `ui-gpui` (`crates/ui-gpui/src/copia_unica.rs`): `File::try_lock` sobre
//! `vintagelightbox.trava`, no catálogo, e o carimbo em
//! `vintagelightbox.acordar` para pedir a janela. Aquele arquivo não muda por
//! causa da Beta (garantia 5 da #51); os nomes e o protocolo estão repetidos
//! aqui, e o teste cruzado de `testes` prova que os dois lados se enxergam.
//!
//! # A volta nunca pergunta
//!
//! - **"Voltar ao VintageLightbox"**, fechar a janela ou um pânico: a Beta abre
//!   o app de sempre com `--reabertura` (ele espera esta largar a trava, como
//!   na reabertura depois de atualizar) e sai.
//! - **O atalho do app com a Beta aberta**: o app de sempre acha a trava presa,
//!   escreve em `vintagelightbox.acordar` e sai, como hoje. A Beta vê o
//!   carimbo, abre o app de sempre e sai.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Os mesmos nomes de `ui_gpui::copia_unica`.
pub const ARQUIVO_DA_TRAVA: &str = "vintagelightbox.trava";
pub const ARQUIVO_DE_ACORDAR: &str = "vintagelightbox.acordar";
/// O argumento com que o app de sempre espera a trava em vez de acordar quem
/// está saindo (`ui_gpui::copia_unica::ARG_REABERTURA`).
pub const ARG_REABERTURA: &str = "--reabertura";
/// Quanto a Beta espera o app de sempre largar a trava ao abrir.
pub const ESPERA_DA_ABERTURA: Duration = Duration::from_secs(20);
/// De quanto em quanto a Beta olha se pediram a janela do app.
pub const PASSO: Duration = Duration::from_millis(400);
/// O caminho do binário do app de sempre, que ele passa ao abrir a Beta.
pub const VAR_APP_DE_SEMPRE: &str = "VLB_APP_DE_SEMPRE";

/// A trava da Beta. Enquanto vive, o catálogo é dela.
#[derive(Debug)]
pub struct Trava {
    _arquivo: File,
    acordar: PathBuf,
    visto: Option<String>,
}

/// Toma a trava do catálogo, insistindo por até `espera`. `Ok(None)` é
/// "o app de sempre está com ela".
pub fn tomar(catalogo: &Path, espera: Duration) -> std::io::Result<Option<Trava>> {
    std::fs::create_dir_all(catalogo)?;
    let mut arquivo = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(catalogo.join(ARQUIVO_DA_TRAVA))?;
    let limite = Instant::now() + espera;
    loop {
        match arquivo.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < limite => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
            Err(std::fs::TryLockError::Error(erro)) => return Err(erro),
        }
    }
    let _ = arquivo.set_len(0);
    let _ = writeln!(arquivo, "{}", std::process::id());
    let acordar = catalogo.join(ARQUIVO_DE_ACORDAR);
    let visto = std::fs::read_to_string(&acordar).ok();
    Ok(Some(Trava {
        _arquivo: arquivo,
        acordar,
        visto,
    }))
}

/// O pedido de quem achou a trava presa: "mostre a janela".
pub fn acordar(catalogo: &Path) {
    let carimbo = format!(
        "{} {}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    );
    if let Err(erro) = std::fs::write(catalogo.join(ARQUIVO_DE_ACORDAR), carimbo) {
        tracing::warn!(%erro, "não deu para acordar a interface aberta");
    }
}

impl Trava {
    /// Se alguém abriu o app desde a última conferência.
    pub fn pediram_a_janela(&mut self) -> bool {
        let agora = std::fs::read_to_string(&self.acordar).ok();
        if agora.is_some() && agora != self.visto {
            self.visto = agora;
            return true;
        }
        false
    }
}

/// Vigia o pedido da janela: quem abre o VintageLightbox pelo atalho quer o
/// app de sempre, e a Beta dá lugar a ele.
pub fn vigiar(mut trava: Trava) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(PASSO);
            if trava.pediram_a_janela() {
                tracing::info!("abriram o VintageLightbox: a Beta volta ao app de sempre");
                voltar_e_sair();
            }
        }
    });
}

/// O binário do app de sempre: o que ele passou ao abrir a Beta, ou o
/// `ui-gpui` ao lado desta.
pub fn app_de_sempre() -> Option<PathBuf> {
    if let Some(caminho) = std::env::var_os(VAR_APP_DE_SEMPRE).map(PathBuf::from)
        && caminho.exists()
    {
        return Some(caminho);
    }
    let pasta = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let nome = if cfg!(windows) {
        "ui-gpui.exe"
    } else {
        "ui-gpui"
    };
    Some(pasta.join(nome)).filter(|c| c.exists())
}

/// Abre o app de sempre com `--reabertura`. `Err` quando ele não abriu: a
/// Beta então fica aberta — nunca as duas fecham juntas.
pub fn abrir_o_app_de_sempre() -> Result<(), String> {
    let binario = app_de_sempre().ok_or("o VintageLightbox não foi encontrado neste computador")?;
    abrir(&binario).map_err(|erro| format!("o VintageLightbox não abriu: {erro}"))
}

fn abrir(binario: &Path) -> std::io::Result<()> {
    // No macOS o app instalado é um `.app`, aberto pelo `open` como a
    // reabertura da atualização faz (`atualizacao::compilar::reabrir_o_instalado`).
    #[cfg(target_os = "macos")]
    if let Some(app) = binario
        .ancestors()
        .nth(3)
        .filter(|a| a.extension().is_some_and(|e| e == "app"))
    {
        std::process::Command::new("open")
            .arg("-n")
            .arg(app)
            .args(["--args", ARG_REABERTURA])
            .spawn()?;
        return Ok(());
    }
    std::process::Command::new(binario)
        .arg(ARG_REABERTURA)
        .spawn()
        .map(|_| ())
}

/// A volta: abre o app de sempre e sai. Se ele não abrir, devolve o erro e a
/// Beta continua aberta para dizer.
pub fn voltar_e_sair() -> String {
    match abrir_o_app_de_sempre() {
        Ok(()) => std::process::exit(0),
        Err(erro) => {
            tracing::error!(%erro, "a volta ao app de sempre falhou");
            erro
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_segunda_abertura_nao_toma_a_trava_e_acorda_a_primeira() {
        let pasta = tempfile::tempdir().unwrap();
        let mut primeira = tomar(pasta.path(), Duration::ZERO).unwrap().unwrap();
        assert!(!primeira.pediram_a_janela());
        assert!(tomar(pasta.path(), Duration::ZERO).unwrap().is_none());
        acordar(pasta.path());
        assert!(primeira.pediram_a_janela());
        assert!(!primeira.pediram_a_janela(), "um pedido acorda uma vez só");
    }

    /// 🔁 A ida: o app de sempre ainda está saindo quando a Beta abre.
    #[test]
    fn a_beta_espera_o_app_de_sempre_largar() {
        let pasta = tempfile::tempdir().unwrap();
        let antiga = tomar(pasta.path(), Duration::ZERO).unwrap().unwrap();
        let saindo = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(antiga);
        });
        let nova = tomar(pasta.path(), Duration::from_secs(5)).unwrap();
        saindo.join().unwrap();
        assert!(nova.is_some());
    }

    /// 🔒 O teste cruzado da garantia 5: o `ui-gpui` de verdade (o binário, com
    /// a trava dele) e a Beta se enxergam pelo mesmo arquivo. Roda quando
    /// `VLB_UI_GPUI` aponta o binário compilado do app de sempre.
    #[test]
    fn o_app_de_sempre_ve_a_trava_da_beta() {
        let Some(binario) = std::env::var_os("VLB_UI_GPUI") else {
            eprintln!("VLB_UI_GPUI ausente: o teste cruzado com o binário fica de fora");
            return;
        };
        let pasta = tempfile::tempdir().unwrap();
        let mut beta = tomar(pasta.path(), Duration::ZERO).unwrap().unwrap();
        let saida = std::process::Command::new(binario)
            .env("VLB_CATALOG", pasta.path())
            .output()
            .unwrap();
        let texto = String::from_utf8_lossy(&saida.stderr);
        assert!(saida.status.success(), "{texto}");
        assert!(texto.contains("já está aberto"), "{texto}");
        assert!(beta.pediram_a_janela(), "o app de sempre acordou a Beta");
    }
}
