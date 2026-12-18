//! 🪟 A janela da Projeção vintage (#99), em duas etapas, como a da Beta:
//!
//! 1. **Escolha:** à esquerda, as sessões com fotos neste computador; no meio, as fotos da sessão
//!    marcada, cada uma com a caixa de marcar; à direita, as escolhidas na ordem do vídeo (setas
//!    para mudar a ordem) e o nome do vídeo. "Montar projeção" revela as fotos e abre o projetor.
//! 2. **Projetor:** os quatro modelos, a prévia tocando (640 px, de meio em meio segundo) e os
//!    três formatos do vídeo, um por vez, com andamento e Cancelar. Os vídeos prontos ficam
//!    listados, com "Mostrar na pasta".
//!
//! Tudo o que demora (ler o catálogo, as miniaturas, revelar, o motor) roda fora da janela e
//! volta por um canal que a janela colhe a cada [`PASSO`].

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme, Icon};
use gpui_kit::{
    div, img, prelude::*, px, Context, Entity, FontWeight, ObjectFit, RenderImage, SharedString,
    Task, Window,
};

use super::catalogo::{self, FotoDaProjecao, FotoDoCatalogo, Origem};
use super::programa::{self, Aberto, Evento};
use crate::estilo;
use crate::recursos::Icone;

/// De quanto em quanto a janela colhe o que chegou e anda a prévia.
const PASSO: Duration = Duration::from_millis(100);
/// Os quadros da prévia vêm de meio em meio segundo.
const QUADRO_MS: u64 = 500;
/// Quantas fotos de uma sessão a grade mostra.
const FOTOS_NA_GRADE: usize = 240;
/// O lado da miniatura na grade.
const LADO_DA_MINIATURA: f32 = 132.;
/// Segundos de cada slide (o padrão do motor).
const SEGUNDOS_POR_SLIDE: f64 = 5.0;

/// Os modelos de projetor: a palavra do `--modelo`, o nome e a linha de baixo (os mesmos da Beta).
const MODELOS: [(&str, &str, &str); 4] = [
    (
        "carrossel-quente",
        "Carrossel quente",
        "Luz quente, grão médio, clack",
    ),
    (
        "desbotado",
        "Desbotado anos 60",
        "Pretos levantados, magenta",
    ),
    ("prata", "Prata", "Preto e branco, grão fino"),
    (
        "sala-3d",
        "Sala escura 3D",
        "O feixe de luz atravessa a sala",
    ),
];
/// O pedaço do nome do arquivo de cada modelo, na ordem de [`MODELOS`].
const MODELOS_NO_ARQUIVO: [&str; 4] = ["carrossel quente", "desbotado", "prata", "sala 3D"];

/// Os formatos: a palavra do `--formato` (que é também o pedaço do nome do arquivo) e o nome.
const FORMATOS: [(&str, &str); 3] = [
    ("16x9", "16:9 · TV"),
    ("9x16", "9:16 · Reels e Stories"),
    ("1x1", "1:1 · feed do Instagram"),
];

/// O que volta dos trabalhos de fundo.
enum Recado {
    Catalogo(Result<Vec<FotoDoCatalogo>, String>),
    Miniatura(String, Option<Arc<RenderImage>>),
    Revelando(usize, usize),
    Reveladas(Result<Vec<FotoDaProjecao>, String>),
    /// Da prévia de uma montagem (`revisao`): os quadros chegam já decodificados.
    DaPrevia(u64, Evento, Option<Arc<RenderImage>>),
    DaGeracao(Evento),
}

/// Uma sessão do catálogo, com as fotos dela (índices no catálogo).
struct Grupo {
    sessao: Option<String>,
    titulo: String,
    fotos: Vec<usize>,
}

enum Catalogo {
    Lendo,
    Pronto(Vec<FotoDoCatalogo>),
    Falhou(String),
}

enum Etapa {
    Escolha,
    Revelando { feitas: usize, total: usize },
    Projetor,
}

enum Previa {
    Nada,
    Montando,
    Pronta { duracao_ms: u64, slides: usize },
    Falhou(String),
}

/// O vídeo sendo gerado.
struct Geracao {
    formato: usize,
    programa: Aberto,
    gerando: PathBuf,
    fracao: Option<f64>,
    mensagem: String,
}

pub struct Projecao {
    catalogo_raiz: PathBuf,
    titulos: HashMap<String, String>,
    catalogo: Catalogo,
    grupos: Vec<Grupo>,
    grupo: usize,
    miniaturas: HashMap<String, Option<Arc<RenderImage>>>,
    pedidas: HashSet<String>,
    escolhidas: Vec<String>,
    /// A sessão que veio aberta da lista: as fotos dela entram escolhidas quando o catálogo chega.
    sessao_inicial: Option<String>,
    nome: Entity<InputState>,
    /// O nome do vídeo quando o campo fica vazio: o da sessão que veio aberta, ou o compilado.
    nome_padrao: String,
    etapa: Etapa,
    reveladas: Vec<FotoDaProjecao>,
    modelo: usize,
    previa: Previa,
    programa_da_previa: Option<Aberto>,
    revisao: u64,
    quadros: HashMap<u64, Arc<RenderImage>>,
    quadros_pedidos: HashSet<u64>,
    momento_ms: u64,
    tocando: bool,
    geracao: Option<Geracao>,
    prontos: Vec<PathBuf>,
    aviso: Option<(String, bool)>,
    recados: (Sender<Recado>, Receiver<Recado>),
    _colheita: Option<Task<()>>,
}

