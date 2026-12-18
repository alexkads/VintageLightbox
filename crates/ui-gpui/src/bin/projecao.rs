//! 🎞️ A janela da Projeção vintage **sozinha** (#99): sem conta do site, sem balcão, sobre o
//! catálogo que `VLB_CATALOG` apontar — para testar a Projeção sem montar o app inteiro, como o
//! `editor` avulso.
//!
//! ```bash
//! cargo run -p ui-gpui --bin semear-catalogo -- 12          # (catálogo de teste, se não houver)
//! cargo build --manifest-path crates/projetor/Cargo.toml    # o motor
//! VLB_CATALOG=/tmp/catalogo VLB_PROJETOR=crates/projetor/target/debug/vintagelightbox-projetor \
//!   cargo run -p ui-gpui --bin projecao
//! ```
//!
//! Sem `VLB_CATALOG`, abre o catálogo do balcão: a Projeção só lê dele e revela para a pasta
//! `Projeção/` ao lado, como no app.

use std::collections::HashMap;

use gpui_kit::App;
use ui_gpui::tema;

fn main() {
    gpui_kit::application()
        .with_assets(ui_gpui::recursos::Recursos)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            ui_gpui::imagem::coleta::ligar(cx);
            tema::aplicar(
                tema::escolha_guardada(&tema::arquivo_da_escolha()),
                None,
                cx,
            );
            ui_gpui::projecao::abrir(HashMap::new(), None, cx);
            // Fechar a janela encerra.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
        });
}
