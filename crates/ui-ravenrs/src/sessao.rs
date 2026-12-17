//! 📂 **Dentro de uma sessão** (#73, fase 1): as fotos do site, os recortes do balcão e os
//! gestos de curadoria — a mesma tela que o app de sempre tem em
//! `crates/ui-gpui/src/sessoes/detalhe.rs`, com as peças do RCB.
//!
//! | Peça | Componente / história |
//! |---|---|
//! | Cabeçalho | `SidebarTrigger`, `IconButton` voltar, título, `Badge` Warning "sem e-mail", `Button` Secondary Small |
//! | Barra das fotos | `Button` Primary Small, `IconButton` Ghost, `ZoomControl`, `Checkbox` "Todas" |
//! | Grade das fotos | `ImageGrid` Multiple, 160 × 200, com `ZStack` (foto + `Badge` do estado) |
//! | Miniatura | `Image` Fit (e `Skeleton` block enquanto chega) |
//! | Nota | `Rating` só leitura na célula; teclas 1–5 e 0, e o submenu "Nota" |
//! | Menu da foto | `ContextMenu` com `MenuItem` (submenu, atalho, checked, destructive) |
//! | Recortes | `Tabs` Segmented com as contagens do `acervo` |
//! | Atalhos | `Text` caption + `Kbd` |
//! | Tira | `Filmstrip` com a mesma seleção da grade |
//!
//! # As fotos são as do site
//!
//! Como no app de sempre: a grade mostra o que está **no storage**, pelo
//! `GET /pos-venda/galerias/{id}`, com as miniaturas da API. Os recortes e as
//! contagens são os do `biblioteca_core::acervo`, os mesmos do app e do site.
//!
//! # Os gestos gravam pelas mesmas rotas
//!
//! Nota, rejeição e sinalização vão pelo `PATCH /pos-venda/fotos/{id}`
//! (`PosVendaApi::mudar_foto`), como no app. A grade muda na hora e volta atrás se o
//! site recusar. ⚠️ A fila de gestos sem rede mora no `ui-gpui` (regra 0 da #51): aqui,
//! sem internet, o toast diz que o gesto precisa dela e nada muda.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use biblioteca_core::acervo::{self, Contagens, Estado, Filtro};
use biblioteca_core::dinheiro;
use domain::services::pos_venda::{
    EstadoDaFotoNoSite, EstadoNoBalcao, FotoDaGaleria, GaleriaAberta, MudancaDaFoto,
};
use ravenrs::prelude::*;

/// Os recortes da barra, na ordem do app de sempre (`detalhe.rs`, `FILTROS`).
pub const RECORTES: [(&str, Filtro); 8] = [
    ("Todas", Filtro::Todas),
    ("Classificadas", Filtro::Classificadas),
    ("Sinalizadas", Filtro::Situacao(Estado::LevadaNoBalcao)),
    ("À venda", Filtro::Situacao(Estado::Disponivel)),
    ("Compradas", Filtro::Situacao(Estado::Comprada)),
    ("Apagadas", Filtro::Apagadas),
    ("Rejeitadas", Filtro::Rejeitadas),
    ("Sem nota", Filtro::SemNota),
];
/// O lado da célula da grade em 100% (prancheta `Sessao`: `cell_size(160)`, `cell_height(200)`).
const CELULA: f32 = 160.0;
/// O que a célula tem abaixo da foto: nome, nota e preço.
const LEGENDA: f32 = 40.0;
/// O zoom das miniaturas: de 75% a 200% da célula.
const ZOOM: (f32, f32) = (0.75, 2.0);
/// A altura da tira.
const TIRA: f32 = 72.0;
/// Quantas miniaturas descem do site ao mesmo tempo.
const LEITORES: usize = 4;
/// O que o toast diz quando o site não responde a um gesto.
pub const SEM_INTERNET: &str =
    "Sem internet: este gesto precisa do site. No VintageLightbox de sempre ele espera na fila.";

/// O caminho até o site, para a tela não saber de tokio nem de chaveiro. Bloqueia: quem
/// chama é uma thread, nunca a janela.
pub trait PortaDaSessao: Send + Sync {
    fn abrir(&self, galeria_id: &str) -> Result<GaleriaAberta, String>;
    fn miniatura(&self, foto_id: &str) -> Result<Vec<u8>, String>;
    fn mudar(&self, foto_id: &str, mudanca: &MudancaDaFoto) -> Result<(), String>;
    fn link(&self, galeria_id: &str) -> Result<String, String>;
}

/// A porta de verdade: o mesmo cliente do site da lista, no tokio da Beta.
pub struct PortaDoSite {
    pub api: Arc<infrastructure::PosVendaApiHttp>,
    pub tokio: tokio::runtime::Handle,
}

impl PortaDoSite {
    fn com_sessao<T>(
        &self,
        f: impl AsyncFnOnce(&domain::services::pos_venda::Sessao) -> domain::DomainResult<T>,
    ) -> Result<T, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.tokio.block_on(async {
            let sessao = match self.api.retomar_sessao().await {
                Ok(Some(sessao)) => sessao,
                Ok(None) => return Err("Entre pelo VintageLightbox para usar a Beta".to_owned()),
                Err(erro) => return Err(erro.to_string()),
            };
            f(&sessao).await.map_err(|e| e.to_string())
        })
    }
}

impl PortaDaSessao for PortaDoSite {
    fn abrir(&self, galeria_id: &str) -> Result<GaleriaAberta, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.abrir_galeria(s, galeria_id).await)
    }

    fn miniatura(&self, foto_id: &str) -> Result<Vec<u8>, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.miniatura(s, foto_id).await)
    }

    fn mudar(&self, foto_id: &str, mudanca: &MudancaDaFoto) -> Result<(), String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.mudar_foto(s, foto_id, mudanca).await)
    }

    fn link(&self, galeria_id: &str) -> Result<String, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.link_da_galeria(s, galeria_id).await)
            .map(|l| l.url)
    }
}

/// A porta de quando não há site: tudo responde que precisa dele.
#[derive(Debug, Default)]
pub struct SemSite;