impl Projecao {
    pub fn nova(
        catalogo_raiz: PathBuf,
        titulos: HashMap<String, String>,
        sessao: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let nome = cx.new(|cx| InputState::new(window, cx).placeholder("Sem nome, usa o de baixo"));
        let mut projecao = Self {
            catalogo_raiz,
            titulos,
            catalogo: Catalogo::Lendo,
            grupos: Vec::new(),
            grupo: 0,
            miniaturas: HashMap::new(),
            pedidas: HashSet::new(),
            escolhidas: Vec::new(),
            sessao_inicial: sessao,
            nome,
            nome_padrao: format!("Compilado de {}", hoje()),
            etapa: Etapa::Escolha,
            reveladas: Vec::new(),
            modelo: 0,
            previa: Previa::Nada,
            programa_da_previa: None,
            revisao: 0,
            quadros: HashMap::new(),
            quadros_pedidos: HashSet::new(),
            momento_ms: 0,
            tocando: true,
            geracao: None,
            prontos: Vec::new(),
            aviso: None,
            recados: channel(),
            _colheita: None,
        };
        projecao.ler_o_catalogo();
        projecao._colheita = Some(cx.spawn_in(window, async move |tela, cx| loop {
            cx.background_executor().timer(PASSO).await;
            if tela.update(cx, |tela, cx| tela.passo(cx)).is_err() {
                return;
            }
        }));
        projecao
    }

    // ── O trabalho de fundo ──────────────────────────────────────────────

    fn ler_o_catalogo(&mut self) {
        let enviar = self.recados.0.clone();
        let raiz = self.catalogo_raiz.clone();
        std::thread::spawn(move || {
            let lido = em_tokio(async move {
                let repositorio = catalogo::abrir_catalogo(&raiz).await?;
                let fotos = repositorio
                    .find_all()
                    .await
                    .map_err(|e| format!("o catálogo não leu: {e}"))?;
                Ok(catalogo::listar(fotos))
            });
            let _ = enviar.send(Recado::Catalogo(lido));
        });
    }

    fn pedir_miniaturas(&mut self) {
        let Catalogo::Pronto(fotos) = &self.catalogo else {
            return;
        };
        let Some(grupo) = self.grupos.get(self.grupo) else {
            return;
        };
        let faltam: Vec<(String, PathBuf)> = grupo
            .fotos
            .iter()
            .take(FOTOS_NA_GRADE)
            .map(|&i| &fotos[i])
            .filter(|f| !self.pedidas.contains(&f.id))
            .map(|f| (f.id.clone(), f.miniatura.clone()))
            .collect();
        if faltam.is_empty() {
            return;
        }
        self.pedidas.extend(faltam.iter().map(|(id, _)| id.clone()));
        let enviar = self.recados.0.clone();
        // A miniatura que o app já fez (o cache de prévias do catálogo); sem ela, o arquivo.
        let cache = infrastructure::cache::preview_manager::PreviewManager::new_with_path(
            self.catalogo_raiz.join("Previews.lrdata"),
        );
        std::thread::spawn(move || {
            for (id, caminho) in faltam {
                let imagem = cache
                    .get_thumbnail(&id)
                    .or_else(|| image::open(&caminho).ok());
                let miniatura = imagem.map(|imagem| {
                    crate::imagem::para_gpui(imagem.thumbnail(
                        (LADO_DA_MINIATURA * 2.) as u32,
                        (LADO_DA_MINIATURA * 2.) as u32,
                    ))
                });
                if enviar.send(Recado::Miniatura(id, miniatura)).is_err() {
                    return;
                }
            }
        });
    }

    fn titulo_do_video(&self, cx: &Context<Self>) -> String {
        let digitado = self.nome.read(cx).value().trim().to_string();
        if digitado.is_empty() {
            self.nome_padrao.clone()
        } else {
            digitado
        }
    }

    fn pasta(&self, cx: &Context<Self>) -> PathBuf {
        catalogo::pasta_da_projecao(&self.catalogo_raiz, &self.titulo_do_video(cx))
    }

    fn montar(&mut self, cx: &mut Context<Self>) {
        if self.escolhidas.is_empty() {
            return;
        }
        if programa::binario().is_none() {
            self.aviso = Some((
                "A Projeção ainda não está disponível neste computador. Ela chega com a próxima atualização do VintageLightbox.".into(),
                true,
            ));
            cx.notify();
            return;
        }
        self.aviso = None;
        self.etapa = Etapa::Revelando {
            feitas: 0,
            total: self.escolhidas.len(),
        };
        let enviar = self.recados.0.clone();
        let raiz = self.catalogo_raiz.clone();
        let origem = Origem::Fotos(self.escolhidas.clone());
        let destino = catalogo::pasta_das_reveladas(&raiz);
        std::thread::spawn(move || {
            let andamento = enviar.clone();
            let reveladas = em_tokio(async move {
                let repositorio = catalogo::abrir_catalogo(&raiz).await?;
                catalogo::revelar(repositorio, &origem, &destino, |feitas, total| {
                    let _ = andamento.send(Recado::Revelando(feitas, total));
                })
                .await
            });
            let _ = enviar.send(Recado::Reveladas(reveladas));
        });
        cx.notify();
    }

