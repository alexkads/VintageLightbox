//! 🎞️ `vintagelightbox-projetor`: a Projeção vintage sem tela, para o app de sempre chamar
//! (alexkads/VintageLightbox#99).
//!
//! Conversa por **linhas JSON** na saída padrão, uma por evento, sempre com `"evento"`:
//!
//! ```text
//! vintagelightbox-projetor --versao
//!
//! vintagelightbox-projetor previa --pasta P --modelo M [--formato F] [--segundos S] FOTO...
//!   ← {"evento":"aberta","segundos":12.5,"slides":3}
//!   → 1500                      (um momento em milissegundos, por linha, na entrada)
//!   ← {"evento":"quadro","ms":1500,"arquivo":"P/.quadros/1500.png"}
//!
//! vintagelightbox-projetor gerar --pasta P --modelo M --formato F --saida X [--segundos S] FOTO...
//!   ← {"evento":"andamento","fracao":0.42,"mensagem":"…"}
//!   ← {"evento":"pronto","arquivo":"X","slides":3,"segundos":12.5,"largura":1080,"altura":1920}
//! ```
//!
//! - Qualquer falha é `{"evento":"falhou","motivo":"…"}`, e a saída é 1.
//! - **Cancelar é fechar a entrada padrão** (ou mandar a linha `cancelar`): vale em todo sistema,
//!   e o app que fecha no meio cancela sozinho, porque a entrada fecha com ele. O arquivo pela
//!   metade sai, e o evento é `{"evento":"cancelado"}`.
//! - `--modelo`: `carrossel-quente`, `desbotado`, `prata`, `sala-3d`. `--formato`: `9x16`
//!   (TikTok, Reels, Shorts), `4x5` (feed), `1x1`, `16x9` (YouTube), todos em 1080. A prévia
//!   sem `--formato` é a 9:16.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use projetor::{Formato, Modelo, SEGUNDOS_POR_SLIDE, Versao};
use serde_json::{Value, json};

/// O lado maior dos quadros da prévia (o mesmo da Beta).
const LADO_DA_PREVIA: u32 = 640;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let codigo = match args.first().map(String::as_str) {
        Some("--versao") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("previa") => responder(previa(&args[1..])),
        Some("gerar") => responder(gerar(&args[1..])),
        _ => {
            eprintln!(
                "uso: vintagelightbox-projetor --versao | previa --pasta P --modelo M FOTO... | \
                 gerar --pasta P --modelo M --formato F --saida X FOTO..."
            );
            2
        }
    };
    std::process::exit(codigo);
}

fn emitir(evento: Value) {
    let mut saida = std::io::stdout().lock();
    let _ = writeln!(saida, "{evento}");
    let _ = saida.flush();
}

fn responder(resultado: Result<(), String>) -> i32 {
    match resultado {
        Ok(()) => 0,
        Err(motivo) => {
            emitir(json!({ "evento": "falhou", "motivo": motivo }));
            1
        }
    }
}

/// As opções de um pedido: `--nome valor` e, no fim, as fotos.
#[derive(Debug, Default, PartialEq)]
struct Pedido {
    pasta: Option<PathBuf>,
    modelo: Option<Modelo>,
    formato: Option<Formato>,
    saida: Option<PathBuf>,
    segundos: Option<f64>,
    fotos: Vec<PathBuf>,
}

