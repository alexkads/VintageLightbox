//! 🧪 **A Beta RavenRS, vista do app de sempre** (alexkads/VintageLightbox#51).
//!
//! > *"na abertura do sistema ele informa que estamos num processo de migração
//! > para RavenRS em estágio Beta teste e que podem testar quando quiser"* ·
//! > *"O usuário tem que conseguir voltar para a UI com GPKIT a hora que ele
//! > quiser"* — dono, 25/11/2026.
//!
//! # Tudo da Beta, deste lado, mora aqui
//!
//! O gpui-kit está estável e sem reclamações, e a Beta não pode gerar defeito
//! nele (garantias da #51). Por isso este módulo é isolado: o `app.rs` só o
//! monta e o desenha, e as Configurações só ganham o item. Nada de
//! `copia_unica`, `novidades`, `telemetria`, `encerramento` ou `atualizacao`
//! muda por causa dele.
//!
//! - **O popup** aparece uma vez, depois das novidades e antes de qualquer
//!   trabalho. Fechado por qualquer botão, grava a versão vista em
//!   `interface.json` (ao lado do catálogo) e não volta. "Agora não" é a saída
//!   do `Esc`; o `Enter` não tem botão: uma tecla sem querer nunca tira o
//!   operador daqui.
//! - **A chave do dono**: o `docs/beta-ravenrs.json` do `main`, lido em segundo
//!   plano. Sem resposta, com erro ou com `ativa: false`, nem popup nem item.
//! - **"Testar agora"** confirma com texto fixo, abre o `vintagelightbox-raven`
//!   ao lado do executável e sai de verdade (`segundo_plano::sair_agora`), para
//!   soltar a trava do catálogo. Ele espera a trava (como a reabertura depois de
//!   atualizar), e volta para cá quando o operador quiser.
//! - **A Beta fica pronta antes do clique** (#70; dono, 14/12/2026: *"preciso que
//!   ao clicar no ícone … já esteja disponível para uso"*): sem o binário desta
//!   versão, o `scripts/preparar-beta-ravenrs.*` roda sozinho, em silêncio e
//!   **só com o balcão parado** — se o operador volta, a compilação para e
//!   recomeça na próxima parada. Versão nova instalada, à espera do "Reabrir":
//!   a Beta preparada já é a dela.
//! - **O clique antes disso** começa na hora e vai até o fim, como o botão
//!   "Atualizar": o operador escolheu a hora.
//! - A atualização do app de sempre não compila a Beta, e as duas nunca compilam
//!   juntas: o instalador troca a pasta do código que a Beta usa.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use gpui_kit::{
    div, prelude::*, px, AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Global,
    KeyDownEvent, SharedString, WeakEntity, Window,
};
use infrastructure::paths::AppPaths;
use serde::{Deserialize, Serialize};

use crate::app::Aplicativo;
use crate::atualizacao::compilar::{self, Memoria};
use crate::atualizacao::novidades::{jeito_desta_instalacao, JeitoDaInstalacao};
use crate::estilo::{self, Toast};

/// A versão do popup. Subir este número anuncia uma etapa nova da migração
/// (o `interface.json` guarda qual já foi vista).
pub const VERSAO_DO_POPUP: u32 = 1;
/// Onde o dono liga e desliga a Beta, sem lançar versão.
pub const ENDERECO_DA_CHAVE: &str =
    "https://raw.githubusercontent.com/alexkads/VintageLightbox/main/docs/beta-ravenrs.json";
/// 🔧 Só em desenvolvimento: `VLB_BETA_RAVENRS=1` liga a Beta sem ler o `main`.
pub const VAR_DA_CHAVE: &str = "VLB_BETA_RAVENRS";
/// O que o app de sempre passa à Beta: o caminho dele, para a volta.
pub const VAR_APP_DE_SEMPRE: &str = "VLB_APP_DE_SEMPRE";
/// De quanto em quanto a preparação confere o balcão e a compilação.
const PASSO: Duration = Duration::from_secs(2);

pub const TITULO: &str = "Estamos migrando para o RavenRS";
pub const TEXTO: &str = "O VintageLightbox está ganhando uma interface nova, feita com o RavenRS, a interface da casa. Ela está em Beta: teste quando quiser e volte a esta quando quiser. Achou algo errado, confuso ou tem uma sugestão? Use o botão Relatar problema da Beta. O VintageLightbox de sempre continua aqui, do mesmo jeito.";
pub const CONFIRMACAO: &str = "O VintageLightbox de sempre vai fechar e a versão Beta vai abrir. Você volta quando quiser, pelo botão Voltar ao VintageLightbox.";
pub const PREPARANDO: &str =
    "Preparando a versão Beta: na primeira vez pode levar meia hora. Pode seguir trabalhando, avisamos quando ela estiver pronta.";
pub const DEPOIS_DA_ATUALIZACAO: &str =
    "O VintageLightbox está se atualizando. A versão Beta se prepara em seguida, e avisamos quando ela estiver pronta.";
pub const PRONTA: &str = "A versão Beta está pronta: clique em Testar Beta para abrir.";
pub const FALHOU: &str = "Não foi possível preparar a versão Beta agora";
pub const ITEM: &str = "Testar a interface RavenRS (Beta)";

/// O `interface.json`, ao lado do catálogo.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    /// A última versão do popup que o operador fechou.
    #[serde(default)]
    pub popup_visto: u32,
}

pub fn caminho_da_interface(catalogo: &Path) -> PathBuf {
    catalogo.join("interface.json")
}