    /// Monta (ou remonta, ao trocar de modelo) a prévia no projetor.
    fn montar_a_previa(&mut self, cx: &mut Context<Self>) {
        self.programa_da_previa = None;
        self.revisao += 1;
        self.quadros.clear();
        self.quadros_pedidos.clear();
        self.momento_ms = 0;
        let Some(binario) = programa::binario() else {
            self.previa = Previa::Falhou("a Projeção não está disponível neste computador".into());
            return;
        };
        let pasta = self.pasta(cx).join(".previa");
        let mut args = vec![
            "previa".to_string(),
            "--pasta".into(),
            pasta.to_string_lossy().into_owned(),
            "--modelo".into(),
            MODELOS[self.modelo].0.into(),
            "--segundos".into(),
            SEGUNDOS_POR_SLIDE.to_string(),
        ];
        args.extend(
            self.reveladas
                .iter()
                .map(|f| f.revelada.to_string_lossy().into_owned()),
        );
        let revisao = self.revisao;
        match Aberto::abrir(&binario, &args, self.recados.0.clone(), move |evento| {
            let quadro = match &evento {
                Evento::Quadro { arquivo, .. } => {
                    image::open(arquivo).ok().map(crate::imagem::para_gpui)
                }
                _ => None,
            };
            Recado::DaPrevia(revisao, evento, quadro)
        }) {
            Ok(aberto) => {
                self.programa_da_previa = Some(aberto);
                self.previa = Previa::Montando;
            }
            Err(motivo) => self.previa = Previa::Falhou(motivo),
        }
        cx.notify();
    }

    fn gerar(&mut self, formato: usize, cx: &mut Context<Self>) {
        if self.geracao.is_some() {
            return;
        }
        let Some(binario) = programa::binario() else {
            return;
        };
        let pasta = self.pasta(cx);
        let titulo = self.titulo_do_video(cx);
        let livre = espaco_livre(&pasta);
        if livre.is_some_and(|bytes| bytes < 2 * 1024 * 1024 * 1024) {
            self.aviso = Some((
                "Falta espaço neste computador para gerar o vídeo (precisa de 2 GB livres).".into(),
                true,
            ));
            cx.notify();
            return;
        }
        let final_ = pasta.join(nome_do_video(&titulo, self.modelo, formato));
        let gerando = com_sufixo(&final_, " (gerando)");
        let mut args = vec![
            "gerar".to_string(),
            "--pasta".into(),
            pasta.to_string_lossy().into_owned(),
            "--modelo".into(),
            MODELOS[self.modelo].0.into(),
            "--formato".into(),
            FORMATOS[formato].0.into(),
            "--segundos".into(),
            SEGUNDOS_POR_SLIDE.to_string(),
            "--saida".into(),
            gerando.to_string_lossy().into_owned(),
        ];
        args.extend(
            self.reveladas
                .iter()
                .map(|f| f.revelada.to_string_lossy().into_owned()),
        );
        match Aberto::abrir(&binario, &args, self.recados.0.clone(), Recado::DaGeracao) {
            Ok(programa) => {
                self.aviso = None;
                self.geracao = Some(Geracao {
                    formato,
                    programa,
                    gerando,
                    fracao: Some(0.0),
                    mensagem: "Começando".into(),
                });
            }
            Err(motivo) => self.aviso = Some((motivo, true)),
        }
        cx.notify();
    }

    fn cancelar(&mut self, cx: &mut Context<Self>) {
        if let Some(geracao) = self.geracao.as_mut() {
            geracao.programa.cancelar();
            geracao.mensagem = "Cancelando".into();
        }
        cx.notify();
    }

    // ── A colheita ──────────────────────────────────────────────────────

    fn passo(&mut self, cx: &mut Context<Self>) {
        let mut mudou = false;
        while let Ok(recado) = self.recados.1.try_recv() {
            mudou = true;
            self.colher(recado, cx);
        }
        if matches!(self.etapa, Etapa::Projetor) && self.tocando {
            if let Previa::Pronta { duracao_ms, .. } = self.previa {
                if duracao_ms > 0 {
                    self.momento_ms = (self.momento_ms + PASSO.as_millis() as u64) % duracao_ms;
                    self.pedir_quadro(self.momento_ms + QUADRO_MS, duracao_ms);
                    mudou = true;
                }
            }
        }
        if mudou {
            cx.notify();
        }
    }

