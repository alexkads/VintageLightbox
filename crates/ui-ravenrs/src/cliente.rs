//! 🖥️ **A tela do cliente** (#90, fase 1B, parte 1): a foto grande, ou a grade numerada,
//! no monitor virado para o cliente — o que o app de sempre faz em
//! `crates/ui-gpui/src/cliente.rs` e `crates/ui-gpui/src/app/monitor_do_cliente.rs`.
//!
//! | Peça | Componente / história |
//! |---|---|
//! | Em qual monitor (`MonitorDoCliente`) | `Dialog`, `CardView` com um `Card` por monitor, `Badge`, `Kbd`, `Button` Primary |
//! | A janela | `ChildWindow::full_screen` no monitor escolhido (`ChildWindow/Fullscreen`) |
//! | Foto única (`TelaDoCliente`) | `Image` Contain sobre o `Scrim`, `Text` Headline, `Rating` só leitura, `Badge` Warning "Escolhida" |
//! | Grade (`TelaDoClienteGrade`) | `Grid` de `Image` Contain com o número em `Text` Display, `Rating`, `Badge` Warning e a borda da foto em foco |
//! | Atalhos | `Text` Caption + `Kbd`, num fundo do `Scrim` |
//!
//! # A foto não tem marca d'água
//!
//! Como no app de sempre (`ParaRevelar`): a imagem é a **cópia de trabalho** do site
//! (`GET /pos-venda/fotos/{id}/copia-de-trabalho`), sem a marca da galeria, revelada aqui
//! com os ajustes e o corte que o site guardou — pelo mesmo shader da tela e da exportação
//! (`ImageExporterImpl::renderizar_bytes`). A revelação local (máscaras) mora no catálogo
//! da máquina, e não no site: a foto do site sai sem ela até a fase 3.
//!
//! # O número é o do balconista
//!
//! A grade numera pela posição na sessão inteira (`biblioteca_core::grade_do_cliente`): a
//! rejeitada e a apagada ficam de fora e o número delas fica vago. A foto única diz a
//! posição no recorte, como o rodapé do operador.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use biblioteca_core::grade_do_cliente as conta;
use domain::value_objects::{CropSettings, PerspectivaGuiada};
use infrastructure::gpu_adjustments::{Ajustes, ParametrosLocais};
use ravenrs::prelude::*;

/// O maior lado da foto revelada: o de um monitor 2560 × 1440. Mais que isso só pesa na
/// memória, e o cliente não vê.
pub const MAIOR_LADO: u32 = 2560;
/// O arquivo do app de sempre com o modo da tela (`Lembranca` do `ui-gpui`): a Beta lê e
/// grava só `grade` e `por_linha`, e deixa o resto como está.
pub const ARQUIVO_DO_MODO: &str = "tela-do-cliente.json";
/// O monitor que a Beta escolheu por último. Arquivo próprio: o id do RavenRS (`ScreenId`)
/// não é o `uuid` que o app de sempre guarda, e um não pode apagar o do outro.
pub const ARQUIVO_DO_MONITOR: &str = "tela-do-cliente-beta.json";
/// O que a janela diz quando a cópia de trabalho não veio.
pub const SEM_A_FOTO: &str = "A foto não chegou do site. Confira a internet do balcão.";

// ── A revelação do site ─────────────────────────────────────────────────────────────

/// Os ajustes e o enquadramento como o site os grava (um objeto só, por nome, o corte
/// com prefixo `corte_`), de volta para o motor.
///
/// 🔑 **É o `de_json` do app de sempre** (`ui-gpui/src/revelacao/persistencia.rs`), com
/// o enquadramento já como `CropSettings` (o `para_crop_settings` de lá). Campo ausente
/// ou que não é número finito fica no neutro; nome desconhecido é ignorado. A receita
/// antiga do P&B do darktable passa pela mesma migração (`use_cases::presets`).
pub fn revelacao_do_site(json: &serde_json::Value) -> (Ajustes, CropSettings) {
    let migrado;
    let json = match json.as_object() {
        Some(receita) if use_cases::presets::receita_a_migrar(receita) => {
            let mut receita = receita.clone();
            use_cases::presets::migrar_do_darktable(&mut receita);
            migrado = serde_json::Value::Object(receita);
            &migrado
        }
        _ => json,
    };
    let numero = |chave: &str| {
        json.get(chave)
            .and_then(serde_json::Value::as_f64)
            .filter(|v| v.is_finite())
            .map(|v| v as f32)
    };
    let mut vetor = Ajustes::default().como_vetor();
    for (posicao, nome) in Ajustes::NOMES.iter().enumerate() {
        if let Some(valor) = numero(nome) {
            vetor[posicao] = valor;
        }
    }
    let ajustes = Ajustes::de_vetor(&vetor).unwrap_or_default();
    let perspectiva = PerspectivaGuiada::de_json(json);
    let corte = CropSettings::new(
        numero("corte_x").unwrap_or(0.0),
        numero("corte_y").unwrap_or(0.0),
        numero("corte_largura").unwrap_or(1.0),
        numero("corte_altura").unwrap_or(1.0),
        numero("corte_giro90").map_or(0, |v| v.round() as i32),
        numero("corte_angulo").unwrap_or(0.0),
        numero("corte_espelho_h") == Some(1.0),
        numero("corte_espelho_v") == Some(1.0),
    )
    .with_perspectiva(perspectiva)
    .with_restringir(domain::value_objects::perspectiva::restringir_de_json(json));
    (ajustes, corte)
}

/// Revela a cópia de trabalho para a tela. Bloqueia: quem chama é a thread da tela do
/// cliente, nunca a janela.
pub trait Revelador: Send + Sync {
    fn revelar(
        &self,
        bytes: &[u8],
        ajustes: Option<&serde_json::Value>,
    ) -> Result<ImageData, String>;
}

/// O revelador de verdade: o motor da exportação, aberto uma vez.
#[derive(Default)]
pub struct ReveladorDoMotor {
    exportador: infrastructure::ImageExporterImpl,
}