pub fn ler_interface(arquivo: &Path) -> Interface {
    std::fs::read_to_string(arquivo)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn gravar_interface(arquivo: &Path, interface: &Interface) {
    if let Ok(texto) = serde_json::to_string_pretty(interface) {
        if let Err(erro) = std::fs::write(arquivo, texto) {
            eprintln!("⚠️ [Beta] o interface.json não foi gravado: {erro}");
        }
    }
}

/// A pergunta "Em qual estúdio você está?" da tela de Sessões já foi
/// respondida nesta máquina? Ela grava a resposta no `sessao-nova.json`
/// (`estudio_id`, ou `ver_todos` para "Todos os estúdios"), inclusive quando a
/// conta tem um estúdio só. Lido aqui, sem mudar a tela de Sessões.
pub fn estudio_respondido(arquivo: &Path) -> bool {
    #[derive(Deserialize)]
    struct Lembranca {
        #[serde(default)]
        estudio_id: Option<String>,
        #[serde(default)]
        ver_todos: bool,
    }
    std::fs::read_to_string(arquivo)
        .ok()
        .and_then(|t| serde_json::from_str::<Lembranca>(&t).ok())
        .is_some_and(|l| l.ver_todos || l.estudio_id.is_some_and(|id| !id.trim().is_empty()))
}

/// A chave do dono, lida do texto do `docs/beta-ravenrs.json`. Qualquer coisa
/// que não seja `{"ativa": true}` desliga: falha fechada.
pub fn chave_do_texto(texto: &str) -> bool {
    #[derive(Deserialize)]
    struct Chave {
        #[serde(default)]
        ativa: bool,
    }
    serde_json::from_str::<Chave>(texto).is_ok_and(|c| c.ativa)
}

/// A chave do dono, do `main`. Bloqueia: roda numa thread.
fn buscar_a_chave() -> bool {
    if crate::depuracao::ferramentas_ligadas() {
        if let Some(valor) = std::env::var_os(VAR_DA_CHAVE) {
            return valor == "1";
        }
    }
    let Ok(cliente) = cargo_packager_updater::reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
    else {
        return false;
    };
    cliente
        .get(ENDERECO_DA_CHAVE)
        .send()
        .ok()
        .filter(|r| r.status().is_success())
        .and_then(|r| r.text().ok())
        .is_some_and(|t| chave_do_texto(&t))
}

/// A Beta no macOS, dentro de `~/.vintagelightbox`: um app dela, com nome e ícone.
const APP_NO_MAC: &str = "beta/VintageLightbox Beta.app/Contents/MacOS/vintagelightbox-raven";

/// O binário da Beta: ao lado do executável do app e, no macOS instalado, fora
/// dele. Um arquivo a mais dentro do `.app` quebra o selo da assinatura do app
/// de sempre (`codesign --verify`: "a sealed resource is missing or invalid"), e
/// a atualização, que troca o `.app` inteiro, o apagaria (#70).
pub fn binario_da_beta() -> Option<PathBuf> {
    if cfg!(target_os = "macos") && jeito_desta_instalacao() == JeitoDaInstalacao::Compilado {
        return compilar::casa().map(|casa| casa.join(APP_NO_MAC));
    }
    let pasta = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let nome = if cfg!(windows) {
        "vintagelightbox-raven.exe"
    } else {
        "vintagelightbox-raven"
    };
    Some(pasta.join(nome))
}

/// A Beta está ao lado do app **e é da mesma versão** (cada atualização do app
/// a deixa desatualizada, e ela recompila no próximo "Testar agora").
fn beta_pronta(versao: &str) -> bool {
    let Some(binario) = binario_da_beta().filter(|b| b.exists()) else {
        return false;
    };
    std::process::Command::new(binario)
        .arg("--versao")
        .output()
        .ok()
        .is_some_and(|s| String::from_utf8_lossy(&s.stdout).trim() == versao)
}

/// O script da preparação, embutido: o balcão não tem o repositório ao lado.
#[cfg(not(windows))]
const SCRIPT: (&str, &str) = (
    "preparar-beta-ravenrs.sh",
    include_str!("../../../scripts/preparar-beta-ravenrs.sh"),
);
#[cfg(windows)]
const SCRIPT: (&str, &str) = (
    "preparar-beta-ravenrs.ps1",
    include_str!("../../../scripts/preparar-beta-ravenrs.ps1"),
);

/// O código que o instalador baixou tem a Beta? Um app instalado por pacote não
/// tem esse código, e nele não há o que compilar.
fn codigo_da_beta(casa: &Path) -> bool {
    casa.join("fonte-gpui/crates/ui-ravenrs/Cargo.toml")
        .exists()
}

/// Começa a preparação: o script num arquivo temporário, em segundo plano, com
/// a saída no registro (um só, o da última tentativa).
fn comecar_a_preparacao(casa: &Path, roteiro: &str, versao: &str) -> std::io::Result<Child> {
    let pasta = binario_da_beta()
        .and_then(|b| b.parent().map(Path::to_path_buf))
        .ok_or_else(|| std::io::Error::other("sem a pasta do app"))?;
    let registro = registro_da_preparacao(casa);
    if let Some(pai) = registro.parent() {
        std::fs::create_dir_all(pai)?;
    }
    let saida = std::fs::File::create(&registro)?;
    let script = casa.join(SCRIPT.0);
    std::fs::write(&script, roteiro)?;
    let mut comando = if cfg!(windows) {
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
        c.arg(&script);
        c
    } else {
        let mut c = std::process::Command::new("sh");
        c.arg(&script);
        c
    };
    comando
        .arg(&pasta)
        .env("VLB_CASA", casa)
        .env("VLB_VERSAO_DO_APP", versao)
        // Fechado o app, a compilação para com ele.
        .env("VLB_PID_DO_APP", std::process::id().to_string())
        .stdin(std::process::Stdio::null())
        .stderr(saida.try_clone()?)
        .stdout(saida);
    // Um grupo de processos só da preparação: é por ele que `encerrar` alcança
    // o `cargo` e cada `rustc`.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        comando.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
        comando.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    comando.spawn()
}

fn registro_da_preparacao(casa: &Path) -> PathBuf {
    casa.join("registros").join("beta-ravenrs.log")
}

/// Para a preparação **e o que ela abriu**. Matar só o primeiro processo deixava
/// o `cargo` órfão, comendo a máquina por cima do trabalho do balcão (#70).
fn encerrar(filho: &mut Child) {
    let pid = filho.id().to_string();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid])
            .creation_flags(0x0800_0000)
            .output();
    }
    #[cfg(not(windows))]
    let _ = std::process::Command::new("kill")
        .args(["-TERM", &format!("-{pid}")])
        .output();
    let _ = filho.kill();
    let _ = filho.wait();
}

/// O que o operador lê quando a preparação que ele pediu não deu certo: os
/// códigos de saída do `preparar-beta-ravenrs.*`.
fn motivo_da_falha(codigo: Option<i32>) -> &'static str {
    match codigo {
        Some(3) => "faltam 10 GB livres no disco desta máquina",
        Some(4) => "o código desta versão não está nesta máquina",
        Some(5) => "a compilação não terminou",
        Some(6) => "a Beta compilada não abriu",
        Some(8) => "falta o Rust nesta máquina",
        _ => "a preparação parou no meio",
    }
}