impl PortaDaSessao for SemSite {
    fn abrir(&self, _: &str) -> Result<GaleriaAberta, String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn miniatura(&self, _: &str) -> Result<Vec<u8>, String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn mudar(&self, _: &str, _: &MudancaDaFoto) -> Result<(), String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn link(&self, _: &str) -> Result<String, String> {
        Err(SEM_INTERNET.to_owned())
    }
}

/// A foto do site como o `acervo` a conta — o `para_o_core` do app de sempre.
pub fn para_o_core(foto: &FotoDaGaleria) -> acervo::Foto {
    acervo::Foto {
        rejeitada: foto.rejeitada,
        id: foto.id.clone(),
        arquivo: foto.arquivo.clone(),
        estado: match foto.estado {
            EstadoDaFotoNoSite::LevadaNoBalcao => Estado::LevadaNoBalcao,
            EstadoDaFotoNoSite::Disponivel => Estado::Disponivel,
            EstadoDaFotoNoSite::Comprada => Estado::Comprada,
        },
        apagada: foto.apagada,
        produto_efetivo: foto.produto_efetivo.clone(),
        preco_negociado: foto
            .preco_negociado
            .as_deref()
            .and_then(dinheiro::ler_campo),
        observacao: foto.observacao_da_negociacao.clone(),
        preco_de_venda: foto.preco_de_venda.as_deref().and_then(dinheiro::ler_campo),
        pedido_id: foto.pedido_id.clone(),
        downloads: foto.downloads,
        revelada: foto.revelada,
        nota: foto.nota,
        ordem: foto.ordem as i64,
    }
}

/// O que a abertura da sessão trouxe.
#[derive(Clone, Debug)]
enum Carga {
    Lendo,
    Pronta(Box<GaleriaAberta>),
    Falhou(String),
}

/// Um aviso para o toast, da thread para a janela.
#[derive(Clone, Debug, PartialEq)]
pub struct Aviso {
    pub titulo: String,
    pub texto: String,
    pub tom: Tone,
}

/// O estado da tela de uma sessão aberta.
#[derive(Clone)]
pub struct TelaDaSessao {
    pub galeria_id: String,
    pub titulo: String,
    porta: Arc<dyn PortaDaSessao>,
    carga: Arc<Mutex<Carga>>,
    miniaturas: Arc<Mutex<HashMap<String, ImageData>>>,
    pedidas: Arc<Mutex<HashSet<String>>>,
    avisos: Arc<Mutex<Vec<Aviso>>>,
    pedir: Sender<String>,
    acordar: Arc<dyn Fn() + Send + Sync>,
    /// O link que o site devolveu e a janela ainda não copiou.
    link_a_copiar: Arc<Mutex<Option<String>>>,
    recorte: State<usize>,
    /// As fotos escolhidas, por posição no recorte: a grade e a tira dividem a mesma.
    selecao: State<BTreeSet<usize>>,
    /// O tamanho das miniaturas (`ZoomControl`).
    zoom: State<ZoomView>,
}

impl std::fmt::Debug for TelaDaSessao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelaDaSessao")
            .field("galeria_id", &self.galeria_id)
            .finish_non_exhaustive()
    }
}

impl TelaDaSessao {
    /// Abre a sessão: lê o site numa thread e liga os leitores das miniaturas.
    pub fn abrir(
        porta: Arc<dyn PortaDaSessao>,
        galeria_id: String,
        titulo: String,
        acordar: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let tela = Self::montar(porta, galeria_id, titulo, acordar);
        tela.reler();
        tela
    }

    /// A tela com os leitores das miniaturas ligados, sem ler a sessão ainda.
    fn montar(
        porta: Arc<dyn PortaDaSessao>,
        galeria_id: String,
        titulo: String,
        acordar: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (pedir, fila) = channel::<String>();
        let fila = Arc::new(Mutex::new(fila));
        let tela = Self {
            galeria_id,
            titulo,
            porta,
            carga: Arc::new(Mutex::new(Carga::Lendo)),
            miniaturas: Arc::default(),
            pedidas: Arc::default(),
            avisos: Arc::default(),
            pedir,
            acordar,
            link_a_copiar: Arc::default(),
            recorte: State::new(0),
            selecao: State::new(BTreeSet::new()),
            zoom: State::new(ZoomView {
                scale: 1.0,
                fit: false,
                ..ZoomView::default()
            }),
        };
        for _ in 0..LEITORES {
            let (fila, porta, miniaturas, acordar) = (
                fila.clone(),
                tela.porta.clone(),
                tela.miniaturas.clone(),
                tela.acordar.clone(),
            );
            std::thread::spawn(move || {
                loop {
                    let proxima = fila.lock().ok().and_then(|f| f.recv().ok());
                    let Some(id) = proxima else { break };
                    let Some(dados) = porta.miniatura(&id).ok().and_then(|b| decodificar(&b))
                    else {
                        continue;
                    };
                    if let Ok(mut m) = miniaturas.lock() {
                        m.insert(id, dados);
                    }
                    acordar();
                }
            });
        }
        tela
    }

    /// 🧪 A tela já com a galeria (captura e canal de teste).
    #[cfg(test)]
    pub fn pronta(galeria: GaleriaAberta) -> Self {
        let tela = Self::montar(
            Arc::new(SemSite),
            galeria.galeria.id.clone(),
            galeria.galeria.titulo.clone(),
            Arc::new(|| {}),
        );
        if let Ok(mut c) = tela.carga.lock() {
            *c = Carga::Pronta(Box::new(galeria));
        }
        tela
    }

    /// 🧪 A miniatura já descida (captura).
    #[cfg(test)]
    pub fn com_miniatura(&self, id: &str, dados: ImageData) {
        if let Ok(mut m) = self.miniaturas.lock() {
            m.insert(id.to_owned(), dados);
        }
    }

    /// 🧪 Escolhe fotos da grade, por posição no recorte.
    #[cfg(test)]
    pub fn escolher(&self, posicoes: &[usize]) {
        self.selecao.set(posicoes.iter().copied().collect());
    }

    /// 🧪 Os avisos que esperam o toast.
    #[cfg(test)]
    fn avisos_pendentes(&self) -> Vec<Aviso> {
        self.avisos.lock().map(|a| a.clone()).unwrap_or_default()
    }