    fn colher(&mut self, recado: Recado, cx: &mut Context<Self>) {
        match recado {
            Recado::Catalogo(Ok(fotos)) => {
                self.grupos = agrupar(&fotos, &self.titulos);
                if let Some(sessao) = self.sessao_inicial.take() {
                    if let Some(i) = self
                        .grupos
                        .iter()
                        .position(|g| g.sessao.as_deref() == Some(sessao.as_str()))
                    {
                        self.grupo = i;
                        self.escolhidas = self.grupos[i]
                            .fotos
                            .iter()
                            .rev() // da importação mais velha para a mais nova
                            .map(|&f| fotos[f].id.clone())
                            .collect();
                        self.nome_padrao = self.grupos[i].titulo.clone();
                    }
                }
                self.catalogo = Catalogo::Pronto(fotos);
                self.pedir_miniaturas();
            }
            Recado::Catalogo(Err(motivo)) => self.catalogo = Catalogo::Falhou(motivo),
            Recado::Miniatura(id, miniatura) => {
                self.miniaturas.insert(id, miniatura);
            }
            Recado::Revelando(feitas, total) => {
                if let Etapa::Revelando { .. } = self.etapa {
                    self.etapa = Etapa::Revelando { feitas, total };
                }
            }
            Recado::Reveladas(Ok(reveladas)) if !reveladas.is_empty() => {
                self.reveladas = reveladas;
                self.etapa = Etapa::Projetor;
                self.montar_a_previa(cx);
            }
            Recado::Reveladas(Ok(_)) => {
                self.etapa = Etapa::Escolha;
                self.aviso = Some(("Nenhuma das fotos escolhidas revelou.".into(), true));
            }
            Recado::Reveladas(Err(motivo)) => {
                self.etapa = Etapa::Escolha;
                self.aviso = Some((motivo, true));
            }
            Recado::DaPrevia(revisao, _, _) if revisao != self.revisao => {}
            Recado::DaPrevia(_, evento, quadro) => match evento {
                Evento::Aberta { duracao_ms, slides } => {
                    self.previa = Previa::Pronta { duracao_ms, slides };
                    self.pedir_quadro(0, duracao_ms);
                }
                Evento::Quadro { ms, .. } => {
                    if let Some(quadro) = quadro {
                        self.quadros.insert(ms, quadro);
                    }
                }
                Evento::Falhou(motivo) => self.previa = Previa::Falhou(motivo),
                Evento::Saiu if matches!(self.previa, Previa::Montando) => {
                    self.previa =
                        Previa::Falhou("o projetor fechou antes de montar a prévia".into())
                }
                _ => {}
            },
            Recado::DaGeracao(evento) => self.colher_a_geracao(evento),
        }
    }

    fn colher_a_geracao(&mut self, evento: Evento) {
        match evento {
            Evento::Andamento { fracao, mensagem } => {
                if let Some(g) = self.geracao.as_mut() {
                    g.fracao = fracao.or(g.fracao);
                    if !mensagem.is_empty() {
                        g.mensagem = mensagem;
                    }
                }
            }
            Evento::Pronto { arquivo, .. } => {
                let Some(g) = self.geracao.take() else { return };
                let final_ = sem_sufixo(&g.gerando, " (gerando)");
                let arquivo = if arquivo == g.gerando && std::fs::rename(&arquivo, &final_).is_ok()
                {
                    // O projeto do EffectCraft, ao lado, ganha o mesmo nome.
                    let _ = std::fs::rename(
                        g.gerando.with_extension("ecproj"),
                        final_.with_extension("ecproj"),
                    );
                    final_
                } else {
                    arquivo
                };
                self.aviso = Some((format!("Vídeo {} pronto.", FORMATOS[g.formato].1), false));
                self.prontos.retain(|p| p != &arquivo);
                self.prontos.push(arquivo);
            }
            Evento::Cancelado => {
                if let Some(g) = self.geracao.take() {
                    apagar_o_pela_metade(&g.gerando);
                }
                self.aviso = Some(("Vídeo cancelado.".into(), false));
            }
            Evento::Falhou(motivo) => {
                if let Some(g) = self.geracao.take() {
                    apagar_o_pela_metade(&g.gerando);
                }
                self.aviso = Some((format!("O vídeo não saiu: {motivo}"), true));
            }
            Evento::Saiu => {
                if let Some(g) = self.geracao.take() {
                    apagar_o_pela_metade(&g.gerando);
                    self.aviso =
                        Some(("O projetor fechou antes de terminar o vídeo.".into(), true));
                }
            }
            _ => {}
        }
    }

    fn pedir_quadro(&mut self, ms: u64, duracao_ms: u64) {
        let ms = (ms % duracao_ms.max(1)) / QUADRO_MS * QUADRO_MS;
        if self.quadros.contains_key(&ms) || !self.quadros_pedidos.insert(ms) {
            return;
        }
        if let Some(previa) = self.programa_da_previa.as_mut() {
            previa.mandar(&ms.to_string());
        }
    }

    fn quadro_da_vez(&self) -> Option<Arc<RenderImage>> {
        let alvo = self.momento_ms / QUADRO_MS * QUADRO_MS;
        // O do momento ou, enquanto ele não chega, o mais perto antes dele.
        self.quadros.get(&alvo).cloned().or_else(|| {
            self.quadros
                .iter()
                .filter(|(ms, _)| **ms <= alvo)
                .max_by_key(|(ms, _)| **ms)
                .map(|(_, q)| q.clone())
        })
    }