/// Abre a Beta. Ela espera a trava do catálogo, que este app solta ao sair.
fn abrir_a_beta() -> std::io::Result<()> {
    let binario = binario_da_beta().ok_or_else(|| std::io::Error::other("sem a Beta"))?;
    let mut comando = std::process::Command::new(binario);
    if let Ok(eu) = std::env::current_exe() {
        comando.env(VAR_APP_DE_SEMPRE, eu);
    }
    comando.spawn().map(|_| ())
}

/// Em que pé está a preparação da Beta.
#[derive(Debug, Default)]
pub enum Preparo {
    #[default]
    Nada,
    /// Na fila: espera o balcão parar, ou só a próxima volta se foi pedida.
    Esperando,
    /// Compilando, com o balcão parado ou porque o operador pediu.
    Compilando(Child),
}

enum Recado {
    Chave(bool),
    Pronta(bool),
}

/// A Beta, do lado do app de sempre.
pub struct BetaRavenrs {
    raiz: WeakEntity<Aplicativo>,
    interface: PathBuf,
    /// A chave do dono. `None` enquanto lê: nada aparece.
    ativa: Option<bool>,
    /// O binário está ao lado e é desta versão. `None` enquanto confere.
    pronta: Option<bool>,
    popup: bool,
    confirmando: bool,
    preparo: Preparo,
    /// O operador clicou e espera por ela: começa já, não para quando ele volta
    /// ao trabalho, e o fim é avisado. A preparação automática é muda.
    pedida: bool,
    /// A versão que a Beta tem de ter: a deste app ou, depois de uma
    /// atualização, a que está instalada à espera do "Reabrir".
    versao: String,
    /// `~/.vintagelightbox`. `None`: esta instalação não prepara a Beta
    /// (desenvolvimento e testes).
    casa: Option<PathBuf>,
    /// O script da preparação ([`SCRIPT`]; nos testes, um de mentira).
    roteiro: &'static str,
    avisos: Vec<(SharedString, Toast)>,
    /// O popup toma o foco ao abrir (o `Esc` é dele) e o devolve ao fechar
    /// (`crate::modal`): sem isso, os atalhos da tela morreriam até o próximo clique.
    foco: FocusHandle,
    devolver: crate::modal::DevolverFoco,
    recados: (Sender<Recado>, Receiver<Recado>),
    _vigia: Option<gpui_kit::Task<()>>,
}

/// Para as Configurações acharem a Beta sem que a raiz as ligue.
struct BetaGlobal(WeakEntity<BetaRavenrs>);
impl Global for BetaGlobal {}

impl BetaRavenrs {
    /// Monta a Beta da raiz e começa a ler a chave e o binário.
    pub fn nova(raiz: WeakEntity<Aplicativo>, cx: &mut App) -> Entity<Self> {
        let interface = caminho_da_interface(&AppPaths::catalog_root());
        let beta = Self::com_interface(raiz, interface, cx);
        if jeito_desta_instalacao() == JeitoDaInstalacao::Compilado {
            beta.update(cx, |beta, _| beta.casa = compilar::casa());
        }
        beta
    }

    pub fn com_interface(
        raiz: WeakEntity<Aplicativo>,
        interface: PathBuf,
        cx: &mut App,
    ) -> Entity<Self> {
        let beta = cx.new(|cx| {
            let recados = channel();
            if !cfg!(test) {
                let envia = recados.0.clone();
                std::thread::spawn(move || {
                    let _ = envia.send(Recado::Chave(buscar_a_chave()));
                    let _ = envia.send(Recado::Pronta(beta_pronta(env!("CARGO_PKG_VERSION"))));
                });
            }
            let mut beta = Self {
                raiz,
                interface,
                ativa: None,
                pronta: None,
                popup: false,
                confirmando: false,
                preparo: Preparo::Nada,
                pedida: false,
                versao: env!("CARGO_PKG_VERSION").into(),
                casa: None,
                roteiro: SCRIPT.1,
                avisos: Vec::new(),
                foco: cx.focus_handle(),
                devolver: crate::modal::DevolverFoco::default(),
                recados,
                _vigia: None,
            };
            beta.vigiar(cx);
            beta
        });
        cx.set_global(BetaGlobal(beta.downgrade()));
        beta
    }

    fn vigiar(&mut self, cx: &mut Context<Self>) {
        self._vigia = Some(cx.spawn(async move |beta, cx| loop {
            cx.background_executor().timer(PASSO).await;
            if beta.update(cx, |beta, cx| beta.passo(cx)).is_err() {
                return;
            }
        }));
    }

    /// 🧪 A chave e o binário, sem rede nem disco.
    #[cfg(test)]
    pub(crate) fn com_chave(&mut self, ativa: bool, pronta: bool) {
        self.ativa = Some(ativa);
        self.pronta = Some(pronta);
    }

    pub fn ativa(&self) -> bool {
        self.ativa == Some(true)
    }

    pub fn popup_aberto(&self) -> bool {
        self.popup
    }

    pub fn confirmando(&self) -> bool {
        self.confirmando
    }

    pub fn preparo(&self) -> &Preparo {
        &self.preparo
    }

    /// O operador clicou e a Beta ainda está sendo preparada? (O rótulo do botão.)
    pub fn preparando_a_pedido(&self) -> bool {
        self.pedida
    }

    /// Uma volta: os recados da thread, e a preparação contra o balcão.
    fn passo(&mut self, cx: &mut Context<Self>) {
        let mut mudou = false;
        while let Ok(recado) = self.recados.1.try_recv() {
            mudou = true;
            match recado {
                Recado::Chave(ativa) => self.ativa = Some(ativa),
                Recado::Pronta(pronta) => self.conferida(pronta),
            }
        }
        let (parado, instalada) = match self.raiz.upgrade() {
            Some(raiz) => {
                let raiz = raiz.read(cx);
                (raiz.balcao_parado(cx), raiz.versao_instalada_a_espera())
            }
            None => (false, None),
        };
        if let Some(versao) = instalada {
            self.mudou_de_versao(versao);
        }
        mudou |= self.preparar(parado);
        if mudou {
            cx.notify();
        }
    }

