//! 🔧 A atualização que **compila nesta máquina**, sozinha — o mesmo
//! instalador que o balcão sempre rodou, agora rodado pelo app.
//!
//! ## O pedido (dono, 25/set/2026)
//!
//! *"O sistema tem que detectar que existe uma versão nova … se ele não
//! conseguir baixar ela compilada, o sistema tem que conseguir rodar o script
//! também, porque eu não posso ficar dependendo de lembrar de compilar e
//! colocar lá no repositório."* E: *"tudo automático, tudo claro, e não pode
//! corromper a aplicação que já está funcionando. Se por algum motivo falhar,
//! ele tem a aplicação anterior, e ela tem que continuar funcionando."*
//!
//! ## Por que nada se corrompe
//!
//! | Etapa | Se falhar |
//! |---|---|
//! | baixar o instalador | nada foi tocado; o app segue |
//! | compilar (pasta própria, `~/.vintagelightbox/target-gpui`) | nada foi tocado |
//! | o instalador **roda o binário novo** (`--versao`) antes de trocar | nada foi tocado |
//! | a troca: o instalado vira `.anterior`, o novo entra por renomeação | o instalador devolve o anterior |
//! | o app confere a versão do binário instalado | a faixa diz o que houve; o app aberto segue |
//!
//! 🚨 **Nunca `curl … | sh`.** Num encadeamento, o `curl` que falha entrega um
//! script vazio ao `sh`, que sai com **sucesso** sem ter feito nada. Aqui o
//! instalador é baixado para um arquivo, conferido, e só então rodado.
//!
//! ## Sem laço de falha, sem dois ao mesmo tempo
//!
//! - uma versão que falhou não é tentada de novo **sozinha** por
//!   [`ESPERA_DEPOIS_DE_FALHAR`] (o botão "Tentar de novo" continua valendo);
//! - uma trava em `~/.vintagelightbox` impede dois instaladores juntos (o app
//!   reaberto no meio da compilação não começa outra).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::novidades::{self, JeitoDaInstalacao, Novidades};
use super::porta::{JeitoDeAtualizar, VersaoNova};

/// O "erro" de [`rodar_travado`] quando o balcão pediu a máquina de volta.
const INTERROMPIDA: &str = "interrompida: o balcão voltou ao trabalho";

/// Quanto esperar para tentar de novo, sozinho, uma versão que falhou.
pub const ESPERA_DEPOIS_DE_FALHAR: Duration = Duration::from_secs(24 * 3600);
/// Uma trava mais velha que isto é de um instalador que morreu sem apagá-la.
pub const TRAVA_VENCE_EM: Duration = Duration::from_secs(3 * 3600);

/// O instalador que o app baixa e roda — o mesmo da documentação.
pub const INSTALADOR: &str =
    "https://raw.githubusercontent.com/alexkads/VintageLightbox/main/scripts/instalar-vintagelightbox-gpui.cmd";

// ── A decisão ──────────────────────────────────────────────────────────────

/// O que o app faz ao saber das versões.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decisao {
    /// Está em dia (ou não há como saber): silêncio.
    Nada,
    /// Há versão nova. `automatico` diz se a compilação começa sozinha.
    Avisar {
        versao: VersaoNova,
        automatico: bool,
    },
}

/// Lembrança de uma atualização que falhou (`atualizacao.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memoria {
    /// A versão que falhou por último.
    pub falhou: Option<String>,
    /// Quando, em segundos desde 1970.
    pub quando: Option<u64>,
}

/// A regra inteira, sem rede e sem disco — o que [`super::porta`] faz com o
/// que achou.
///
/// - `pacote`: a versão que o `latest.json` tem **para esta plataforma**
///   (`None` se não tem pacote nenhum para ela);
/// - `main`: o `novidades.json` do `main`;
/// - `ocupado`: há um instalador rodando (a trava).
pub fn decidir(
    jeito: JeitoDaInstalacao,
    atual: &str,
    pacote: Option<VersaoNova>,
    main: Option<Novidades>,
    memoria: &Memoria,
    ocupado: bool,
    agora: u64,
) -> Decisao {
    // O MSIX é atualizado pelo Windows. O RPM não: ele segue a ordem do #55.
    if jeito == JeitoDaInstalacao::Msix {
        return Decisao::Nada;
    }
    // Quem desenvolve atualiza por `git pull`: só o pacote, como sempre foi.
    if jeito == JeitoDaInstalacao::Desenvolvimento {
        return match pacote {
            Some(versao) => Decisao::Avisar {
                versao,
                automatico: false,
            },
            None => Decisao::Nada,
        };
    }
    // 🔑 Instalado por pacote e há pacote da versão nova: o caminho assinado.
    if jeito == JeitoDaInstalacao::Pacote {
        if let Some(mut versao) = pacote {
            versao.novidades = novidades::para_o_pacote(&versao.versao, main);
            return Decisao::Avisar {
                versao,
                automatico: false,
            };
        }
    }
    // O resto compila: a instalação compilada sempre, e o pacote que não tem
    // pacote da versão nova.
    let Some(versao) = novidades::aviso_do_main(atual, main) else {
        return Decisao::Nada;
    };
    let falhou_ha_pouco = memoria.falhou.as_deref() == Some(versao.versao.as_str())
        && memoria
            .quando
            .is_some_and(|q| agora.saturating_sub(q) < ESPERA_DEPOIS_DE_FALHAR.as_secs());
    Decisao::Avisar {
        automatico: !ocupado && !falhou_ha_pouco,
        versao,
    }
}