    // ── A escolha ───────────────────────────────────────────────────────

    fn alternar(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(i) = self.escolhidas.iter().position(|e| e == id) {
            self.escolhidas.remove(i);
        } else {
            self.escolhidas.push(id.to_owned());
        }
        cx.notify();
    }

    fn mover(&mut self, i: usize, para_cima: bool, cx: &mut Context<Self>) {
        let j = if para_cima {
            i.checked_sub(1)
        } else {
            Some(i + 1)
        };
        if let Some(j) = j.filter(|&j| j < self.escolhidas.len()) {
            self.escolhidas.swap(i, j);
            cx.notify();
        }
    }

    fn escolher_grupo(&mut self, i: usize, cx: &mut Context<Self>) {
        self.grupo = i;
        self.pedir_miniaturas();
        cx.notify();
    }

    fn todas_do_grupo(&mut self, cx: &mut Context<Self>) {
        let Catalogo::Pronto(fotos) = &self.catalogo else {
            return;
        };
        if let Some(grupo) = self.grupos.get(self.grupo) {
            for &i in grupo.fotos.iter().rev() {
                if !self.escolhidas.contains(&fotos[i].id) {
                    self.escolhidas.push(fotos[i].id.clone());
                }
            }
        }
        cx.notify();
    }

    // ── O desenho ───────────────────────────────────────────────────────