    /// A conferência do binário voltou. Quem clicou antes dela tem a resposta agora.
    fn conferida(&mut self, pronta: bool) {
        self.pronta = Some(pronta);
        if self.pedida {
            if pronta {
                self.pedida = false;
                self.preparo = Preparo::Nada;
                self.confirmando = true;
            } else {
                self.avisar_que_prepara();
            }
        }
    }

    /// A atualização instalou outra versão: a Beta que serve é a dela.
    fn mudou_de_versao(&mut self, versao: String) {
        if versao != self.versao {
            eprintln!("🧪 [Beta] a {versao} está instalada: a Beta a preparar é a dela");
            self.versao = versao;
            self.pronta = Some(false);
            if let Preparo::Compilando(filho) = &mut self.preparo {
                encerrar(filho);
                self.preparo = Preparo::Esperando;
            }
        }
    }

    fn memoria(casa: &Path) -> PathBuf {
        casa.join("beta-ravenrs.json")
    }

    /// Cabe preparar sem ninguém ter pedido? Com a chave do dono ligada, a Beta
    /// faltando, o código dela nesta máquina e sem uma falha recente desta versão.
    fn cabe_sozinha(&self) -> bool {
        let Some(casa) = &self.casa else {
            return false;
        };
        if !self.ativa() || self.pronta != Some(false) || !codigo_da_beta(casa) {
            return false;
        }
        let memoria = compilar::ler_memoria(&Self::memoria(casa));
        let falhou_ha_pouco = memoria.falhou.as_deref() == Some(self.versao.as_str())
            && memoria.quando.is_some_and(|quando| {
                compilar::agora().saturating_sub(quando)
                    < compilar::ESPERA_DEPOIS_DE_FALHAR.as_secs()
            });
        !falhou_ha_pouco
    }

    /// O instalador está no ar? Ele troca a pasta do código que a Beta compila.
    fn atualizando(&self) -> bool {
        self.casa.as_ref().is_some_and(|casa| {
            compilar::ocupado(&casa.join("atualizando.trava"), compilar::agora())
        })
    }

    /// A preparação automática só anda com o balcão parado; o operador que volta
    /// a interrompe, e ela recomeça na próxima parada. A pedida começa já e vai
    /// até o fim. Nenhuma das duas anda junto com a atualização do app.
    fn preparar(&mut self, parado: bool) -> bool {
        let liberada = (parado || self.pedida) && self.pronta == Some(false);
        match std::mem::take(&mut self.preparo) {
            Preparo::Nada => {
                if parado && self.cabe_sozinha() {
                    self.preparo = Preparo::Esperando;
                }
                false
            }
            Preparo::Esperando if liberada && !self.atualizando() => {
                self.comecar();
                true
            }
            Preparo::Esperando => {
                self.preparo = Preparo::Esperando;
                false
            }
            Preparo::Compilando(mut filho) => match filho.try_wait() {
                Ok(None) if !liberada || self.atualizando() => {
                    eprintln!("🧪 [Beta] a máquina é do balcão ou da atualização: parou");
                    encerrar(&mut filho);
                    self.preparo = Preparo::Esperando;
                    true
                }
                Ok(None) => {
                    self.preparo = Preparo::Compilando(filho);
                    false
                }
                Ok(Some(saida)) if saida.success() => {
                    self.terminou();
                    true
                }
                Ok(Some(saida)) => {
                    self.falhou(motivo_da_falha(saida.code()));
                    true
                }
                Err(erro) => {
                    eprintln!("⚠️ [Beta] a preparação sumiu: {erro}");
                    self.falhou(motivo_da_falha(None));
                    true
                }
            },
        }
    }

    fn comecar(&mut self) {
        let Some(casa) = self.casa.clone() else {
            return self.falhou("esta instalação não compila a Beta");
        };
        match comecar_a_preparacao(&casa, self.roteiro, &self.versao) {
            Ok(filho) => {
                eprintln!("🧪 [Beta] preparando a Beta {}", self.versao);
                self.preparo = Preparo::Compilando(filho);
            }
            Err(erro) => {
                eprintln!("⚠️ [Beta] a preparação não começou: {erro}");
                self.falhou("a preparação não começou");
            }
        }
    }

    fn terminou(&mut self) {
        eprintln!("✅ [Beta] pronta");
        self.pronta = Some(true);
        if let Some(casa) = &self.casa {
            compilar::guardar_memoria(&Self::memoria(casa), &Memoria::default());
        }
        if std::mem::take(&mut self.pedida) {
            self.avisos.push((PRONTA.into(), Toast::Sucesso));
        }
    }

    /// A falha fica no registro e no painel de ocorrências; na tela, só para quem
    /// pediu. Sozinha, a mesma versão só é tentada de novo em 24 h.
    fn falhou(&mut self, motivo: &str) {
        eprintln!("⚠️ [Beta] a preparação da {} falhou: {motivo}", self.versao);
        crate::telemetria::erro(
            "ravenrs-beta/preparo",
            &format!("a Beta {} não ficou pronta: {motivo}", self.versao),
        );
        if let Some(casa) = &self.casa {
            compilar::guardar_memoria(
                &Self::memoria(casa),
                &Memoria {
                    falhou: Some(self.versao.clone()),
                    quando: Some(compilar::agora()),
                },
            );
        }
        if std::mem::take(&mut self.pedida) {
            self.avisos
                .push((format!("{FALHOU}: {motivo}.").into(), Toast::Erro));
        }
    }

    fn avisar_que_prepara(&mut self) {
        let texto = if self.atualizando() {
            DEPOIS_DA_ATUALIZACAO
        } else {
            PREPARANDO
        };
        self.avisos.push((texto.into(), Toast::Alerta));
    }

    /// O popup cabe agora? Uma vez só, com a chave ligada, e só depois de a
    /// máquina responder em que estúdio está: dois diálogos da abertura
    /// empilhados deixam o operador sem saber qual responder.
    fn talvez_abrir_o_popup(&mut self) {
        let estudio_respondido = self
            .interface
            .parent()
            .is_some_and(|catalogo| estudio_respondido(&catalogo.join("sessao-nova.json")));
        if self.ativa()
            && !self.popup
            && estudio_respondido
            && ler_interface(&self.interface).popup_visto < VERSAO_DO_POPUP
        {
            self.popup = true;
        }
    }

    /// Fechado por qualquer botão, o popup não volta.
    fn fechar_o_popup(&mut self, cx: &mut App) {
        self.popup = false;
        self.devolver.devolver_depois(cx);
        let mut interface = ler_interface(&self.interface);
        interface.popup_visto = VERSAO_DO_POPUP;
        gravar_interface(&self.interface, &interface);
    }