/// 🔎 A decisão em uma frase, para o `procurou` que vai ao servidor: o que
/// o app fez com a procura e **por quê** — em 29/09 o Mac ficou calado sem
/// que ninguém soubesse o motivo.
pub fn motivo(
    atual: &str,
    main: Option<&Novidades>,
    memoria: &Memoria,
    ocupado: bool,
    agora: u64,
    decisao: &Decisao,
) -> String {
    match decisao {
        Decisao::Avisar {
            versao,
            automatico: true,
        } => format!(
            "avisou a {} e a compilação começa sozinha quando o balcão ficar parado",
            versao.versao
        ),
        Decisao::Avisar { versao, .. } => {
            let porque = if ocupado {
                "outra atualização está compilando nesta máquina".to_string()
            } else if memoria.falhou.as_deref() == Some(versao.versao.as_str()) {
                let ha = memoria
                    .quando
                    .map(|q| agora.saturating_sub(q) / 60)
                    .unwrap_or(0);
                format!("esta versão falhou há {ha} min e espera 24 h para tentar sozinha")
            } else {
                "pacote assinado: espera o clique em Atualizar".to_string()
            };
            format!("avisou a {} sem começar sozinha: {porque}", versao.versao)
        }
        Decisao::Nada => match main {
            None => "silêncio: nenhum endereço respondeu".into(),
            Some(n) if !novidades::mais_nova(&n.versao, atual) => {
                format!(
                    "silêncio: a mais nova conhecida ({}) não passa da instalada ({atual})",
                    n.versao
                )
            }
            Some(n) => format!(
                "silêncio com a {} disponível (instalação de desenvolvimento)",
                n.versao
            ),
        },
    }
}

// ── O disco ────────────────────────────────────────────────────────────────

/// `~/.vintagelightbox` — a mesma casa do instalador (`$HOME/.vintagelightbox`
/// e `%USERPROFILE%\.vintagelightbox`).
pub fn casa() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(|h| PathBuf::from(h).join(".vintagelightbox"))
}

pub fn ler_memoria(arquivo: &Path) -> Memoria {
    std::fs::read(arquivo)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_memoria(arquivo: &Path, memoria: &Memoria) {
    if let Some(pai) = arquivo.parent() {
        let _ = std::fs::create_dir_all(pai);
    }
    if let Ok(texto) = serde_json::to_vec_pretty(memoria) {
        let _ = std::fs::write(arquivo, texto);
    }
}

/// Há um instalador rodando? A trava guarda a hora em que começou.
pub fn ocupado(trava: &Path, agora: u64) -> bool {
    std::fs::read_to_string(trava)
        .ok()
        .and_then(|t| t.trim().parse::<u64>().ok())
        .is_some_and(|inicio| agora.saturating_sub(inicio) < TRAVA_VENCE_EM.as_secs())
}

pub fn agora() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ── O instalador ───────────────────────────────────────────────────────────

/// O arquivo baixado é mesmo o instalador inteiro? O começo do bloco do
/// `cmd`, as duas marcas do PowerShell e **o fim do arquivo**: a parte do `sh`
/// é um grupo `{ … }` que termina na linha "Apagar o cache é seguro" e no `}`
/// que o fecha. Um HTML de erro, um arquivo vazio ou cortado em qualquer
/// ponto não passa.
pub fn instalador_inteiro(texto: &str) -> bool {
    let fim = texto.trim_end();
    let ultima_linha = fim
        .strip_suffix('}')
        .map(str::trim_end)
        .and_then(|antes| antes.lines().last());
    texto.starts_with(":<<\"::FIM-DO-CMD\"")
        && texto.contains("\n#==POWERSHELL==")
        && texto.contains("\n#==FIM-POWERSHELL==")
        && ultima_linha.is_some_and(|l| l.contains("Apagar o cache é seguro"))
}

/// Como rodar o instalador neste sistema: `(programa, argumentos)`.
///
/// - Windows: o próprio `.cmd`, pelo `cmd /c` — ele baixa o bloco PowerShell
///   mais novo do `main` e roda. `VLB_SEM_PAUSA=1` tira o `pause` do fim, que
///   prenderia um processo sem janela para sempre.
/// - Linux e macOS: `nice -n 10 sh <arquivo>` — prioridade baixa, para a
///   compilação não disputar o processador com o operador.
pub fn comando(arquivo: &Path) -> (String, Vec<String>) {
    let caminho = arquivo.display().to_string();
    if cfg!(windows) {
        ("cmd".into(), vec!["/c".into(), caminho])
    } else {
        (
            "nice".into(),
            vec!["-n".into(), "10".into(), "sh".into(), caminho],
        )
    }
}

/// Onde o instalador põe o binário — é ele que se confere no fim, e é ele que
/// o "Reabrir agora" abre.
pub fn binario_instalado() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|l| {
            PathBuf::from(l)
                .join("Programs")
                .join("VintageLightbox-GPUI")
                .join("VintageLightbox-GPUI.exe")
        })
    } else if cfg!(target_os = "macos") {
        let app = "VintageLightbox (Zed GPUI).app/Contents/MacOS/ui-gpui";
        let global = PathBuf::from("/Applications").join(app);
        if global.exists() {
            return Some(global);
        }
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications").join(app))
    } else {
        let local = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".local/bin/vintagelightbox-gpui"));
        // 📦 Só o RPM nesta máquina (#55): o app mora em /usr/bin.
        match local {
            Some(l) if !l.exists() && Path::new(BINARIO_DO_RPM).exists() => {
                Some(PathBuf::from(BINARIO_DO_RPM))
            }
            outro => outro,
        }
    }
}

/// A etapa que o instalador anunciou, numa linha do registro: `> texto` no
/// PowerShell e `▸ texto` no `sh`, com ou sem as cores do terminal.
pub fn etapa(linha: &str) -> Option<String> {
    let limpa = sem_cores(linha);
    let limpa = limpa.trim();
    let texto = limpa
        .strip_prefix("▸ ")
        .or_else(|| limpa.strip_prefix("> "))?
        .trim();
    (!texto.is_empty()).then(|| texto.to_string())
}