    /// Lê de novo a sessão do site.
    pub fn reler(&self) {
        let (porta, carga, id, acordar) = (
            self.porta.clone(),
            self.carga.clone(),
            self.galeria_id.clone(),
            self.acordar.clone(),
        );
        std::thread::spawn(move || {
            let lida = match porta.abrir(&id) {
                Ok(galeria) => Carga::Pronta(Box::new(galeria)),
                Err(erro) => Carga::Falhou(erro),
            };
            if let Ok(mut c) = carga.lock() {
                *c = lida;
            }
            acordar();
        });
    }

    fn galeria(&self) -> Option<GaleriaAberta> {
        match self.carga.lock().ok()?.clone() {
            Carga::Pronta(g) => Some(*g),
            _ => None,
        }
    }

    /// Os avisos que as threads deixaram, para o toast (esvazia a fila).
    pub fn avisos(&self, toasts: &Toasts) {
        let pendentes = self
            .avisos
            .lock()
            .map(|mut a| std::mem::take(&mut *a))
            .unwrap_or_default();
        for aviso in pendentes {
            toasts.show(aviso.titulo, aviso.texto, aviso.tom);
        }
    }

    fn avisar(avisos: &Mutex<Vec<Aviso>>, titulo: &str, texto: String, tom: Tone) {
        if let Ok(mut a) = avisos.lock() {
            a.push(Aviso {
                titulo: titulo.to_owned(),
                texto,
                tom,
            });
        }
    }

    /// 🔑 O gesto: muda a grade na hora, grava no site numa thread e volta atrás se o site
    /// recusar ou não responder.
    pub fn gesto(&self, foto_id: &str, mudanca: MudancaDaFoto) {
        let antes = {
            let Ok(mut carga) = self.carga.lock() else {
                return;
            };
            let Carga::Pronta(galeria) = &mut *carga else {
                return;
            };
            let Some(antes) = galeria.fotos.iter().find(|f| f.id == foto_id).cloned() else {
                return;
            };
            if !para_o_core(&antes).editavel() {
                return;
            }
            galeria.aplicar(foto_id, &mudanca);
            antes
        };
        (self.acordar)();
        let (porta, carga, avisos, acordar, id) = (
            self.porta.clone(),
            self.carga.clone(),
            self.avisos.clone(),
            self.acordar.clone(),
            foto_id.to_owned(),
        );
        std::thread::spawn(move || {
            if let Err(erro) = porta.mudar(&id, &mudanca) {
                if let Ok(mut c) = carga.lock()
                    && let Carga::Pronta(galeria) = &mut *c
                    && let Some(foto) = galeria.fotos.iter_mut().find(|f| f.id == id)
                {
                    *foto = antes;
                }
                tracing::warn!(%erro, foto = %id, "o site não gravou o gesto da Beta");
                Self::avisar(
                    &avisos,
                    "O gesto não foi gravado",
                    explicar(&erro),
                    Tone::Danger,
                );
                acordar();
            }
        });
    }

    /// Copia o link da galeria do cliente para a área de transferência.
    pub fn copiar_link(&self) {
        let (porta, avisos, acordar, id) = (
            self.porta.clone(),
            self.avisos.clone(),
            self.acordar.clone(),
            self.galeria_id.clone(),
        );
        // O link vem do site numa thread; a área de transferência é da janela, então o
        // texto volta por um aviso e é copiado no próximo desenho.
        let copiar = self.link_a_copiar.clone();
        std::thread::spawn(move || {
            match porta.link(&id) {
                Ok(url) => {
                    if let Ok(mut c) = copiar.lock() {
                        *c = Some(url);
                    }
                }
                Err(erro) => Self::avisar(
                    &avisos,
                    "Não foi possível copiar o link",
                    explicar(&erro),
                    Tone::Danger,
                ),
            }
            acordar();
        });
    }
}

impl TelaDaSessao {
    /// O link que chegou do site e ainda não foi copiado (esvazia).
    fn tirar_link(&self) -> Option<String> {
        self.link_a_copiar.lock().ok().and_then(|mut l| l.take())
    }

    /// O recorte escolhido, como posição em [`RECORTES`].
    fn recorte_atual(&self) -> usize {
        self.recorte.get().min(RECORTES.len() - 1)
    }

    /// Troca o recorte: a seleção era de outra grade e sai.
    fn escolher_recorte(&self, indice: usize) {
        self.recorte.set(indice.min(RECORTES.len() - 1));
        self.selecao.set(BTreeSet::new());
    }

    /// As fotos do site como o `acervo` as conta, na ordem do site.
    fn fotos(&self) -> Vec<acervo::Foto> {
        let mut fotos: Vec<acervo::Foto> = self
            .galeria()
            .map(|g| g.fotos.iter().map(para_o_core).collect())
            .unwrap_or_default();
        fotos.sort_by_key(|f| f.ordem);
        fotos
    }

    /// As fotos do recorte, na ordem da grade.
    pub fn visiveis(&self) -> Vec<acervo::Foto> {
        let filtro = RECORTES[self.recorte_atual()].1;
        self.fotos()
            .into_iter()
            .filter(|f| filtro.bate(f))
            .collect()
    }

    /// As fotos escolhidas na grade (ou na tira, que é a mesma seleção).
    fn escolhidas(&self) -> Vec<acervo::Foto> {
        let visiveis = self.visiveis();
        self.selecao
            .get()
            .iter()
            .filter_map(|i| visiveis.get(*i).cloned())
            .collect()
    }

    /// 🔑 Nota nas escolhidas (tecla 1–5, 0 tira): a mesma rota do app de sempre.
    pub fn dar_nota(&self, nota: Option<i16>) {
        for foto in self.escolhidas() {
            self.gesto(&foto.id, mudanca_de_nota(nota));
        }
    }

    /// Levada no balcão ↔ à venda, nas escolhidas (tecla P). Rejeitada não se sinaliza.
    pub fn alternar_levada(&self) {
        for foto in self.escolhidas().into_iter().filter(|f| !f.rejeitada) {
            self.gesto(&foto.id, mudanca_de_levada(&foto));
        }
    }