    /// "Agora não": nada muda.
    pub fn agora_nao(&mut self, cx: &mut Context<Self>) {
        self.fechar_o_popup(cx);
        cx.notify();
    }

    /// "Testar agora" (no popup ou nas Configurações).
    pub fn testar_agora(&mut self, cx: &mut Context<Self>) {
        if self.popup {
            self.fechar_o_popup(cx);
        }
        if self.pronta == Some(true) {
            self.confirmando = true;
        } else {
            if matches!(self.preparo, Preparo::Nada) {
                self.preparo = Preparo::Esperando;
            }
            self.pedida = true;
            // Ainda conferindo o binário (a abertura do app): a resposta vem já,
            // em `conferida`.
            if self.pronta.is_some() {
                self.avisar_que_prepara();
            }
        }
        cx.notify();
    }

    pub fn cancelar_a_ida(&mut self, cx: &mut Context<Self>) {
        self.confirmando = false;
        self.devolver.devolver_depois(cx);
        cx.notify();
    }

    /// A ida: abre a Beta e sai de verdade, pelo mesmo caminho do "Sair".
    pub fn ir_para_a_beta(&mut self, cx: &mut Context<Self>) {
        self.confirmando = false;
        match abrir_a_beta() {
            Ok(()) => {
                eprintln!("🧪 [Beta] abrindo a Beta: o app de sempre sai");
                crate::segundo_plano::sair_agora(cx);
            }
            Err(erro) => {
                eprintln!("⚠️ [Beta] a Beta não abriu: {erro}");
                self.pronta = Some(false);
                self.avisos.push((FALHOU.into(), Toast::Erro));
                cx.notify();
            }
        }
    }

    fn miolo_e_rodape(&self, cx: &mut Context<Self>) -> Option<(AnyElement, AnyElement)> {
        if self.confirmando {
            let miolo = crate::dialogo::miolo_da_pergunta(
                "beta-ravenrs-confirmacao",
                "Abrir a versão Beta?",
                CONFIRMACAO,
                cx,
            );
            let rodape = crate::dialogo::rodape_da_pergunta(cx)
                .child(
                    estilo::botao_contorno("beta-ravenrs-cancelar", cx)
                        .child("Cancelar")
                        .on_click(
                            cx.listener(|beta, _: &ClickEvent, _, cx| beta.cancelar_a_ida(cx)),
                        ),
                )
                .child(
                    estilo::botao_primario("beta-ravenrs-ir", cx)
                        .child("Abrir a Beta")
                        .on_click(
                            cx.listener(|beta, _: &ClickEvent, _, cx| beta.ir_para_a_beta(cx)),
                        ),
                )
                .into_any_element();
            return Some((miolo, rodape));
        }
        if !self.popup {
            return None;
        }
        let miolo = crate::dialogo::miolo_da_pergunta("beta-ravenrs-popup", TITULO, TEXTO, cx);
        let rodape = crate::dialogo::rodape_da_pergunta(cx)
            .child(
                estilo::botao_contorno("beta-ravenrs-agora-nao", cx)
                    .child("Agora não")
                    .on_click(cx.listener(|beta, _: &ClickEvent, _, cx| beta.agora_nao(cx))),
            )
            .child(
                estilo::botao_primario("beta-ravenrs-testar", cx)
                    .child("Testar agora")
                    .on_click(cx.listener(|beta, _: &ClickEvent, _, cx| beta.testar_agora(cx))),
            )
            .into_any_element();
        Some((miolo, rodape))
    }
}

impl Render for BetaRavenrs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for (texto, tipo) in self.avisos.drain(..) {
            estilo::mostrar_toast(estilo::toast(texto, tipo, cx), window, cx);
        }
        let dialogo = self.miolo_e_rodape(cx).and_then(|(miolo, rodape)| {
            crate::dialogo::desenhar_conteudo(
                Some(miolo),
                Some(rodape),
                crate::dialogo::Jeito::alerta(448.),
                |beta: &mut Self, _window, cx| {
                    if beta.confirmando {
                        beta.cancelar_a_ida(cx);
                    } else {
                        beta.agora_nao(cx);
                    }
                },
                window,
                cx,
            )
        });
        let aberto = dialogo.is_some();
        if aberto && !self.foco.contains_focused(window, cx) {
            self.devolver.lembrar(window, cx);
            window.focus(&self.foco, cx);
        }
        div()
            .track_focus(&self.foco)
            // O `Esc` é "Agora não" (ou "Cancelar" na confirmação); o `Enter`
            // não tem botão: nenhuma tecla sem querer tira o operador daqui.
            .on_key_down(cx.listener(|beta, evento: &KeyDownEvent, _window, cx| {
                if evento.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if beta.confirmando {
                        beta.cancelar_a_ida(cx);
                    } else if beta.popup {
                        beta.agora_nao(cx);
                    }
                }
            }))
            .children(dialogo)
    }
}

/// O que a raiz desenha: o popup (só quando `pode_mostrar`, isto é, sem as
/// novidades abertas) e a confirmação da ida.
pub fn desenhar(beta: &Entity<BetaRavenrs>, pode_mostrar: bool, cx: &mut App) -> AnyElement {
    decidir_o_popup(beta, pode_mostrar, cx);
    beta.clone().into_any_element()
}

/// A decisão do popup a cada quadro da raiz, sem o desenho.
fn decidir_o_popup(beta: &Entity<BetaRavenrs>, pode_mostrar: bool, cx: &mut App) {
    if pode_mostrar {
        beta.update(cx, |beta, _| beta.talvez_abrir_o_popup());
    }
}

/// A chave do dono está ligada? É o que decide se o botão da barra lateral aparece (#66).
pub fn ligada(cx: &App) -> bool {
    cx.try_global::<BetaGlobal>()
        .and_then(|g| g.0.upgrade())
        .is_some_and(|beta| beta.read(cx).ativa())
}

/// O botão da barra lateral (#66): a mesma ida das Configurações, com a confirmação de sempre. Com a
/// Beta ainda não preparada, o clique a prepara na hora (#70).
pub fn pedir(cx: &mut App) {
    if let Some(beta) = cx.try_global::<BetaGlobal>().map(|g| g.0.clone()) {
        let _ = beta.update(cx, |beta, cx| beta.testar_agora(cx));
    }
}

