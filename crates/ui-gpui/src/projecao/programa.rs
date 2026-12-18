//! ⚙️ A conversa com o `vintagelightbox-projetor` (`crates/projetor`, #99): o motor da Projeção
//! roda num programa à parte, e este módulo o acha, o abre e lê as linhas JSON dele.
//!
//! - **Onde ele mora:** ao lado do executável do app (o instalador o põe lá). Em
//!   desenvolvimento, `VLB_PROJETOR=<caminho>` aponta outro.
//! - **Cancelar é fechar a entrada dele:** vale em todo sistema, e o app que fecha leva o
//!   projetor junto (o `Drop` daqui também o encerra).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::Sender;

use serde_json::Value;

/// 🔧 Só em desenvolvimento: aponta o binário do projetor.
pub const VAR_DO_PROJETOR: &str = "VLB_PROJETOR";

/// O nome do binário neste sistema.
pub fn nome_do_binario() -> &'static str {
    if cfg!(windows) {
        "vintagelightbox-projetor.exe"
    } else {
        "vintagelightbox-projetor"
    }
}

/// O binário do projetor, se existe nesta máquina.
pub fn binario() -> Option<PathBuf> {
    if let Some(caminho) = std::env::var_os(VAR_DO_PROJETOR) {
        let caminho = PathBuf::from(caminho);
        return caminho.is_file().then_some(caminho);
    }
    let pasta = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let caminho = pasta.join(nome_do_binario());
    caminho.is_file().then_some(caminho)
}

/// Um evento do projetor, já lido.
#[derive(Clone, Debug, PartialEq)]
pub enum Evento {
    /// A prévia está montada.
    Aberta { duracao_ms: u64, slides: usize },
    /// O quadro do momento `ms` está no arquivo.
    Quadro { ms: u64, arquivo: PathBuf },
    /// O vídeo anda.
    Andamento {
        fracao: Option<f64>,
        mensagem: String,
    },
    /// O vídeo está pronto.
    Pronto { arquivo: PathBuf, slides: usize },
    /// Cancelado a pedido.
    Cancelado,
    /// Falhou, com o motivo do motor.
    Falhou(String),
    /// O programa saiu sem dizer o fim (fechou, travou, morreu).
    Saiu,
}

/// Lê uma linha da saída do projetor. Linha que não é evento conhecido some.
pub fn ler_linha(linha: &str) -> Option<Evento> {
    let v: Value = serde_json::from_str(linha.trim()).ok()?;
    let texto = |campo: &str| v.get(campo).and_then(Value::as_str).unwrap_or_default();
    let numero = |campo: &str| v.get(campo).and_then(Value::as_u64).unwrap_or_default();
    Some(match texto("evento") {
        "aberta" => Evento::Aberta {
            duracao_ms: (v
                .get("segundos")
                .and_then(Value::as_f64)
                .unwrap_or_default()
                * 1000.0)
                .round() as u64,
            slides: numero("slides") as usize,
        },
        "quadro" => Evento::Quadro {
            ms: numero("ms"),
            arquivo: PathBuf::from(texto("arquivo")),
        },
        "andamento" => Evento::Andamento {
            fracao: v.get("fracao").and_then(Value::as_f64),
            mensagem: texto("mensagem").to_owned(),
        },
        "pronto" => Evento::Pronto {
            arquivo: PathBuf::from(texto("arquivo")),
            slides: numero("slides") as usize,
        },
        "cancelado" => Evento::Cancelado,
        "falhou" => Evento::Falhou(texto("motivo").to_owned()),
        _ => return None,
    })
}

/// O programa aberto: a entrada (para pedir e cancelar) e o processo.
pub struct Aberto {
    filho: Child,
    entrada: Option<ChildStdin>,
}

impl Aberto {
    /// Abre o projetor com `args`; cada evento vai para `enviar`, marcado com `etiqueta` (para a
    /// tela descartar o que vem de uma montagem velha).
    pub fn abrir<T: Send + 'static>(
        binario: &Path,
        args: &[String],
        enviar: Sender<T>,
        embrulhar: impl Fn(Evento) -> T + Send + 'static,
    ) -> Result<Self, String> {
        let mut comando = Command::new(binario);
        comando
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Sem a janela preta do console no balcão.
            comando.creation_flags(0x0800_0000);
        }
        let mut filho = comando
            .spawn()
            .map_err(|e| format!("o projetor não abriu: {e}"))?;
        let saida = filho.stdout.take().ok_or("o projetor não deu saída")?;
        let entrada = filho.stdin.take();
        std::thread::Builder::new()
            .name("projecao-leitura".into())
            .spawn(move || {
                let mut terminou = false;
                for linha in BufReader::new(saida).lines() {
                    let Ok(linha) = linha else { break };
                    if let Some(evento) = ler_linha(&linha) {
                        terminou |= matches!(
                            evento,
                            Evento::Pronto { .. } | Evento::Cancelado | Evento::Falhou(_)
                        );
                        if enviar.send(embrulhar(evento)).is_err() {
                            return;
                        }
                    }
                }
                if !terminou {
                    let _ = enviar.send(embrulhar(Evento::Saiu));
                }
            })
            .map_err(|e| format!("o projetor não abriu: {e}"))?;
        Ok(Self { filho, entrada })
    }

    /// Manda uma linha ao projetor (um momento da prévia, ou `cancelar`).
    pub fn mandar(&mut self, linha: &str) {
        let falhou = match self.entrada.as_mut() {
            Some(entrada) => writeln!(entrada, "{linha}")
                .and_then(|_| entrada.flush())
                .is_err(),
            None => false,
        };
        if falhou {
            self.entrada = None;
        }
    }

    /// Cancela: fecha a entrada, e o projetor apaga o arquivo pela metade e sai.
    pub fn cancelar(&mut self) {
        self.mandar("cancelar");
        self.entrada = None;
    }
}

impl Drop for Aberto {
    fn drop(&mut self) {
        self.entrada = None;
        // A prévia sai sozinha ao ver a entrada fechar; o `kill` é a rede para o que travou.
        let _ = self.filho.kill();
        let _ = self.filho.wait();
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_linhas_do_projetor_viram_eventos() {
        assert_eq!(
            ler_linha(r#"{"evento":"aberta","segundos":12.5,"slides":3}"#),
            Some(Evento::Aberta {
                duracao_ms: 12_500,
                slides: 3
            })
        );
        assert_eq!(
            ler_linha(r#"{"evento":"quadro","ms":1500,"arquivo":"/p/1500.png"}"#),
            Some(Evento::Quadro {
                ms: 1500,
                arquivo: "/p/1500.png".into()
            })
        );
        assert_eq!(
            ler_linha(r#"{"evento":"andamento","fracao":null,"mensagem":"montando"}"#),
            Some(Evento::Andamento {
                fracao: None,
                mensagem: "montando".into()
            })
        );
        assert_eq!(
            ler_linha(r#"{"evento":"falhou","motivo":"sem disco"}"#),
            Some(Evento::Falhou("sem disco".into()))
        );
        assert_eq!(ler_linha("Compiling…"), None);
        assert_eq!(ler_linha(r#"{"evento":"outro"}"#), None);
    }

    #[test]
    fn sem_o_binario_nao_ha_projetor() {
        std::env::set_var(VAR_DO_PROJETOR, "/nao/existe/projetor");
        assert_eq!(binario(), None);
        std::env::remove_var(VAR_DO_PROJETOR);
    }
}