    /// Rejeitar ou desfazer, nas escolhidas (tecla X).
    pub fn alternar_rejeitada(&self) {
        for foto in self.escolhidas() {
            self.gesto(&foto.id, mudanca_de_rejeicao(&foto));
        }
    }

    /// O texto do rodapé da Beta com a sessão aberta.
    pub fn no_rodape(&self) -> String {
        match self.carga.lock().map(|c| c.clone()) {
            Ok(Carga::Pronta(g)) => {
                let c = contar(&g.fotos.iter().map(para_o_core).collect::<Vec<_>>());
                format!(
                    "{} fotos · {} sinalizadas · {} à venda · {} compradas",
                    c.todas, c.levadas, c.a_venda, c.compradas
                )
            }
            Ok(Carga::Falhou(_)) => "A sessão não abriu".to_owned(),
            _ => "Abrindo a sessão…".to_owned(),
        }
    }

    /// O cabeçalho da prancheta `Sessao`: a volta, o título, o aviso de sem e-mail e as ações.
    /// Atendimento, Dados do cliente e Avisar cliente gravam no site: chegam nas fases
    /// seguintes, e até lá aparecem como no app, desligados.
    pub fn cabecalho<V: Fn() + 'static, P: Fn() + 'static>(
        &self,
        ao_voltar: V,
        ao_projetar: P,
        barra: SidebarState,
    ) -> impl View + use<V, P> {
        let galeria = self.galeria();
        let sem_email = galeria.as_ref().is_some_and(|g| {
            g.galeria
                .email
                .as_deref()
                .is_none_or(|e| e.trim().is_empty())
        });
        let expirada = galeria.as_ref().is_some_and(|g| {
            g.galeria
                .expira_em
                .is_some_and(|v| v < chrono::Utc::now().timestamp())
        });
        let mut selos: Vec<AnyView> = Vec::new();
        if sem_email {
            selos.push(Box::new(Badge::new("sem e-mail").tone(Tone::Warning)));
        }
        if expirada {
            selos.push(Box::new(Badge::new("Expirada").tone(Tone::Danger)));
        }
        let tela = self.clone();
        HStack::new((
            SidebarTrigger::new(barra),
            IconButton::new(IconName::ChevronLeft)
                .label("Voltar às sessões")
                .style(ButtonStyle::Ghost)
                .on_click(ao_voltar),
            Text::new(self.titulo.clone())
                .style(TextStyle::Headline)
                .truncate(),
            HStack::new(selos).spacing(6.0).align(Align::Center),
            Spacer::new(),
            Button::new("Atendimento")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .disabled(true),
            Button::new("Dados do cliente")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .disabled(true),
            Button::new("Copiar link")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .icon(IconName::Link)
                .disabled(galeria.is_none())
                .on_click(move || tela.copiar_link()),
            Button::new("Avisar cliente")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .disabled(true),
            Button::new("Projeção da sessão")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .icon(IconName::Video)
                .on_click(ao_projetar),
        ))
        .spacing(8.0)
        .align(Align::Center)
        .height(56.0)
        .padding((0.0, 16.0))
    }

    /// O corpo: a barra das fotos, a grade, os recortes, os atalhos e a tira.
    pub fn corpo(&self) -> AnyView {
        let carga = self.carga.lock().map(|c| c.clone()).unwrap_or(Carga::Lendo);
        let miolo: AnyView = match carga {
            // Prancheta `SessaoCarregando`: o lugar das fotos já desenhado.
            Carga::Lendo => Box::new(
                VStack::new((
                    Grid::new(
                        6,
                        (0..12)
                            .map(|_| -> AnyView {
                                Box::new(Skeleton::block(CELULA, CELULA + LEGENDA))
                            })
                            .collect::<Vec<_>>(),
                    )
                    .spacing(8.0),
                    Text::new("Abrindo a sessão…")
                        .style(TextStyle::Callout)
                        .foreground(Semantic::InkMuted),
                ))
                .spacing(16.0)
                .padding((12.0, 16.0))
                .align(Align::Start)
                .grow(1.0),
            ),
            Carga::Falhou(erro) => {
                let tela = self.clone();
                Box::new(
                    VStack::new((EmptyState::new("A sessão não abriu")
                        .description(explicar(&erro))
                        .action(
                            Button::new("Tentar de novo")
                                .icon(IconName::RefreshCw)
                                .on_click(move || tela.reler()),
                        ),))
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .grow(1.0),
                )
            }
            Carga::Pronta(_) => return self.aberta(),
        };
        Box::new(
            VStack::new((self.barra_das_fotos(0), Divider::horizontal(), miolo))
                .spacing(0.0)
                .align(Align::Stretch)
                .grow(1.0),
        )
    }

    /// A barra de cima da grade (Toolbar da prancheta).
    fn barra_das_fotos(&self, quantas: usize) -> impl View + use<> {
        let selecao = self.selecao.clone();
        let todas = Binding::new(
            {
                let selecao = selecao.clone();
                move || quantas > 0 && selecao.get().len() == quantas
            },
            move |marcar: bool| {
                selecao.set(if marcar {
                    (0..quantas).collect()
                } else {
                    BTreeSet::new()
                })
            },
        );
        HStack::new((
            Button::new("Importar fotos")
                .icon(IconName::Upload)
                .size(ButtonSize::Small)
                .disabled(true),
            IconButton::new(IconName::FolderOpen)
                .label("Abrir a pasta da sessão")
                .style(ButtonStyle::Ghost)
                .disabled(true),
            Spacer::new(),
            ZoomControl::new(self.zoom.binding())
                .range(ZOOM.0, ZOOM.1)
                .size(ButtonSize::Small)
                .label("Tamanho das miniaturas"),
            Button::new("Revelar")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .icon(IconName::SlidersHorizontal)
                .disabled(true),
            Checkbox::new(format!("Todas ({quantas})"), todas).disabled(quantas == 0),
        ))
        .spacing(8.0)
        .align(Align::Center)
        .height(52.0)
        .padding((0.0, 16.0))
    }

