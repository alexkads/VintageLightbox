//! A Beta diz a versão do app de sempre que a trouxe: é a mesma árvore, e o
//! relato de problema precisa dizer de que versão veio.
//!
//! A versão mora no `[workspace.package]` da raiz, que este crate não herda
//! (ele é um workspace à parte). Aqui ela é lida do arquivo, sem `toml`.

fn main() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    println!("cargo:rerun-if-changed={}", raiz.display());
    let texto = std::fs::read_to_string(&raiz).unwrap_or_default();
    let mut na_secao = false;
    let mut versao = String::from("0.0.0");
    for linha in texto.lines() {
        let linha = linha.trim();
        if linha.starts_with('[') {
            na_secao = linha == "[workspace.package]";
            continue;
        }
        if na_secao
            && let Some(resto) = linha.strip_prefix("version")
            && let Some(valor) = resto.trim_start().strip_prefix('=')
        {
            versao = valor.trim().trim_matches('"').to_string();
            break;
        }
    }
    println!("cargo:rustc-env=VLB_VERSAO={versao}");
}