impl Revelador for ReveladorDoMotor {
    fn revelar(
        &self,
        bytes: &[u8],
        ajustes: Option<&serde_json::Value>,
    ) -> Result<ImageData, String> {
        let revelada = match ajustes {
            Some(json) => {
                let (ajustes, corte) = revelacao_do_site(json);
                match self.exportador.renderizar_bytes(
                    bytes,
                    &ajustes,
                    &corte,
                    &ParametrosLocais::default(),
                    92,
                ) {
                    Ok(jpeg) => image::load_from_memory(&jpeg).map_err(|e| e.to_string())?,
                    // Sem GPU (ou o motor recusou): a cópia sem revelar, que ainda é sem
                    // marca — melhor que a janela preta.
                    Err(erro) => {
                        tracing::warn!(%erro, "tela do cliente: a revelação falhou, vai a cópia");
                        image::load_from_memory(bytes).map_err(|e| e.to_string())?
                    }
                }
            }
            None => image::load_from_memory(bytes).map_err(|e| e.to_string())?,
        };
        para_a_tela(revelada)
    }
}

/// A imagem no tamanho da tela, em pixels para o `Image`.
fn para_a_tela(imagem: image::DynamicImage) -> Result<ImageData, String> {
    let imagem = if imagem.width().max(imagem.height()) > MAIOR_LADO {
        imagem.resize(
            MAIOR_LADO,
            MAIOR_LADO,
            image::imageops::FilterType::Triangle,
        )
    } else {
        imagem
    };
    let rgba = imagem.to_rgba8();
    ImageData::from_rgba8(rgba.width(), rgba.height(), rgba.into_raw())
        .ok_or_else(|| "a imagem revelada veio vazia".to_owned())
}

/// O que a janela sabe de uma foto: pronta, a caminho ou que não veio.
#[derive(Clone, Debug)]
pub enum Revelada {
    Pronta(ImageData),
    Falhou(String),
}

/// O pedido de uma foto à thread: o id do site, a chave do que se revela (a mesma foto
/// com outra revelação é outro pedido) e os ajustes.
struct Pedido {
    id: String,
    chave: String,
    ajustes: Option<serde_json::Value>,
}

/// A chave de uma revelação: o id e os ajustes. A foto revelada de novo no site volta a
/// ser pedida; a mesma, não.
fn chave_da(id: &str, ajustes: Option<&serde_json::Value>) -> String {
    match ajustes {
        Some(json) => format!("{id}#{json}"),
        None => id.to_owned(),
    }
}

// ── O que se lembra entre aberturas ─────────────────────────────────────────────────

/// O modo da tela, lido do arquivo do app de sempre: grade e fotos por linha.
pub fn ler_o_modo(pasta: &Path) -> (bool, usize) {
    let json: serde_json::Value = std::fs::read_to_string(pasta.join(ARQUIVO_DO_MODO))
        .ok()
        .and_then(|texto| serde_json::from_str(&texto).ok())
        .unwrap_or_default();
    let grade = json
        .get("grade")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let por_linha = json
        .get("por_linha")
        .and_then(serde_json::Value::as_u64)
        .map_or(conta::POR_LINHA_PADRAO, |n| {
            conta::por_linha_valido(n as usize)
        });
    (grade, por_linha)
}

/// Grava a grade no arquivo do app de sempre sem mexer no que é dele (monitor, janela).
pub fn gravar_o_modo(pasta: &Path, grade: bool) {
    let caminho = pasta.join(ARQUIVO_DO_MODO);
    let mut json: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&caminho)
        .ok()
        .and_then(|texto| serde_json::from_str(&texto).ok())
        .unwrap_or_default();
    if grade {
        json.insert("grade".into(), true.into());
    } else {
        // O app de sempre não grava `false` (`skip_serializing_if`): some, como lá.
        json.remove("grade");
    }
    if let Ok(texto) = serde_json::to_string_pretty(&json) {
        let _ = std::fs::write(caminho, texto);
    }
}

/// O monitor da última vez, pelo id do RavenRS.
pub fn ler_o_monitor(pasta: &Path) -> Option<ScreenId> {
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(pasta.join(ARQUIVO_DO_MONITOR)).ok()?)
            .ok()?;
    json.get("monitor")
        .and_then(serde_json::Value::as_str)
        .map(ScreenId::new)
}

pub fn gravar_o_monitor(pasta: &Path, monitor: &ScreenId) {
    let json = serde_json::json!({ "monitor": monitor.as_str() });
    let _ = std::fs::write(pasta.join(ARQUIVO_DO_MONITOR), json.to_string());
}

// ── Qual monitor ────────────────────────────────────────────────────────────────────

/// O monitor que a pergunta traz marcado: o da última vez, se está ligado; senão o
/// primeiro que não é o do app; senão o primeiro. O `monitor_sugerido` do app de sempre.
pub fn monitor_sugerido(
    monitores: &[ScreenInfo],
    lembrado: Option<&ScreenId>,
    do_app: Option<&ScreenId>,
) -> Option<ScreenId> {
    if let Some(lembrado) = lembrado
        && monitores.iter().any(|m| &m.id == lembrado)
    {
        return Some(lembrado.clone());
    }
    monitores
        .iter()
        .find(|m| Some(&m.id) != do_app)
        .or_else(|| monitores.first())
        .map(|m| m.id.clone())
}

/// Perguntar só faz sentido com dois monitores ou mais; com um, a janela abre direto.
pub fn precisa_perguntar(monitores: &[ScreenInfo]) -> bool {
    monitores.len() > 1
}

// ── O estado ────────────────────────────────────────────────────────────────────────

/// Uma foto como a janela a mostra.
#[derive(Clone, Debug)]
pub struct FotoNaTela {
    pub id: String,
    pub arquivo: String,
    /// O número da grade: a posição na sessão inteira, mais um.
    pub numero: usize,
    pub nota: u8,
    /// Levada no balcão: o cliente já disse que leva esta.
    pub escolhida: bool,
    pub ajustes: Option<serde_json::Value>,
    /// A miniatura que a sessão já baixou (a grade usa esta).
    pub miniatura: Option<ImageData>,
}