    /// A sessão lida: grade (ou o vazio), recortes, atalhos e tira.
    fn aberta(&self) -> AnyView {
        let todas = self.fotos();
        let contagens = contar(&todas);
        let visiveis = Rc::new(self.visiveis());
        let quantas = visiveis.len();
        // "Encaixar" do ZoomControl não tem sentido numa grade que já ocupa a largura: volta a 100%.
        let zoom = self.zoom.get();
        let lado = CELULA
            * if zoom.fit {
                1.0
            } else {
                zoom.scale.clamp(ZOOM.0, ZOOM.1)
            };
        let grade: AnyView = if todas.is_empty() {
            // Prancheta `SessaoVazia`.
            Box::new(
                VStack::new((EmptyState::new("Nenhuma foto nesta sessão ainda")
                    .description("Arraste a primeira leva para cá ou use Importar fotos.")
                    .action(
                        Button::new("Importar fotos")
                            .icon(IconName::Upload)
                            .disabled(true),
                    ),))
                .align(Align::Center)
                .justify(Justify::Center)
                .grow(1.0),
            )
        } else if visiveis.is_empty() {
            Box::new(
                VStack::new((EmptyState::new("Nenhuma foto neste recorte"),))
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .grow(1.0),
            )
        } else {
            let (tela, fotos) = (self.clone(), visiveis.clone());
            let nomes = visiveis.clone();
            let chaves = visiveis.clone();
            Box::new(
                VStack::new((ImageGrid::new(quantas, move |c: ImageGridCell| {
                    tela.celula(&fotos[c.index], c.index, lado)
                })
                .key(move |i| chave(&chaves[i].id))
                .cell_name(move |i| nomes[i].arquivo.clone())
                .selection(self.selecao.binding())
                .mode(SelectionMode::Multiple)
                .cell_size(lado)
                .cell_height(lado + LEGENDA)
                .spacing(8.0)
                .label("Fotos da sessão"),))
                .padding((12.0, 16.0))
                .align(Align::Stretch)
                .grow(1.0),
            )
        };
        // Os recortes: Todas e os que têm foto, como no app de hoje; o escolhido fica mesmo vazio.
        let atual = self.recorte_atual();
        let mostrados: Vec<usize> = (0..RECORTES.len())
            .filter(|&i| i == 0 || i == atual || contagens.de(RECORTES[i].1) > 0)
            .collect();
        let posicao = {
            let (tela, mostrados) = (self.clone(), mostrados.clone());
            let lidos = mostrados.clone();
            let recorte = self.recorte.clone();
            Binding::new(
                move || lidos.iter().position(|&i| i == recorte.get()).unwrap_or(0),
                move |p: usize| tela.escolher_recorte(mostrados.get(p).copied().unwrap_or(0)),
            )
        };
        let mut recortes = Tabs::new(posicao)
            .variant(TabsVariant::Segmented)
            .size(ButtonSize::Small);
        for &i in &mostrados {
            let (nome, filtro) = RECORTES[i];
            recortes = recortes.item(format!("{nome} {}", contagens.de(filtro)));
        }
        let baixo = HStack::new((
            Button::new("Tela do cliente")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .icon(IconName::Monitor)
                .disabled(true),
            // A linha inteira para os recortes: sem ela, o Tabs mede pouco e esconde os do fim.
            VStack::new((recortes,)).align(Align::Stretch).grow(1.0),
        ))
        .spacing(8.0)
        .align(Align::Center)
        .height(48.0)
        .padding((0.0, 16.0));
        let onde = self.selecao.get().iter().next().map_or_else(
            || format!("{quantas} fotos"),
            |i| format!("{} / {quantas}", i + 1),
        );
        let mut pecas: Vec<AnyView> = vec![Box::new(legenda(&onde))];
        for (teclas, texto) in [
            (&["←", "→"][..], "andam ·"),
            (&["1"][..], "–"),
            (&["5"][..], "nota ·"),
            (&["0"][..], "tira a nota ·"),
            (&["P"][..], "levada no balcão ·"),
            (&["X"][..], "rejeita ·"),
        ] {
            for tecla in teclas {
                pecas.push(Box::new(Kbd::new(*tecla)));
            }
            pecas.push(Box::new(legenda(texto)));
        }
        pecas.push(Box::new(legenda("botão direito: o menu da foto")));
        let atalhos = HStack::new(pecas)
            .spacing(4.0)
            .align(Align::Center)
            .height(28.0)
            .padding((0.0, 16.0));
        let tira: AnyView = if quantas == 0 {
            Box::new(
                HStack::new((Text::new("A tira aparece com a primeira foto.")
                    .style(TextStyle::Caption)
                    .foreground(Semantic::InkMuted),))
                .justify(Justify::Center)
                .align(Align::Center)
                .height(TIRA),
            )
        } else {
            let (tela, fotos) = (self.clone(), visiveis.clone());
            let nomes = visiveis.clone();
            let chaves = visiveis.clone();
            Box::new(
                Filmstrip::new(quantas, move |c: FilmstripCell| tela.mini(&fotos[c.index]))
                    .key(move |i| chave(&chaves[i].id))
                    .cell_name(move |i| nomes[i].arquivo.clone())
                    .selection(self.selecao.binding())
                    .mode(SelectionMode::Multiple)
                    .height(TIRA)
                    .label("Tira das fotos"),
            )
        };
        Box::new(
            VStack::new((
                Teclas(self.clone()),
                self.barra_das_fotos(quantas),
                Divider::horizontal(),
                grade,
                Divider::horizontal(),
                baixo,
                atalhos,
                tira,
            ))
            .spacing(0.0)
            .align(Align::Stretch)
            .grow(1.0),
        )
    }

    /// A miniatura, pedida ao site na primeira vez que a grade a desenha.
    fn miniatura(&self, id: &str) -> Option<ImageData> {
        if let Some(dados) = self.miniaturas.lock().ok().and_then(|m| m.get(id).cloned()) {
            return Some(dados);
        }
        if let Ok(mut pedidas) = self.pedidas.lock()
            && pedidas.insert(id.to_owned())
        {
            let _ = self.pedir.send(id.to_owned());
        }
        None
    }