    fn cabecalho(&self, subtitulo: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme();
        v_flex()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Projeção vintage"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(tema.muted_foreground)
                    .child(subtitulo.to_owned()),
            )
    }

    fn aviso(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (texto, perigo) = self.aviso.clone()?;
        Some(estilo::aviso(texto, perigo, cx))
    }

    fn render_escolha(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let tema = cx.theme().clone();
        let fotos: &[FotoDoCatalogo] = match &self.catalogo {
            Catalogo::Pronto(fotos) => fotos,
            Catalogo::Lendo => {
                return centro("Lendo as fotos deste computador…", tema.muted_foreground)
                    .into_any_element()
            }
            Catalogo::Falhou(motivo) => {
                return centro(
                    &format!("Não deu para ler as fotos: {motivo}"),
                    tema.muted_foreground,
                )
                .into_any_element()
            }
        };
        if self.grupos.is_empty() {
            return centro(
                "Ainda não há fotos neste computador. Importe as fotos de uma sessão para montar a projeção.",
                tema.muted_foreground,
            )
            .into_any_element();
        }
        let por_id: HashMap<&str, &FotoDoCatalogo> =
            fotos.iter().map(|f| (f.id.as_str(), f)).collect();

        // Sessões
        let sessoes = v_flex()
            .id("projecao-sessoes")
            .w(px(260.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .gap(px(4.))
            .children(self.grupos.iter().enumerate().map(|(i, g)| {
                let escolhidas_aqui = g
                    .fotos
                    .iter()
                    .filter(|&&f| self.escolhidas.contains(&fotos[f].id))
                    .count();
                let mut botao =
                    estilo::botao_fantasma(SharedString::from(format!("projecao-sessao-{i}")), cx)
                        .w_full()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .gap(px(8.))
                                .child(div().truncate().child(g.titulo.clone()))
                                .child(div().text_xs().text_color(tema.muted_foreground).child(
                                    if escolhidas_aqui > 0 {
                                        format!("{escolhidas_aqui}/{}", g.fotos.len())
                                    } else {
                                        g.fotos.len().to_string()
                                    },
                                )),
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| tela.escolher_grupo(i, cx)));
                if i == self.grupo {
                    botao = estilo::botao_secundario(
                        SharedString::from(format!("projecao-sessao-{i}")),
                        cx,
                    )
                    .w_full()
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .child(div().truncate().child(g.titulo.clone()))
                            .child(div().text_xs().child(g.fotos.len().to_string())),
                    );
                }
                botao
            }));

        // Fotos da sessão marcada
        let grupo = &self.grupos[self.grupo];
        let grade = div()
            .id("projecao-grade")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .child(div().flex().flex_wrap().gap(px(8.)).children(
                grupo.fotos.iter().take(FOTOS_NA_GRADE).map(|&i| {
                    let foto = &fotos[i];
                    let id = foto.id.clone();
                    let marcada = self.escolhidas.contains(&foto.id);
                    let miniatura = self.miniaturas.get(&foto.id).cloned().flatten();
                    let alternar = id.clone();
                    v_flex()
                        .id(SharedString::from(format!("projecao-foto-{id}")))
                        .w(px(LADO_DA_MINIATURA))
                        .gap(px(4.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |tela, _, _, cx| tela.alternar(&alternar, cx)))
                        .child(
                            div()
                                .size(px(LADO_DA_MINIATURA))
                                .rounded(crate::tema::canto(6.))
                                .overflow_hidden()
                                .bg(tema.muted)
                                .border_2()
                                .border_color(if marcada { tema.primary } else { tema.border })
                                .flex()
                                .items_center()
                                .justify_center()
                                .children(
                                    miniatura
                                        .map(|m| img(m).size_full().object_fit(ObjectFit::Cover)),
                                ),
                        )
                        .child(
                            Checkbox::new(SharedString::from(format!("projecao-marca-{id}")))
                                .checked(marcada)
                                .label(foto.nome.clone())
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    // O cartão em volta também alterna: o clique para aqui.
                                    cx.stop_propagation();
                                    tela.alternar(&id, cx)
                                })),
                        )
                }),
            ));

        // Escolhidas, na ordem do vídeo
        let total = self.escolhidas.len();
        let lista = v_flex()
            .id("projecao-escolhidas")
            .flex_1()
            .overflow_y_scroll()
            .gap(px(2.))
            .children(self.escolhidas.iter().enumerate().map(|(i, id)| {
                let nome = por_id
                    .get(id.as_str())
                    .map(|f| f.nome.clone())
                    .unwrap_or_default();
                let tirar = id.clone();
                h_flex()
                    .gap(px(4.))
                    .child(
                        div()
                            .w(px(22.))
                            .text_xs()
                            .text_color(tema.muted_foreground)
                            .child(format!("{}", i + 1)),
                    )
                    .child(div().flex_1().truncate().text_sm().child(nome))
                    .child(
                        estilo::botao_icone_pequeno(
                            SharedString::from(format!("projecao-sobe-{i}")),
                            Icone::ArrowUp,
                        )
                        .tooltip("Mais cedo no vídeo")
                        .on_click(cx.listener(move |tela, _, _, cx| tela.mover(i, true, cx))),
                    )
                    .child(
                        estilo::botao_icone_pequeno(
                            SharedString::from(format!("projecao-desce-{i}")),
                            Icone::ArrowDown,
                        )
                        .tooltip("Mais tarde no vídeo")
                        .on_click(cx.listener(move |tela, _, _, cx| tela.mover(i, false, cx))),
                    )
                    .child(
                        estilo::botao_icone_pequeno(
                            SharedString::from(format!("projecao-tira-{i}")),
                            Icone::Minus,
                        )
                        .tooltip("Tirar do vídeo")
                        .on_click(cx.listener(move |tela, _, _, cx| tela.alternar(&tirar, cx))),
                    )
            }));
        let direita = v_flex()
            .w(px(320.))
            .flex_none()
            .h_full()
            .gap(px(8.))
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("No vídeo · {total} fotos")),
                    )
                    .child(
                        estilo::botao_fantasma_pequeno("projecao-limpar", cx)
                            .child("Limpar")
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.escolhidas.clear();
                                cx.notify();
                            })),
                    ),
            )
            .child(lista)
            .child(div().text_sm().child("Nome do vídeo"))
            .child(estilo::campo(Input::new(&self.nome)))
            .child(
                div()
                    .text_xs()
                    .text_color(tema.muted_foreground)
                    .child(format!(
                        "O vídeo vai se chamar \u{201c}{}\u{201d}.",
                        self.titulo_do_video(cx)
                    )),
            )
            .child(estilo::desligado(
                estilo::botao_primario("projecao-montar", cx)
                    .w_full()
                    .child(if total == 0 {
                        "Escolha as fotos".to_string()
                    } else {
                        format!("Montar projeção ({total} fotos)")
                    })
                    .on_click(cx.listener(|tela, _, _, cx| tela.montar(cx))),
                total == 0,
            ));

        v_flex()
            .size_full()
            .gap(px(12.))
            .child(
                h_flex()
                    .justify_between()
                    .child(self.cabecalho(
                        "Escolha as fotos de uma ou várias sessões, na ordem em que vão aparecer.",
                        cx,
                    ))
                    .child(
                        estilo::botao_contorno_pequeno("projecao-todas", cx)
                            .child("Todas desta sessão")
                            .on_click(cx.listener(|tela, _, _, cx| tela.todas_do_grupo(cx))),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap(px(16.))
                    .child(sessoes)
                    .child(grade)
                    .child(direita),
            )
            // No pé: o aviso que chega não empurra a tela (dono, 10/10/2026).
            .children(self.aviso(cx))
            .into_any_element()
    }

    fn render_projetor(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let tema = cx.theme().clone();
        let gerando = self.geracao.is_some();

        let modelos = v_flex()
            .w(px(260.))
            .flex_none()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Modelo do projetor"),
            )
            .children(MODELOS.iter().enumerate().map(|(i, (_, nome, descricao))| {
                let aceso = i == self.modelo;
                estilo::opcao_do_dialogo(SharedString::from(format!("projecao-modelo-{i}")), cx)
                    .when(aceso, |o| o.border_color(tema.primary).border_2())
                    .child(div().font_weight(FontWeight::MEDIUM).child(*nome))
                    .child(
                        div()
                            .text_xs()
                            .text_color(tema.muted_foreground)
                            .child(*descricao),
                    )
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        if tela.modelo != i && tela.geracao.is_none() {
                            tela.modelo = i;
                            tela.montar_a_previa(cx);
                        }
                    }))
            }));

        let palco: gpui_kit::AnyElement = match &self.previa {
            Previa::Pronta { .. } => match self.quadro_da_vez() {
                Some(quadro) => img(quadro)
                    .max_w_full()
                    .max_h_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => div()
                    .text_color(gpui_kit::white())
                    .child("Desenhando a prévia…")
                    .into_any_element(),
            },
            Previa::Montando | Previa::Nada => div()
                .text_color(gpui_kit::white())
                .child("Montando o projetor…")
                .into_any_element(),
            Previa::Falhou(motivo) => div()
                .text_color(gpui_kit::white())
                .child(format!("A prévia não abriu: {motivo}"))
                .into_any_element(),
        };
        let (duracao_ms, slides) = match self.previa {
            Previa::Pronta { duracao_ms, slides } => (duracao_ms, slides),
            _ => (0, self.reveladas.len()),
        };
        let centro = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(
                div()
                    .w_full()
                    .h(px(420.))
                    .rounded(crate::tema::canto(8.))
                    .bg(gpui_kit::black())
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(palco),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        estilo::botao_contorno_pequeno("projecao-tocar", cx)
                            .child(if self.tocando { "Pausar" } else { "Tocar" })
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.tocando = !tela.tocando;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(tema.muted_foreground)
                            .child(format!(
                                "{} / {} · {slides} slides · prévia rápida 640 px",
                                relogio(self.momento_ms),
                                relogio(duracao_ms)
                            )),
                    ),
            );

        let formatos = v_flex()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Gerar o vídeo"),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .children(FORMATOS.iter().enumerate().map(|(i, (_, nome))| {
                        estilo::desligado(
                            estilo::botao_primario(
                                SharedString::from(format!("projecao-gerar-{i}")),
                                cx,
                            )
                            .child(*nome)
                            .on_click(cx.listener(move |tela, _, _, cx| tela.gerar(i, cx))),
                            gerando || !matches!(self.previa, Previa::Pronta { .. }),
                        )
                    })),
            )
            .children(self.geracao.as_ref().map(|g| {
                v_flex()
                    .gap(px(6.))
                    .child(
                        h_flex()
                            .justify_between()
                            .child(div().text_sm().child(format!(
                                "Gerando {} · {}",
                                FORMATOS[g.formato].1, g.mensagem
                            )))
                            .child(
                                estilo::botao_contorno_pequeno("projecao-cancelar", cx)
                                    .child("Cancelar")
                                    .on_click(cx.listener(|tela, _, _, cx| tela.cancelar(cx))),
                            ),
                    )
                    .child(
                        Progress::new("projecao-andamento")
                            .value((g.fracao.unwrap_or(0.0) * 100.0).clamp(0.0, 100.0) as f32)
                            .h(px(6.)),
                    )
            }))
            .children(self.prontos.iter().enumerate().map(|(i, arquivo)| {
                let nome = arquivo
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let mostrar = arquivo.clone();
                h_flex()
                    .gap(px(8.))
                    .child(
                        Icon::new(Icone::CircleCheck)
                            .size(px(16.))
                            .text_color(tema.success),
                    )
                    .child(div().flex_1().truncate().text_sm().child(nome))
                    .child(
                        estilo::botao_contorno_pequeno(
                            SharedString::from(format!("projecao-mostrar-{i}")),
                            cx,
                        )
                        .child("Mostrar na pasta")
                        .on_click(move |_, _, cx| cx.reveal_path(&mostrar)),
                    )
            }));

        v_flex()
            .size_full()
            .gap(px(12.))
            .child(
                h_flex()
                    .justify_between()
                    .child(self.cabecalho(
                        &format!(
                            "{} · {} fotos",
                            self.titulo_do_video(cx),
                            self.reveladas.len()
                        ),
                        cx,
                    ))
                    .child(estilo::desligado(
                        estilo::botao_contorno_pequeno("projecao-trocar", cx)
                            .icon(Icon::new(Icone::ArrowLeft))
                            .child("Trocar fotos")
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.programa_da_previa = None;
                                tela.previa = Previa::Nada;
                                tela.etapa = Etapa::Escolha;
                                cx.notify();
                            })),
                        gerando,
                    )),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(modelos)
                    .child(centro),
            )
            .child(formatos)
            // No pé: o aviso que chega não empurra a tela (dono, 10/10/2026).
            .children(self.aviso(cx))
            .into_any_element()
    }
}