/// O que a sessão manda desenhar: as fotos que o cliente vê, a em foco e "n / total".
#[derive(Clone, Debug, Default)]
pub struct Quadro {
    pub fotos: Vec<FotoNaTela>,
    /// O índice, em `fotos`, da foto em foco do operador.
    pub foco: Option<usize>,
    /// A posição da foto em foco no recorte e o tamanho do recorte (o rodapé do operador).
    pub posicao: Option<(usize, usize)>,
    /// 📸 O QR do bot no canto (#94) — `None` quando o balconista o desligou.
    pub convite: Option<crate::bot::ConviteNaTela>,
}

/// O estado da tela do cliente de uma sessão. Mora na sessão; a janela e o diálogo leem.
#[derive(Clone)]
pub struct TelaDoCliente {
    /// A janela está aberta.
    pub aberta: State<bool>,
    /// A pergunta "Em qual monitor" está na tela.
    pub escolhendo: State<bool>,
    /// O monitor marcado na pergunta.
    pub marcado: State<Option<ScreenId>>,
    /// O monitor onde a janela está, e se ela o ocupa (tela cheia) ou fica em janela.
    pub monitor: State<Option<ScreenId>>,
    pub cheia: State<bool>,
    /// `I`: o nome do arquivo no rodapé da foto única.
    pub nome: State<bool>,
    /// A grade numerada no lugar da foto em foco.
    pub grade: State<bool>,
    pub por_linha: usize,
    pasta: PathBuf,
    reveladas: Arc<Mutex<HashMap<String, Revelada>>>,
    pedidas: Arc<Mutex<HashSet<String>>>,
    pedir: Sender<Pedido>,
}

impl std::fmt::Debug for TelaDoCliente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelaDoCliente")
            .field("aberta", &self.aberta.get())
            .finish_non_exhaustive()
    }
}

/// O caminho até a cópia de trabalho de uma foto do site. Bloqueia.
pub type BuscarCopia = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

impl TelaDoCliente {
    /// O estado, com a thread que baixa e revela ligada. `pasta` é a do catálogo, onde
    /// moram os dois arquivos do modo e do monitor.
    pub fn novo(
        pasta: PathBuf,
        copia: BuscarCopia,
        revelador: Arc<dyn Revelador>,
        acordar: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (grade, por_linha) = ler_o_modo(&pasta);
        let (pedir, fila) = channel::<Pedido>();
        let tela = Self {
            aberta: State::new(false),
            escolhendo: State::new(false),
            marcado: State::new(None),
            monitor: State::new(None),
            cheia: State::new(true),
            nome: State::new(false),
            grade: State::new(grade),
            por_linha,
            pasta,
            reveladas: Arc::default(),
            pedidas: Arc::default(),
            pedir,
        };
        let (reveladas, pedidas) = (tela.reveladas.clone(), tela.pedidas.clone());
        std::thread::spawn(move || {
            revelar_na_fila(&fila, &copia, &*revelador, &reveladas, &pedidas, &*acordar)
        });
        tela
    }

    /// A foto revelada (ou o motivo de não ter vindo); `None` enquanto chega. Pede na
    /// primeira vez, e a mesma revelação nunca vai duas vezes ao site.
    pub fn revelada(&self, foto: &FotoNaTela) -> Option<Revelada> {
        let chave = chave_da(&foto.id, foto.ajustes.as_ref());
        if let Some(pronta) = self.reveladas.lock().ok()?.get(&chave).cloned() {
            return Some(pronta);
        }
        if let Ok(mut pedidas) = self.pedidas.lock()
            && pedidas.insert(chave.clone())
        {
            let _ = self.pedir.send(Pedido {
                id: foto.id.clone(),
                chave,
                ajustes: foto.ajustes.clone(),
            });
        }
        None
    }

    /// O botão "Tela do cliente": fecha a aberta; com dois monitores ou mais pergunta
    /// qual; com um, abre direto em janela.
    pub fn alternar(&self, monitores: &[ScreenInfo], do_app: Option<&ScreenId>) {
        if self.aberta.get() {
            self.fechar();
            return;
        }
        if precisa_perguntar(monitores) {
            let lembrado = ler_o_monitor(&self.pasta);
            self.marcado
                .set(monitor_sugerido(monitores, lembrado.as_ref(), do_app));
            self.cheia.set(true);
            self.escolhendo.set(true);
        } else {
            self.monitor.set(monitores.first().map(|m| m.id.clone()));
            // Com um monitor só, ocupar a tela tiraria o app de vista: abre em janela.
            self.cheia.set(false);
            self.aberta.set(true);
        }
    }

    /// `Enter` ou "Abrir em …": abre no marcado e lembra dele.
    pub fn confirmar(&self) {
        let Some(monitor) = self.marcado.get() else {
            return;
        };
        gravar_o_monitor(&self.pasta, &monitor);
        self.monitor.set(Some(monitor));
        self.escolhendo.set(false);
        self.aberta.set(true);
    }

    /// `1`–`4`: escolhe e abre, da esquerda para a direita.
    pub fn escolher_e_abrir(&self, monitores: &[ScreenInfo], indice: usize) {
        if let Some(monitor) = monitores.get(indice) {
            self.marcado.set(Some(monitor.id.clone()));
            self.confirmar();
        }
    }

    pub fn cancelar(&self) {
        self.escolhendo.set(false);
    }

    pub fn fechar(&self) {
        self.escolhendo.set(false);
        self.aberta.set(false);
    }

    /// `F` ou `⇧⌘F`: tela cheia ou janela.
    pub fn alternar_tela_cheia(&self) {
        self.cheia.set(!self.cheia.get());
    }

    /// "Uma foto" ou "Grade", lembrado no arquivo do app de sempre.
    pub fn mudar_o_modo(&self, grade: bool) {
        self.grade.set(grade);
        gravar_o_modo(&self.pasta, grade);
    }

    /// 🧪 Uma foto já revelada (captura e testes).
    #[cfg(test)]
    pub fn com_revelada(&self, foto: &FotoNaTela, dados: ImageData) {
        if let Ok(mut r) = self.reveladas.lock() {
            r.insert(
                chave_da(&foto.id, foto.ajustes.as_ref()),
                Revelada::Pronta(dados),
            );
        }
    }
}