    /// A miniatura da tira.
    fn mini(&self, foto: &acervo::Foto) -> AnyView {
        match self.miniatura(&foto.id).filter(|_| !foto.apagada) {
            Some(dados) => Box::new(
                Image::new(dados)
                    .content_mode(ContentMode::Fill)
                    .stretch()
                    .corner_radius(4.0)
                    .alt(foto.arquivo.clone()),
            ),
            None => Box::new(Skeleton::block(TIRA, TIRA)),
        }
    }

    /// Uma célula da grade: a foto com o selo do estado, o nome, a nota e o preço; o botão
    /// direito abre o menu da foto (prancheta `SessaoMenu`).
    fn celula(&self, foto: &acervo::Foto, posicao: usize, lado: f32) -> impl View + use<> {
        let imagem: AnyView = if foto.apagada {
            Box::new(
                VStack::new((Text::new("Apagada pela retenção")
                    .style(TextStyle::Caption)
                    .foreground(Semantic::InkMuted),))
                .align(Align::Center)
                .justify(Justify::Center)
                .height(lado),
            )
        } else {
            match self.miniatura(&foto.id) {
                Some(dados) => Box::new(
                    Image::new(dados)
                        .content_mode(ContentMode::Fit)
                        .height(lado)
                        .stretch()
                        .corner_radius(6.0)
                        .alt(foto.arquivo.clone()),
                ),
                None => Box::new(Skeleton::block(lado, lado)),
            }
        };
        let (rotulo, tom) = selo(foto);
        let quadro = ZStack::new((
            imagem,
            HStack::new((Badge::new(rotulo).tone(tom), Spacer::new())).padding(6.0),
        ))
        .align(Align::Start);
        let legenda_da_foto = match foto.preco_de_venda {
            Some(preco) => format!(
                "{} · {} download(s)",
                dinheiro::formatar(preco),
                foto.downloads
            ),
            None => format!("{} download(s)", foto.downloads),
        };
        let conteudo = VStack::new((
            quadro,
            HStack::new((
                Text::new(format!("{}. {}", posicao + 1, foto.arquivo))
                    .style(TextStyle::Caption)
                    .truncate()
                    .grow(1.0),
                Rating::read_only(u32::from(foto.nota.unwrap_or(0).clamp(0, 5) as u16))
                    .size(11.0)
                    .label(format!("Nota de {}", foto.arquivo)),
            ))
            .spacing(4.0)
            .align(Align::Center),
            Text::new(legenda_da_foto)
                .style(TextStyle::Caption)
                .foreground(Semantic::InkMuted)
                .truncate(),
        ))
        .spacing(4.0)
        .align(Align::Stretch);
        self.menu_da_foto(foto, conteudo)
    }

    /// O menu do botão direito, sobre esta foto: o do app de hoje (`menu_da_tira.rs`).
    fn menu_da_foto<V: View>(&self, foto: &acervo::Foto, conteudo: V) -> ContextMenu<V> {
        const FASE: &str = "Chega numa fase seguinte da Beta";
        let travada = if foto.editavel() {
            None
        } else if foto.apagada {
            Some("Foto apagada pela retenção não muda")
        } else {
            Some("Foto comprada não muda")
        };
        let gesto = |item: MenuItem, mudanca: MudancaDaFoto| -> MenuItem {
            match travada {
                Some(motivo) => item.disabled(motivo),
                None => {
                    let (tela, id) = (self.clone(), foto.id.clone());
                    item.on_select(move || tela.gesto(&id, mudanca.clone()))
                }
            }
        };
        let mut nota = MenuItem::new("Nota").icon(IconName::Star);
        for n in (1..=5_i16).rev() {
            nota = nota.item(
                gesto(
                    MenuItem::new("★".repeat(n as usize)),
                    mudanca_de_nota(Some(n)),
                )
                .shortcut(n.to_string())
                .checked(foto.nota == Some(n as u8)),
            );
        }
        let sem_nota = gesto(MenuItem::new("Sem nota"), mudanca_de_nota(None)).shortcut("0");
        nota = nota.item(if foto.nota.is_none() {
            sem_nota.disabled("A foto já está sem nota")
        } else {
            sem_nota
        });
        let levada = foto.estado == Estado::LevadaNoBalcao;
        let sinal = gesto(
            MenuItem::new("Levada no balcão").icon(IconName::CircleCheck),
            mudanca_de_levada(foto),
        )
        .shortcut("P")
        .checked(levada);
        ContextMenu::new(conteudo)
            .item(MenuItem::new(foto.arquivo.clone()).disabled(""))
            .item(
                MenuItem::new("Revelar")
                    .icon(IconName::SlidersHorizontal)
                    .disabled(FASE),
            )
            .item(nota)
            .separator()
            .item(
                MenuItem::new("Exportar…")
                    .icon(IconName::Share)
                    .disabled(FASE),
            )
            .item(
                MenuItem::new("Enviar por WhatsApp…")
                    .icon(IconName::MessageCircle)
                    .disabled(FASE),
            )
            .separator()
            .item(if foto.rejeitada {
                sinal.disabled("Foto rejeitada não vai ao balcão")
            } else {
                sinal
            })
            .item(
                gesto(
                    MenuItem::new("Rejeitar").icon(IconName::X),
                    mudanca_de_rejeicao(foto),
                )
                .shortcut("X")
                .checked(foto.rejeitada),
            )
            .separator()
            .item(
                MenuItem::new("Excluir…")
                    .icon(IconName::Trash2)
                    .destructive()
                    .disabled(FASE),
            )
    }
}

/// O selo da célula: o estado da foto no site.
fn selo(foto: &acervo::Foto) -> (&'static str, Tone) {
    if foto.apagada {
        ("Apagada", Tone::Neutral)
    } else if foto.rejeitada {
        ("Rejeitada", Tone::Danger)
    } else {
        match foto.estado {
            Estado::LevadaNoBalcao => ("Levada", Tone::Success),
            Estado::Comprada => ("Comprada", Tone::Accent),
            Estado::Disponivel => ("À venda", Tone::Neutral),
        }
    }
}

