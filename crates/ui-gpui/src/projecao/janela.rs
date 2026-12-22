//! 🪟 A janela da Projeção vintage (#99), em duas etapas, como a da Beta:
//!
//! 1. **Escolha:** à esquerda, as sessões; no meio, as fotos da sessão marcada, cada uma com a
//!    caixa de marcar; à direita, as escolhidas na ordem do vídeo (setas para mudar a ordem) e o
//!    nome do vídeo. "Montar projeção" revela as fotos e abre o projetor.
//! 2. **Projetor:** os quatro modelos, a prévia tocando (640 px, dez quadros por segundo, com o som do projetor) e os
//!    três formatos do vídeo, um por vez, com andamento e Cancelar. Os vídeos prontos ficam
//!    listados, com "Mostrar na pasta".
//!
//! # As sessões vêm do site
//!
//! 🚨 A primeira versão só lia o catálogo deste computador, e o dono abriu a janela no Mac dele
//! com dezenas de sessões no site e leu *"Ainda não há fotos neste computador"* (18/12/2026). As
//! fotos das sessões dos clientes moram no **pós-venda**: a lista é a das Sessões do app, cada
//! sessão abre pelo mesmo `abrir_galeria` da tela da sessão, a miniatura vem pela mesma porta, e a
//! foto sai revelada pelo **mesmo caminho do "Exportar"** ([`Exportador`]), sempre limpa: o vídeo é
//! publicação do estúdio, não entrega ao cliente, e a prévia marcada saía "zebrada" (18/12/2026).
//! As fotos importadas neste computador sem sessão no site entram por último, pelo catálogo.
//!
//! Tudo o que demora roda fora da janela e volta por canais que a janela colhe a cada [`PASSO`].

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use adapters::view_models::PhotoViewModel;
use biblioteca_core::sessoes::{self as lista, Criterio, FaixaDeDatas, SessaoFotografica};
use domain::entities::Preset;
use domain::services::pos_venda::{GaleriaAberta, Sessao};
use domain::value_objects::ExportOptions;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme, Icon};
use gpui_kit::{
    div, img, prelude::*, px, Context, Entity, FontWeight, ObjectFit, RenderImage, SharedString,
    Task, WeakEntity, Window,
};

use super::catalogo::{self, FotoDaProjecao, FotoDoCatalogo, Origem};
use super::programa::{self, Aberto, Evento};
use crate::app::Aplicativo;
use crate::estilo;
use crate::exportacao::porta::{self as exportar, Andamento, Exportador, Saida};
use crate::pos_venda::porta::{Publicador, Recado as DoSite};
use crate::recursos::Icone;
use crate::revelacao::persistencia;
use crate::sessoes::periodo::{self, EstadoDoPeriodo};

/// De quanto em quanto a janela colhe o que chegou e anda a prévia.
const PASSO: Duration = Duration::from_millis(40);
/// Os quadros da prévia vêm de décimo em décimo de segundo: de meio em meio, a troca de slide
/// (o slide subindo, o clarão da lâmpada, o novo caindo, uns 0,4 s) caía entre dois quadros e
/// nunca aparecia (dono, 18/12/2026: *"ainda não vi as transições"*). O motor faz um quadro em
/// ~45 ms, folgado para 10 por segundo.
const QUADRO_MS: u64 = 100;
/// Quantos quadros a prévia pede adiante do que mostra.
const ADIANTE: u64 = 6;
/// Quantas fotos de uma sessão a grade mostra.
const FOTOS_NA_GRADE: usize = 240;
/// O lado da miniatura na grade.
const LADO_DA_MINIATURA: f32 = 132.;
/// Segundos de cada slide (o padrão do motor).
const SEGUNDOS_POR_SLIDE: f64 = 5.0;
/// O lado maior da foto revelada para o vídeo (o maior formato é 1280, com folga para a sala 3D).
const LADO_MAIOR: u32 = 1920;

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

/// 🎛️ As cores do filme (a palavra do `--cor` e o nome), trocáveis por cima do preset.
const CORES: [(&str, &str); 3] = [
    ("quente", "Quente"),
    ("desbotado", "Desbotada"),
    ("prata", "Prata"),
];
/// Onde a luz cai (a palavra do `--parede` e o nome).
const PAREDES: [(&str, &str); 4] = [
    ("escuro", "No escuro"),
    ("parede", "Na parede"),
    ("tela", "Na tela"),
    ("sala-3d", "Sala 3D"),
];

/// As peças de um preset, como o operador as deixou: índices de [`CORES`] e [`PAREDES`] e os
/// três interruptores. Escolher um modelo põe as dele (as mesmas de `projetor::Modelo::ajustes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pecas {
    cor: usize,
    parede: usize,
    chuvisco: bool,
    poeira: bool,
    lente: bool,
}

impl Pecas {
    fn do_modelo(modelo: usize) -> Self {
        let (cor, parede, lente, poeira) = match modelo {
            0 => (0, 1, true, true),
            1 => (1, 2, true, true),
            2 => (2, 0, false, true),
            _ => (0, 3, false, false),
        };
        Self {
            cor,
            parede,
            chuvisco: true,
            poeira,
            lente,
        }
    }

    /// As opções da linha de comando, por cima do `--modelo`.
    fn args(self) -> Vec<String> {
        let sim = |v: bool| if v { "sim" } else { "nao" }.to_string();
        vec![
            "--cor".into(),
            CORES[self.cor].0.into(),
            "--parede".into(),
            PAREDES[self.parede].0.into(),
            "--chuvisco".into(),
            sim(self.chuvisco),
            "--poeira".into(),
            sim(self.poeira),
            "--lente".into(),
            sim(self.lente),
        ]
    }
}

/// Os formatos: a palavra do `--formato` (que é também o pedaço do nome do arquivo) e o nome.
/// 📱 Todos os formatos do TikTok, do Instagram e do YouTube, em 1080, o vertical primeiro: a
/// Projeção existe para as publicações do estúdio (dono, 18/12/2026: *"preciso gerar mais
/// publicações e mídias sociais"* e *"temos que ter todos os formatos"*). A palavra do
/// `--formato`, a proporção, onde se publica e o tamanho.
const FORMATOS: [(&str, &str, &str, (u32, u32)); 4] = [
    (
        "9x16",
        "9:16",
        "TikTok, Reels, Stories e Shorts",
        (1080, 1920),
    ),
    (
        "4x5",
        "4:5",
        "Feed do Instagram e do Facebook",
        (1080, 1350),
    ),
    ("1x1", "1:1", "Quadrado do feed", (1080, 1080)),
    ("16x9", "16:9", "YouTube e TV", (1920, 1080)),
];

/// O que a Projeção usa do app: as sessões do site e o "Exportar". Sem elas (o binário avulso),
/// só o catálogo deste computador.
pub struct Fontes {
    /// Quem tem a conta do site (lida na hora de cada pedido: ela renova sozinha).
    pub raiz: WeakEntity<Aplicativo>,
    pub publicador: Arc<dyn Publicador>,
    pub exportador: Arc<dyn Exportador>,
    /// As sessões da lista do app, na ordem dela (com e-mail, WhatsApp e data, para a busca).
    pub sessoes: Vec<SessaoFotografica>,
    /// As predefinições da Revelação (sistema e operador): cada foto do vídeo pode trocar a sua.
    pub presets: Vec<Preset>,
}

/// O que volta dos trabalhos de fundo.
enum Recado {
    Catalogo(Result<Vec<FotoDoCatalogo>, String>),
    Miniatura(String, Option<Arc<RenderImage>>),
    /// A foto grande do zoom, já revelada e decodificada.
    Grande(String, Option<Arc<RenderImage>>),
    Revelando(usize),
    Reveladas(Result<Vec<FotoDaProjecao>, String>),
    /// Da prévia de uma montagem (`revisao`): os quadros chegam já decodificados.
    DaPrevia(u64, Evento, Option<Arc<RenderImage>>),
    DaGeracao(Evento),
}

/// De onde vem uma foto da escolha.
#[derive(Clone)]
enum Fonte {
    /// Do catálogo deste computador: a miniatura no disco.
    Local(PathBuf),
    /// Do site: a foto como a grade da sessão a tem (com a revelação e se foi levada).
    Site(Box<PhotoViewModel>),
}

/// Uma foto que pode entrar no vídeo.
#[derive(Clone)]
struct Item {
    nome: String,
    fonte: Fonte,
}