/// A thread da tela do cliente: baixa a cópia e revela, sempre o pedido **mais novo**.
///
/// 🚨 O operador anda pelas fotos mais rápido que o site responde. A fila inteira
/// atenderia a foto de dez fotos atrás enquanto a da tela espera (o defeito de
/// 22/09/2026 no app de sempre, `resolucao_cheia.rs`): os pedidos que ficaram para trás
/// saem da lista de pedidas e voltam a ser pedidos se a tela os mostrar de novo.
fn revelar_na_fila(
    fila: &Receiver<Pedido>,
    copia: &BuscarCopia,
    revelador: &dyn Revelador,
    reveladas: &Mutex<HashMap<String, Revelada>>,
    pedidas: &Mutex<HashSet<String>>,
    acordar: &(dyn Fn() + Send + Sync),
) {
    while let Ok(mut pedido) = fila.recv() {
        while let Ok(mais_novo) = fila.try_recv() {
            if let Ok(mut p) = pedidas.lock() {
                p.remove(&pedido.chave);
            }
            pedido = mais_novo;
        }
        let resultado =
            copia(&pedido.id).and_then(|bytes| revelador.revelar(&bytes, pedido.ajustes.as_ref()));
        let falhou = resultado.is_err();
        let revelada = match resultado {
            Ok(dados) => Revelada::Pronta(dados),
            Err(erro) => {
                tracing::warn!(%erro, foto = %pedido.id, "tela do cliente: a foto não veio");
                Revelada::Falhou(SEM_A_FOTO.to_owned())
            }
        };
        if let Ok(mut r) = reveladas.lock() {
            r.insert(pedido.chave.clone(), revelada);
        }
        // Sai das pedidas só depois do "Falhou" gravado: antes, o desenho do meio não achava
        // nem a resposta nem o pedido e baixava a mesma foto outra vez.
        // A próxima vez que a tela a mostrar sem o "Falhou", tenta de novo.
        if falhou && let Ok(mut p) = pedidas.lock() {
            p.remove(&pedido.chave);
        }
        acordar();
    }
}

// ── A pergunta ──────────────────────────────────────────────────────────────────────

/// "Em qual monitor abrir a tela do cliente?" (prancheta `MonitorDoCliente`).
pub struct PerguntaDoMonitor(pub TelaDoCliente);

impl View for PerguntaDoMonitor {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        let tela = self.0.clone();
        if !tela.escolhendo.get() {
            return cx.empty();
        }
        let janelas = cx.windows();
        let monitores = em_ordem(janelas.screen_info());
        let do_app = janelas.screen_of(janelas.current()).map(|m| m.id);
        teclas_da_pergunta(cx, &tela, &monitores);

        let marcado = tela.marcado.get();
        let rotulo_do_marcado = marcado
            .as_ref()
            .and_then(|id| monitores.iter().find(|m| &m.id == id))
            .map(ScreenInfo::label);
        let selecao = {
            let (lidos, escolhidos, lendo, marcado) = (
                monitores.clone(),
                monitores.clone(),
                tela.marcado.clone(),
                tela.marcado.clone(),
            );
            Binding::new(
                move || {
                    lendo
                        .get()
                        .and_then(|id| lidos.iter().position(|m| m.id == id))
                        .into_iter()
                        .collect()
                },
                move |escolha: std::collections::BTreeSet<usize>| {
                    if let Some(i) = escolha.into_iter().next() {
                        marcado.set(escolhidos.get(i).map(|m| m.id.clone()));
                    }
                },
            )
        };
        let cartoes = {
            let (desenhados, do_app) = (monitores.clone(), do_app.clone());
            CardView::new(monitores.len(), move |i| -> AnyView {
                cartao_do_monitor(i, &desenhados[i], do_app.as_ref())
            })
            .card_width(268.0)
            .card_height(92.0)
            .height(108.0)
            .selection_mode(SelectionMode::Single)
            .selection(selecao)
            .on_open({
                let tela = tela.clone();
                let monitores = monitores.clone();
                move |i| tela.escolher_e_abrir(&monitores, i)
            })
            .card_name({
                let monitores = monitores.clone();
                move |i| monitores[i].label()
            })
            .label("Monitores")
        };
        let mut atalhos: Vec<AnyView> = Vec::new();
        for (teclas, texto) in [
            (&["1"][..], "–"),
            (&["4"][..], "escolhem ·"),
            (&["F"][..], "tela cheia ou janela ·"),
            (&["Esc"][..], "cancela"),
        ] {
            for tecla in teclas {
                atalhos.push(Box::new(Kbd::new(*tecla)));
            }
            atalhos.push(Box::new(legenda(texto)));
        }
        let (cancelar, abrir) = (tela.clone(), tela.clone());
        let rodape = HStack::new((
            Spacer::new(),
            Button::new("Cancelar")
                .style(ButtonStyle::Secondary)
                .on_click(move || cancelar.cancelar()),
            Button::new(match &rotulo_do_marcado {
                Some(rotulo) => format!("Abrir em {}", nome_curto(rotulo)),
                None => "Abrir".to_owned(),
            })
            .shortcut("Enter")
            .disabled(rotulo_do_marcado.is_none())
            .on_click(move || abrir.confirmar()),
        ))
        .spacing(8.0)
        .align(Align::Center);
        let aberto = {
            let (lendo, fechando) = (tela.escolhendo.clone(), tela.clone());
            Binding::new(
                move || lendo.get(),
                move |abrir: bool| {
                    if !abrir {
                        fechando.cancelar();
                    }
                },
            )
        };
        cx.child(
            &Dialog::new(aberto, "Em qual monitor abrir a tela do cliente?")
                .description("Escolha a tela que fica virada para o cliente. Nela a foto abre em tela cheia.")
                .width(600.0)
                .close_label("Fechar")
                .content(
                    VStack::new((
                        cartoes,
                        HStack::new(atalhos).spacing(4.0).align(Align::Center),
                        rodape,
                    ))
                    .spacing(16.0)
                    .align(Align::Stretch),
                ),
        )
    }
}