fn ler_pedido(args: &[String]) -> Result<Pedido, String> {
    let mut pedido = Pedido::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let valor = || {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("{arg} sem valor"))
        };
        match arg.as_str() {
            "--pasta" => pedido.pasta = Some(PathBuf::from(valor()?)),
            "--saida" => pedido.saida = Some(PathBuf::from(valor()?)),
            "--modelo" => {
                let v = valor()?;
                pedido.modelo =
                    Some(Modelo::da_chave(&v).ok_or_else(|| format!("modelo desconhecido: {v}"))?);
            }
            "--formato" => {
                let v = valor()?;
                pedido.formato = Some(
                    Formato::da_chave(&v).ok_or_else(|| format!("formato desconhecido: {v}"))?,
                );
            }
            "--segundos" => {
                let v = valor()?;
                let s: f64 = v.parse().map_err(|_| format!("segundos inválidos: {v}"))?;
                if !(s.is_finite() && s > 0.0) {
                    return Err(format!("segundos inválidos: {v}"));
                }
                pedido.segundos = Some(s);
            }
            outro if outro.starts_with("--") => return Err(format!("opção desconhecida: {outro}")),
            foto => {
                pedido.fotos.push(PathBuf::from(foto));
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    if pedido.fotos.is_empty() {
        return Err("nenhuma foto".into());
    }
    if let Some(falta) = pedido.fotos.iter().find(|f| !f.is_file()) {
        return Err(format!("a foto não existe: {}", falta.display()));
    }
    Ok(pedido)
}

fn previa(args: &[String]) -> Result<(), String> {
    let pedido = ler_pedido(args)?;
    let pasta = pedido.pasta.ok_or("falta --pasta")?;
    let modelo = pedido.modelo.ok_or("falta --modelo")?;
    let segundos = pedido.segundos.unwrap_or(SEGUNDOS_POR_SLIDE);
    let mut aberta = projetor::abrir_previa(
        &pasta,
        &pedido.fotos,
        modelo,
        pedido.formato.unwrap_or(Formato::Celular),
        segundos,
    )?;
    let quadros = pasta.join(".quadros");
    if quadros.exists() {
        let _ = std::fs::remove_dir_all(&quadros);
    }
    std::fs::create_dir_all(&quadros).map_err(|e| format!("{}: {e}", quadros.display()))?;
    emitir(json!({ "evento": "aberta", "segundos": aberta.segundos, "slides": aberta.slides }));
    for linha in std::io::stdin().lock().lines() {
        let Ok(linha) = linha else { break };
        let linha = linha.trim();
        if linha == "cancelar" {
            break;
        }
        let Ok(ms) = linha.parse::<u64>() else {
            continue;
        };
        let arquivo = quadros.join(format!("{ms}.png"));
        match aberta
            .sessao
            .frame_png(ms as f64 / 1000.0, LADO_DA_PREVIA)
            .map_err(|e| e.to_string())
            .and_then(|png| std::fs::write(&arquivo, png).map_err(|e| e.to_string()))
        {
            Ok(()) => emitir(json!({ "evento": "quadro", "ms": ms, "arquivo": arquivo })),
            Err(motivo) => emitir(json!({ "evento": "quadro_falhou", "ms": ms, "motivo": motivo })),
        }
    }
    Ok(())
}

fn gerar(args: &[String]) -> Result<(), String> {
    let pedido = ler_pedido(args)?;
    let pasta = pedido.pasta.ok_or("falta --pasta")?;
    let modelo = pedido.modelo.ok_or("falta --modelo")?;
    let formato = pedido.formato.ok_or("falta --formato")?;
    let saida = pedido.saida.ok_or("falta --saida")?;
    let segundos = pedido.segundos.unwrap_or(SEGUNDOS_POR_SLIDE);
    let carrossel = projetor::montar_carrossel(&pasta, &pedido.fotos)?;

    // Fechar a entrada (ou a linha `cancelar`) cancela: o app que fecha leva o projetor junto.
    let cancelar = Arc::new(AtomicBool::new(false));
    {
        let cancelar = Arc::clone(&cancelar);
        std::thread::spawn(move || {
            for linha in std::io::stdin().lock().lines() {
                match linha {
                    Ok(l) if l.trim() == "cancelar" => break,
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
            cancelar.store(true, Ordering::Relaxed);
        });
    }

    let versao = Versao {
        modelo,
        formato,
        segundos,
    };
    let mut andamento = |fracao: Option<f64>, mensagem: &str| {
        emitir(json!({ "evento": "andamento", "fracao": fracao, "mensagem": mensagem }));
    };
    match projetor::gerar(
        &pasta,
        &carrossel,
        versao,
        &saida,
        &cancelar,
        &mut andamento,
    ) {
        Ok(pronto) => {
            emitir(json!({
                "evento": "pronto",
                "arquivo": pronto.arquivo,
                "slides": pronto.slides,
                "segundos": pronto.fatos.seconds,
                "largura": pronto.fatos.width,
                "altura": pronto.fatos.height,
            }));
            Ok(())
        }
        Err(projetor::Falha::Cancelado) => {
            emitir(json!({ "evento": "cancelado" }));
            Ok(())
        }
        Err(projetor::Falha::Motor(motivo)) => Err(motivo),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn o_pedido_le_as_opcoes_e_as_fotos() {
        let pasta = tempfile::tempdir().unwrap();
        let foto = pasta.path().join("a.jpg");
        std::fs::write(&foto, b"x").unwrap();
        let foto = foto.to_string_lossy().into_owned();
        let pedido = ler_pedido(&args(&[
            "--pasta",
            "/p",
            "--modelo",
            "prata",
            "--formato",
            "9x16",
            "--segundos",
            "3",
            &foto,
        ]))
        .unwrap();
        assert_eq!(pedido.modelo, Some(Modelo::Prata));
        assert_eq!(pedido.formato, Some(Formato::Celular));
        assert_eq!(pedido.segundos, Some(3.0));
        assert_eq!(pedido.fotos, [PathBuf::from(&foto)]);
    }

    #[test]
    fn o_pedido_recusa_o_que_nao_entende() {
        assert!(ler_pedido(&args(&["--modelo", "neon", "x.jpg"])).is_err());
        assert!(ler_pedido(&args(&["--segundos", "0", "x.jpg"])).is_err());
        assert!(ler_pedido(&args(&["--pasta"])).is_err());
        assert!(ler_pedido(&args(&["--pasta", "/p"])).is_err(), "sem foto");
        assert!(ler_pedido(&args(&["/nao/existe.jpg"])).is_err());
    }
}