fn mudanca_de_nota(nota: Option<i16>) -> MudancaDaFoto {
    MudancaDaFoto {
        nota: Some(nota),
        ..MudancaDaFoto::default()
    }
}

fn mudanca_de_levada(foto: &acervo::Foto) -> MudancaDaFoto {
    MudancaDaFoto {
        estado: Some(if foto.estado == Estado::LevadaNoBalcao {
            EstadoNoBalcao::Disponivel
        } else {
            EstadoNoBalcao::LevadaNoBalcao
        }),
        ..MudancaDaFoto::default()
    }
}

fn mudanca_de_rejeicao(foto: &acervo::Foto) -> MudancaDaFoto {
    MudancaDaFoto {
        rejeitada: Some(!foto.rejeitada),
        ..MudancaDaFoto::default()
    }
}

/// A chave estável de uma foto na grade e na tira: o id do site.
fn chave(id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

fn legenda(texto: &str) -> Text {
    Text::new(texto.to_owned())
        .style(TextStyle::Caption)
        .foreground(Semantic::InkMuted)
}

/// ⌨️ As teclas da sessão aberta, enquanto ela está na tela: 1–5 e 0 dão e tiram a nota, P
/// sinaliza a levada no balcão e X rejeita — nas fotos escolhidas, como no app de hoje.
struct Teclas(TelaDaSessao);

impl View for Teclas {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        use ravenrs::core::Key;
        for n in 1..=5_i16 {
            let tela = self.0.clone();
            cx.shortcut(
                Key::Character(n.to_string()),
                false,
                Rc::new(move || tela.dar_nota(Some(n))),
            );
        }
        let tela = self.0.clone();
        cx.shortcut(
            Key::Character("0".into()),
            false,
            Rc::new(move || tela.dar_nota(None)),
        );
        for letra in ["p", "P"] {
            let tela = self.0.clone();
            cx.shortcut(
                Key::Character(letra.into()),
                false,
                Rc::new(move || tela.alternar_levada()),
            );
        }
        for letra in ["x", "X"] {
            let tela = self.0.clone();
            cx.shortcut(
                Key::Character(letra.into()),
                false,
                Rc::new(move || tela.alternar_rejeitada()),
            );
        }
        cx.empty()
    }
}

/// As contagens dos recortes.
fn contar(fotos: &[acervo::Foto]) -> Contagens {
    let mut a = acervo::Acervo::novo();
    a.definir(fotos.to_vec());
    a.contagens()
}

/// 📋 Copia, na janela, o link que o site devolveu: a área de transferência só existe no
/// desenho (`BuildCx::clipboard`).
pub struct Transferencia(pub Option<TelaDaSessao>);

impl View for Transferencia {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        if let Some(tela) = &self.0
            && let Some(url) = tela.tirar_link()
        {
            cx.clipboard().write(&url);
            TelaDaSessao::avisar(
                &tela.avisos,
                "Link copiado",
                format!(
                    "O link da galeria de {} está na área de transferência.",
                    tela.titulo
                ),
                Tone::Success,
            );
            (tela.acordar)();
        }
        cx.empty()
    }
}

/// O erro do site em português do balcão: sem rede, a frase fixa.
fn explicar(erro: &str) -> String {
    let minusculo = erro.to_lowercase();
    if [
        "conex",
        "connect",
        "timed out",
        "tempo",
        "dns",
        "network",
        "rede",
    ]
    .iter()
    .any(|p| minusculo.contains(p))
    {
        SEM_INTERNET.to_owned()
    } else {
        erro.to_owned()
    }
}