/// O cartão de um monitor: o número que a tecla escolhe, o nome, o tamanho e onde o app
/// está.
fn cartao_do_monitor(indice: usize, monitor: &ScreenInfo, do_app: Option<&ScreenId>) -> AnyView {
    let tamanho = format!(
        "{} × {}",
        monitor.rect.size.width.round() as i32,
        monitor.rect.size.height.round() as i32
    );
    let nome = if monitor.name.is_empty() {
        format!("Monitor {}", indice + 1)
    } else {
        monitor.name.clone()
    };
    let mut abaixo: Vec<AnyView> = vec![Box::new(
        Text::new(tamanho)
            .style(TextStyle::Caption)
            .foreground(Semantic::InkMuted),
    )];
    if do_app == Some(&monitor.id) {
        abaixo.push(Box::new(Badge::new("Onde está o app").tone(Tone::Neutral)));
    }
    Box::new(
        VStack::new((
            HStack::new((
                Kbd::new((indice + 1).to_string()),
                Text::new(nome)
                    .style(TextStyle::Headline)
                    .truncate()
                    .grow(1.0),
            ))
            .spacing(8.0)
            .align(Align::Center),
            HStack::new(abaixo).spacing(8.0).align(Align::Center),
        ))
        .spacing(6.0)
        .padding(12.0)
        .align(Align::Stretch),
    )
}

/// "Built-in Retina Display · 1352 × 878" → "Built-in Retina Display": o botão já fica
/// longo com o nome.
fn nome_curto(rotulo: &str) -> &str {
    rotulo.split(" · ").next().unwrap_or(rotulo)
}

/// Os monitores da esquerda para a direita: a ordem das teclas `1`–`4`.
pub fn em_ordem(mut monitores: Vec<ScreenInfo>) -> Vec<ScreenInfo> {
    monitores.sort_by(|a, b| {
        a.rect
            .origin
            .x
            .total_cmp(&b.rect.origin.x)
            .then(a.rect.origin.y.total_cmp(&b.rect.origin.y))
    });
    monitores
}

fn teclas_da_pergunta(cx: &mut BuildCx<'_>, tela: &TelaDoCliente, monitores: &[ScreenInfo]) {
    use ravenrs::core::Key;
    for n in 0..monitores.len().min(4) {
        let (tela, monitores) = (tela.clone(), monitores.to_vec());
        cx.shortcut(
            Key::Character((n + 1).to_string()),
            false,
            Rc::new(move || tela.escolher_e_abrir(&monitores, n)),
        );
    }
    let confirmar = tela.clone();
    cx.shortcut(Key::Enter, false, Rc::new(move || confirmar.confirmar()));
    let cancelar = tela.clone();
    cx.shortcut(Key::Escape, false, Rc::new(move || cancelar.cancelar()));
    for letra in ["f", "F"] {
        let tela = tela.clone();
        cx.shortcut(
            Key::Character(letra.into()),
            false,
            Rc::new(move || tela.alternar_tela_cheia()),
        );
    }
}

// ── A janela ────────────────────────────────────────────────────────────────────────

/// Abre a janela enquanto a tela está aberta (`ChildWindow`), com o quadro da sessão.
pub struct JanelaDoCliente {
    pub tela: TelaDoCliente,
    pub quadro: Quadro,
}

impl View for JanelaDoCliente {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        let tela = &self.tela;
        if !tela.aberta.get() || !cx.windows().supported() {
            return cx.empty();
        }
        let janelas = cx.windows();
        let lugar = tela
            .monitor
            .get()
            .and_then(|id| janelas.screen(&id))
            .map(|m| m.rect);
        // Em janela: no meio do monitor escolhido, com dois terços dele.
        let retangulo = match lugar {
            Some(r) => Rect::new(
                r.origin.x + r.size.width / 6.0,
                r.origin.y + r.size.height / 6.0,
                r.size.width * 2.0 / 3.0,
                r.size.height * 2.0 / 3.0,
            ),
            None => Rect::new(80.0, 80.0, 960.0, 600.0),
        };
        let cheia = if tela.cheia.get() {
            tela.monitor.get()
        } else {
            None
        };
        let fechar = tela.clone();
        cx.window(
            ChildWindow::new(
                90,
                "Tela do cliente",
                retangulo,
                ConteudoDoCliente {
                    tela: tela.clone(),
                    quadro: self.quadro.clone(),
                },
            )
            .min_size(Size::new(480.0, 320.0))
            .full_screen(cheia)
            .on_close(move || fechar.fechar()),
        );
        cx.empty()
    }
}

/// O que a janela mostra: a foto em foco ou a grade, sobre o fundo escuro.
pub struct ConteudoDoCliente {
    pub tela: TelaDoCliente,
    pub quadro: Quadro,
}

impl View for ConteudoDoCliente {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        teclas_da_janela(cx, &self.tela);
        // 🔑 Cada camada do `ZStack` guarda a própria altura: o tamanho vem da janela.
        let tela = cx.viewport();
        let miolo: AnyView = if self.tela.grade.get() {
            self.grade(tela)
        } else {
            self.foto_unica(tela)
        };
        // 📸 O QR do bot no canto de baixo à direita (prancheta `TelaDoCliente`).
        let qr: AnyView = match &self.quadro.convite {
            Some(convite) => Box::new(
                VStack::new((
                    Spacer::new(),
                    HStack::new((Spacer::new(), crate::bot::canto_da_tela_do_cliente(convite))),
                ))
                .padding(32.0)
                .align(Align::Stretch)
                .width(tela.width)
                .height(tela.height),
            ),
            None => Box::new(Spacer::new()),
        };
        cx.child(
            &ZStack::new((
                miolo,
                VStack::new((HStack::new((Spacer::new(), self.atalhos())), Spacer::new()))
                    .padding((20.0, 24.0))
                    .align(Align::Stretch)
                    .width(tela.width)
                    .height(tela.height),
                qr,
            ))
            .align(Align::Start)
            .width(tela.width)
            .height(tela.height)
            .background(Semantic::Scrim),
        )
    }
}