impl Render for Projecao {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme().clone();
        let conteudo = match self.etapa {
            Etapa::Escolha => self.render_escolha(cx),
            Etapa::Revelando { feitas, total } => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .child(div().child(format!("Revelando as fotos: {feitas} de {total}")))
                .child(
                    div().w(px(360.)).child(
                        Progress::new("projecao-revelando")
                            .value(if total == 0 {
                                0.0
                            } else {
                                feitas as f32 * 100.0 / total as f32
                            })
                            .h(px(6.)),
                    ),
                )
                .into_any_element(),
            Etapa::Projetor => self.render_projetor(cx),
        };
        div()
            .size_full()
            .bg(tema.background)
            .text_color(tema.foreground)
            .p(px(20.))
            .child(conteudo)
    }
}

// ── Contas soltas ───────────────────────────────────────────────────────

/// As sessões do catálogo, com as fotos de cada uma (a mais nova primeiro, como a lista do
/// catálogo vem). A sessão mais recente fica em cima; fotos sem sessão, por último.
fn agrupar(fotos: &[FotoDoCatalogo], titulos: &HashMap<String, String>) -> Vec<Grupo> {
    let mut grupos: Vec<Grupo> = Vec::new();
    let mut posicao: HashMap<Option<String>, usize> = HashMap::new();
    for (i, foto) in fotos.iter().enumerate() {
        let chave = foto.sessao.clone();
        let g = *posicao.entry(chave.clone()).or_insert_with(|| {
            let titulo = match &chave {
                Some(id) => titulos
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| format!("Sessão {}", &id[..id.len().min(8)])),
                None => "Fotos sem sessão".to_string(),
            };
            grupos.push(Grupo {
                sessao: chave.clone(),
                titulo,
                fotos: Vec::new(),
            });
            grupos.len() - 1
        });
        grupos[g].fotos.push(i);
    }
    // As sem sessão vão para o fim.
    grupos.sort_by_key(|g| g.sessao.is_none());
    grupos
}

