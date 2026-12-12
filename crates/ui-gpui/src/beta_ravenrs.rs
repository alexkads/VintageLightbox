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
//! - **A Beta compila sob demanda**: sem o binário (ou de outra versão), o
//!   "Testar agora" diz "Preparando…", e o `scripts/preparar-beta-ravenrs.*`
//!   roda em segundo plano **só com o balcão parado** — se o operador volta, a
//!   compilação para e recomeça na próxima parada. A atualização do app de
//!   sempre não compila a Beta.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use gpui_kit::{
    div, prelude::*, px, AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Global,
    KeyDownEvent, WeakEntity, Window,
};
use infrastructure::paths::AppPaths;
use serde::{Deserialize, Serialize};

use crate::app::Aplicativo;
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
    "Preparando a versão Beta. Pode seguir trabalhando: avisamos quando ela estiver pronta.";
pub const PRONTA: &str =
    "A versão Beta está pronta: abra em Configurações, Testar a interface RavenRS (Beta).";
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

/// O binário da Beta, ao lado do executável do app.
pub fn binario_da_beta() -> Option<PathBuf> {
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
fn beta_pronta() -> bool {
    let Some(binario) = binario_da_beta().filter(|b| b.exists()) else {
        return false;
    };
    std::process::Command::new(binario)
        .arg("--versao")
        .output()
        .ok()
        .is_some_and(|s| String::from_utf8_lossy(&s.stdout).trim() == env!("CARGO_PKG_VERSION"))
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

/// Começa a preparação: o script num arquivo temporário, em segundo plano.
fn comecar_a_preparacao() -> std::io::Result<Child> {
    let pasta = binario_da_beta()
        .and_then(|b| b.parent().map(Path::to_path_buf))
        .ok_or_else(|| std::io::Error::other("sem a pasta do app"))?;
    let script = std::env::temp_dir().join(SCRIPT.0);
    std::fs::write(&script, SCRIPT.1)?;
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
        .env("VLB_VERSAO_DO_APP", env!("CARGO_PKG_VERSION"))
        .stdin(std::process::Stdio::null())
        .spawn()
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
    /// Pedida: espera o balcão parar.
    Esperando,
    /// Compilando, com o balcão parado.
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
    avisos: Vec<(&'static str, Toast)>,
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
        Self::com_interface(raiz, interface, cx)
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
                    let _ = envia.send(Recado::Pronta(beta_pronta()));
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

    /// Uma volta: os recados da thread, e a preparação contra o balcão.
    fn passo(&mut self, cx: &mut Context<Self>) {
        let mut mudou = false;
        while let Ok(recado) = self.recados.1.try_recv() {
            mudou = true;
            match recado {
                Recado::Chave(ativa) => self.ativa = Some(ativa),
                Recado::Pronta(pronta) => self.pronta = Some(pronta),
            }
        }
        let parado = self
            .raiz
            .upgrade()
            .is_some_and(|raiz| raiz.read(cx).balcao_parado(cx));
        mudou |= self.preparar(parado);
        if mudou {
            cx.notify();
        }
    }

    /// A compilação só anda com o balcão parado; o operador que volta a
    /// interrompe, e ela recomeça na próxima parada.
    fn preparar(&mut self, parado: bool) -> bool {
        match std::mem::take(&mut self.preparo) {
            Preparo::Nada => false,
            Preparo::Esperando if parado => {
                match comecar_a_preparacao() {
                    Ok(filho) => {
                        eprintln!("🧪 [Beta] balcão parado: preparando a Beta");
                        self.preparo = Preparo::Compilando(filho);
                    }
                    Err(erro) => {
                        eprintln!("⚠️ [Beta] a preparação não começou: {erro}");
                        self.avisos.push((FALHOU, Toast::Erro));
                    }
                }
                true
            }
            Preparo::Esperando => {
                self.preparo = Preparo::Esperando;
                false
            }
            Preparo::Compilando(mut filho) if !parado => {
                eprintln!("🧪 [Beta] o balcão voltou ao trabalho: a preparação para");
                let _ = filho.kill();
                let _ = filho.wait();
                self.preparo = Preparo::Esperando;
                true
            }
            Preparo::Compilando(mut filho) => match filho.try_wait() {
                Ok(None) => {
                    self.preparo = Preparo::Compilando(filho);
                    false
                }
                Ok(Some(saida)) if saida.success() => {
                    eprintln!("✅ [Beta] pronta");
                    self.pronta = Some(true);
                    self.avisos.push((PRONTA, Toast::Sucesso));
                    true
                }
                Ok(Some(saida)) => {
                    eprintln!("⚠️ [Beta] a preparação falhou ({saida})");
                    self.avisos.push((FALHOU, Toast::Erro));
                    true
                }
                Err(erro) => {
                    eprintln!("⚠️ [Beta] a preparação sumiu: {erro}");
                    self.avisos.push((FALHOU, Toast::Erro));
                    true
                }
            },
        }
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
            self.avisos.push((PREPARANDO, Toast::Alerta));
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
                self.avisos.push((FALHOU, Toast::Erro));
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
/// Beta ainda não preparada, ela se prepara com o balcão parado.
pub fn pedir(cx: &mut App) {
    if let Some(beta) = cx.try_global::<BetaGlobal>().map(|g| g.0.clone()) {
        let _ = beta.update(cx, |beta, cx| beta.testar_agora(cx));
    }
}

/// O texto do botão da barra lateral: o espelho do "Voltar ao VintageLightbox" da Beta.
pub const NA_BARRA: &str = "Testar Beta";

/// O botão do pé da barra lateral (#66), logo acima da conta, no mesmo lugar em que a Beta tem
/// o "Voltar ao VintageLightbox". Com a barra recolhida, só o ícone.
///
/// 🔓 **Sempre visível** (dono, 12/12/2026: *"um botão para clicar e abrir a versão beta em
/// qualquer momento"*): não depende da chave do `main` nem de rede. A chave só decide o popup
/// de anúncio.
pub fn botao_da_barra(barra_aberta: bool, cx: &App) -> Option<AnyElement> {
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
            .tooltip(|window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(NA_BARRA).build(window, cx)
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
        .child(NA_BARRA)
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
        cx.update(|cx| pedir(cx));
        assert!(beta.read_with(cx, |b, _| b.confirmando()));
        // Com a chave desligada, o botão e o item continuam: só o popup de anúncio some.
        let (desligada, _outra) = montar(cx, false, true);
        assert!(!cx.update(|cx| ligada(cx)));
        assert!(cx.update(|cx| botao_da_barra(true, cx).is_some()));
        assert!(cx.update(|cx| item_das_configuracoes(cx).is_some()));
        cx.update(|cx| pedir(cx));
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

    /// Sem a Beta preparada, "Testar agora" só pede a preparação, que espera o
    /// balcão parar — e o operador segue aqui.
    #[gpui_kit::test]
    fn sem_a_beta_pronta_prepara_com_o_balcao_parado(cx: &mut TestAppContext) {
        let (beta, _pasta) = montar(cx, true, false);
        beta.update(cx, |b, cx| b.testar_agora(cx));
        beta.read_with(cx, |b, _| {
            assert!(!b.confirmando());
            assert!(matches!(b.preparo(), Preparo::Esperando));
            assert_eq!(b.avisos, vec![(PREPARANDO, Toast::Alerta)]);
        });
        // O balcão não está parado: a preparação não começa.
        beta.update(cx, |b, _| assert!(!b.preparar(false)));
        assert!(beta.read_with(cx, |b, _| matches!(b.preparo(), Preparo::Esperando)));
    }

    /// A chave do dono no repositório liga a Beta (é o que o `main` vai servir).
    #[test]
    fn a_chave_do_repositorio_e_valida() {
        let texto = include_str!("../../../docs/beta-ravenrs.json");
        assert!(chave_do_texto(texto));
    }
}