impl ConteudoDoCliente {
    /// A foto em foco inteira, com o rodapé (prancheta `TelaDoCliente`).
    fn foto_unica(&self, tela: Size) -> AnyView {
        let Some(foto) = self.quadro.foco.and_then(|i| self.quadro.fotos.get(i)) else {
            return Box::new(
                centro(Text::new("Nenhuma foto para mostrar").foreground(Semantic::InkMuted))
                    .frame(Some(tela.width), Some(tela.height)),
            );
        };
        let imagem: AnyView = match self.tela.revelada(foto) {
            Some(Revelada::Pronta(dados)) => Box::new(
                Image::new(dados)
                    .content_mode(ContentMode::Fit)
                    .width(tela.width)
                    .height(tela.height)
                    .alt(foto.arquivo.clone()),
            ),
            Some(Revelada::Falhou(frase)) => Box::new(
                centro(Text::new(frase).foreground(Semantic::InkMuted))
                    .frame(Some(tela.width), Some(tela.height)),
            ),
            None => Box::new(centro(Spinner::new()).frame(Some(tela.width), Some(tela.height))),
        };
        let mut linha: Vec<AnyView> = Vec::new();
        if let Some((n, total)) = self.quadro.posicao {
            linha.push(Box::new(
                Text::new(format!("{n} / {total}"))
                    .style(TextStyle::Headline)
                    .foreground(Semantic::Ink),
            ));
        }
        if self.tela.nome.get() {
            linha.push(Box::new(
                Text::new(foto.arquivo.clone()).foreground(Semantic::InkMuted),
            ));
        }
        let mut abaixo: Vec<AnyView> = Vec::new();
        if foto.nota > 0 {
            abaixo.push(Box::new(
                Rating::read_only(u32::from(foto.nota.min(5)))
                    .size(16.0)
                    .label(format!("Nota de {}", foto.arquivo)),
            ));
        }
        if foto.escolhida {
            abaixo.push(Box::new(Badge::new("Escolhida").tone(Tone::Warning)));
        }
        Box::new(
            ZStack::new((
                VStack::new((imagem,))
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .width(tela.width)
                    .height(tela.height),
                VStack::new((VStack::new((
                    HStack::new(linha).spacing(8.0).align(Align::Center),
                    HStack::new(abaixo).spacing(8.0).align(Align::Center),
                ))
                .spacing(6.0)
                .align(Align::Start),))
                .padding(32.0)
                .align(Align::Start)
                .justify(Justify::End)
                .width(tela.width)
                .height(tela.height),
            ))
            .align(Align::Start),
        )
    }

    /// A página da grade com a foto em foco (prancheta `TelaDoClienteGrade`).
    fn grade(&self, tela: Size) -> AnyView {
        let fotos = &self.quadro.fotos;
        if fotos.is_empty() {
            return Box::new(
                centro(Text::new("Nenhuma foto para mostrar").foreground(Semantic::InkMuted))
                    .frame(Some(tela.width), Some(tela.height)),
            );
        }
        // A linha do rodapé ("Fotos 1 a 8 · página 1 de 1") sai da altura das fotos.
        let arranjo = conta::arranjo(
            tela.width,
            tela.height - RODAPE_DA_GRADE,
            self.tela.por_linha,
            false,
            1.0,
        );
        let por_pagina = arranjo.por_pagina();
        let foco = self.quadro.foco.unwrap_or(0);
        let pagina = conta::pagina_de(foco, por_pagina);
        let paginas = conta::paginas(fotos.len(), por_pagina);
        let faixa = conta::faixa_da_pagina(pagina, por_pagina, fotos.len());
        let celulas: Vec<AnyView> = faixa
            .clone()
            .map(|i| self.celula(&fotos[i], i == foco, &arranjo))
            .collect();
        let rodape = format!(
            "Fotos {} a {} · página {} de {paginas}",
            fotos[faixa.start].numero,
            fotos[faixa.end - 1].numero,
            pagina + 1
        );
        Box::new(
            ZStack::new((
                VStack::new((Grid::new(arranjo.por_linha as u16, celulas)
                    .spacing(conta::VAO)
                    .padding(conta::VAO),))
                .align(Align::Start)
                .width(tela.width)
                .height(tela.height),
                VStack::new((HStack::new((Text::new(rodape)
                    .style(TextStyle::Caption)
                    .foreground(Semantic::InkMuted),))
                .justify(Justify::Center)
                .align(Align::Center)
                .height(RODAPE_DA_GRADE),))
                .align(Align::Stretch)
                .justify(Justify::End)
                .width(tela.width)
                .height(tela.height),
            ))
            .align(Align::Start),
        )
    }

    /// Uma célula: a foto inteira, o número embaixo, a nota e o selo; a em foco com borda.
    fn celula(&self, foto: &FotoNaTela, em_foco: bool, arranjo: &conta::Arranjo) -> AnyView {
        let imagem: AnyView = match foto.miniatura.clone() {
            Some(dados) => Box::new(
                Image::new(dados)
                    .content_mode(ContentMode::Fit)
                    .width(arranjo.largura_da_celula)
                    .height(arranjo.altura_da_foto)
                    .alt(foto.arquivo.clone()),
            ),
            None => Box::new(Skeleton::block(
                arranjo.largura_da_celula,
                arranjo.altura_da_foto,
            )),
        };
        let mut selos: Vec<AnyView> = Vec::new();
        if foto.escolhida {
            selos.push(Box::new(Badge::new("Escolhida").tone(Tone::Warning)));
        }
        selos.push(Box::new(Spacer::new()));
        if foto.nota > 0 {
            selos.push(Box::new(
                Rating::read_only(u32::from(foto.nota.min(5)))
                    .size(12.0)
                    .label(format!("Nota de {}", foto.arquivo)),
            ));
        }
        let quadro = ZStack::new((
            imagem,
            HStack::new(selos)
                .padding(6.0)
                .align(Align::Center)
                .frame(Some(arranjo.largura_da_celula), None),
        ))
        .align(Align::Start)
        .frame(
            Some(arranjo.largura_da_celula),
            Some(arranjo.altura_da_foto),
        );
        let numero = HStack::new((Text::new(foto.numero.to_string())
            .style(TextStyle::Display)
            .foreground(Semantic::Ink),))
        .justify(Justify::Center)
        .height(arranjo.altura_do_numero);
        let celula = VStack::new((quadro, numero))
            .spacing(0.0)
            .align(Align::Stretch)
            .frame(
                Some(arranjo.largura_da_celula),
                Some(arranjo.altura_da_celula),
            )
            .corner_radius(8.0);
        if em_foco {
            Box::new(celula.border(3.0, Semantic::Warning))
        } else {
            Box::new(celula)
        }
    }