fn sem_cores(texto: &str) -> String {
    let mut fora = String::with_capacity(texto.len());
    let mut chars = texto.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // `ESC [ … letra`
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        fora.push(c);
    }
    fora
}

/// A saída de `--versao` do binário instalado: a primeira linha, limpa.
pub fn versao_respondida(saida: &[u8]) -> Option<String> {
    let texto = String::from_utf8_lossy(saida);
    let linha = texto.lines().next()?.trim();
    (!linha.is_empty()).then(|| linha.to_string())
}

/// O que a compilação diz à faixa enquanto roda, e no fim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Andamento {
    Etapa(String),
    Instalada(String),
    Falhou(String),
    /// O balcão voltou ao trabalho e a compilação automática foi parada
    /// ([`interromper`]). **Não é falha**: nada foi trocado, e a próxima
    /// tentativa reaproveita o que o `cargo` já compilou em `target-gpui`.
    Interrompida,
}

// ── 🧑‍💼 O balcão em primeiro lugar (dono, 19/out/2026) ─────────────────────
//
// Em 18/10 saíram sete versões, e os dois balcões Windows do Canela passaram o
// dia compilando: das 09:56 às 17:53, cada compilação de 40 min a 2h18, por
// cima da importação e da seleção com o cliente. A funcionária anotou as fotos
// escolhidas num caderno. Em 10/10, com o balcão parado, a mesma compilação
// levava de 18 a 34 min. A prioridade baixa do processo não basta: cada `rustc`
// grande passa de 2 GiB, e é a memória (e o disco) que o balcão perde.
//
// Por isso a compilação **automática** só começa com o balcão parado (a raiz
// decide, `app.rs`) e é **interrompida** quando o trabalho volta — e só nas
// etapas em que parar não estraga nada: baixar o código e compilar. Conferir o
// app novo e trocar o binário vão até o fim.

static PEDIDO_DE_INTERRUPCAO: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Pede à compilação em curso que pare na próxima olhada (meio segundo). Sem
/// compilação, ou numa etapa que não se interrompe, o pedido espera — e é
/// esquecido quando a próxima compilação começa.
pub fn interromper() {
    PEDIDO_DE_INTERRUPCAO.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// As etapas em que parar o instalador não deixa nada pela metade: o código
/// baixado vai para uma pasta à parte, e o `cargo` guarda o que já compilou.
/// Os textos são os do `Diga`/`diga` do instalador (Windows e Unix).
pub fn etapa_interrompivel(etapa: &str) -> bool {
    let etapa = etapa.trim_start();
    etapa.starts_with("baixando o c") || etapa.starts_with("compilando")
}

/// Encerra o instalador **e o que ele abriu** (o PowerShell, o `cargo`, cada
/// `rustc`). Sozinho, matar o primeiro processo deixaria o `cargo` órfão,
/// comendo a máquina do mesmo jeito.
fn encerrar_a_arvore(filho: &mut std::process::Child) {
    let pid = filho.id().to_string();
    if cfg!(windows) {
        let mut taskkill = std::process::Command::new("taskkill");
        taskkill.args(["/T", "/F", "/PID", &pid]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: sem piscar um console no balcão.
            taskkill.creation_flags(0x0800_0000);
        }
        let _ = taskkill.output();
    } else {
        // `desanexar` pôs o instalador num grupo próprio, com o pid dele:
        // o sinal ao grupo alcança o `sh`, o `cargo` e cada `rustc`.
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &format!("-{pid}")])
            .output();
    }
    let _ = filho.kill();
    let _ = filho.wait();
}

/// Baixa o instalador, roda, acompanha o registro e confere o resultado.
/// **Bloqueia** — chamar numa thread própria.
pub fn rodar(versao_esperada: &str, avisar: &dyn Fn(Andamento)) {
    let Some(casa) = casa() else {
        avisar(Andamento::Falhou(
            "não achei a pasta pessoal deste usuário".into(),
        ));
        return;
    };
    let registros = casa.join("registros");
    let _ = std::fs::create_dir_all(&registros);
    let trava = casa.join("atualizando.trava");
    let memoria_arquivo = casa.join("atualizacao.json");
    let _ = std::fs::write(&trava, agora().to_string());
    let registro = registros.join(format!("atualizacao-{}.log", agora()));
    // Um pedido que sobrou de antes (o trabalho voltou sem compilação no ar)
    // não pode parar esta.
    PEDIDO_DE_INTERRUPCAO.store(false, std::sync::atomic::Ordering::SeqCst);

    let desfecho = rodar_travado(versao_esperada, &casa, &registro, avisar);
    let _ = std::fs::remove_file(&trava);
    match desfecho {
        // Parada a pedido: nada de "falhou" na memória, que faria a próxima
        // tentativa sozinha esperar 24 h.
        Err(motivo) if motivo == INTERROMPIDA => avisar(Andamento::Interrompida),
        Ok(instalada) => {
            guardar_memoria(&memoria_arquivo, &Memoria::default());
            avisar(Andamento::Instalada(instalada));
        }
        Err(motivo) => {
            guardar_memoria(
                &memoria_arquivo,
                &Memoria {
                    falhou: Some(versao_esperada.into()),
                    quando: Some(agora()),
                },
            );
            avisar(Andamento::Falhou(format!(
                "{motivo}. O registro está em {}",
                registro.display()
            )));
        }
    }
}