/// Os bytes da miniatura (JPEG ou WebP do site) em pixels para o `Image`.
pub fn decodificar(bytes: &[u8]) -> Option<ImageData> {
    let imagem = image::load_from_memory(bytes).ok()?.to_rgba8();
    ImageData::from_rgba8(imagem.width(), imagem.height(), imagem.into_raw())
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use std::time::{Duration, Instant};

    /// Uma galeria inventada: `n` fotos à venda, a terceira comprada e a quinta rejeitada.
    pub fn galeria(titulo: &str, email: Option<&str>, n: usize) -> GaleriaAberta {
        use domain::services::pos_venda::{GaleriaDoPainel, ResumosDoAtendimento};
        GaleriaAberta {
            galeria: GaleriaDoPainel {
                id: "g1".into(),
                titulo: titulo.into(),
                email: email.map(str::to_owned),
                ..GaleriaDoPainel::default()
            },
            fotos: (0..n)
                .map(|i| FotoDaGaleria {
                    id: format!("f{i}"),
                    arquivo: format!("IMG_{}.jpg", 4101 + i),
                    estado: if i == 2 {
                        EstadoDaFotoNoSite::Comprada
                    } else {
                        EstadoDaFotoNoSite::Disponivel
                    },
                    rejeitada: i == 4,
                    ordem: i as i32,
                    produto_efetivo: "Ensaio Vintage Família".into(),
                    preco_de_venda: Some("29.00".into()),
                    nota: (i == 1).then_some(4),
                    ..FotoDaGaleria::default()
                })
                .collect(),
            vence_venda: None,
            vence_download: None,
            faixas: Vec::new(),
            avisos: Vec::new(),
            resumos: ResumosDoAtendimento::default(),
            conflitos: Vec::new(),
        }
    }

    /// A porta de teste: guarda o que foi pedido ao site e responde o que mandarem.
    #[derive(Default)]
    struct Gravadora {
        pedidos: Mutex<Vec<(String, MudancaDaFoto)>>,
        recusar: bool,
    }

    impl PortaDaSessao for Gravadora {
        fn abrir(&self, _: &str) -> Result<GaleriaAberta, String> {
            Ok(galeria("Família Souza", None, 6))
        }
        fn miniatura(&self, _: &str) -> Result<Vec<u8>, String> {
            Err("sem miniatura no teste".into())
        }
        fn mudar(&self, foto: &str, mudanca: &MudancaDaFoto) -> Result<(), String> {
            self.pedidos
                .lock()
                .unwrap()
                .push((foto.to_owned(), mudanca.clone()));
            if self.recusar {
                Err("error sending request: connection refused".into())
            } else {
                Ok(())
            }
        }
        fn link(&self, _: &str) -> Result<String, String> {
            Ok("https://exemplo.com/g/g1".into())
        }
    }

    fn aberta(porta: Arc<Gravadora>) -> TelaDaSessao {
        let tela = TelaDaSessao::abrir(porta, "g1".into(), "Família Souza".into(), Arc::new(|| {}));
        esperar(|| tela.galeria().is_some());
        tela
    }

    fn esperar(feito: impl Fn() -> bool) {
        let ate = Instant::now() + Duration::from_secs(5);
        while !feito() {
            assert!(Instant::now() < ate, "o tempo acabou");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn foto(tela: &TelaDaSessao, id: &str) -> acervo::Foto {
        tela.fotos().into_iter().find(|f| f.id == id).unwrap()
    }

    #[test]
    fn a_tecla_3_da_nota_3_nas_escolhidas_pela_mesma_rota_do_app() {
        let porta = Arc::new(Gravadora::default());
        let tela = aberta(porta.clone());
        tela.escolher(&[0, 3]);
        tela.dar_nota(Some(3));
        esperar(|| porta.pedidos.lock().unwrap().len() == 2);
        // Cada gesto sobe na sua thread: a ordem de chegada não importa.
        let mut pedidos = porta.pedidos.lock().unwrap().clone();
        pedidos.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(pedidos[0], ("f0".into(), mudanca_de_nota(Some(3))));
        assert_eq!(pedidos[1].0, "f3");
        assert_eq!(foto(&tela, "f0").nota, Some(3), "a grade muda na hora");
    }

    #[test]
    fn foto_comprada_nao_muda() {
        let porta = Arc::new(Gravadora::default());
        let tela = aberta(porta.clone());
        tela.escolher(&[2]);
        tela.dar_nota(Some(5));
        tela.alternar_levada();
        tela.alternar_rejeitada();
        std::thread::sleep(Duration::from_millis(50));
        assert!(porta.pedidos.lock().unwrap().is_empty());
        assert_eq!(foto(&tela, "f2").nota, None);
    }

    #[test]
    fn p_sinaliza_e_rejeitada_nao_vai_ao_balcao() {
        let porta = Arc::new(Gravadora::default());
        let tela = aberta(porta.clone());
        tela.escolher(&[0, 4]);
        tela.alternar_levada();
        esperar(|| !porta.pedidos.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(30));
        let pedidos = porta.pedidos.lock().unwrap().clone();
        assert_eq!(pedidos.len(), 1, "a rejeitada (f4) fica de fora");
        assert_eq!(pedidos[0].1.estado, Some(EstadoNoBalcao::LevadaNoBalcao));
        assert_eq!(foto(&tela, "f0").estado, Estado::LevadaNoBalcao);
    }

    #[test]
    fn sem_internet_a_grade_volta_e_o_toast_explica() {
        let porta = Arc::new(Gravadora {
            recusar: true,
            ..Gravadora::default()
        });
        let tela = aberta(porta);
        tela.escolher(&[0]);
        tela.alternar_rejeitada();
        esperar(|| !tela.avisos_pendentes().is_empty());
        assert!(!foto(&tela, "f0").rejeitada, "o gesto voltou atrás");
        let aviso = &tela.avisos_pendentes()[0];
        assert_eq!(aviso.texto, SEM_INTERNET);
        assert_eq!(aviso.tom, Tone::Danger);
    }

    #[test]
    fn o_recorte_a_venda_so_tem_as_disponiveis_e_troca_limpa_a_selecao() {
        let tela = aberta(Arc::new(Gravadora::default()));
        tela.escolher(&[1]);
        let a_venda = RECORTES.iter().position(|(n, _)| *n == "À venda").unwrap();
        tela.escolher_recorte(a_venda);
        assert!(tela.selecao.get().is_empty());
        let visiveis = tela.visiveis();
        // f2 comprada; a rejeitada (f4) segue à venda no site, como no app de sempre.
        assert!(visiveis.iter().all(|f| f.estado == Estado::Disponivel));
        assert!(!visiveis.iter().any(|f| f.id == "f2"));
    }

    /// 🌐 A porta de verdade contra a pilha local: abre a sessão, desce uma miniatura, dá nota 3,
    /// reabre e confere que ficou. Ignorado sem a pilha; para rodar:
    ///
    ///   VLB_POS_VENDA_URL=http://localhost:<porta> VLB_SESSAO_ARQUIVO=<token.json> \
    ///   VLB_CATALOG=<pasta> VLB_TESTE_GALERIA=<id> cargo test … contra_a_api_local -- --ignored
    #[test]
    #[ignore = "precisa da pilha local (API e Postgres)"]
    fn contra_a_api_local() {
        let galeria = std::env::var("VLB_TESTE_GALERIA").expect("VLB_TESTE_GALERIA");
        let tokio = tokio::runtime::Runtime::new().unwrap();
        let porta = PortaDoSite {
            api: crate::dados::cliente(&crate::dados::catalogo()),
            tokio: tokio.handle().clone(),
        };
        let aberta = porta.abrir(&galeria).expect("abrir a sessão");
        assert!(!aberta.fotos.is_empty(), "a sessão tem fotos");
        let primeira = aberta.fotos[0].id.clone();
        let bytes = porta.miniatura(&primeira).expect("miniatura");
        assert!(decodificar(&bytes).is_some(), "a miniatura vira pixels");
        porta
            .mudar(&primeira, &mudanca_de_nota(Some(3)))
            .expect("nota 3");
        let reaberta = porta.abrir(&galeria).expect("reabrir");
        let nota = reaberta
            .fotos
            .iter()
            .find(|f| f.id == primeira)
            .unwrap()
            .nota;
        porta
            .mudar(&primeira, &mudanca_de_nota(None))
            .expect("tirar a nota");
        assert_eq!(nota, Some(3), "reabrir a sessão mantém a nota");
        // Sem e-mail o site recusa o link e diz por quê: é a frase que o toast mostra.
        match porta.link(&galeria) {
            Ok(url) => assert!(url.starts_with("http")),
            Err(erro) => assert!(erro.contains("e-mail"), "{erro}"),
        }
    }
}