    /// Os atalhos de quem está no balcão, discretos, no canto de cima.
    fn atalhos(&self) -> AnyView {
        let mut pecas: Vec<AnyView> = Vec::new();
        let mut par = |tecla: &str, texto: &str| {
            pecas.push(Box::new(Kbd::new(tecla.to_owned())));
            pecas.push(Box::new(legenda(texto)));
        };
        par("Esc", "fecha ·");
        if !self.tela.grade.get() {
            par("I", "mostra o nome ·");
        }
        par("F", "ou");
        par("⇧⌘F", "sai da tela cheia");
        Box::new(
            HStack::new(pecas)
                .spacing(4.0)
                .align(Align::Center)
                .padding((6.0, 10.0))
                .background(Semantic::Scrim)
                .corner_radius(10.0),
        )
    }
}

/// A linha do pé da grade.
const RODAPE_DA_GRADE: f32 = 30.0;

fn teclas_da_janela(cx: &mut BuildCx<'_>, tela: &TelaDoCliente) {
    use ravenrs::core::Key;
    let fechar = tela.clone();
    cx.shortcut(Key::Escape, false, Rc::new(move || fechar.fechar()));
    for letra in ["f", "F"] {
        let tela = tela.clone();
        cx.shortcut(
            Key::Character(letra.into()),
            false,
            Rc::new(move || tela.alternar_tela_cheia()),
        );
    }
    for letra in ["i", "I"] {
        let tela = tela.clone();
        cx.shortcut(
            Key::Character(letra.into()),
            false,
            Rc::new(move || tela.nome.set(!tela.nome.get())),
        );
    }
}

fn centro(vista: impl View + 'static) -> impl View {
    VStack::new((vista,))
        .align(Align::Center)
        .justify(Justify::Center)
        .grow(1.0)
}