fn rodar_travado(
    versao_esperada: &str,
    casa: &Path,
    registro: &Path,
    avisar: &dyn Fn(Andamento),
) -> Result<String, String> {
    // 📦 #55: no Fedora com o RPM, a ordem do dono — o RPM do R2, o do GitHub
    // (as duas no ajudante) e, só se nenhum servir, o script abaixo.
    if cfg!(target_os = "linux") {
        match tentar_o_rpm(
            Path::new(AJUDANTE_DO_RPM),
            "pkexec",
            versao_esperada,
            registro,
            avisar,
        ) {
            Ok(()) => {
                if let Some(home) = std::env::var_os("HOME") {
                    apontar_para_o_rpm(&PathBuf::from(home), Path::new(BINARIO_DO_RPM));
                }
                return conferir_o_instalado(versao_esperada);
            }
            Err(motivo) => anotar(registro, &format!("RPM: {motivo}; segue pelo script")),
        }
    }
    avisar(Andamento::Etapa("baixando o instalador".into()));
    let texto = cargo_packager_updater::reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .and_then(|c| c.get(INSTALADOR).send())
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map_err(|e| format!("não consegui baixar o instalador ({e})"))?;
    if !instalador_inteiro(&texto) {
        return Err("o instalador baixado veio incompleto".into());
    }
    let arquivo = casa.join("instalar-vintagelightbox-gpui.cmd");
    std::fs::write(&arquivo, &texto)
        .map_err(|e| format!("não consegui guardar o instalador ({e})"))?;

    let saida = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(registro)
        .map_err(|e| format!("não consegui abrir o registro ({e})"))?;
    let erros = saida
        .try_clone()
        .map_err(|e| format!("não consegui abrir o registro ({e})"))?;
    let (programa, argumentos) = comando(&arquivo);
    let mut processo = std::process::Command::new(&programa);
    processo
        .args(&argumentos)
        .env("VLB_SEM_PAUSA", "1")
        .stdin(std::process::Stdio::null())
        .stdout(saida)
        .stderr(erros);
    desanexar(&mut processo);
    let mut filho = processo
        .spawn()
        .map_err(|e| format!("não consegui rodar o instalador ({e})"))?;

    // Acompanha o registro enquanto o instalador roda: cada etapa anunciada
    // vira a frase da faixa.
    let mut lidas = 0usize;
    let mut etapa_atual = String::new();
    let codigo = loop {
        if let Ok(texto) = std::fs::read_to_string(registro) {
            let linhas: Vec<&str> = texto.lines().collect();
            for linha in &linhas[lidas.min(linhas.len())..] {
                if let Some(e) = etapa(linha) {
                    etapa_atual = e.clone();
                    avisar(Andamento::Etapa(e));
                }
            }
            lidas = linhas.len();
        }
        if etapa_interrompivel(&etapa_atual)
            && PEDIDO_DE_INTERRUPCAO.swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            encerrar_a_arvore(&mut filho);
            return Err(INTERROMPIDA.into());
        }
        match filho.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => return Err(format!("perdi o instalador de vista ({e})")),
        }
    };
    if !codigo.success() {
        return Err(format!(
            "o instalador parou ({}); a versão que está aberta continua instalada",
            codigo
        ));
    }

    conferir_o_instalado(versao_esperada)
}

/// 🔑 Só é "instalada" se o binário no lugar responde a versão.
fn conferir_o_instalado(versao_esperada: &str) -> Result<String, String> {
    let binario = binario_instalado().ok_or("não sei onde o instalador põe o app")?;
    let resposta = std::process::Command::new(&binario)
        .arg("--versao")
        .output()
        .map_err(|e| format!("o app instalado não abriu ({e})"))?;
    let instalada =
        versao_respondida(&resposta.stdout).ok_or("o app instalado não respondeu a versão")?;
    if novidades::mais_nova(versao_esperada, &instalada) {
        return Err(format!(
            "o instalador terminou, mas o app instalado é a versão {instalada}, e não a {versao_esperada}"
        ));
    }
    Ok(instalada)
}

// ── 📦 O RPM (#55) ─────────────────────────────────────────────────────────

/// O ajudante que o RPM instala e o polkit libera sem senha para a sessão
/// ativa (`empacotamento/linux/`). Ele tenta o R2 e depois o GitHub.
pub const AJUDANTE_DO_RPM: &str = "/usr/libexec/vintagelightbox/atualizar-rpm";
/// Onde o RPM põe o app.
pub const BINARIO_DO_RPM: &str = "/usr/bin/vintagelightbox-gpui";

/// Uma linha no registro da atualização, para o caminho que não deu certo.
fn anotar(registro: &Path, texto: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(registro)
    {
        let _ = writeln!(f, "{texto}");
    }
}