/// O texto do botão da barra lateral: o espelho do "Voltar ao VintageLightbox" da Beta.
pub const NA_BARRA: &str = "Testar Beta";
/// O mesmo botão enquanto a preparação que o operador pediu não termina (#70).
pub const NA_BARRA_PREPARANDO: &str = "Preparando Beta…";

/// O rótulo do botão agora.
fn rotulo_da_barra(cx: &App) -> &'static str {
    let preparando = cx
        .try_global::<BetaGlobal>()
        .and_then(|g| g.0.upgrade())
        .is_some_and(|beta| beta.read(cx).preparando_a_pedido());
    if preparando {
        NA_BARRA_PREPARANDO
    } else {
        NA_BARRA
    }
}

/// O botão do pé da barra lateral (#66), logo acima da conta, no mesmo lugar em que a Beta tem
/// o "Voltar ao VintageLightbox". Com a barra recolhida, só o ícone.
///
/// 🔓 **Sempre visível** (dono, 12/12/2026: *"um botão para clicar e abrir a versão beta em
/// qualquer momento"*): não depende da chave do `main` nem de rede. A chave só decide o popup
/// de anúncio.
pub fn botao_da_barra(barra_aberta: bool, cx: &App) -> Option<AnyElement> {
    let rotulo = rotulo_da_barra(cx);
    if !barra_aberta {
        // Recolhida: um quadrado de 32 px com o ícone, como o retrato da conta logo abaixo.
        let tema = gpui_kit::component::ActiveTheme::theme(cx);
        let (acento, apagado) = (tema.sidebar_accent, tema.sidebar_foreground.opacity(0.8));
        let quadrado = gpui_kit::component::h_flex()
            .id("beta-ravenrs-barra")
            .size(px(32.))
            .justify_center()
            .items_center()
            .rounded(crate::tema::canto(8.))
            .cursor_pointer()
            .hover(move |s| s.bg(acento))
            .child(
                gpui_kit::component::Icon::new(crate::recursos::Icone::WandSparkles)
                    .size(px(16.))
                    .text_color(apagado),
            )
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(rotulo).build(window, cx)
            })
            .on_click(|_, _, cx| pedir(cx));
        return Some(div().pb(px(8.)).child(quadrado).into_any_element());
    }
    let botao = estilo::botao_contorno("beta-ravenrs-barra", cx)
        .icon(gpui_kit::component::Icon::new(
            crate::recursos::Icone::WandSparkles,
        ))
        .tooltip("Abrir a interface nova (Beta). Você volta quando quiser.")
        .w_full()
        .child(rotulo)
        .on_click(|_, _, cx| pedir(cx));
    Some(div().w_full().pb(px(8.)).child(botao).into_any_element())
}