fn legenda(texto: &str) -> Text {
    Text::new(texto.to_owned())
        .style(TextStyle::Caption)
        .foreground(Semantic::InkMuted)
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn monitor(nome: &str, x: f32, largura: f32) -> ScreenInfo {
        ScreenInfo::new(
            nome,
            Rect::new(x, 0.0, largura, 900.0),
            (largura as u32, 900),
            1.0,
            x == 0.0,
        )
    }

    #[test]
    fn a_revelacao_do_site_le_os_ajustes_e_o_corte_por_nome() {
        let json = serde_json::json!({
            "exposure": 0.5,
            "contrast": 20.0,
            "nome_que_nao_existe": 3.0,
            "saturation": "texto não é número",
            "corte_x": 0.1,
            "corte_largura": 0.8,
            "corte_giro90": 1.0,
            "corte_espelho_h": 1.0,
        });
        let (ajustes, corte) = revelacao_do_site(&json);
        assert_eq!(ajustes.exposure, 0.5);
        assert_eq!(ajustes.contrast, 20.0);
        assert_eq!(
            ajustes.saturation,
            Ajustes::default().saturation,
            "texto fica no neutro"
        );
        assert_eq!(corte.crop_x(), 0.1);
        assert_eq!(corte.crop_width(), 0.8);
        assert_eq!(corte.crop_height(), 1.0, "corte ausente é a foto inteira");
        assert_eq!(corte.rotation_90(), 1);
        assert!(corte.flip_horizontal());
        assert!(!corte.flip_vertical());
    }

    #[test]
    fn a_revelacao_vazia_e_o_neutro_e_a_foto_inteira() {
        let (ajustes, corte) = revelacao_do_site(&serde_json::json!({}));
        assert_eq!(ajustes.como_vetor(), Ajustes::default().como_vetor());
        assert_eq!(
            corte,
            CropSettings::default().with_restringir(corte.restringir())
        );
    }

    #[test]
    fn com_um_monitor_abre_direto_em_janela() {
        let tela = tela_de_teste(
            Arc::new(|_| Ok(Vec::new())),
            Arc::new(ReveladorDeMentira::default()),
        );
        tela.alternar(&[monitor("Built-in", 0.0, 1352.0)], None);
        assert!(tela.aberta.get());
        assert!(!tela.escolhendo.get());
        assert!(
            !tela.cheia.get(),
            "com um monitor, tela cheia tiraria o app de vista"
        );
        tela.alternar(&[], None);
        assert!(!tela.aberta.get(), "o mesmo botão fecha");
    }

    #[test]
    fn com_dois_monitores_pergunta_e_marca_o_que_nao_e_do_app() {
        let tela = tela_de_teste(
            Arc::new(|_| Ok(Vec::new())),
            Arc::new(ReveladorDeMentira::default()),
        );
        let monitores = vec![
            monitor("Built-in", 0.0, 1352.0),
            monitor("LG", 1352.0, 1920.0),
        ];
        let do_app = monitores[0].id.clone();
        tela.alternar(&monitores, Some(&do_app));
        assert!(tela.escolhendo.get());
        assert!(!tela.aberta.get());
        assert_eq!(tela.marcado.get(), Some(monitores[1].id.clone()));
        tela.confirmar();
        assert!(tela.aberta.get() && tela.cheia.get());
        assert_eq!(tela.monitor.get(), Some(monitores[1].id.clone()));
        assert_eq!(
            ler_o_monitor(&tela.pasta),
            Some(monitores[1].id.clone()),
            "lembrado"
        );
    }

    #[test]
    fn o_monitor_lembrado_volta_marcado_e_o_desligado_nao() {
        let a = monitor("Built-in", 0.0, 1352.0);
        let b = monitor("LG", 1352.0, 1920.0);
        let c = monitor("EPSON", 3272.0, 1280.0);
        let todos = [a.clone(), b.clone(), c.clone()];
        assert_eq!(
            monitor_sugerido(&todos, Some(&c.id), Some(&a.id)),
            Some(c.id.clone())
        );
        let desligado = ScreenId::new("Projetor · 800 × 600");
        assert_eq!(
            monitor_sugerido(&todos, Some(&desligado), Some(&a.id)),
            Some(b.id.clone())
        );
        assert_eq!(
            monitor_sugerido(std::slice::from_ref(&a), None, Some(&a.id)),
            Some(a.id.clone())
        );
        assert_eq!(monitor_sugerido(&[], None, None), None);
    }

    #[test]
    fn as_teclas_escolhem_da_esquerda_para_a_direita() {
        let direita = monitor("LG", 1352.0, 1920.0);
        let esquerda = monitor("Built-in", 0.0, 1352.0);
        let ordem = em_ordem(vec![direita.clone(), esquerda.clone()]);
        assert_eq!(ordem[0].id, esquerda.id);
        let tela = tela_de_teste(
            Arc::new(|_| Ok(Vec::new())),
            Arc::new(ReveladorDeMentira::default()),
        );
        tela.alternar(&ordem, Some(&esquerda.id));
        tela.escolher_e_abrir(&ordem, 1);
        assert_eq!(tela.monitor.get(), Some(direita.id));
    }

    #[test]
    fn o_modo_grava_no_arquivo_do_app_sem_apagar_o_dele() {
        let pasta = tempfile::tempdir().unwrap();
        std::fs::write(
            pasta.path().join(ARQUIVO_DO_MODO),
            r#"{"monitor":"uuid-do-lg","por_linha":6}"#,
        )
        .unwrap();
        assert_eq!(ler_o_modo(pasta.path()), (false, 6));
        gravar_o_modo(pasta.path(), true);
        assert_eq!(ler_o_modo(pasta.path()), (true, 6));
        let texto = std::fs::read_to_string(pasta.path().join(ARQUIVO_DO_MODO)).unwrap();
        assert!(
            texto.contains("uuid-do-lg"),
            "o monitor do app de sempre fica"
        );
        gravar_o_modo(pasta.path(), false);
        assert_eq!(ler_o_modo(pasta.path()), (false, 6));
        assert_eq!(
            ler_o_modo(&pasta.path().join("nada")),
            (false, conta::POR_LINHA_PADRAO)
        );
    }

    #[test]
    fn a_mesma_foto_vai_uma_vez_ao_site_e_a_que_falhou_tenta_de_novo() {
        let baixadas = Arc::new(AtomicUsize::new(0));
        let contar = baixadas.clone();
        let falhar = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let falha = falhar.clone();
        let tela = tela_de_teste(
            Arc::new(move |_| {
                contar.fetch_add(1, Ordering::SeqCst);
                if falha.load(Ordering::SeqCst) {
                    Err("sem internet".into())
                } else {
                    Ok(vec![1, 2, 3])
                }
            }),
            Arc::new(ReveladorDeMentira::default()),
        );
        let foto = foto_de_teste("f1");
        assert!(tela.revelada(&foto).is_none());
        let falhou = esperar(|| tela.revelada(&foto));
        assert!(matches!(falhou, Revelada::Falhou(ref f) if f == SEM_A_FOTO));
        falhar.store(false, Ordering::SeqCst);
        // A que falhou saiu das pedidas: a próxima leitura pede de novo.
        if let Ok(mut r) = tela.reveladas.lock() {
            r.clear();
        }
        let pronta = esperar(|| tela.revelada(&foto));
        assert!(matches!(pronta, Revelada::Pronta(_)));
        for _ in 0..5 {
            assert!(matches!(tela.revelada(&foto), Some(Revelada::Pronta(_))));
        }
        assert_eq!(
            baixadas.load(Ordering::SeqCst),
            2,
            "uma falha e uma que veio"
        );
    }

    #[test]
    fn a_revelacao_nova_no_site_e_outro_pedido() {
        let foto = foto_de_teste("f1");
        let mut revelada = foto.clone();
        revelada.ajustes = Some(serde_json::json!({ "exposure": 1.0 }));
        assert_ne!(
            chave_da(&foto.id, foto.ajustes.as_ref()),
            chave_da(&revelada.id, revelada.ajustes.as_ref())
        );
    }

    /// Um revelador que devolve um pixel e conta os ajustes que recebeu.
    #[derive(Default)]
    pub struct ReveladorDeMentira {
        pub com_ajustes: AtomicUsize,
    }

    impl Revelador for ReveladorDeMentira {
        fn revelar(
            &self,
            _: &[u8],
            ajustes: Option<&serde_json::Value>,
        ) -> Result<ImageData, String> {
            if ajustes.is_some() {
                self.com_ajustes.fetch_add(1, Ordering::SeqCst);
            }
            ImageData::from_rgba8(1, 1, vec![255, 255, 255, 255]).ok_or_else(|| "vazia".into())
        }
    }

    pub fn tela_de_teste(copia: BuscarCopia, revelador: Arc<dyn Revelador>) -> TelaDoCliente {
        let pasta = tempfile::tempdir().unwrap().keep();
        TelaDoCliente::novo(pasta, copia, revelador, Arc::new(|| {}))
    }

    pub fn foto_de_teste(id: &str) -> FotoNaTela {
        FotoNaTela {
            id: id.into(),
            arquivo: format!("{id}.jpg"),
            numero: 1,
            nota: 0,
            escolhida: false,
            ajustes: None,
            miniatura: None,
        }
    }

    fn esperar(f: impl Fn() -> Option<Revelada>) -> Revelada {
        let inicio = std::time::Instant::now();
        loop {
            if let Some(r) = f() {
                return r;
            }
            assert!(
                inicio.elapsed() < std::time::Duration::from_secs(5),
                "a thread não respondeu"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