/// Roda o ajudante do RPM (`programa ajudante versão`, o `pkexec` fora dos
/// testes) e repassa as etapas dele à faixa. `Err` diz por que não serviu —
/// sem o ajudante, sem RPM publicado, sha256 errado, `dnf` recusando — e a
/// atualização segue pelo script.
///
/// ⚠️ Não se interrompe: o `dnf` no meio de uma transação é a única etapa que
/// pode deixar o sistema pela metade, e o download inteiro leva segundos.
fn tentar_o_rpm(
    ajudante: &Path,
    programa: &str,
    versao: &str,
    registro: &Path,
    avisar: &dyn Fn(Andamento),
) -> Result<(), String> {
    if !ajudante.exists() {
        return Err("esta máquina não tem o RPM (sem o ajudante)".into());
    }
    // 🔐 Só pelo pkexec de verdade: se o polkit pediria senha (a sessão não é
    // a ativa da máquina, ou a regra não carregou), uma janela de senha de
    // administrador apareceria no meio do balcão. Pergunta antes, sem
    // interação, e segue pelo script (achado na fedora, 26/11).
    if programa == "pkexec" && !liberado_sem_senha() {
        return Err("o polkit pediria senha nesta sessão".into());
    }
    let saida = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(registro)
        .map_err(|e| format!("não consegui abrir o registro ({e})"))?;
    let erros = saida
        .try_clone()
        .map_err(|e| format!("não consegui abrir o registro ({e})"))?;
    let lidas_antes = std::fs::read_to_string(registro)
        .map(|t| t.lines().count())
        .unwrap_or(0);
    let mut filho = std::process::Command::new(programa)
        .arg(ajudante)
        .arg(versao)
        .stdin(std::process::Stdio::null())
        .stdout(saida)
        .stderr(erros)
        .spawn()
        .map_err(|e| format!("não consegui rodar o ajudante ({e})"))?;
    let mut lidas = lidas_antes;
    loop {
        // O fim primeiro, a leitura depois: o ajudante que sai entre as duas
        // deixaria as últimas etapas sem ler (o teste pegou, 26/11).
        let fim = filho
            .try_wait()
            .map_err(|e| format!("perdi o ajudante de vista ({e})"))?;
        if let Ok(texto) = std::fs::read_to_string(registro) {
            let linhas: Vec<&str> = texto.lines().collect();
            for linha in &linhas[lidas.min(linhas.len())..] {
                if let Some(e) = etapa(linha) {
                    avisar(Andamento::Etapa(e));
                }
            }
            lidas = linhas.len();
        }
        match fim {
            Some(status) if status.success() => return Ok(()),
            Some(status) => {
                return Err(match status.code() {
                    Some(3) => "nenhum RPM desta versão no R2 nem no GitHub".into(),
                    _ => format!("o ajudante do RPM parou ({status})"),
                })
            }
            None => std::thread::sleep(Duration::from_millis(300)),
        }
    }
}

