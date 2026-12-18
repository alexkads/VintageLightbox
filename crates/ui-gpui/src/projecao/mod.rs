//! 🎞️ **A Projeção vintage no app de sempre** (alexkads/VintageLightbox#99).
//!
//! > *"Eu preciso colocar o Projetor Vintage pra funcionar com GPUI-KIT mesmo na versão antiga"*
//! > — dono, 18/12/2026.
//!
//! As fotos do cliente viram o vídeo de um projetor de slides antigo: a troca do carrossel, o
//! clack, a luz da lâmpada e a cor de filme. É a Projeção da Beta (#63, #68), com a tela em
//! gpui-kit e o mesmo motor.
//!
//! - **O motor roda num programa à parte**, o `vintagelightbox-projetor` (`crates/projetor`,
//!   workspace próprio), que o instalador compila depois do app. O RavenRS e o wgpu dele não
//!   entram no `ui-gpui`, e uma compilação dele que falhe não segura a atualização do app: a
//!   Projeção só diz que não está disponível nesta máquina ([`programa`]).
//! - **Numa janela própria**, aberta pelo botão "Projeção" do pé da barra lateral: o operador
//!   monta o vídeo enquanto o balcão segue na janela de sempre, e nenhuma tela do app muda.
//! - **As fotos** são as deste computador, de uma ou várias sessões, reveladas pelo "Exportar"
//!   ([`catalogo`]). Com uma sessão aberta na lista, as fotos dela já vêm escolhidas.
//! - **Os vídeos** ficam em `<catálogo>/Projeção/<nome>/`, gravados como `… (gerando).mp4` até
//!   terminar.

pub mod catalogo;
mod janela;
pub mod programa;
mod som;

use gpui_kit::{div, prelude::*, px, AnyElement, AnyWindowHandle, App, Global};

pub use janela::{Fontes, Projecao};

use crate::estilo;

/// O rótulo do botão da barra.
pub const NA_BARRA: &str = "Projeção vintage";

/// A janela aberta, para o segundo clique trazê-la à frente em vez de abrir outra.
#[derive(Default)]
struct JanelaDaProjecao(Option<AnyWindowHandle>);

impl Global for JanelaDaProjecao {}

/// Abre a janela da Projeção (ou traz à frente a que já está aberta). `fontes` são as sessões do
/// site e o "Exportar" do app (sem elas, só o catálogo deste computador); `sessao` é a aberta na
/// lista, cujas fotos já vêm escolhidas.
pub fn abrir(fontes: Option<Fontes>, sessao: Option<String>, cx: &mut App) {
    let aberta = cx.default_global::<JanelaDaProjecao>().0;
    if let Some(janela) = aberta {
        if janela
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
        {
            return;
        }
    }
    let opcoes = gpui_kit::WindowOptions {
        app_id: Some(crate::menu::APP_ID.into()),
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(
            gpui_kit::Bounds::centered(None, gpui_kit::size(px(1280.), px(840.)), cx),
        )),
        titlebar: Some(gpui_kit::TitlebarOptions {
            title: Some(NA_BARRA.into()),
            ..Default::default()
        }),
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        window_background: gpui_kit::WindowBackgroundAppearance::Opaque,
        window_decorations: crate::janela::decoracoes_ao_abrir(),
        ..Default::default()
    };
    let catalogo = infrastructure::paths::AppPaths::catalog_root();
    match cx.open_window(opcoes, |window, cx| {
        let projecao = cx.new(|cx| Projecao::nova(catalogo, fontes, sessao, window, cx));
        cx.new(|cx| gpui_kit::component::Root::new(projecao, window, cx))
    }) {
        Ok(janela) => cx.set_global(JanelaDaProjecao(Some(janela.into()))),
        Err(e) => crate::telemetria::avisar!("⚠️ [Projeção] o sistema não abriu a janela: {e}"),
    }
}

/// O botão do pé da barra lateral, acima do "Testar Beta". Com a barra recolhida, só o ícone.
/// `abrir_com` é quem colhe os títulos e a sessão aberta na hora do clique.
pub fn botao_da_barra(
    barra_aberta: bool,
    abrir_com: impl Fn(&mut App) + 'static,
    cx: &App,
) -> AnyElement {
    if !barra_aberta {
        let tema = gpui_kit::component::ActiveTheme::theme(cx);
        let (acento, apagado) = (tema.sidebar_accent, tema.sidebar_foreground.opacity(0.8));
        let quadrado = gpui_kit::component::h_flex()
            .id("projecao-barra")
            .size(px(32.))
            .justify_center()
            .items_center()
            .rounded(crate::tema::canto(8.))
            .cursor_pointer()
            .hover(move |s| s.bg(acento))
            .child(
                gpui_kit::component::Icon::new(crate::recursos::Icone::Play)
                    .size(px(16.))
                    .text_color(apagado),
            )
            .tooltip(|window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(NA_BARRA).build(window, cx)
            })
            .on_click(move |_, _, cx| abrir_com(cx));
        return div().pb(px(8.)).child(quadrado).into_any_element();
    }
    let botao = estilo::botao_contorno("projecao-barra", cx)
        .icon(gpui_kit::component::Icon::new(crate::recursos::Icone::Play))
        .tooltip("Monte o vídeo de projetor de slides com as fotos das sessões.")
        .w_full()
        .child(NA_BARRA)
        .on_click(move |_, _, cx| abrir_com(cx));
    div().w_full().pb(px(8.)).child(botao).into_any_element()
}