fn nome_do_video(titulo: &str, modelo: usize, formato: usize) -> String {
    let titulo: String = titulo
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let titulo = titulo.trim();
    let titulo = if titulo.is_empty() { "Sessão" } else { titulo };
    format!(
        "{titulo} — projeção {} {}.mp4",
        MODELOS_NO_ARQUIVO[modelo], FORMATOS[formato].0
    )
}

fn com_sufixo(arquivo: &std::path::Path, sufixo: &str) -> PathBuf {
    let tronco = arquivo
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    arquivo.with_file_name(format!("{tronco}{sufixo}.mp4"))
}

fn sem_sufixo(arquivo: &std::path::Path, sufixo: &str) -> PathBuf {
    let tronco = arquivo
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tronco = tronco.strip_suffix(sufixo).unwrap_or(&tronco).to_string();
    arquivo.with_file_name(format!("{tronco}.mp4"))
}

/// O vídeo pela metade e o projeto dele (`.ecproj`), quando o vídeo não sai.
fn apagar_o_pela_metade(gerando: &std::path::Path) {
    let _ = std::fs::remove_file(gerando);
    let _ = std::fs::remove_file(gerando.with_extension("ecproj"));
}

fn relogio(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn hoje() -> String {
    chrono::Local::now().format("%d/%m/%Y").to_string()
}

/// O espaço livre no disco da pasta: o do disco montado mais perto dela.
fn espaco_livre(pasta: &std::path::Path) -> Option<u64> {
    let discos = sysinfo::Disks::new_with_refreshed_list();
    discos
        .list()
        .iter()
        .filter(|d| pasta.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

fn centro(texto: &str, cor: gpui_kit::Hsla) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(cor)
        .child(texto.to_owned())
}

/// Roda um futuro num tokio próprio, de uma thread só: a janela não segura o do app.
fn em_tokio<T>(futuro: impl std::future::Future<Output = Result<T, String>>) -> Result<T, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("não deu para começar: {e}"))?
        .block_on(futuro)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn foto(id: &str, sessao: Option<&str>) -> FotoDoCatalogo {
        FotoDoCatalogo {
            id: id.into(),
            nome: format!("{id}.jpg"),
            sessao: sessao.map(str::to_owned),
            importada: chrono::Utc::now(),
            miniatura: PathBuf::from(format!("/m/{id}.jpg")),
        }
    }

    #[test]
    fn as_fotos_se_agrupam_por_sessao_com_o_titulo_do_site() {
        let fotos = [
            foto("a", Some("s1")),
            foto("b", None),
            foto("c", Some("s2")),
            foto("d", Some("s1")),
        ];
        let titulos = HashMap::from([("s1".to_string(), "Ensaio da Ana".to_string())]);
        let grupos = agrupar(&fotos, &titulos);
        let resumo: Vec<(&str, Vec<usize>)> = grupos
            .iter()
            .map(|g| (g.titulo.as_str(), g.fotos.clone()))
            .collect();
        assert_eq!(
            resumo,
            [
                ("Ensaio da Ana", vec![0, 3]),
                ("Sessão s2", vec![2]),
                ("Fotos sem sessão", vec![1]),
            ]
        );
    }

    #[test]
    fn o_video_e_gravado_com_gerando_ate_terminar() {
        let final_ = PathBuf::from("/p").join(nome_do_video("Ensaio: Souza/2026", 2, 1));
        assert_eq!(
            final_,
            PathBuf::from("/p/Ensaio- Souza-2026 — projeção prata 9x16.mp4")
        );
        let gerando = com_sufixo(&final_, " (gerando)");
        assert_eq!(
            gerando,
            PathBuf::from("/p/Ensaio- Souza-2026 — projeção prata 9x16 (gerando).mp4")
        );
        assert_eq!(sem_sufixo(&gerando, " (gerando)"), final_);
    }

    #[test]
    fn o_relogio_da_previa() {
        assert_eq!(relogio(0), "0:00");
        assert_eq!(relogio(65_400), "1:05");
    }
}