/// Uma sessão da lista.
struct Grupo {
    titulo: String,
    /// A sessão como a lista do app a tem (busca e período); `None` = fotos deste computador.
    sessao: Option<SessaoFotografica>,
    /// A sessão no site; `None` = fotos deste computador.
    galeria: Option<String>,
    /// Os ids das fotos, na ordem da sessão. `None` = ainda não abriu.
    itens: Option<Vec<String>>,
    falhou: Option<String>,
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

/// A revelação das escolhidas, nas duas fontes ao mesmo tempo.
#[derive(Default)]
struct Revelacao {
    locais: Option<Vec<FotoDaProjecao>>,
    /// Do site: o destino de cada uma pelo id da escolha.
    do_site: HashMap<String, PathBuf>,
    site_terminou: bool,
    feitas_no_site: usize,
    feitas_locais: usize,
    falhas: Vec<String>,
}

pub struct Projecao {
    catalogo_raiz: PathBuf,
    fontes: Option<Fontes>,
    lendo_o_catalogo: bool,
    grupos: Vec<Grupo>,
    grupo: usize,
    itens: HashMap<String, Item>,
    miniaturas: HashMap<String, Option<Arc<RenderImage>>>,
    pedidas: HashSet<String>,
    escolhidas: Vec<String>,
    /// A sessão aberta na lista do app: as fotos dela entram escolhidas quando ela abrir.
    sessao_inicial: Option<String>,
    nome: Entity<InputState>,
    /// 🔎 A busca das sessões: título, e-mail ou telefone, a mesma da tela de Sessões (dono,
    /// 18/12/2026: *"tinha que ter filtro de datas e nome do cliente"*).
    busca: Entity<InputState>,
    /// 📅 O período de criação das sessões; `None` = todas.
    faixa: Option<FaixaDeDatas>,
    /// O calendário aberto (o mês desenhado e o primeiro clique de um intervalo).
    periodo_aberto: Option<EstadoDoPeriodo>,
    _busca_ativa: gpui_kit::Subscription,
    /// 🔍 A foto aberta no zoom (dono, 18/12/2026: *"preciso de um zoom"*): a revelada grande,
    /// com as setas para a vizinha e o "pôr no vídeo" ali mesmo.
    zoom: Option<String>,
    /// 🎨 A revelação trocada de cada foto do vídeo: o índice em `Fontes::presets` (dono,
    /// 18/12/2026: *"os funcionários podem querer usar outros efeitos de revelação"*). Sem
    /// entrada, a foto vai com a revelação da sessão.
    revelacoes: HashMap<String, usize>,
    grandes: HashMap<String, Option<Arc<RenderImage>>>,
    /// 🔁 Com que revelação está a grande de cada foto, e com qual se está revelando agora.
    /// A última escolha sempre vale: trocar de novo com uma revelação ainda a caminho era
    /// descartado, e a foto ficava com a anterior (dono, 18/12/2026: *"os efeitos dos presets
    /// não estão sendo aplicados"*).
    versao_grande: HashMap<String, Option<usize>>,
    revelando_grande: HashMap<String, Option<usize>>,
    /// A revelação que o zoom pediu ao "Exportar": o destino de cada foto pelo id dela.
    zoom_destinos: HashMap<PathBuf, String>,
    zoom_andamento: (Sender<Andamento>, Receiver<Andamento>),
    /// O nome do vídeo quando o campo fica vazio: o da sessão que veio aberta, ou o compilado.
    nome_padrao: String,
    etapa: Etapa,
    revelacao: Revelacao,
    reveladas: Vec<FotoDaProjecao>,
    modelo: usize,
    /// O formato escolhido (de [`FORMATOS`]): a prévia já toca nele, e "Gerar" grava nele.
    formato: usize,
    /// As peças do preset, trocáveis uma a uma.
    pecas: Pecas,
    previa: Previa,
    programa_da_previa: Option<Aberto>,
    revisao: u64,
    quadros: HashMap<u64, Arc<RenderImage>>,
    quadros_pedidos: HashSet<u64>,
    momento_ms: u64,
    tocando: bool,
    /// O som do projetor, tocado junto da prévia.
    som: super::som::SomDaPrevia,
    /// Onde o motor grava o som da prévia montada.
    wav_da_previa: Option<PathBuf>,
    geracao: Option<Geracao>,
    prontos: Vec<PathBuf>,
    aviso: Option<(String, bool)>,
    recados: (Sender<Recado>, Receiver<Recado>),
    do_site: (Sender<DoSite>, Receiver<DoSite>),
    /// A galeria que cada pedido de abertura espera, na ordem (o recado não diz qual é).
    abrindo: Vec<String>,
    andamento: (Sender<Andamento>, Receiver<Andamento>),
    _colheita: Option<Task<()>>,
}

impl Projecao {
    pub fn nova(
        catalogo_raiz: PathBuf,
        fontes: Option<Fontes>,
        sessao: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let nome = cx.new(|cx| InputState::new(window, cx).placeholder("Sem nome, usa o de baixo"));
        let busca = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Cliente, e-mail, telefone ou título")
        });
        // A lista se refaz a cada letra, como a de Sessões.
        let busca_ativa = cx.subscribe_in(&busca, window, |_, _, evento: &InputEvent, _, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        });
        let grupos = fontes
            .as_ref()
            .map(|f| {
                f.sessoes
                    .iter()
                    .map(|s| Grupo {
                        titulo: s.titulo.clone(),
                        sessao: Some(s.clone()),
                        galeria: Some(s.id.clone()),
                        itens: None,
                        falhou: None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut projecao = Self {
            catalogo_raiz,
            fontes,
            lendo_o_catalogo: true,
            grupos,
            grupo: 0,
            itens: HashMap::new(),
            miniaturas: HashMap::new(),
            pedidas: HashSet::new(),
            escolhidas: Vec::new(),
            sessao_inicial: sessao,
            nome,
            busca,
            faixa: None,
            periodo_aberto: None,
            _busca_ativa: busca_ativa,
            zoom: None,
            revelacoes: HashMap::new(),
            grandes: HashMap::new(),
            versao_grande: HashMap::new(),
            revelando_grande: HashMap::new(),
            zoom_destinos: HashMap::new(),
            zoom_andamento: channel(),
            nome_padrao: format!("Compilado de {}", hoje()),
            etapa: Etapa::Escolha,
            revelacao: Revelacao::default(),
            reveladas: Vec::new(),
            modelo: 0,
            formato: 0,
            pecas: Pecas::do_modelo(0),
            previa: Previa::Nada,
            programa_da_previa: None,
            revisao: 0,
            quadros: HashMap::new(),
            quadros_pedidos: HashSet::new(),
            momento_ms: 0,
            tocando: true,
            som: Default::default(),
            wav_da_previa: None,
            geracao: None,
            prontos: Vec::new(),
            aviso: None,
            recados: channel(),
            do_site: channel(),
            abrindo: Vec::new(),
            andamento: channel(),
            _colheita: None,
        };
        // A sessão aberta no app vem marcada e aberta; senão, a primeira da lista.
        if let Some(i) = projecao.sessao_inicial.as_deref().and_then(|s| {
            projecao
                .grupos
                .iter()
                .position(|g| g.galeria.as_deref() == Some(s))
        }) {
            projecao.grupo = i;
            projecao.nome_padrao = projecao.grupos[i].titulo.clone();
        } else {
            projecao.sessao_inicial = None;
        }
        projecao.abrir_o_grupo(cx);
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

    /// A conta do site agora (ela renova sozinha no app).
    fn conta(&self, cx: &Context<Self>) -> Option<Sessao> {
        let raiz = self.fontes.as_ref()?.raiz.upgrade()?;
        raiz.read(cx).sessao().cloned()
    }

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

    /// Abre a sessão marcada no site, se ainda não abriu; e pede as miniaturas dela.
    fn abrir_o_grupo(&mut self, cx: &mut Context<Self>) {
        let Some(grupo) = self.grupos.get_mut(self.grupo) else {
            return;
        };
        if grupo.itens.is_some() {
            self.pedir_miniaturas(cx);
            return;
        }
        let Some(galeria) = grupo.galeria.clone() else {
            return;
        };
        if self.abrindo.contains(&galeria) {
            return;
        }
        let (Some(conta), Some(fontes)) = (self.conta(cx), self.fontes.as_ref()) else {
            if let Some(g) = self.grupos.get_mut(self.grupo) {
                g.falhou =
                    Some("Entre na conta do site no VintageLightbox para ver as sessões.".into());
            }
            return;
        };
        self.abrindo.push(galeria.clone());
        fontes
            .publicador
            .abrir_galeria(conta, galeria, self.do_site.0.clone());
    }

    /// A sessão chegou do site: as fotos que podem entrar num vídeo (sem as apagadas e as
    /// rejeitadas), na ordem da sessão.
    fn chegou_a_galeria(&mut self, aberta: GaleriaAberta, cx: &mut Context<Self>) {
        let galeria = aberta.galeria.id.clone();
        self.abrindo.retain(|g| g != &galeria);
        let mut fotos: Vec<_> = aberta
            .fotos
            .iter()
            .filter(|f| !f.apagada && !f.rejeitada)
            .collect();
        fotos.sort_by_key(|f| f.ordem);
        let ids: Vec<String> = fotos
            .iter()
            .map(|foto| {
                let vm = crate::app::do_site_para_a_grade(foto, Some(galeria.clone()));
                let id = vm.id.clone();
                self.itens.insert(
                    id.clone(),
                    Item {
                        nome: foto.arquivo.clone(),
                        fonte: Fonte::Site(Box::new(vm)),
                    },
                );
                id
            })
            .collect();
        if self.sessao_inicial.as_deref() == Some(galeria.as_str()) {
            self.sessao_inicial = None;
            for id in &ids {
                if !self.escolhidas.contains(id) {
                    self.escolhidas.push(id.clone());
                }
            }
        }
        if let Some(g) = self
            .grupos
            .iter_mut()
            .find(|g| g.galeria.as_deref() == Some(galeria.as_str()))
        {
            g.itens = Some(ids);
            g.falhou = None;
        }
        self.pedir_miniaturas(cx);
    }

    fn pedir_miniaturas(&mut self, cx: &mut Context<Self>) {
        let Some(ids) = self.grupos.get(self.grupo).and_then(|g| g.itens.clone()) else {
            return;
        };
        let faltam: Vec<String> = ids
            .into_iter()
            .take(FOTOS_NA_GRADE)
            .filter(|id| !self.pedidas.contains(id))
            .collect();
        if faltam.is_empty() {
            return;
        }
        self.pedidas.extend(faltam.iter().cloned());
        let mut locais = Vec::new();
        for id in faltam {
            match self.itens.get(&id).map(|i| i.fonte.clone()) {
                Some(Fonte::Local(caminho)) => locais.push((id, caminho)),
                Some(Fonte::Site(vm)) => {
                    if let (Some(conta), Some(fontes), Some(no_site)) = (
                        self.conta(cx),
                        self.fontes.as_ref(),
                        vm.pos_venda_foto_id.clone(),
                    ) {
                        fontes
                            .publicador
                            .miniatura(conta, no_site, self.do_site.0.clone());
                    }
                }
                None => {}
            }
        }
        if locais.is_empty() {
            return;
        }
        let enviar = self.recados.0.clone();
        // A miniatura que o app já fez (o cache de prévias do catálogo); sem ela, o arquivo.
        let cache = infrastructure::cache::preview_manager::PreviewManager::new_with_path(
            self.catalogo_raiz.join("Previews.lrdata"),
        );
        std::thread::spawn(move || {
            for (id, caminho) in locais {
                let catalogo_id = id.trim_start_matches(PREFIXO_LOCAL).to_string();
                let imagem = cache
                    .get_thumbnail(&catalogo_id)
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
        self.revelacao = Revelacao::default();
        let destino = catalogo::pasta_das_reveladas(&self.catalogo_raiz);

        // As do computador, pelo catálogo (o "Exportar" da foto local).
        let locais: Vec<String> = self
            .escolhidas
            .iter()
            .filter(|id| matches!(self.itens.get(*id).map(|i| &i.fonte), Some(Fonte::Local(_))))
            .map(|id| id.trim_start_matches(PREFIXO_LOCAL).to_string())
            .collect();
        if locais.is_empty() {
            self.revelacao.locais = Some(Vec::new());
        } else {
            let enviar = self.recados.0.clone();
            let raiz = self.catalogo_raiz.clone();
            let origem = Origem::Fotos(locais);
            let destino = destino.clone();
            std::thread::spawn(move || {
                let andamento = enviar.clone();
                let reveladas = em_tokio(async move {
                    let repositorio = catalogo::abrir_catalogo(&raiz).await?;
                    catalogo::revelar(repositorio, &origem, &destino, |feitas, _total| {
                        let _ = andamento.send(Recado::Revelando(feitas));
                    })
                    .await
                });
                let _ = enviar.send(Recado::Reveladas(reveladas));
            });
        }

        // As do site, pelo "Exportar": a levada sai limpa, a outra sai a prévia marcada (C27).
        let mut saidas = Vec::new();
        let pedidos: Vec<(String, Box<PhotoViewModel>, Option<Preset>)> = self
            .escolhidas
            .iter()
            .filter_map(|id| match self.itens.get(id) {
                Some(Item {
                    fonte: Fonte::Site(vm),
                    ..
                }) => Some((id.clone(), vm.clone(), self.preset_da(id).cloned())),
                _ => None,
            })
            .collect();
        for (id, vm, preset) in pedidos {
            let Some((arquivo, saida)) = saida_do_site(&vm, &destino, preset.as_ref()) else {
                continue;
            };
            self.revelacao.do_site.insert(id.clone(), arquivo.clone());
            match saida {
                None => self.revelacao.feitas_no_site += 1,
                Some(saida) => saidas.push(saida),
            }
        }
        if saidas.is_empty() {
            self.revelacao.site_terminou = true;
        } else if let (Some(fontes), Some(conta)) = (self.fontes.as_ref(), self.conta(cx)) {
            let _ = std::fs::create_dir_all(&destino);
            fontes.exportador.exportar(
                saidas,
                ExportOptions::default()
                    .with_quality(92)
                    .with_longest_edge(LADO_MAIOR),
                Some(conta),
                None,
                Arc::new(AtomicBool::new(false)),
                self.andamento.0.clone(),
            );
        } else {
            self.revelacao.site_terminou = true;
            self.revelacao
                .falhas
                .push("Entre na conta do site para revelar as fotos das sessões.".into());
        }
        self.etapa = Etapa::Revelando {
            feitas: 0,
            total: self.escolhidas.len(),
        };
        self.talvez_terminou_a_revelacao(cx);
        cx.notify();
    }

    /// As duas fontes terminaram? Junta as reveladas na ordem da escolha e abre o projetor.
    fn talvez_terminou_a_revelacao(&mut self, cx: &mut Context<Self>) {
        let feitas = self.revelacao.feitas_no_site + self.revelacao.feitas_locais;
        if let Etapa::Revelando { total, .. } = self.etapa {
            self.etapa = Etapa::Revelando { feitas, total };
        } else {
            return;
        }
        if !self.revelacao.site_terminou {
            return;
        }
        let Some(locais) = self.revelacao.locais.as_ref() else {
            return;
        };
        let locais: HashMap<String, FotoDaProjecao> = locais
            .iter()
            .map(|f| (format!("{PREFIXO_LOCAL}{}", f.id), f.clone()))
            .collect();
        let reveladas: Vec<FotoDaProjecao> = self
            .escolhidas
            .iter()
            .filter_map(|id| {
                if let Some(f) = locais.get(id) {
                    return Some(f.clone());
                }
                let arquivo = self.revelacao.do_site.get(id)?;
                arquivo.is_file().then(|| FotoDaProjecao {
                    id: id.clone(),
                    nome: self
                        .itens
                        .get(id)
                        .map(|i| i.nome.clone())
                        .unwrap_or_default(),
                    revelada: arquivo.clone(),
                })
            })
            .collect();
        let faltaram = self.escolhidas.len() - reveladas.len();
        if reveladas.is_empty() {
            self.etapa = Etapa::Escolha;
            let motivo = self
                .revelacao
                .falhas
                .first()
                .cloned()
                .unwrap_or_else(|| "Nenhuma das fotos escolhidas revelou.".into());
            self.aviso = Some((motivo, true));
            return;
        }
        if faltaram > 0 {
            self.aviso = Some((
                format!("{faltaram} foto(s) não revelaram e ficaram de fora do vídeo."),
                true,
            ));
        }
        self.reveladas = reveladas;
        self.etapa = Etapa::Projetor;
        self.montar_a_previa(cx);
    }

    fn montar_a_previa(&mut self, cx: &mut Context<Self>) {
        self.programa_da_previa = None;
        self.revisao += 1;
        self.quadros.clear();
        self.quadros_pedidos.clear();
        self.momento_ms = 0;
        self.som.esquecer();
        let Some(binario) = programa::binario() else {
            self.previa = Previa::Falhou("a Projeção não está disponível neste computador".into());
            return;
        };
        let pasta = self.pasta(cx).join(".previa");
        self.wav_da_previa = Some(pasta.join(".projetor").join("projetor.wav"));
        let mut args = vec![
            "previa".to_string(),
            "--pasta".into(),
            pasta.to_string_lossy().into_owned(),
            "--modelo".into(),
            MODELOS[self.modelo].0.into(),
            "--formato".into(),
            FORMATOS[self.formato].0.into(),
            "--segundos".into(),
            SEGUNDOS_POR_SLIDE.to_string(),
        ];
        args.extend(self.pecas.args());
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
        args.extend(self.pecas.args());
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
        while let Ok(recado) = self.do_site.1.try_recv() {
            mudou = true;
            self.colher_do_site(recado, cx);
        }
        while let Ok(andamento) = self.zoom_andamento.1.try_recv() {
            mudou = true;
            match andamento {
                Andamento::Feita { destino } => {
                    if let Some(id) = self.zoom_destinos.remove(&destino) {
                        abrir_grande(id, destino, self.recados.0.clone());
                    }
                }
                Andamento::Falhou { destino, .. } => {
                    if let Some(id) = self.zoom_destinos.remove(&destino) {
                        self.revelando_grande.remove(&id);
                        self.grandes.entry(id).or_insert(None);
                    }
                }
                _ => {}
            }
        }
        while let Ok(andamento) = self.andamento.1.try_recv() {
            mudou = true;
            match andamento {
                Andamento::Feita { .. } => self.revelacao.feitas_no_site += 1,
                Andamento::Falhou { erro, .. } => self.revelacao.falhas.push(erro),
                Andamento::Terminou { .. } => self.revelacao.site_terminou = true,
                Andamento::Comecou { .. } | Andamento::Livro { .. } => {}
            }
            self.talvez_terminou_a_revelacao(cx);
        }
        if matches!(self.etapa, Etapa::Projetor) && self.tocando {
            if let Previa::Pronta { duracao_ms, .. } = self.previa {
                // Espera o quadro de agora chegar, em vez de pular a troca; o som espera junto.
                let alvo = self.momento_ms / QUADRO_MS * QUADRO_MS;
                if duracao_ms > 0 && self.quadros.contains_key(&alvo) {
                    if !self.som.tocando() {
                        self.som.tocar_de(self.momento_ms);
                    }
                    let antes = self.momento_ms;
                    self.momento_ms = (self.momento_ms + PASSO.as_millis() as u64) % duracao_ms;
                    if self.momento_ms < antes {
                        // Deu a volta: o som recomeça do início, junto com a imagem.
                        self.som.tocar_de(0);
                    }
                    mudou = true;
                } else if self.som.tocando() {
                    self.som.parar();
                }
                for i in 0..=ADIANTE {
                    self.pedir_quadro(self.momento_ms + i * QUADRO_MS, duracao_ms);
                }
            }
        }
        if mudou {
            cx.notify();
        }
    }

    fn colher_do_site(&mut self, recado: DoSite, cx: &mut Context<Self>) {
        match recado {
            DoSite::Aberta(aberta) => self.chegou_a_galeria(*aberta, cx),
            DoSite::Miniatura { foto_id, bytes } => {
                let miniatura = image::load_from_memory(&bytes).ok().map(|imagem| {
                    crate::imagem::para_gpui(imagem.thumbnail(
                        (LADO_DA_MINIATURA * 2.) as u32,
                        (LADO_DA_MINIATURA * 2.) as u32,
                    ))
                });
                self.miniaturas.insert(
                    format!("{}{foto_id}", persistencia::PREFIXO_DO_SITE),
                    miniatura,
                );
            }
            DoSite::Falhou(motivo) => {
                // O recado não diz qual pedido falhou: uma miniatura que falha some sem aviso;
                // a sessão que estava abrindo diz o motivo.
                if let Some(galeria) = self.abrindo.first().cloned() {
                    if let Some(g) = self.grupos.iter_mut().find(|g| {
                        g.galeria.as_deref() == Some(galeria.as_str()) && g.itens.is_none()
                    }) {
                        self.abrindo.retain(|a| a != &galeria);
                        g.falhou = Some(format!("A sessão não abriu: {motivo}"));
                    }
                }
            }
            _ => {}
        }
    }

    fn colher(&mut self, recado: Recado, cx: &mut Context<Self>) {
        match recado {
            Recado::Catalogo(Ok(fotos)) => {
                self.lendo_o_catalogo = false;
                // As do computador que não estão numa sessão da lista vão para o fim, num grupo
                // só: as das sessões aparecem pelo site.
                let do_site: HashSet<&str> = self
                    .grupos
                    .iter()
                    .filter_map(|g| g.galeria.as_deref())
                    .collect();
                let ids: Vec<String> = fotos
                    .iter()
                    .filter(|f| !f.sessao.as_deref().is_some_and(|s| do_site.contains(s)))
                    .map(|f| {
                        let id = format!("{PREFIXO_LOCAL}{}", f.id);
                        self.itens.insert(
                            id.clone(),
                            Item {
                                nome: f.nome.clone(),
                                fonte: Fonte::Local(f.miniatura.clone()),
                            },
                        );
                        id
                    })
                    .collect();
                if !ids.is_empty() {
                    self.grupos.push(Grupo {
                        titulo: "Fotos deste computador".into(),
                        sessao: None,
                        galeria: None,
                        itens: Some(ids),
                        falhou: None,
                    });
                    if self.grupos.len() == 1 {
                        self.grupo = 0;
                    }
                    self.pedir_miniaturas(cx);
                }
            }
            Recado::Catalogo(Err(_)) => self.lendo_o_catalogo = false,
            Recado::Miniatura(id, miniatura) => {
                self.miniaturas.insert(id, miniatura);
            }
            Recado::Grande(id, imagem) => {
                let feita = self.revelando_grande.remove(&id).flatten();
                self.grandes.insert(id.clone(), imagem);
                self.versao_grande.insert(id.clone(), feita);
                // Trocou de novo enquanto esta vinha: revela a que vale agora.
                if feita != self.revelacoes.get(&id).copied() {
                    self.revelar_grande(id, cx);
                }
            }
            Recado::Revelando(feitas) => {
                self.revelacao.feitas_locais = feitas;
                self.talvez_terminou_a_revelacao(cx);
            }
            Recado::Reveladas(Ok(reveladas)) => {
                self.revelacao.feitas_locais = reveladas.len();
                self.revelacao.locais = Some(reveladas);
                self.talvez_terminou_a_revelacao(cx);
            }
            Recado::Reveladas(Err(motivo)) => {
                self.revelacao.falhas.push(motivo);
                self.revelacao.locais = Some(Vec::new());
                self.talvez_terminou_a_revelacao(cx);
            }
            Recado::DaPrevia(revisao, _, _) if revisao != self.revisao => {}
            Recado::DaPrevia(_, evento, quadro) => match evento {
                Evento::Aberta { duracao_ms, slides } => {
                    self.previa = Previa::Pronta { duracao_ms, slides };
                    if let Some(wav) = self.wav_da_previa.clone() {
                        self.som.carregar(&wav);
                    }
                    for i in 0..=ADIANTE {
                        self.pedir_quadro(i * QUADRO_MS, duracao_ms);
                    }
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
                self.aviso = Some((
                    format!("Vídeo {} pronto para publicar.", FORMATOS[g.formato].1),
                    false,
                ));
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

    /// A lista suspensa da revelação das `alvos`: "A da sessão" e as predefinições da Revelação.
    /// Mostra a comum a todas, ou "Várias". Sem foto do site entre elas, não aparece.
    fn menu_de_revelacao(
        &self,
        chave: String,
        alvos: Vec<String>,
        destaque: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let nomes: Vec<String> = self
            .fontes
            .as_ref()?
            .presets
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let alvos: Vec<String> = alvos
            .into_iter()
            .filter(|id| matches!(self.itens.get(id).map(|i| &i.fonte), Some(Fonte::Site(_))))
            .collect();
        if nomes.is_empty() || alvos.is_empty() {
            return None;
        }
        let atuais: HashSet<Option<usize>> = alvos
            .iter()
            .map(|id| self.revelacoes.get(id).copied())
            .collect();
        let comum = (atuais.len() == 1).then(|| atuais.into_iter().next().flatten());
        let rotulo = match comum {
            Some(None) => "A da sessão".to_string(),
            Some(Some(i)) => nomes.get(i).cloned().unwrap_or_default(),
            None => "Várias".to_string(),
        };
        let tela = cx.entity().downgrade();
        Some(
            (if destaque {
                estilo::botao_contorno_pequeno(SharedString::from(chave), cx)
                    .icon(Icon::new(Icone::SlidersHorizontal))
            } else {
                gpui_kit::component::button::Button::new(SharedString::from(chave))
                    .ghost()
                    .xsmall()
            })
            .child(
                h_flex()
                    .gap(px(4.))
                    .max_w(px(200.))
                    .child(div().truncate().child(rotulo))
                    .child(Icon::new(Icone::ChevronsUpDown).size(px(12.))),
            )
            .dropdown_menu(move |menu, _window, _cx| {
                let opcao = |nome: String, preset: Option<usize>| {
                    let tela = tela.clone();
                    let alvos = alvos.clone();
                    PopupMenuItem::new(nome)
                        .checked(comum == Some(preset))
                        .on_click(move |_, _, cx| {
                            let _ = tela.update(cx, |tela, cx| {
                                tela.trocar_revelacao(alvos.clone(), preset, cx)
                            });
                        })
                };
                let menu = menu
                    .scrollable(true)
                    .max_h(px(420.))
                    .item(opcao("A da sessão".into(), None))
                    .separator();
                nomes.iter().enumerate().fold(menu, |menu, (i, nome)| {
                    menu.item(opcao(nome.clone(), Some(i)))
                })
            })
            .into_any_element(),
        )
    }

    /// A predefinição trocada da foto `id`, se há.
    fn preset_da(&self, id: &str) -> Option<&Preset> {
        let i = *self.revelacoes.get(id)?;
        self.fontes.as_ref()?.presets.get(i)
    }

    /// Troca a revelação das `ids` (`None` = volta à da sessão) e refaz a prévia grande do zoom.
    fn trocar_revelacao(
        &mut self,
        ids: Vec<String>,
        preset: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            let antes = self.revelacoes.get(&id).copied();
            if antes == preset {
                continue;
            }
            match preset {
                Some(i) => self.revelacoes.insert(id.clone(), i),
                None => self.revelacoes.remove(&id),
            };
            // Revela já com a nova: a miniatura da lista e o zoom mostram a troca.
            self.revelar_grande(id, cx);
        }
        cx.notify();
    }

    /// A `arrastada` passa sobre a `alvo` na lista do vídeo: vai para o lugar dela. Diz se mudou.
    fn passar_sobre(&mut self, arrastada: &str, alvo: &str) -> bool {
        mover_para(&mut self.escolhidas, arrastada, alvo)
    }

    /// Abre a foto `id` no zoom e pede a revelada grande dela (a mesma que o vídeo vai usar).
    fn abrir_zoom(&mut self, id: String, cx: &mut Context<Self>) {
        self.zoom = Some(id.clone());
        self.revelar_grande(id, cx);
    }

    /// Revela a foto `id` em tamanho grande (com a revelação trocada, se há), para o zoom e para
    /// a miniatura da lista do vídeo.
    fn revelar_grande(&mut self, id: String, cx: &mut Context<Self>) {
        let quer = self.revelacoes.get(&id).copied();
        let em_dia = self.grandes.contains_key(&id) && self.versao_grande.get(&id) == Some(&quer);
        if !em_dia && !self.revelando_grande.contains_key(&id) {
            self.revelando_grande.insert(id.clone(), quer);
            match self.itens.get(&id).map(|i| i.fonte.clone()) {
                Some(Fonte::Site(vm)) => {
                    let destino = catalogo::pasta_das_reveladas(&self.catalogo_raiz);
                    let preset = self.preset_da(&id).cloned();
                    match saida_do_site(&vm, &destino, preset.as_ref()) {
                        Some((arquivo, None)) => abrir_grande(id, arquivo, self.recados.0.clone()),
                        Some((arquivo, Some(saida))) => {
                            if let (Some(fontes), Some(conta)) =
                                (self.fontes.as_ref(), self.conta(cx))
                            {
                                self.zoom_destinos.insert(arquivo, id);
                                fontes.exportador.exportar(
                                    vec![saida],
                                    ExportOptions::default()
                                        .with_quality(92)
                                        .with_longest_edge(LADO_MAIOR),
                                    Some(conta),
                                    None,
                                    Arc::new(AtomicBool::new(false)),
                                    self.zoom_andamento.0.clone(),
                                );
                            } else {
                                self.revelando_grande.remove(&id);
                            }
                        }
                        None => {
                            self.revelando_grande.remove(&id);
                        }
                    }
                }
                // A do computador: o arquivo dela, aberto grande.
                Some(Fonte::Local(caminho)) => abrir_grande(id, caminho, self.recados.0.clone()),
                None => {
                    self.revelando_grande.remove(&id);
                }
            }
        }
        cx.notify();
    }

    /// Por onde as setas do zoom andam: a sessão marcada, se a foto é dela; senão (aberta pela
    /// lista do vídeo, de outra sessão) as escolhidas, na ordem do vídeo.
    fn lista_do_zoom(&self, id: &str) -> Vec<String> {
        match self.grupos.get(self.grupo).and_then(|g| g.itens.clone()) {
            Some(ids) if ids.iter().any(|i| i == id) => ids,
            _ => self.escolhidas.clone(),
        }
    }

    /// A vizinha da foto do zoom.
    fn andar_zoom(&mut self, passo: isize, cx: &mut Context<Self>) {
        let Some(atual) = self.zoom.clone() else {
            return;
        };
        let ids = self.lista_do_zoom(&atual);
        let Some(i) = ids.iter().position(|id| id == &atual) else {
            return;
        };
        let j = i as isize + passo;
        if j >= 0 && (j as usize) < ids.len() {
            self.abrir_zoom(ids[j as usize].clone(), cx);
        }
    }

    fn render_zoom(&self, id: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme().clone();
        let nome = self
            .itens
            .get(id)
            .map(|i| i.nome.clone())
            .unwrap_or_default();
        let ids = self.lista_do_zoom(id);
        let posicao = ids.iter().position(|i| i == id);
        let marcada = self.escolhidas.iter().any(|e| e == id);
        // Enquanto a grande não chega, a miniatura grande no lugar (e o aviso embaixo).
        let grande = self.grandes.get(id).cloned().flatten();
        let carregando = self.revelando_grande.contains_key(id) || !self.grandes.contains_key(id);
        let imagem = grande.or_else(|| self.miniaturas.get(id).cloned().flatten());
        let alternar = id.to_string();
        // 🎨 A coluna das revelações: só para a foto do site (a do computador vai como está).
        let do_site = matches!(self.itens.get(id).map(|i| &i.fonte), Some(Fonte::Site(_)));
        // (nome, grupo) de cada predefinição, na ordem da Revelação.
        let presets: Vec<(String, String)> = self
            .fontes
            .as_ref()
            .map(|f| {
                f.presets
                    .iter()
                    .map(|p| {
                        let grupo = match (&p.grupo, p.is_system) {
                            (Some(g), _) => g.clone(),
                            (None, true) => "Do sistema".to_string(),
                            (None, false) => "Salvas pela equipe".to_string(),
                        };
                        (p.name.clone(), grupo)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let escolhida = self.revelacoes.get(id).copied();
        let nome_da_escolhida = match escolhida {
            Some(i) => presets.get(i).map(|p| p.0.clone()).unwrap_or_default(),
            None => "A da sessão".to_string(),
        };
        let aplicando = self.revelando_grande.contains_key(id);
        let coluna_de_revelacoes = (do_site && !presets.is_empty()).then(|| {
            let linha = |chave: String,
                         nome: String,
                         acesa: bool,
                         preset: Option<usize>,
                         alvo: String,
                         cx: &mut Context<Self>| {
                h_flex()
                    .id(SharedString::from(chave))
                    .w_full()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(crate::tema::canto(4.))
                    .cursor_pointer()
                    .text_sm()
                    .when(acesa, |l| {
                        l.bg(cx.theme().primary)
                            .text_color(cx.theme().primary_foreground)
                    })
                    .when(!acesa, |l| l.hover(|l| l.bg(cx.theme().muted)))
                    .child(
                        div().w(px(14.)).flex_none().children(
                            acesa.then(|| Icon::new(Icone::Check).size(px(14.))),
                        ),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(nome))
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        cx.stop_propagation();
                        tela.trocar_revelacao(vec![alvo.clone()], preset, cx)
                    }))
            };
            let mut lista = v_flex()
                .id("projecao-zoom-revelacoes-lista")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .gap(px(1.))
                .child(linha(
                    "projecao-revelacao-sessao".into(),
                    "A da sessão (como o cliente vê)".into(),
                    escolhida.is_none(),
                    None,
                    id.to_string(),
                    cx,
                ));
            let mut grupo_de_antes = String::new();
            for (i, (nome, grupo)) in presets.iter().enumerate() {
                if *grupo != grupo_de_antes {
                    grupo_de_antes = grupo.clone();
                    lista = lista.child(
                        div()
                            .pt(px(10.))
                            .pb(px(2.))
                            .px(px(8.))
                            .text_xs()
                            .text_color(tema.muted_foreground)
                            .child(grupo.clone()),
                    );
                }
                lista = lista.child(linha(
                    format!("projecao-revelacao-{i}"),
                    nome.clone(),
                    escolhida == Some(i),
                    Some(i),
                    id.to_string(),
                    cx,
                ));
            }
            let todas = self.escolhidas.clone();
            let quantas = todas.len();
            v_flex()
                .id("projecao-zoom-revelacoes")
                .w(px(260.))
                .flex_none()
                .h_full()
                .gap(px(8.))
                .p(px(12.))
                .rounded(crate::tema::canto(8.))
                .bg(tema.background)
                .text_color(tema.foreground)
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(Self::secao("Revelação desta foto", cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(tema.muted_foreground)
                        .child(
                            "Clique numa predefinição: a foto é revelada de novo com ela, e o vídeo sai assim.",
                        ),
                )
                .child(
                    h_flex()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(crate::tema::canto(4.))
                        .bg(tema.muted)
                        .text_sm()
                        .child(
                            Icon::new(if aplicando {
                                Icone::LoaderCircle
                            } else {
                                Icone::CircleCheck
                            })
                            .size(px(14.))
                            .text_color(if aplicando { tema.muted_foreground } else { tema.success }),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(if aplicando {
                            format!("Aplicando \u{201c}{nome_da_escolhida}\u{201d}…")
                        } else {
                            format!("Aplicada: {nome_da_escolhida}")
                        })),
                )
                .child(lista)
                .child(estilo::desligado(
                    estilo::botao_contorno_pequeno("projecao-revelacao-todas", cx)
                        .w_full()
                        .child(format!("Usar esta nas {quantas} fotos do vídeo"))
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            cx.stop_propagation();
                            tela.trocar_revelacao(todas.clone(), escolhida, cx)
                        })),
                    quantas < 2,
                ))
        });
        div()
            .id("projecao-zoom")
            .absolute()
            .inset_0()
            .bg(gpui_kit::black().opacity(0.94))
            .flex()
            .flex_col()
            .p(px(20.))
            .gap(px(12.))
            .on_click(cx.listener(|tela, _, _, cx| {
                tela.zoom = None;
                cx.notify();
            }))
            .child(
                h_flex()
                    .justify_between()
                    .text_color(gpui_kit::white())
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(nome))
                            .children(posicao.map(|p| {
                                div()
                                    .text_sm()
                                    .text_color(tema.muted_foreground)
                                    .child(format!("{} de {}", p + 1, ids.len()))
                            }))
                            .when(carregando, |h| {
                                h.child(
                                    div()
                                        .text_sm()
                                        .text_color(tema.muted_foreground)
                                        .child("Revelando…"),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                if marcada {
                                    estilo::botao_contorno_pequeno("projecao-zoom-marcar", cx)
                                        .icon(Icon::new(Icone::Minus))
                                        .child("Tirar do vídeo")
                                } else {
                                    estilo::botao_primario("projecao-zoom-marcar", cx)
                                        .icon(Icon::new(Icone::Plus))
                                        .child("Pôr no vídeo")
                                }
                                .on_click(cx.listener(
                                    move |tela, _, _, cx| {
                                        cx.stop_propagation();
                                        tela.alternar(&alternar, cx)
                                    },
                                )),
                            )
                            .child(
                                estilo::botao_icone_pequeno("projecao-zoom-fechar", Icone::X)
                                    .tooltip("Fechar o zoom")
                                    .on_click(cx.listener(|tela, _, _, cx| {
                                        cx.stop_propagation();
                                        tela.zoom = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(12.))
                    .child(
                        estilo::botao_icone_pequeno("projecao-zoom-antes", Icone::ChevronLeft)
                            .tooltip("A foto anterior")
                            .on_click(cx.listener(|tela, _, _, cx| {
                                cx.stop_propagation();
                                tela.andar_zoom(-1, cx)
                            })),
                    )
                    .children(coluna_de_revelacoes)
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .children(
                                imagem.map(|m| img(m).size_full().object_fit(ObjectFit::Contain)),
                            ),
                    )
                    .child(
                        estilo::botao_icone_pequeno("projecao-zoom-depois", Icone::ChevronRight)
                            .tooltip("A próxima foto")
                            .on_click(cx.listener(|tela, _, _, cx| {
                                cx.stop_propagation();
                                tela.andar_zoom(1, cx)
                            })),
                    ),
            )
    }

    fn escolher_grupo(&mut self, i: usize, cx: &mut Context<Self>) {
        self.grupo = i;
        self.abrir_o_grupo(cx);
        cx.notify();
    }

    fn todas_do_grupo(&mut self, cx: &mut Context<Self>) {
        if let Some(ids) = self.grupos.get(self.grupo).and_then(|g| g.itens.clone()) {
            for id in ids {
                if !self.escolhidas.contains(&id) {
                    self.escolhidas.push(id);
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
        if self.grupos.is_empty() {
            let texto = if self.lendo_o_catalogo {
                "Lendo as sessões…"
            } else if self.fontes.is_none() {
                "Ainda não há fotos neste computador. Importe as fotos de uma sessão para montar a projeção."
            } else {
                "Não há sessões na lista. Abra as Sessões no VintageLightbox e tente de novo."
            };
            return centro(texto, tema.muted_foreground).into_any_element();
        }

        // Sessões: a busca e o período, como na tela de Sessões (a busca procura em todas as datas).
        let criterio = Criterio {
            busca: self.busca.read(cx).value().to_string(),
            situacao: None,
            periodo: self.faixa.clone(),
        };
        let buscando = !criterio.busca.trim().is_empty();
        let visiveis: Vec<usize> = (0..self.grupos.len())
            .filter(|&i| match &self.grupos[i].sessao {
                Some(s) => !lista::filtrar(std::slice::from_ref(s), &criterio, 0).is_empty(),
                None => !buscando && self.faixa.is_none(),
            })
            .collect();
        let hoje_ = chrono::Local::now().date_naive();
        let rotulo_do_periodo = periodo::rotulo(self.faixa.as_ref(), hoje_);
        let filtros = v_flex()
            .gap(px(8.))
            .child(estilo::campo(Input::new(&self.busca).cleanable(true)))
            .child(
                estilo::botao_contorno_pequeno("projecao-periodo", cx)
                    .w_full()
                    .icon(Icon::new(Icone::Calendar))
                    .child(rotulo_do_periodo)
                    .on_click(cx.listener(|tela, _, _, cx| {
                        tela.periodo_aberto = match tela.periodo_aberto {
                            Some(_) => None,
                            None => Some(EstadoDoPeriodo::no_mes_de(
                                chrono::Local::now().date_naive(),
                            )),
                        };
                        cx.notify();
                    })),
            )
            .children(self.periodo_aberto.as_ref().map(|estado| {
                v_flex()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(crate::tema::canto(8.))
                    .border_1()
                    .border_color(tema.border)
                    .bg(tema.popover)
                    .child(div().flex().flex_wrap().gap(px(4.)).children(
                        periodo::atalhos(hoje_).into_iter().map(|(rotulo, faixa)| {
                            estilo::botao_fantasma_pequeno(
                                SharedString::from(format!("projecao-periodo-{rotulo}")),
                                cx,
                            )
                            .child(rotulo)
                            .on_click(cx.listener(
                                move |tela, _, _, cx| {
                                    tela.faixa = faixa.clone();
                                    tela.periodo_aberto = None;
                                    cx.notify();
                                },
                            ))
                        }),
                    ))
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                estilo::botao_icone_pequeno(
                                    "projecao-mes-antes",
                                    Icone::ChevronLeft,
                                )
                                .on_click(cx.listener(
                                    |tela, _, _, cx| {
                                        if let Some(e) = tela.periodo_aberto.as_mut() {
                                            e.andar_mes(-1);
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(div().text_sm().child(periodo::titulo_do_mes(estado.mes)))
                            .child(
                                estilo::botao_icone_pequeno(
                                    "projecao-mes-depois",
                                    Icone::ChevronRight,
                                )
                                .on_click(cx.listener(
                                    |tela, _, _, cx| {
                                        if let Some(e) = tela.periodo_aberto.as_mut() {
                                            e.andar_mes(1);
                                        }
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(periodo::calendario(
                        estado,
                        self.faixa.as_ref(),
                        hoje_,
                        cx,
                        |tela: &mut Self, dia, _, cx| {
                            if let Some(e) = tela.periodo_aberto.as_mut() {
                                let faixa = periodo::clicar_no_dia(e, dia);
                                // O segundo clique fecha o intervalo: aí o calendário fecha.
                                let fechou = e.comecando.is_none();
                                tela.faixa = Some(faixa);
                                if fechou {
                                    tela.periodo_aberto = None;
                                }
                            }
                            cx.notify();
                        },
                    ))
            }))
            .child(div().text_xs().text_color(tema.muted_foreground).child(
                if visiveis.len() == 1 {
                    "1 sessão".to_string()
                } else {
                    format!("{} sessões", visiveis.len())
                },
            ));
        let sessoes = v_flex()
            .id("projecao-sessoes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(4.))
            .children(
                visiveis
                    .iter()
                    .map(|&i| (i, &self.grupos[i]))
                    .map(|(i, g)| {
                        let id_do_botao = SharedString::from(format!("projecao-sessao-{i}"));
                        let escolhidas_aqui = g
                            .itens
                            .as_ref()
                            .map(|ids| ids.iter().filter(|id| self.escolhidas.contains(id)).count())
                            .unwrap_or(0);
                        let contagem = match &g.itens {
                            Some(ids) if escolhidas_aqui > 0 => {
                                format!("{escolhidas_aqui}/{}", ids.len())
                            }
                            Some(ids) => ids.len().to_string(),
                            None => String::new(),
                        };
                        let botao = if i == self.grupo {
                            estilo::botao_secundario(id_do_botao, cx)
                        } else {
                            estilo::botao_fantasma(id_do_botao, cx)
                        };
                        botao
                            .w_full()
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        v_flex()
                                            .min_w_0()
                                            .items_start()
                                            .child(div().truncate().child(g.titulo.clone()))
                                            .children(g.sessao.as_ref().map(|s| {
                                                div()
                                                    .text_xs()
                                                    .text_color(tema.muted_foreground)
                                                    .truncate()
                                                    .child(linha_da_sessao(s))
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(tema.muted_foreground)
                                            .child(contagem),
                                    ),
                            )
                            .on_click(cx.listener(move |tela, _, _, cx| tela.escolher_grupo(i, cx)))
                    }),
            );

        // Fotos da sessão marcada
        let grupo = &self.grupos[self.grupo];
        let ids: Vec<String> = grupo.itens.clone().unwrap_or_default();
        let estado_do_grupo = match (&grupo.itens, &grupo.falhou) {
            (_, Some(motivo)) => Some(motivo.clone()),
            (None, None) => Some("Abrindo a sessão no site…".to_string()),
            (Some(ids), None) if ids.is_empty() => {
                Some("Esta sessão não tem fotos que possam entrar num vídeo.".to_string())
            }
            _ => None,
        };
        let grade = div()
            .id("projecao-grade")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .children(estado_do_grupo.map(|texto| {
                div()
                    .text_sm()
                    .text_color(tema.muted_foreground)
                    .child(texto)
            }))
            .child(div().flex().flex_wrap().gap(px(8.)).children(
                ids.iter().take(FOTOS_NA_GRADE).map(|id| {
                    let nome = self
                        .itens
                        .get(id)
                        .map(|i| i.nome.clone())
                        .unwrap_or_default();
                    let id = id.clone();
                    let marcada = self.escolhidas.contains(&id);
                    let miniatura = self.miniaturas.get(&id).cloned().flatten();
                    let alternar = id.clone();
                    let ampliar = id.clone();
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
                                .relative()
                                .flex()
                                .items_center()
                                .justify_center()
                                .children(
                                    miniatura
                                        .map(|m| img(m).size_full().object_fit(ObjectFit::Cover)),
                                )
                                // 🔍 A lupa abre o zoom; o resto do cartão segue marcando.
                                .child(
                                    div().absolute().top(px(6.)).right(px(6.)).child(
                                        estilo::botao_icone_pequeno(
                                            SharedString::from(format!("projecao-lupa-{id}")),
                                            Icone::ZoomIn,
                                        )
                                        .tooltip("Ver grande")
                                        .on_click(
                                            cx.listener(move |tela, _, _, cx| {
                                                cx.stop_propagation();
                                                tela.abrir_zoom(ampliar.clone(), cx)
                                            }),
                                        ),
                                    ),
                                ),
                        )
                        .child(
                            Checkbox::new(SharedString::from(format!("projecao-marca-{id}")))
                                .checked(marcada)
                                .label(nome)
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
                let nome = self
                    .itens
                    .get(id)
                    .map(|i| i.nome.clone())
                    .unwrap_or_default();
                let tirar = id.clone();
                let ampliar = id.clone();
                // Com a revelação trocada, a miniatura mostra a foto com ela (a grande, já revelada).
                let miniatura = (self.revelacoes.contains_key(id)
                    && self.versao_grande.get(id) == Some(&self.revelacoes.get(id).copied()))
                .then(|| self.grandes.get(id).cloned().flatten())
                .flatten()
                .or_else(|| self.miniaturas.get(id).cloned().flatten());
                let arrasto = ArrastoDaFoto {
                    id: id.clone(),
                    nome: SharedString::from(nome.clone()),
                    miniatura: miniatura.clone(),
                };
                let sob_o_arrasto = id.clone();
                h_flex()
                    .id(SharedString::from(format!("projecao-linha-{id}")))
                    .gap(px(8.))
                    .py(px(2.))
                    .rounded(crate::tema::canto(4.))
                    .cursor_grab()
                    // ✋ Arrastar e soltar muda a ordem ao vivo: passar sobre a vizinha já troca o
                    // lugar, como as guias do app (dono, 18/12/2026: *"possibilite arrastar e soltar"*).
                    .on_drag(arrasto, |valor, _, _, cx| {
                        let fantasma = FantasmaDaFoto {
                            nome: valor.nome.clone(),
                            miniatura: valor.miniatura.clone(),
                        };
                        cx.new(|_| fantasma)
                    })
                    .on_drag_move(cx.listener(
                        move |tela, evento: &gpui_kit::DragMoveEvent<ArrastoDaFoto>, _, cx| {
                            if !evento.bounds.contains(&evento.event.position) {
                                return;
                            }
                            let arrastada = evento.drag(cx).id.clone();
                            if tela.passar_sobre(&arrastada, &sob_o_arrasto) {
                                cx.notify();
                            }
                        },
                    ))
                    .child(
                        div()
                            .w(px(18.))
                            .text_xs()
                            .text_color(tema.muted_foreground)
                            .child(format!("{}", i + 1)),
                    )
                    // A miniatura da escolhida: a ordem do vídeo se confere de olho; o clique abre o zoom.
                    .child(
                        div()
                            .id(SharedString::from(format!("projecao-escolhida-{i}")))
                            .w(px(64.))
                            .h(px(48.))
                            .flex_none()
                            .rounded(crate::tema::canto(4.))
                            .overflow_hidden()
                            .bg(tema.muted)
                            .cursor_pointer()
                            .children(
                                miniatura.map(|m| img(m).size_full().object_fit(ObjectFit::Cover)),
                            )
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                tela.abrir_zoom(ampliar.clone(), cx)
                            })),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_sm().child(nome))
                            // 🎨 A revelação desta foto, à vista e trocável ali mesmo.
                            .children(self.menu_de_revelacao(
                                format!("projecao-revelacao-da-{i}"),
                                vec![id.clone()],
                                false,
                                cx,
                            )),
                    )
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
            // 🎨 A revelação de todas as fotos do vídeo de uma vez (dono, 18/12/2026: *"eu não vi a
            // troca de presets"* — ela morava só no zoom).
            .children((total > 0).then(|| {
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(tema.muted_foreground)
                            .child("Revelação das fotos"),
                    )
                    .children(self.menu_de_revelacao(
                        "projecao-revelacao-de-todas".into(),
                        self.escolhidas.clone(),
                        true,
                        cx,
                    ))
            }))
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
                        "Escolha fotos do acervo das sessões, na ordem em que vão aparecer no vídeo.",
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
                    .child(
                        v_flex()
                            .w(px(280.))
                            .flex_none()
                            .h_full()
                            .gap(px(10.))
                            .child(filtros)
                            .child(sessoes),
                    )
                    .child(grade)
                    .child(direita),
            )
            // No pé: o aviso que chega não empurra a tela (dono, 10/10/2026).
            .children(self.aviso(cx))
            .into_any_element()
    }

    /// Um título de seção da coluna, em versalete pequeno, como as barras do app.
    fn secao(texto: &'static str, cx: &Context<Self>) -> impl IntoElement {
        div()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().muted_foreground)
            .child(texto.to_uppercase())
    }

    fn render_projetor(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let tema = cx.theme().clone();
        let gerando = self.geracao.is_some();

        // ── À esquerda: o modelo e o formato ──
        let modelos = v_flex()
            .gap(px(6.))
            .child(Self::secao("Preset", cx))
            .children(MODELOS.iter().enumerate().map(|(i, (_, nome, descricao))| {
                let aceso = i == self.modelo;
                estilo::opcao_do_dialogo(SharedString::from(format!("projecao-modelo-{i}")), cx)
                    .when(aceso, |o| o.border_color(tema.primary).bg(tema.accent))
                    .child(div().font_weight(FontWeight::MEDIUM).child(*nome))
                    .child(
                        div()
                            .text_xs()
                            .text_color(tema.muted_foreground)
                            .child(*descricao),
                    )
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        if tela.geracao.is_none()
                            && (tela.modelo != i || tela.pecas != Pecas::do_modelo(i))
                        {
                            tela.modelo = i;
                            tela.pecas = Pecas::do_modelo(i);
                            tela.montar_a_previa(cx);
                        }
                    }))
            }));
        // As peças do preset: cada uma se troca sem mexer nas outras.
        let trocar = |tela: &mut Self, nova: Pecas, cx: &mut Context<Self>| {
            if tela.geracao.is_none() && tela.pecas != nova {
                tela.pecas = nova;
                tela.montar_a_previa(cx);
            }
        };
        let pecas = self.pecas;
        let botoes = |id: &'static str,
                      nomes: &[(&'static str, &'static str)],
                      aceso: usize,
                      escolher: fn(Pecas, usize) -> Pecas,
                      cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(nomes.iter().enumerate().map(|(i, (_, nome))| {
                    let id = SharedString::from(format!("{id}-{i}"));
                    let botao = if i == aceso {
                        estilo::botao_secundario_pequeno(id, cx)
                    } else {
                        estilo::botao_contorno_pequeno(id, cx)
                    };
                    botao
                        .child(*nome)
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            let nova = escolher(tela.pecas, i);
                            trocar(tela, nova, cx)
                        }))
                }))
        };
        let interruptor = |id: &'static str,
                           nome: &'static str,
                           ligado: bool,
                           virar: fn(Pecas, bool) -> Pecas,
                           cx: &mut Context<Self>| {
            h_flex()
                .justify_between()
                .child(div().text_sm().child(nome))
                .child(
                    Switch::new(id)
                        .checked(ligado)
                        .accessibility_label(nome)
                        .on_change(cx.listener(move |tela, marcado: &bool, _, cx| {
                            let nova = virar(tela.pecas, *marcado);
                            trocar(tela, nova, cx)
                        })),
                )
        };
        let ajustes = v_flex()
            .gap(px(10.))
            .child(Self::secao("Ajustes", cx))
            .child(
                div()
                    .text_xs()
                    .text_color(tema.muted_foreground)
                    .child("Cor do filme"),
            )
            .child(botoes(
                "projecao-cor",
                &CORES,
                pecas.cor,
                |p, i| Pecas { cor: i, ..p },
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(tema.muted_foreground)
                    .child("Onde a luz cai"),
            )
            .child(botoes(
                "projecao-parede",
                &PAREDES,
                pecas.parede,
                |p, i| Pecas { parede: i, ..p },
                cx,
            ))
            .child(interruptor(
                "projecao-chuvisco",
                "Chuvisco do filme",
                pecas.chuvisco,
                |p, v| Pecas { chuvisco: v, ..p },
                cx,
            ))
            .child(interruptor(
                "projecao-poeira",
                "Poeira no slide",
                pecas.poeira,
                |p, v| Pecas { poeira: v, ..p },
                cx,
            ))
            .child(interruptor(
                "projecao-lente",
                "Curva da lente",
                pecas.lente,
                |p, v| Pecas { lente: v, ..p },
                cx,
            ));
        let formatos = v_flex()
            .gap(px(6.))
            .child(Self::secao("Formato", cx))
            .children(
                FORMATOS
                    .iter()
                    .enumerate()
                    .map(|(i, (_, proporcao, onde, (l, a)))| {
                        let aceso = i == self.formato;
                        // A proporção desenhada: 26 px no lado maior.
                        let escala = 26. / (*l.max(a) as f32);
                        let desenho = div()
                            .w(px(30.))
                            .h(px(30.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(*l as f32 * escala))
                                    .h(px(*a as f32 * escala))
                                    .rounded(px(3.))
                                    .border_2()
                                    .border_color(if aceso {
                                        tema.primary
                                    } else {
                                        tema.muted_foreground
                                    }),
                            );
                        estilo::opcao_do_dialogo(
                            SharedString::from(format!("projecao-formato-{i}")),
                            cx,
                        )
                        .when(aceso, |o| o.border_color(tema.primary).bg(tema.accent))
                        .child(
                            h_flex().w_full().gap(px(10.)).child(desenho).child(
                                v_flex()
                                    .min_w_0()
                                    .child(
                                        h_flex()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(*proporcao),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(tema.muted_foreground)
                                                    .child(format!("{l} × {a}")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(tema.muted_foreground)
                                            .truncate()
                                            .child(*onde),
                                    ),
                            ),
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if tela.formato != i && tela.geracao.is_none() {
                                tela.formato = i;
                                tela.montar_a_previa(cx);
                            }
                        }))
                    }),
            );
        let esquerda = v_flex()
            .id("projecao-escolhas")
            .w(px(290.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .gap(px(20.))
            .child(modelos)
            .child(ajustes)
            .child(formatos);

        // ── No meio: o palco, na proporção do formato ──
        let palco: gpui_kit::AnyElement = match &self.previa {
            Previa::Pronta { .. } => match self.quadro_da_vez() {
                Some(quadro) => img(quadro)
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => centro("Desenhando a prévia…", tema.muted_foreground).into_any_element(),
            },
            Previa::Montando | Previa::Nada => {
                centro("Montando o projetor…", tema.muted_foreground).into_any_element()
            }
            Previa::Falhou(motivo) => centro(
                &format!("A prévia não abriu: {motivo}"),
                tema.muted_foreground,
            )
            .into_any_element(),
        };
        let (duracao_ms, slides) = match self.previa {
            Previa::Pronta { duracao_ms, slides } => (duracao_ms, slides),
            _ => (0, self.reveladas.len()),
        };
        let fracao_da_previa = if duracao_ms == 0 {
            0.0
        } else {
            self.momento_ms as f32 * 100.0 / duracao_ms as f32
        };
        let meio = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p(px(16.))
                    .rounded(crate::tema::canto(10.))
                    .bg(gpui_kit::black())
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(palco),
            )
            .child(
                h_flex()
                    .gap(px(12.))
                    .child(
                        estilo::botao_icone_pequeno(
                            "projecao-tocar",
                            if self.tocando {
                                Icone::Square
                            } else {
                                Icone::Play
                            },
                        )
                        .tooltip(if self.tocando { "Pausar" } else { "Tocar" })
                        .on_click(cx.listener(|tela, _, _, cx| {
                            tela.tocando = !tela.tocando;
                            if !tela.tocando {
                                tela.som.parar();
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        div().flex_1().child(
                            Progress::new("projecao-tempo")
                                .value(fracao_da_previa)
                                .h(px(4.)),
                        ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(tema.muted_foreground)
                            .child(format!(
                                "{} / {}",
                                relogio(self.momento_ms),
                                relogio(duracao_ms)
                            )),
                    ),
            );

        // ── À direita: publicar ──
        let (proporcao, onde, (largura, altura)) = {
            let f = FORMATOS[self.formato];
            (f.1, f.2, f.3)
        };
        let resumo = v_flex()
            .gap(px(4.))
            .p(px(14.))
            .rounded(crate::tema::canto(8.))
            .border_1()
            .border_color(tema.border)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(
                if self.pecas == Pecas::do_modelo(self.modelo) {
                    MODELOS[self.modelo].1.to_string()
                } else {
                    format!("{} (ajustado)", MODELOS[self.modelo].1)
                },
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(tema.muted_foreground)
                    .child(format!(
                        "Cor {} · {} · chuvisco {}",
                        CORES[self.pecas.cor].1.to_lowercase(),
                        PAREDES[self.pecas.parede].1.to_lowercase(),
                        if self.pecas.chuvisco {
                            "ligado"
                        } else {
                            "desligado"
                        }
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(tema.muted_foreground)
                    .child(format!("{proporcao} · {largura} × {altura} · {onde}")),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(tema.muted_foreground)
                    .child(format!("{slides} fotos · {}", relogio(duracao_ms))),
            );
        let andamento = self.geracao.as_ref().map(|g| {
            v_flex()
                .gap(px(8.))
                .child(div().text_sm().child(format!(
                    "Gerando o {} · {}",
                    FORMATOS[g.formato].1, g.mensagem
                )))
                .child(
                    Progress::new("projecao-andamento")
                        .value((g.fracao.unwrap_or(0.0) * 100.0).clamp(0.0, 100.0) as f32)
                        .h(px(6.)),
                )
                .child(
                    estilo::botao_contorno_pequeno("projecao-cancelar", cx)
                        .child("Cancelar")
                        .on_click(cx.listener(|tela, _, _, cx| tela.cancelar(cx))),
                )
        });
        let prontos = v_flex()
            .gap(px(6.))
            .when(!self.prontos.is_empty(), |v| {
                v.child(Self::secao("Prontos", cx))
            })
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
                    .child(div().flex_1().min_w_0().truncate().text_sm().child(nome))
                    .child(
                        estilo::botao_icone_pequeno(
                            SharedString::from(format!("projecao-mostrar-{i}")),
                            Icone::FolderOpen,
                        )
                        .tooltip("Mostrar na pasta")
                        .on_click(move |_, _, cx| cx.reveal_path(&mostrar)),
                    )
            }));
        let direita = v_flex()
            .w(px(300.))
            .flex_none()
            .h_full()
            .gap(px(14.))
            .child(Self::secao("Publicar", cx))
            .child(resumo)
            .child(estilo::desligado(
                estilo::botao_primario("projecao-gerar", cx)
                    .w_full()
                    .icon(Icon::new(Icone::Download))
                    .child(format!("Gerar vídeo {proporcao}"))
                    .on_click(cx.listener(|tela, _, _, cx| {
                        let formato = tela.formato;
                        tela.gerar(formato, cx)
                    })),
                gerando || !matches!(self.previa, Previa::Pronta { .. }),
            ))
            .children(andamento)
            .child(prontos);

        v_flex()
            .size_full()
            .gap(px(16.))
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
                                tela.som.esquecer();
                                tela.etapa = Etapa::Escolha;
                                cx.notify();
                            })),
                        gerando,
                    )),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap(px(20.))
                    .child(esquerda)
                    .child(meio)
                    .child(direita),
            )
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
        let zoom = match (&self.etapa, self.zoom.clone()) {
            (Etapa::Escolha, Some(id)) => Some(self.render_zoom(&id, cx)),
            _ => None,
        };
        div()
            .size_full()
            .relative()
            .bg(tema.background)
            .text_color(tema.foreground)
            .child(div().size_full().p(px(20.)).child(conteudo))
            .children(zoom)
    }
}

// ── Contas soltas ───────────────────────────────────────────────────────

/// O que viaja no arrasto de uma foto da lista do vídeo.
struct ArrastoDaFoto {
    id: String,
    nome: SharedString,
    miniatura: Option<Arc<RenderImage>>,
}

/// A foto que acompanha o ponteiro durante o arrasto.
struct FantasmaDaFoto {
    nome: SharedString,
    miniatura: Option<Arc<RenderImage>>,
}

impl Render for FantasmaDaFoto {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme();
        h_flex()
            .gap(px(8.))
            .p(px(4.))
            .pr(px(10.))
            .rounded(crate::tema::canto(6.))
            .bg(tema.background)
            .border_1()
            .border_color(tema.primary)
            .shadow_lg()
            .child(
                div()
                    .w(px(64.))
                    .h(px(48.))
                    .rounded(crate::tema::canto(4.))
                    .overflow_hidden()
                    .bg(tema.muted)
                    .children(
                        self.miniatura
                            .clone()
                            .map(|m| img(m).size_full().object_fit(ObjectFit::Cover)),
                    ),
            )
            .child(div().text_sm().child(self.nome.clone()))
    }
}

/// Põe `arrastada` no lugar de `alvo` em `lista`, empurrando as do meio. Diz se mudou.
fn mover_para(lista: &mut Vec<String>, arrastada: &str, alvo: &str) -> bool {
    let (Some(de), Some(para)) = (
        lista.iter().position(|i| i == arrastada),
        lista.iter().position(|i| i == alvo),
    ) else {
        return false;
    };
    if de == para {
        return false;
    }
    let item = lista.remove(de);
    lista.insert(para, item);
    true
}

/// A revelada de uma foto do site para a Projeção: o arquivo em `destino` e, se ele ainda não
/// está em dia com a revelação da foto, a saída do "Exportar" que o faz (e a chave já gravada).
fn saida_do_site(
    vm: &PhotoViewModel,
    destino: &std::path::Path,
    preset: Option<&Preset>,
) -> Option<(PathBuf, Option<Saida>)> {
    let no_site = vm.pos_venda_foto_id.clone()?;
    let arquivo = destino.join(format!("site-{no_site}.jpg"));
    let chave = chave_do_site(vm, preset);
    if catalogo::revelada_em_dia(&arquivo, &chave) {
        return Some((arquivo, None));
    }
    let _ = std::fs::create_dir_all(destino);
    let _ = std::fs::write(arquivo.with_extension("chave"), &chave);
    let saida = Saida {
        origem: exportar::Origem::Site {
            foto_no_site: no_site,
            ajustes: ajustes_do_video(vm, preset),
            corte: persistencia::para_crop_settings(&persistencia::corte_da_foto(vm)),
            original_local: None,
            // 🧼 Limpa sempre: o vídeo é a publicação do próprio estúdio, e a prévia marcada
            // saía "zebrada" (dono, 18/12/2026). A marca d'água (C27) protege a foto que vai
            // para fora do estúdio sem ser comprada, e o vídeo não é entrega ao cliente.
            levada: true,
        },
        destino: arquivo.clone(),
    };
    Some((arquivo, Some(saida)))
}

/// A revelação com que a foto entra no vídeo: a da sessão ou, trocada, a predefinição aplicada
/// sobre ela (a mesma conta do clique na Revelação, `presets::aplicado`).
fn ajustes_do_video(
    vm: &PhotoViewModel,
    preset: Option<&Preset>,
) -> crate::revelacao::processador::Ajustes {
    let da_sessao = persistencia::da_foto(vm);
    match preset {
        Some(p) => crate::revelacao::presets::aplicado(&da_sessao, p),
        None => da_sessao,
    }
}

/// Decodifica a revelada para o zoom, fora da janela.
fn abrir_grande(id: String, arquivo: PathBuf, enviar: Sender<Recado>) {
    std::thread::spawn(move || {
        let imagem = image::open(&arquivo).ok().map(crate::imagem::para_gpui);
        let _ = enviar.send(Recado::Grande(id, imagem));
    });
}

/// A linha de baixo de uma sessão na lista: o dia e o contato do cliente, para achá-la de olho.
fn linha_da_sessao(s: &SessaoFotografica) -> String {
    let dia = s.criada_em_iso.get(..10).unwrap_or(&s.criada_em_iso);
    let dia = match (dia.get(8..10), dia.get(5..7), dia.get(0..4)) {
        (Some(d), Some(m), Some(a)) => format!("{d}/{m}/{a}"),
        _ => dia.to_string(),
    };
    match s.email.as_deref().or(s.whatsapp.as_deref()) {
        Some(contato) if !contato.trim().is_empty() => format!("{dia} · {contato}"),
        _ => dia,
    }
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

/// O prefixo do id de uma foto do catálogo deste computador na escolha (as do site usam o
/// `site:` da grade).
const PREFIXO_LOCAL: &str = "local:";

/// A chave da revelação de uma foto do site: a revelação inteira (e o versão do recorte: a
/// marcada de antes de 18/12 não serve mais). Mudou a chave, a foto sai de novo.
fn chave_do_site(foto: &PhotoViewModel, preset: Option<&Preset>) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}", ajustes_do_video(foto, preset)).hash(&mut hasher);
    format!("{:?}", persistencia::corte_da_foto(foto)).hash(&mut hasher);
    LADO_MAIOR.hash(&mut hasher);
    format!("site-limpa-{:016x}", hasher.finish())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_foto_do_site_sai_limpa_levada_ou_nao() {
        let mut foto = PhotoViewModel {
            id: "site:f1".into(),
            pos_venda_foto_id: Some("f1".into()),
            ..Default::default()
        };
        let chave = chave_do_site(&foto, None);
        assert!(
            chave.starts_with("site-limpa-"),
            "a marcada de antes não é reaproveitada"
        );
        foto.comprada = true;
        assert_eq!(
            chave,
            chave_do_site(&foto, None),
            "levada ou não, a mesma foto limpa"
        );
    }

    #[test]
    fn o_video_e_gravado_com_gerando_ate_terminar() {
        let final_ = PathBuf::from("/p").join(nome_do_video("Ensaio: Souza/2026", 2, 0));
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

    fn sessao(titulo: &str, dia: &str, email: Option<&str>) -> SessaoFotografica {
        SessaoFotografica {
            id: titulo.into(),
            titulo: titulo.into(),
            email: email.map(Into::into),
            whatsapp: Some("+55 54 99999-1234".into()),
            criada_em_iso: dia.into(),
            expira_em: None,
            user_id: None,
            fotos: Default::default(),
            totais: None,
            caixa: None,
            fotolivro: None,
            sem_estudio: false,
            local: Default::default(),
            como_conheceu: None,
            parceiro: None,
        }
    }

    #[test]
    fn a_sessao_se_acha_pelo_contato_e_pela_data() {
        let s = sessao("03 17/12", "2026-12-17", Some("maria.souza@exemplo.com"));
        assert_eq!(linha_da_sessao(&s), "17/12/2026 · maria.souza@exemplo.com");
        let pela = |busca: &str, periodo: Option<FaixaDeDatas>| {
            let criterio = Criterio {
                busca: busca.into(),
                situacao: None,
                periodo,
            };
            !lista::filtrar(std::slice::from_ref(&s), &criterio, 0).is_empty()
        };
        assert!(pela("souza", None), "pelo nome no e-mail");
        assert!(pela("99999-1234", None), "pelo telefone");
        assert!(pela("", Some(FaixaDeDatas::no_dia("2026-12-17"))));
        assert!(!pela("", Some(FaixaDeDatas::no_dia("2026-12-16"))));
        let sem_email = sessao("x", "2026-12-17", None);
        assert_eq!(
            linha_da_sessao(&sem_email),
            "17/12/2026 · +55 54 99999-1234"
        );
    }

    #[test]
    fn trocar_a_revelacao_revela_a_foto_de_novo() {
        let foto = PhotoViewModel {
            id: "site:f1".into(),
            pos_venda_foto_id: Some("f1".into()),
            ..Default::default()
        };
        let preset = Preset::new(
            "Sépia forte".into(),
            [("exposure", 0.8f32)].into_iter().collect(),
            true,
        );
        let da_sessao = chave_do_site(&foto, None);
        let trocada = chave_do_site(&foto, Some(&preset));
        assert_ne!(da_sessao, trocada, "outra revelação, outro arquivo");
        assert_ne!(
            ajustes_do_video(&foto, Some(&preset)),
            ajustes_do_video(&foto, None)
        );
    }

    #[test]
    fn arrastar_poe_a_foto_no_lugar_da_outra() {
        let mut l: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        assert!(mover_para(&mut l, "a", "c"));
        assert_eq!(l, ["b", "c", "a", "d"]);
        assert!(mover_para(&mut l, "d", "b"));
        assert_eq!(l, ["d", "b", "c", "a"]);
        assert!(!mover_para(&mut l, "b", "b"));
        assert!(!mover_para(&mut l, "z", "b"));
    }

    #[test]
    fn o_relogio_da_previa() {
        assert_eq!(relogio(0), "0:00");
        assert_eq!(relogio(65_400), "1:05");
    }
}