/// O polkit libera o ajudante para este processo sem perguntar nada?
/// (`pkcheck` sem `-u` responde 0 só quando não há o que autenticar.)
fn liberado_sem_senha() -> bool {
    std::process::Command::new("pkcheck")
        .args([
            "--action-id",
            "br.com.recordarfotos.vintagelightbox.atualizar",
            "--process",
            &std::process::id().to_string(),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// 🔗 Depois do RPM, o atalho do script não pode abrir a cópia velha: o
/// `.desktop` de `~/.local` vence o de `/usr` no menu, e aponta para
/// `~/.local/bin`. A cópia compilada vira `.anterior` e o lugar dela passa a
/// ser um atalho para o binário do RPM. Máquina sem nada do script: nada a
/// fazer. (Se depois o script voltar a compilar, ele troca o atalho pelo
/// binário dele, como sempre.)
fn apontar_para_o_rpm(home: &Path, do_rpm: &Path) {
    let bin = home.join(".local/bin/vintagelightbox-gpui");
    let atalho = home.join(".local/share/applications/vintagelightbox-gpui.desktop");
    if std::fs::read_link(&bin).is_ok_and(|alvo| alvo == do_rpm) {
        return;
    }
    let tem_copia = std::fs::symlink_metadata(&bin).is_ok();
    if !tem_copia && !atalho.exists() {
        return;
    }
    if tem_copia {
        let _ = std::fs::rename(&bin, bin.with_extension("anterior"));
    }
    if let Some(pasta) = bin.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    #[cfg(unix)]
    let _ = std::os::unix::fs::symlink(do_rpm, &bin);
}

/// O instalador sobrevive ao app: fechar o VintageLightbox no meio da
/// compilação não a interrompe — a próxima abertura já é a versão nova.
fn desanexar(processo: &mut std::process::Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        processo.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | CREATE_NEW_PROCESS_GROUP
        processo.creation_flags(0x0800_0000 | 0x0000_4000 | 0x0000_0200);
    }
    let _ = processo;
}

/// "Reabrir agora" depois de compilar: abre **o binário instalado** e sai.
///
/// ⚠️ Não é o `current_exe`: no Linux o arquivo foi trocado, e o caminho do
/// processo aberto aponta para o antigo (`… (deleted)`); no macOS quem se abre
/// é o `.app`.
pub fn reabrir_o_instalado() {
    let Some(binario) = binario_instalado() else {
        return;
    };
    #[cfg(target_os = "macos")]
    if let Some(app) = binario.ancestors().nth(3) {
        // `--reabertura`: o novo espera este largar a trava do catálogo
        // (`copia_unica`) em vez de acordá-lo e sair.
        let _ = std::process::Command::new("open")
            .arg("-n")
            .arg(app)
            .args(["--args", crate::copia_unica::ARG_REABERTURA])
            .spawn();
        std::process::exit(0);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = std::process::Command::new(&binario)
            .arg(crate::copia_unica::ARG_REABERTURA)
            .spawn();
        std::process::exit(0);
    }
    #[allow(unreachable_code)]
    let _ = binario;
}

/// Uma versão nova que compila, para a faixa (usado quando o "Tentar de novo"
/// precisa do aviso de volta).
pub fn aviso_de_compilar(versao: &str, novidades: Option<Novidades>) -> VersaoNova {
    VersaoNova {
        versao: versao.into(),
        notas: novidades.as_ref().map(|n| n.titulo.clone()),
        jeito: JeitoDeAtualizar::Compilar,
        novidades,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    // ── 📦 O RPM (#55) ──────────────────────────────────────────────────────

    /// Um ajudante de mentira: um `sh` que anuncia as etapas como o de
    /// verdade e sai com o código pedido.
    fn ajudante(pasta: &Path, codigo: i32) -> PathBuf {
        let arquivo = pasta.join("atualizar-rpm");
        std::fs::write(
            &arquivo,
            format!(
                "echo \"▸ baixando o RPM do Cloudflare R2\"\necho \"versão $1\"\nexit {codigo}\n"
            ),
        )
        .unwrap();
        arquivo
    }

    fn etapas_do_rpm(ajudante: &Path, registro: &Path) -> (Result<(), String>, Vec<String>) {
        let vistas = std::sync::Mutex::new(Vec::new());
        let r = tentar_o_rpm(ajudante, "sh", "0.1.205", registro, &|a| {
            if let Andamento::Etapa(e) = a {
                vistas.lock().unwrap().push(e);
            }
        });
        (r, vistas.into_inner().unwrap())
    }

    #[test]
    fn o_rpm_instalado_dispensa_o_script() {
        let pasta = tempfile::tempdir().unwrap();
        let registro = pasta.path().join("atualizacao.log");
        let (r, etapas) = etapas_do_rpm(&ajudante(pasta.path(), 0), &registro);
        assert_eq!(r, Ok(()));
        assert_eq!(etapas, vec!["baixando o RPM do Cloudflare R2".to_string()]);
        // O ajudante recebeu a versão esperada.
        let texto = std::fs::read_to_string(&registro).unwrap();
        assert!(texto.contains("versão 0.1.205"), "{texto}");
    }

    #[test]
    fn sem_rpm_publicado_ou_sem_ajudante_segue_pelo_script() {
        let pasta = tempfile::tempdir().unwrap();
        let registro = pasta.path().join("atualizacao.log");
        let (r, _) = etapas_do_rpm(&ajudante(pasta.path(), 3), &registro);
        assert_eq!(
            r,
            Err("nenhum RPM desta versão no R2 nem no GitHub".to_string())
        );
        let (r, _) = etapas_do_rpm(&ajudante(pasta.path(), 1), &registro);
        assert!(r.unwrap_err().starts_with("o ajudante do RPM parou"));
        // Máquina sem o RPM: nem roda nada (e nunca pede senha).
        let (r, etapas) = etapas_do_rpm(&pasta.path().join("nao-existe"), &registro);
        assert!(r.unwrap_err().contains("sem o ajudante"));
        assert!(etapas.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn depois_do_rpm_o_atalho_do_script_abre_o_binario_do_rpm() {
        let home = tempfile::tempdir().unwrap();
        let do_rpm = home.path().join("usr-bin-vintagelightbox-gpui");
        std::fs::write(&do_rpm, "rpm").unwrap();
        let bin = home.path().join(".local/bin/vintagelightbox-gpui");

        // Sem nada do script: não cria nada.
        apontar_para_o_rpm(home.path(), &do_rpm);
        assert!(std::fs::symlink_metadata(&bin).is_err());

        // Com a cópia compilada: ela vira .anterior e o lugar aponta para o RPM.
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, "compilado").unwrap();
        apontar_para_o_rpm(home.path(), &do_rpm);
        assert_eq!(std::fs::read_link(&bin).unwrap(), do_rpm);
        assert_eq!(
            std::fs::read_to_string(bin.with_extension("anterior")).unwrap(),
            "compilado"
        );
        // De novo: já aponta, nada muda (o .anterior continua o compilado).
        apontar_para_o_rpm(home.path(), &do_rpm);
        assert_eq!(std::fs::read_link(&bin).unwrap(), do_rpm);
        assert_eq!(
            std::fs::read_to_string(bin.with_extension("anterior")).unwrap(),
            "compilado"
        );
    }

    fn main(versao: &str) -> Option<Novidades> {
        Some(Novidades {
            versao: versao.into(),
            data: None,
            titulo: "Chatbot e Agendamentos".into(),
            importante: true,
            obrigatoria: false,
            novidades: vec!["o chatbot".into()],
            por_que_atualizar: "para não perder cliente".into(),
        })
    }

    fn pacote(versao: &str) -> Option<VersaoNova> {
        Some(VersaoNova {
            versao: versao.into(),
            notas: None,
            jeito: JeitoDeAtualizar::Pacote,
            novidades: None,
        })
    }

    const AGORA: u64 = 1_800_000_000;

    #[test]
    fn msix_nao_inicia_atualizador_proprio() {
        let decisao = decidir(
            JeitoDaInstalacao::Msix,
            "0.1.0",
            pacote("0.2.0"),
            main("0.2.0"),
            &Memoria::default(),
            false,
            AGORA,
        );
        assert!(matches!(decisao, Decisao::Nada));
    }

    /// O RPM (#55) se enxerga como "compilado" e continua recebendo aviso: é
    /// assim que a atualização chega ao ajudante do RPM antes do script.
    #[test]
    fn compilado_do_rpm_continua_avisando() {
        assert!(matches!(
            decidir(
                JeitoDaInstalacao::Compilado,
                "0.1.0",
                pacote("0.2.0"),
                main("0.2.0"),
                &Memoria::default(),
                false,
                AGORA,
            ),
            Decisao::Avisar { .. }
        ));
    }

    /// 🔎 O motivo diz o que o dono precisa ler no painel — o caso de 29/09
    /// (cache do GitHub com a versão velha) inclusive.
    #[test]
    fn o_motivo_explica_cada_decisao() {
        let decide = |main: Option<Novidades>, memoria: &Memoria, ocupado: bool| {
            let d = decidir(
                JeitoDaInstalacao::Compilado,
                "0.1.44",
                None,
                main.clone(),
                memoria,
                ocupado,
                AGORA,
            );
            motivo("0.1.44", main.as_ref(), memoria, ocupado, AGORA, &d)
        };
        assert_eq!(
            decide(main("0.1.44"), &Memoria::default(), false),
            "silêncio: a mais nova conhecida (0.1.44) não passa da instalada (0.1.44)"
        );
        assert_eq!(
            decide(None, &Memoria::default(), false),
            "silêncio: nenhum endereço respondeu"
        );
        assert_eq!(
            decide(main("0.1.45"), &Memoria::default(), false),
            "avisou a 0.1.45 e a compilação começa sozinha quando o balcão ficar parado"
        );
        let falhou = Memoria {
            falhou: Some("0.1.45".into()),
            quando: Some(AGORA - 600),
        };
        assert_eq!(
            decide(main("0.1.45"), &falhou, false),
            "avisou a 0.1.45 sem começar sozinha: esta versão falhou há 10 min e espera 24 h para tentar sozinha"
        );
        assert!(decide(main("0.1.45"), &Memoria::default(), true)
            .contains("outra atualização está compilando"));
    }

    #[test]
    fn a_instalacao_compilada_compila_sozinha_a_versao_do_main() {
        let d = decidir(
            JeitoDaInstalacao::Compilado,
            "0.1.12",
            pacote("0.1.13"),
            main("0.1.13"),
            &Memoria::default(),
            false,
            AGORA,
        );
        let Decisao::Avisar { versao, automatico } = d else {
            panic!("devia avisar")
        };
        assert!(automatico, "tudo automático");
        assert_eq!(
            versao.jeito,
            JeitoDeAtualizar::Compilar,
            "compilada nunca recebe pacote"
        );
        assert_eq!(versao.versao, "0.1.13");
        assert!(versao.novidades.unwrap().importante);
    }

    #[test]
    fn em_dia_nao_avisa() {
        for jeito in [JeitoDaInstalacao::Compilado, JeitoDaInstalacao::Pacote] {
            assert_eq!(
                decidir(
                    jeito,
                    "0.1.13",
                    None,
                    main("0.1.13"),
                    &Memoria::default(),
                    false,
                    AGORA
                ),
                Decisao::Nada
            );
        }
        assert_eq!(
            decidir(
                JeitoDaInstalacao::Compilado,
                "0.1.12",
                None,
                None,
                &Memoria::default(),
                false,
                AGORA
            ),
            Decisao::Nada,
            "sem o arquivo do main não há o que dizer"
        );
    }

    #[test]
    fn o_pacote_usa_o_pacote_quando_ha_e_compila_quando_nao_ha() {
        let com_pacote = decidir(
            JeitoDaInstalacao::Pacote,
            "0.1.12",
            pacote("0.1.13"),
            main("0.1.13"),
            &Memoria::default(),
            false,
            AGORA,
        );
        let Decisao::Avisar { versao, automatico } = com_pacote else {
            panic!()
        };
        assert_eq!(versao.jeito, JeitoDeAtualizar::Pacote);
        assert!(!automatico, "o pacote instala no clique");
        assert!(
            versao.novidades.is_some(),
            "as novidades da mesma versão vão junto"
        );

        let sem_pacote = decidir(
            JeitoDaInstalacao::Pacote,
            "0.1.12",
            None,
            main("0.1.13"),
            &Memoria::default(),
            false,
            AGORA,
        );
        let Decisao::Avisar { versao, automatico } = sem_pacote else {
            panic!("sem pacote, o main ainda avisa")
        };
        assert_eq!(versao.jeito, JeitoDeAtualizar::Compilar);
        assert!(automatico);
    }

    #[test]
    fn a_falha_recente_nao_tenta_de_novo_sozinha_mas_avisa() {
        let memoria = Memoria {
            falhou: Some("0.1.13".into()),
            quando: Some(AGORA - 3600),
        };
        let Decisao::Avisar { automatico, .. } = decidir(
            JeitoDaInstalacao::Compilado,
            "0.1.12",
            None,
            main("0.1.13"),
            &memoria,
            false,
            AGORA,
        ) else {
            panic!()
        };
        assert!(!automatico, "falhou há uma hora: espera o botão");

        let ontem = Memoria {
            falhou: Some("0.1.13".into()),
            quando: Some(AGORA - 25 * 3600),
        };
        let Decisao::Avisar { automatico, .. } = decidir(
            JeitoDaInstalacao::Compilado,
            "0.1.12",
            None,
            main("0.1.13"),
            &ontem,
            false,
            AGORA,
        ) else {
            panic!()
        };
        assert!(automatico, "passadas 24 h, tenta de novo");

        let outra = Memoria {
            falhou: Some("0.1.13".into()),
            quando: Some(AGORA),
        };
        let Decisao::Avisar { automatico, .. } = decidir(
            JeitoDaInstalacao::Compilado,
            "0.1.12",
            None,
            main("0.1.14"),
            &outra,
            false,
            AGORA,
        ) else {
            panic!()
        };
        assert!(automatico, "a falha de uma versão não segura a seguinte");
    }

    #[test]
    fn com_um_instalador_rodando_nao_comeca_outro() {
        let Decisao::Avisar { automatico, .. } = decidir(
            JeitoDaInstalacao::Compilado,
            "0.1.12",
            None,
            main("0.1.13"),
            &Memoria::default(),
            true,
            AGORA,
        ) else {
            panic!()
        };
        assert!(!automatico);
    }

    #[test]
    fn quem_desenvolve_so_ve_o_pacote() {
        assert_eq!(
            decidir(
                JeitoDaInstalacao::Desenvolvimento,
                "0.1.12",
                None,
                main("0.1.13"),
                &Memoria::default(),
                false,
                AGORA
            ),
            Decisao::Nada,
            "desenvolvimento não compila por cima de si"
        );
        let Decisao::Avisar { automatico, .. } = decidir(
            JeitoDaInstalacao::Desenvolvimento,
            "0.1.12",
            pacote("0.1.13"),
            None,
            &Memoria::default(),
            false,
            AGORA,
        ) else {
            panic!()
        };
        assert!(!automatico);
    }

    #[test]
    fn a_memoria_e_a_trava_no_disco() {
        let dir = tempfile::tempdir().unwrap();
        let arquivo = dir.path().join("sub/atualizacao.json");
        assert_eq!(ler_memoria(&arquivo), Memoria::default());
        let m = Memoria {
            falhou: Some("0.1.13".into()),
            quando: Some(AGORA),
        };
        guardar_memoria(&arquivo, &m);
        assert_eq!(ler_memoria(&arquivo), m);
        std::fs::write(&arquivo, b"{torto").unwrap();
        assert_eq!(ler_memoria(&arquivo), Memoria::default());

        let trava = dir.path().join("atualizando.trava");
        assert!(!ocupado(&trava, AGORA), "sem trava, livre");
        std::fs::write(&trava, (AGORA - 60).to_string()).unwrap();
        assert!(ocupado(&trava, AGORA));
        std::fs::write(&trava, (AGORA - 4 * 3600).to_string()).unwrap();
        assert!(!ocupado(&trava, AGORA), "trava velha é de instalador morto");
        std::fs::write(&trava, "lixo").unwrap();
        assert!(!ocupado(&trava, AGORA));
    }

    #[test]
    fn so_o_instalador_inteiro_passa() {
        let real = include_str!("../../../../scripts/instalar-vintagelightbox-gpui.cmd");
        assert!(instalador_inteiro(real), "o instalador do repositório");
        assert!(!instalador_inteiro(""));
        assert!(!instalador_inteiro("<html>404</html>"));
        // Cortado em qualquer ponto — no meio, e a um passo do fim.
        for corte in [real.len() / 2, real.len() * 9 / 10, real.len() - 3] {
            let corte = (0..=corte)
                .rev()
                .find(|i| real.is_char_boundary(*i))
                .unwrap();
            assert!(!instalador_inteiro(&real[..corte]), "cortado em {corte}");
        }
    }

    #[test]
    fn o_comando_de_cada_sistema() {
        let (programa, args) = comando(Path::new("/tmp/x.cmd"));
        if cfg!(windows) {
            assert_eq!(programa, "cmd");
            assert_eq!(args, ["/c", "/tmp/x.cmd"]);
        } else {
            assert_eq!(programa, "nice", "prioridade baixa");
            assert_eq!(args, ["-n", "10", "sh", "/tmp/x.cmd"]);
        }
    }

    #[test]
    fn as_etapas_do_instalador_viram_frase() {
        assert_eq!(
            etapa("\u{1b}[1;36m▸ compilando\u{1b}[0m").as_deref(),
            Some("compilando")
        );
        assert_eq!(
            etapa("> instalando em C:\\x").as_deref(),
            Some("instalando em C:\\x")
        );
        assert_eq!(etapa("   Compiling gpui v0.2.2"), None);
        assert_eq!(etapa("▸ "), None);
        assert_eq!(versao_respondida(b"0.1.13\n").as_deref(), Some("0.1.13"));
        assert_eq!(versao_respondida(b"  \n"), None);
    }

    #[test]
    fn o_binario_instalado_fica_onde_o_instalador_poe() {
        let caminho = binario_instalado()
            .expect("há casa neste sistema")
            .display()
            .to_string();
        if cfg!(windows) {
            assert!(caminho.ends_with("VintageLightbox-GPUI\\VintageLightbox-GPUI.exe"));
        } else if cfg!(target_os = "macos") {
            assert!(caminho.ends_with("VintageLightbox (Zed GPUI).app/Contents/MacOS/ui-gpui"));
        } else {
            assert!(caminho.ends_with(".local/bin/vintagelightbox-gpui"));
        }
    }

    /// 🧑‍💼 Parar só onde nada fica pela metade: baixar o código e compilar.
    /// Os textos são os do instalador, com e sem acento (o PowerShell escreve
    /// sem).
    #[test]
    fn so_baixar_o_codigo_e_compilar_se_interrompem() {
        for etapa in [
            "baixando o código de main",
            "baixando o codigo de 0.1.172",
            "compilando (15 a 40 minutos na primeira vez)",
        ] {
            assert!(etapa_interrompivel(etapa), "{etapa}");
        }
        for etapa in [
            "",
            "conferindo o que esta máquina tem",
            "conferindo o app novo",
            "montando VintageLightbox.app",
            "instalando em /Applications",
        ] {
            assert!(!etapa_interrompivel(etapa), "{etapa}");
        }
    }

    /// 🧑‍💼 Parar o instalador para também o que ele abriu: sozinho, o
    /// primeiro processo morreria e o `cargo` seguiria comendo a máquina.
    #[cfg(unix)]
    #[test]
    fn interromper_encerra_o_instalador_e_os_filhos_dele() {
        let pasta = tempfile::tempdir().unwrap();
        let marca = pasta.path().join("filho.pid");
        let mut processo = std::process::Command::new("sh");
        processo.args([
            "-c",
            &format!("sleep 60 & echo $! > '{}'; wait", marca.display()),
        ]);
        desanexar(&mut processo);
        let mut filho = processo.spawn().unwrap();
        let mut neto = None;
        for _ in 0..100 {
            if let Some(pid) = std::fs::read_to_string(&marca)
                .ok()
                .and_then(|t| t.trim().parse::<u32>().ok())
            {
                neto = Some(pid);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let neto = neto.expect("o sh não abriu o filho");

        encerrar_a_arvore(&mut filho);

        let vivo = |pid: u32| {
            std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .status()
                .is_ok_and(|s| s.success())
        };
        let mut ainda = vivo(neto);
        for _ in 0..50 {
            if !ainda {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            ainda = vivo(neto);
        }
        assert!(!ainda, "o neto ({neto}) sobreviveu ao instalador");
    }
}