/// O item das Configurações: sempre, como o botão da barra (#66).
pub fn item_das_configuracoes(cx: &App) -> Option<AnyElement> {
    let beta = cx.try_global::<BetaGlobal>()?.0.clone();
    Some(
        div()
            .pt(px(4.))
            .child(
                estilo::botao_contorno("beta-ravenrs-item", cx)
                    .child(ITEM)
                    .on_click(move |_, _, cx| {
                        let _ = beta.update(cx, |beta, cx| beta.testar_agora(cx));
                    }),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_chave_falha_fechada() {
        assert!(chave_do_texto(r#"{"ativa": true}"#));
        assert!(!chave_do_texto(r#"{"ativa": false}"#));
        assert!(!chave_do_texto(r#"{}"#));
        assert!(!chave_do_texto("<html>404</html>"));
        assert!(!chave_do_texto(""));
    }

    #[test]
    fn o_interface_json_lembra_o_popup_visto() {
        let pasta = tempfile::tempdir().unwrap();
        let arquivo = caminho_da_interface(pasta.path());
        assert_eq!(ler_interface(&arquivo).popup_visto, 0);
        gravar_interface(
            &arquivo,
            &Interface {
                popup_visto: VERSAO_DO_POPUP,
            },
        );
        assert_eq!(ler_interface(&arquivo).popup_visto, VERSAO_DO_POPUP);
        std::fs::write(&arquivo, "torto").unwrap();
        assert_eq!(ler_interface(&arquivo), Interface::default());
    }

    use gpui_kit::TestAppContext;

    fn montar(
        cx: &mut TestAppContext,
        ativa: bool,
        pronta: bool,
    ) -> (Entity<BetaRavenrs>, tempfile::TempDir) {
        let pasta = tempfile::tempdir().unwrap();
        let arquivo = caminho_da_interface(pasta.path());
        std::fs::write(
            pasta.path().join("sessao-nova.json"),
            r#"{"estudio_id":"e1"}"#,
        )
        .unwrap();
        let beta = cx.update(|cx| {
            let beta = BetaRavenrs::com_interface(WeakEntity::new_invalid(), arquivo, cx);
            beta.update(cx, |b, _| b.com_chave(ativa, pronta));
            beta
        });
        (beta, pasta)
    }

    fn abrir(beta: &Entity<BetaRavenrs>, cx: &mut TestAppContext) {
        cx.update(|cx| decidir_o_popup(beta, true, cx));
    }

    /// O popup aparece uma vez: "Agora não" grava o `interface.json` e ele não volta.
    #[gpui_kit::test]
    fn o_popup_aparece_uma_vez_so(cx: &mut TestAppContext) {
        let (beta, pasta) = montar(cx, true, true);
        abrir(&beta, cx);
        assert!(beta.read_with(cx, |b, _| b.popup_aberto()));
        beta.update(cx, |b, cx| b.agora_nao(cx));
        assert!(!beta.read_with(cx, |b, _| b.popup_aberto()));
        assert_eq!(
            ler_interface(&caminho_da_interface(pasta.path())).popup_visto,
            VERSAO_DO_POPUP
        );
        abrir(&beta, cx);
        assert!(!beta.read_with(cx, |b, _| b.popup_aberto()), "não volta");
        assert!(!beta.read_with(cx, |b, _| b.confirmando()), "nada muda");
    }

    /// Com as novidades abertas, o popup espera.
    #[gpui_kit::test]
    fn o_popup_espera_as_novidades(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, true);
        cx.update(|cx| decidir_o_popup(&beta, false, cx));
        assert!(!beta.read_with(cx, |b, _| b.popup_aberto()));
    }

    /// Com a pergunta do estúdio por responder, o popup espera por ela.
    #[gpui_kit::test]
    fn o_popup_espera_a_pergunta_do_estudio(cx: &mut TestAppContext) {
        let (beta, pasta) = montar(cx, true, true);
        let lembranca = pasta.path().join("sessao-nova.json");
        std::fs::remove_file(&lembranca).unwrap();
        abrir(&beta, cx);
        assert!(!beta.read_with(cx, |b, _| b.popup_aberto()));
        std::fs::write(&lembranca, r#"{"ver_todos":true}"#).unwrap();
        abrir(&beta, cx);
        assert!(beta.read_with(cx, |b, _| b.popup_aberto()));
    }

    /// 🔘 O botão da barra lateral (#66): com a chave ligada, `pedir` abre a confirmação a qualquer
    /// hora, mesmo depois de o popup ter sido fechado; com ela desligada, nem aparece.
    #[gpui_kit::test]
    fn a_barra_chama_a_beta_quando_quiser(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, true);
        abrir(&beta, cx);
        beta.update(cx, |b, cx| b.agora_nao(cx));
        assert!(cx.update(|cx| ligada(cx)));
        cx.update(pedir);
        assert!(beta.read_with(cx, |b, _| b.confirmando()));
        // Com a chave desligada, o botão e o item continuam: só o popup de anúncio some.
        let (desligada, _outra) = montar(cx, false, true);
        assert!(!cx.update(|cx| ligada(cx)));
        assert!(cx.update(|cx| botao_da_barra(true, cx).is_some()));
        assert!(cx.update(|cx| item_das_configuracoes(cx).is_some()));
        cx.update(pedir);
        assert!(desligada.read_with(cx, |b, _| b.confirmando()));
    }

    /// A chave desligada esconde só o popup de anúncio (o botão e o item ficam, #66).
    #[gpui_kit::test]
    fn a_chave_desligada_esconde_o_popup(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, false, true);
        abrir(&beta, cx);
        assert!(!beta.read_with(cx, |b, _| b.popup_aberto()));
        assert!(cx.update(|cx| item_das_configuracoes(cx).is_some()));
    }

    /// Com a Beta pronta, "Testar agora" confirma; o "Cancelar" não muda nada.
    #[gpui_kit::test]
    fn testar_agora_confirma_antes_de_ir(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, true);
        abrir(&beta, cx);
        assert!(cx.update(|cx| item_das_configuracoes(cx).is_some()));
        beta.update(cx, |b, cx| b.testar_agora(cx));
        assert!(beta.read_with(cx, |b, _| b.confirmando() && !b.popup_aberto()));
        beta.update(cx, |b, cx| b.cancelar_a_ida(cx));
        assert!(!beta.read_with(cx, |b, _| b.confirmando()));
    }

    /// Sem a Beta preparada, "Testar agora" a pede na hora — e o operador segue aqui.
    #[gpui_kit::test]
    fn sem_a_beta_pronta_o_clique_prepara_na_hora(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        beta.update(cx, |b, cx| b.testar_agora(cx));
        beta.read_with(cx, |b, _| {
            assert!(!b.confirmando());
            assert!(matches!(b.preparo(), Preparo::Esperando));
            assert_eq!(b.avisos, vec![(PREPARANDO.into(), Toast::Alerta)]);
        });
        assert_eq!(cx.update(|cx| rotulo_da_barra(cx)), NA_BARRA_PREPARANDO);
    }

    // ── 🧪 A preparação, com um script de mentira e processos de verdade (#70) ──

    /// Uma casa com o código da Beta, e o script dado no lugar do de verdade.
    #[cfg(unix)]
    fn com_casa(
        beta: &Entity<BetaRavenrs>,
        roteiro: &'static str,
        cx: &mut TestAppContext,
    ) -> tempfile::TempDir {
        let casa = tempfile::tempdir().unwrap();
        let crate_da_beta = casa.path().join("fonte-gpui/crates/ui-ravenrs");
        std::fs::create_dir_all(&crate_da_beta).unwrap();
        std::fs::write(crate_da_beta.join("Cargo.toml"), "").unwrap();
        beta.update(cx, |b, _| {
            b.casa = Some(casa.path().to_path_buf());
            b.roteiro = roteiro;
        });
        casa
    }

    /// Anda até a preparação sair do ar (ou estourar 10 s).
    #[cfg(unix)]
    fn ate_terminar(beta: &Entity<BetaRavenrs>, parado: bool, cx: &mut TestAppContext) {
        for _ in 0..200 {
            beta.update(cx, |b, _| b.preparar(parado));
            if beta.read_with(cx, |b, _| matches!(b.preparo(), Preparo::Nada)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("a preparação não terminou");
    }

    #[cfg(unix)]
    fn vivo(pid: &str) -> bool {
        std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Espera o arquivo ter conteúdo e o devolve.
    #[cfg(unix)]
    fn esperar_o_arquivo(arquivo: &Path) -> String {
        for _ in 0..200 {
            if let Ok(texto) = std::fs::read_to_string(arquivo) {
                if texto.ends_with('\n') {
                    return texto.trim().to_string();
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("{} não apareceu", arquivo.display());
    }

    /// 🔑 Ninguém clicou: com o balcão parado, a Beta se prepara em silêncio, e o
    /// primeiro clique já abre a confirmação.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn a_beta_fica_pronta_antes_do_clique(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        let casa = com_casa(&beta, "echo \"versao=$VLB_VERSAO_DO_APP\"", cx);
        // Com o operador trabalhando, nada começa.
        beta.update(cx, |b, _| b.preparar(false));
        assert!(beta.read_with(cx, |b, _| matches!(b.preparo(), Preparo::Nada)));
        beta.update(cx, |b, _| b.preparar(true));
        ate_terminar(&beta, true, cx);
        beta.update(cx, |b, cx| {
            assert!(b.avisos.is_empty(), "a preparação automática é muda");
            b.testar_agora(cx);
            assert!(b.confirmando(), "o clique abre na hora");
        });
        let registro = std::fs::read_to_string(registro_da_preparacao(casa.path())).unwrap();
        assert_eq!(
            registro.trim(),
            concat!("versao=", env!("CARGO_PKG_VERSION"))
        );
    }

    /// Nada se prepara sozinho com a chave desligada, sem o código da Beta nesta
    /// máquina ou com ela já pronta. O clique, com a chave desligada, prepara.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn sozinha_so_quando_cabe(cx: &mut TestAppContext) {
        let (desligada, _p1) = montar(cx, false, false);
        let _casa = com_casa(&desligada, "exit 0", cx);
        assert!(!desligada.read_with(cx, |b, _| b.cabe_sozinha()));
        desligada.update(cx, |b, cx| b.testar_agora(cx));
        ate_terminar(&desligada, false, cx);
        assert_eq!(desligada.read_with(cx, |b, _| b.pronta), Some(true));

        let (sem_codigo, _p2) = montar(cx, true, false);
        let casa = com_casa(&sem_codigo, "exit 0", cx);
        assert!(sem_codigo.read_with(cx, |b, _| b.cabe_sozinha()));
        std::fs::remove_dir_all(casa.path().join("fonte-gpui")).unwrap();
        assert!(!sem_codigo.read_with(cx, |b, _| b.cabe_sozinha()));

        let (pronta, _p3) = montar(cx, true, true);
        let _casa = com_casa(&pronta, "exit 0", cx);
        assert!(!pronta.read_with(cx, |b, _| b.cabe_sozinha()));
    }

    /// 🚨 O operador volta no meio da automática: o que o script abriu morre
    /// junto com ele, e a preparação espera a próxima parada.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn o_balcao_que_volta_para_a_compilacao_inteira(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        // O neto (o `cargo` do caso real) anota o pid dele.
        let casa = com_casa(&beta, "sleep 60 &\necho $! > \"$VLB_CASA/neto\"\nwait", cx);
        beta.update(cx, |b, _| {
            b.preparar(true);
            b.preparar(true);
        });
        let neto = esperar_o_arquivo(&casa.path().join("neto"));
        assert!(vivo(&neto));
        beta.update(cx, |b, _| b.preparar(false));
        assert!(beta.read_with(cx, |b, _| matches!(b.preparo(), Preparo::Esperando)));
        for _ in 0..100 {
            if !vivo(&neto) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!vivo(&neto), "o `cargo` não pode ficar órfão");
    }

    /// A pedida não para quando o operador mexe, e o fim é avisado.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn a_pedida_vai_ate_o_fim(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        let _casa = com_casa(&beta, "sleep 0.3", cx);
        beta.update(cx, |b, cx| b.testar_agora(cx));
        ate_terminar(&beta, false, cx);
        beta.read_with(cx, |b, _| {
            assert_eq!(b.avisos.last(), Some(&(PRONTA.into(), Toast::Sucesso)));
            assert!(!b.preparando_a_pedido());
        });
        assert_eq!(cx.update(|cx| rotulo_da_barra(cx)), NA_BARRA);
    }

    /// Nunca junto com a atualização: o instalador troca o código que a Beta usa.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn a_atualizacao_vem_antes(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        let casa = com_casa(&beta, "exit 0", cx);
        let trava = casa.path().join("atualizando.trava");
        std::fs::write(&trava, compilar::agora().to_string()).unwrap();
        beta.update(cx, |b, cx| {
            b.testar_agora(cx);
            assert_eq!(
                b.avisos,
                vec![(DEPOIS_DA_ATUALIZACAO.into(), Toast::Alerta)]
            );
            b.preparar(true);
            assert!(matches!(b.preparo(), Preparo::Esperando));
        });
        std::fs::remove_file(&trava).unwrap();
        ate_terminar(&beta, false, cx);
        assert_eq!(beta.read_with(cx, |b, _| b.pronta), Some(true));
    }

    /// Versão nova instalada, à espera do "Reabrir": a Beta preparada é a dela.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn depois_de_atualizar_prepara_a_da_versao_nova(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, true);
        let casa = com_casa(&beta, "echo \"$VLB_VERSAO_DO_APP\"", cx);
        beta.update(cx, |b, _| {
            b.mudou_de_versao("9.9.9".into());
            b.preparar(true);
        });
        ate_terminar(&beta, true, cx);
        let registro = std::fs::read_to_string(registro_da_preparacao(casa.path())).unwrap();
        assert_eq!(registro.trim(), "9.9.9");
        // A mesma notícia de novo não refaz nada.
        beta.update(cx, |b, _| b.mudou_de_versao("9.9.9".into()));
        assert_eq!(beta.read_with(cx, |b, _| b.pronta), Some(true));
    }

    /// A falha automática é muda e espera 24 h; o clique tenta de novo e diz por quê.
    #[cfg(unix)]
    #[gpui_kit::test]
    fn a_falha_se_explica_so_a_quem_pediu(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        let _casa = com_casa(&beta, "exit 3", cx);
        beta.update(cx, |b, _| b.preparar(true));
        ate_terminar(&beta, true, cx);
        beta.update(cx, |b, cx| {
            assert!(b.avisos.is_empty());
            assert!(!b.cabe_sozinha(), "a mesma versão espera 24 h");
            b.testar_agora(cx);
            b.avisos.clear();
        });
        ate_terminar(&beta, false, cx);
        beta.read_with(cx, |b, _| {
            let texto = format!("{FALHOU}: faltam 10 GB livres no disco desta máquina.");
            assert_eq!(b.avisos, vec![(texto.into(), Toast::Erro)]);
        });
    }

    /// O clique na abertura, antes de a conferência do binário voltar: pronta,
    /// abre a confirmação; faltando, prepara.
    #[gpui_kit::test]
    fn o_clique_antes_da_conferencia_espera_por_ela(cx: &mut TestAppContext) {
        for pronta in [true, false] {
            let (beta, _pasta) = montar(cx, true, pronta);
            beta.update(cx, |b, cx| {
                b.pronta = None;
                b.testar_agora(cx);
                assert!(b.avisos.is_empty() && !b.confirmando());
                b.preparar(true);
                assert!(
                    matches!(b.preparo(), Preparo::Esperando),
                    "não começa às cegas"
                );
                b.conferida(pronta);
                assert_eq!(b.confirmando(), pronta);
                assert_eq!(b.avisos.is_empty(), pronta);
            });
        }
    }

    /// A chave do dono no repositório liga a Beta (é o que o `main` vai servir).
    #[test]
    fn a_chave_do_repositorio_e_valida() {
        let texto = include_str!("../../../docs/beta-ravenrs.json");
        assert!(chave_do_texto(texto));
    }
}
