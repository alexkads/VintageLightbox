//! 🖼️ A Beta na tela: a casca do app de hoje e a tela de Sessões, só leitura.
//!
//! Cada peça é o componente do RCB que a prancheta da fase 0 nomeia (canvas
//! "VintageLightbox · Beta RavenRS (RCB)", pranchetas `Main`, `Recolhida`,
//! `SemSessao`, `Barra` e `Status`). Nenhuma cor, medida ou componente é
//! daqui: só os do RavenRS com os ajustes do cartão (regra 4 da #51).
//!
//! | Peça | Componente / história |
//! |---|---|
//! | Barra lateral | `Sidebar` (Icons) com `SidebarBrand` e `IconTile` Small Accent |
//! | Itens da barra | `SidebarSection` "Operação" e os 5 `SidebarItem` do app |
//! | Pé da barra | `Button` Secondary Small full width, `Avatar` Rounded 36, `Icon` chevrons-up-down |
//! | Cabeçalho | `SidebarTrigger`, `Divider` vertical, título, `Badge` "Beta", `Button` Small |
//! | Barra das sessões | `Button` Primary, `TextField` com ícone, `Button` Secondary, `Tabs` Segmented, `Button` Ghost |
//! | Totais | `Grid` de 2 `Card` com `Stat` (o do Pós-venda com tom Success) |
//! | Tabela | `DataGrid` Empty, bare, com as 13 colunas de `tabela_de_sessoes.rs` |
//! | Rodapé | `StatusBar` Center tone Neutral |
//! | Relato | `BugReporter` |
//! | Sem sessão | `EmptyState` com `Button` Primary "Voltar ao VintageLightbox" |
//!
//! ⚠️ **Fase 0 só lê** (garantia 7): "Nova sessão", "Gráficos", "Retenção" e
//! "Espaço" aparecem como no app, desligados; quem grava é o app de sempre.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use biblioteca_core::dinheiro;
use biblioteca_core::sessoes::{
    self, Criterio, EstadoDoFotolivro, EstadoNoCaixa, SessaoFotografica, Situacao,
};
use ravenrs::movie::{BugLabels, BugReporter, FlightRecorder, RecentErrors};
use ravenrs::prelude::*;
use ravenrs::widgets::grid::{CellAlign, DataGrid, GridColumn, GridData, Value};

use std::collections::BTreeSet;

use crate::dados::{Carga, Lista};
use crate::espaco::{Espaco, Medidas, PortaDoEspaco};
use crate::projecao::escolha::TelaDaEscolha;
use crate::projecao::fotos::{FotoDaProjecao, Origem};
use crate::projecao::projetor::{Fotos, Projetor};
use crate::projecao::tela::TelaDaProjecao;
use crate::sessao::{PortaDaSessao, SemSite, TelaDaSessao, Transferencia};

/// Quanto do fim da sessão o relato pode mostrar (o `FLIGHT_SECONDS` do Raven Finanças).
const SEGUNDOS_DO_FILME: f64 = 240.0;
/// As 13 colunas de `crates/ui-gpui/src/sessoes/tabela_de_sessoes.rs`, com as larguras de lá.
const COLUNAS: [(&str, f32, bool); 13] = [
    ("Galeria", 216.0, false),
    ("Contato", 236.0, false),
    ("Situação", 200.0, false),
    ("Levadas", 100.0, true),
    ("À venda", 100.0, true),
    ("Compradas", 120.0, true),
    ("Balcão", 128.0, true),
    ("Caixa (PDV)", 140.0, true),
    ("Pós-venda", 128.0, true),
    ("Fotolivro", 166.0, true),
    ("Fotolivro enviado em", 166.0, true),
    ("Criada", 152.0, true),
    ("", 44.0, false),
];
/// O texto da lista vazia, o do app.
const LISTA_VAZIA: &str = "Nenhuma galeria ainda. A primeira nasce no botão \"Nova sessão\".";

/// O que a thread do site entrega à janela.
#[derive(Debug)]
pub struct Compartilhado {
    carga: Mutex<Carga>,
    waker: Mutex<Option<UiWaker>>,
    mudou: AtomicBool,
    /// "1,2 GB nesta máquina", do cache de prévias, como o cabeçalho do app.
    espaco: Mutex<Option<String>>,
}

impl Default for Compartilhado {
    fn default() -> Self {
        Self {
            carga: Mutex::new(Carga::Lendo),
            waker: Mutex::new(None),
            mudou: AtomicBool::new(false),
            espaco: Mutex::new(None),
        }
    }
}

impl Compartilhado {
    /// A thread do site entrega a lista e acorda a janela.
    pub fn entregar(&self, carga: Carga) {
        if let Ok(mut atual) = self.carga.lock() {
            *atual = carga;
        }
        self.acordar();
    }

    pub fn entregar_espaco(&self, texto: String) {
        if let Ok(mut atual) = self.espaco.lock() {
            *atual = Some(texto);
        }
        self.acordar();
    }

    fn acordar(&self) {
        self.mudou.store(true, Ordering::Release);
        if let Ok(waker) = self.waker.lock()
            && let Some(waker) = waker.as_ref()
        {
            waker.wake();
        }
    }

    fn carga(&self) -> Carga {
        self.carga.lock().map(|c| c.clone()).unwrap_or(Carga::Lendo)
    }

    fn espaco(&self) -> Option<String> {
        self.espaco.lock().ok().and_then(|e| e.clone())
    }
}

/// Liga o acordador da janela ao que a thread do site entrega.
struct Bomba(Arc<Compartilhado>);

impl View for Bomba {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        if let Ok(mut waker) = self.0.waker.lock()
            && waker.is_none()
        {
            *waker = Some(cx.ui_waker());
        }
        self.0.mudou.store(false, Ordering::Release);
        cx.empty()
    }
}

/// A janela da Beta.
pub struct Beta {
    compartilhado: Arc<Compartilhado>,
    barra: SidebarState,
    busca: State<String>,
    /// O período da lista: abre em hoje, como o app (`Criterio::periodo`); `None` é todo o período.
    periodo: State<Option<DateRange>>,
    /// A aba da situação: 0 é "Todas", e as outras seguem `Situacao::TODAS`.
    aba: State<usize>,
    /// O diálogo do Espaço (#82).
    espaco: Espaco,
    toasts: Toasts,
    gravador: FlightRecorder,
    relator: BugReporter,
    /// A linha escolhida na lista (a sessão da Projeção).
    selecao: State<BTreeSet<usize>>,
    /// A Projeção aberta (#63), no lugar da lista.
    projecao: State<Option<TelaDaProjecao>>,
    /// A escolha das fotos da Projeção, de uma ou várias sessões, no lugar da lista.
    escolha: State<Option<TelaDaEscolha>>,
    /// A sessão aberta (#73), no lugar da lista.
    sessao: State<Option<TelaDaSessao>>,
    /// O caminho até o site para a sessão aberta.
    porta: Arc<dyn PortaDaSessao>,
}

impl std::fmt::Debug for Beta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Beta").finish_non_exhaustive()
    }
}

/// O dia de hoje, `YYYY-MM-DD` do fuso da máquina — o do estúdio.
pub fn dia_de_hoje() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

impl Beta {
    pub fn new(
        compartilhado: Arc<Compartilhado>,
        erros: RecentErrors,
        ao_relatar: impl Fn(ravenrs::movie::BugReport) -> String + 'static,
    ) -> Self {
        let gravador = FlightRecorder::new(SEGUNDOS_DO_FILME);
        let toasts = Toasts::new();
        let avisos = toasts.clone();
        let relator = BugReporter::new(gravador.clone(), move |relato| {
            let frase = ao_relatar(relato);
            avisos.show("Relatar problema", frase, Tone::Success);
        })
        .labels(BugLabels::pt_br())
        .errors(move || erros.lines())
        .details(|| {
            vec![
                ("versão".to_owned(), crate::VERSAO.to_owned()),
                ("sistema".to_owned(), crate::relato::sistema().to_owned()),
                ("máquina".to_owned(), crate::relato::maquina_id()),
                ("tela".to_owned(), "Sessões fotográficas".to_owned()),
                ("interface".to_owned(), "ravenrs-beta".to_owned()),
            ]
        });
        let espaco = Espaco::new(Arc::new(SemDisco), Self::acordador(&compartilhado));
        Self {
            compartilhado,
            barra: SidebarState::new(true),
            busca: State::new(String::new()),
            periodo: State::new(Some(crate::periodo::so_hoje(crate::periodo::hoje()))),
            aba: State::new(0),
            espaco,
            toasts,
            gravador,
            relator,
            selecao: State::new(BTreeSet::new()),
            projecao: State::new(None),
            escolha: State::new(None),
            sessao: State::new(None),
            porta: Arc::new(SemSite),
        }
    }

    /// Liga o Espaço ao disco.
    pub fn com_espaco(mut self, porta: Arc<dyn PortaDoEspaco>) -> Self {
        self.espaco = Espaco::new(porta, Self::acordador(&self.compartilhado));
        self
    }

    /// 🧪 A Beta com o Espaço aberto e medido (captura).
    #[cfg(test)]
    pub fn com_espaco_aberto(self, medidas: crate::espaco::Medidas) -> Self {
        self.espaco.com_medidas(medidas);
        self
    }

    /// 🧪 A Beta noutro período (captura).
    #[cfg(test)]
    pub fn com_periodo(self, periodo: Option<DateRange>) -> Self {
        self.periodo.set(periodo);
        self
    }

    /// Liga a sessão aberta ao site.
    pub fn com_porta(mut self, porta: Arc<dyn PortaDaSessao>) -> Self {
        self.porta = porta;
        self
    }

    /// 🧪 A Beta já com uma sessão aberta (captura da tela).
    #[cfg(test)]
    pub fn com_sessao(self, tela: TelaDaSessao) -> Self {
        self.sessao.set(Some(tela));
        self
    }

    /// Abre uma sessão da lista no lugar dela.
    fn abrir_sessao(
        compartilhado: &Arc<Compartilhado>,
        porta: &Arc<dyn PortaDaSessao>,
        sessao: &State<Option<TelaDaSessao>>,
        id: &str,
        titulo: &str,
    ) {
        sessao.set(Some(TelaDaSessao::abrir(
            porta.clone(),
            id.to_owned(),
            titulo.to_owned(),
            Self::acordador(compartilhado),
        )));
    }

    /// 🧪 A Beta já com uma Projeção aberta (captura da tela).
    #[cfg(test)]
    pub fn com_projecao(self, tela: TelaDaProjecao) -> Self {
        self.projecao.set(Some(tela));
        self
    }

    fn acordador(compartilhado: &Arc<Compartilhado>) -> Arc<dyn Fn() + Send + Sync> {
        let c = compartilhado.clone();
        Arc::new(move || c.acordar())
    }

    /// Abre a Projeção: das fotos de uma sessão (o atalho das Sessões) ou das escolhidas.
    fn abrir_projecao(
        compartilhado: &Arc<Compartilhado>,
        projecao: &State<Option<TelaDaProjecao>>,
        titulo: &str,
        origem: Origem,
    ) {
        let projetor = Projetor::abrir(
            &crate::dados::catalogo(),
            titulo,
            origem,
            Self::acordador(compartilhado),
        );
        projecao.set(Some(TelaDaProjecao::new(projetor)));
    }

    /// Abre a escolha das fotos, já com estas marcadas.
    fn abrir_escolha(
        compartilhado: &Arc<Compartilhado>,
        escolha: &State<Option<TelaDaEscolha>>,
        escolhidas: Vec<String>,
        titulo: String,
    ) {
        let titulos = match compartilhado.carga() {
            Carga::Pronta(lista) => lista
                .sessoes
                .iter()
                .map(|s| (s.id.clone(), s.titulo.clone()))
                .collect(),
            _ => Default::default(),
        };
        escolha.set(Some(TelaDaEscolha::abrir(
            &crate::dados::catalogo(),
            titulos,
            escolhidas,
            titulo,
            Self::acordador(compartilhado),
        )));
    }

    /// Fecha a Projeção e a escolha: de volta às Sessões.
    fn fechar_projecao(
        projecao: &State<Option<TelaDaProjecao>>,
        escolha: &State<Option<TelaDaEscolha>>,
    ) {
        if let Some(tela) = projecao.get() {
            tela.projetor.cancelar();
        }
        projecao.set(None);
        escolha.set(None);
    }

    /// O toast da volta que falhou: as duas interfaces nunca fecham juntas.
    fn voltar(toasts: &Toasts) {
        let erro = crate::troca::voltar_e_sair();
        toasts.show("Não foi possível voltar", erro, Tone::Danger);
    }

    fn barra_lateral(&self, conta: Option<&crate::dados::Conta>) -> impl View + use<> {
        let na_projecao = self.projecao.get().is_some() || self.escolha.get().is_some();
        let (p1, e1, s1) = (
            self.projecao.clone(),
            self.escolha.clone(),
            self.sessao.clone(),
        );
        let (p2, e2, c2) = (
            self.projecao.clone(),
            self.escolha.clone(),
            self.compartilhado.clone(),
        );
        let itens: Vec<AnyView> = vec![
            Box::new(SidebarSection::new("Operação")),
            Box::new(
                SidebarItem::new(IconName::Camera, "Sessões fotográficas")
                    .selected(!na_projecao)
                    .on_click(move || {
                        Self::fechar_projecao(&p1, &e1);
                        s1.set(None);
                    }),
            ),
            Box::new(
                SidebarItem::new(IconName::Video, "Projeção")
                    .selected(na_projecao)
                    .on_click(move || {
                        if p2.get().is_none() && e2.get().is_none() {
                            Self::abrir_escolha(&c2, &e2, Vec::new(), String::new());
                        }
                    }),
            ),
            Box::new(SidebarItem::new(IconName::Calculator, "Caixa").disabled(true)),
            Box::new(SidebarItem::new(IconName::Inbox, "Chatbot").disabled(true)),
            Box::new(SidebarItem::new(IconName::CalendarDays, "Agendamentos").disabled(true)),
            Box::new(SidebarItem::new(IconName::HardDrive, "Recuperar cartão").disabled(true)),
        ];
        let toasts = self.toasts.clone();
        let voltar = Button::new("Voltar ao VintageLightbox")
            .style(ButtonStyle::Secondary)
            .size(ButtonSize::Small)
            .full_width()
            .on_click(move || Self::voltar(&toasts));
        let (nome, email) = match conta {
            Some(conta) => (conta.nome_na_tela(), conta.email.clone()),
            None => ("Conta RecordarFotos".to_owned(), String::new()),
        };
        let pe = VStack::new((
            voltar,
            HStack::new((
                Avatar::new(nome.clone())
                    .size(36.0)
                    .shape(AvatarShape::Rounded),
                VStack::new((
                    Text::new(nome).style(TextStyle::Callout).truncate(),
                    Text::new(email)
                        .style(TextStyle::Callout)
                        .foreground(Semantic::InkMuted)
                        .truncate(),
                ))
                .spacing(0.0)
                .grow(1.0),
                Icon::new(IconName::ChevronsUpDown)
                    .size(16.0)
                    .color(Semantic::InkMuted),
            ))
            .spacing(8.0)
            .align(Align::Center),
        ))
        .spacing(8.0)
        .align(Align::Stretch);
        Sidebar::new(itens)
            .collapsible(SidebarCollapse::Icons)
            .state(self.barra.clone())
            .header(
                SidebarBrand::new(
                    IconTile::new(IconName::Camera)
                        .tone(Tone::Accent)
                        .size(32.0),
                    "RecordarFotos",
                )
                .subtitle("Painel administrativo"),
            )
            .footer(pe)
    }

    fn cabecalho(&self, lista: Option<&Lista>) -> AnyView {
        if let Some(tela) = self.projecao.get() {
            let (projecao, escolha) = (self.projecao.clone(), self.escolha.clone());
            let trocar = {
                let (c, p, e, tela) = (
                    self.compartilhado.clone(),
                    self.projecao.clone(),
                    self.escolha.clone(),
                    tela.clone(),
                );
                move || {
                    // A escolha volta com as fotos desta projeção marcadas, na mesma ordem.
                    let escolhidas = match tela.projetor.ler(|e| e.fotos.clone()) {
                        Some(Fotos::Prontas(prontas)) => prontas
                            .iter()
                            .map(|f: &FotoDaProjecao| f.id.clone())
                            .collect(),
                        _ => match &tela.projetor.origem {
                            Origem::Fotos(ids) => ids.clone(),
                            Origem::Sessao(_) => Vec::new(),
                        },
                    };
                    tela.projetor.cancelar();
                    p.set(None);
                    Self::abrir_escolha(&c, &e, escolhidas, tela.projetor.titulo.clone());
                }
            };
            return Box::new(tela.cabecalho(
                move || Self::fechar_projecao(&projecao, &escolha),
                trocar,
                self.barra.clone(),
            ));
        }
        if let Some(tela) = self.escolha.get() {
            let (projecao, escolha) = (self.projecao.clone(), self.escolha.clone());
            let montar = {
                let (c, p, e, tela) = (
                    self.compartilhado.clone(),
                    self.projecao.clone(),
                    self.escolha.clone(),
                    tela.clone(),
                );
                move || {
                    let ids = tela.escolhidas.get();
                    if ids.is_empty() {
                        return;
                    }
                    Self::abrir_projecao(&c, &p, &tela.titulo_do_video(), Origem::Fotos(ids));
                    e.set(None);
                }
            };
            return Box::new(tela.cabecalho(
                move || Self::fechar_projecao(&projecao, &escolha),
                montar,
                self.barra.clone(),
            ));
        }
        if let Some(tela) = self.sessao.get() {
            let sessao = self.sessao.clone();
            let projetar = {
                let (c, p, tela) = (
                    self.compartilhado.clone(),
                    self.projecao.clone(),
                    tela.clone(),
                );
                move || {
                    Self::abrir_projecao(
                        &c,
                        &p,
                        &tela.titulo,
                        Origem::Sessao(tela.galeria_id.clone()),
                    )
                }
            };
            return Box::new(tela.cabecalho(
                move || sessao.set(None),
                projetar,
                self.barra.clone(),
            ));
        }
        // A sessão é lida na hora do clique, não na hora do desenho: a linha marcada por último
        // é a que vale. Sem linha marcada, o clique diz o que fazer em vez de não fazer nada.
        let abrir = {
            let (c, p, selecao, escolha) = (
                self.compartilhado.clone(),
                self.projecao.clone(),
                self.selecao.clone(),
                self.escolha.clone(),
            );
            let (busca, periodo, aba) =
                (self.busca.clone(), self.periodo.clone(), self.aba.clone());
            let sessoes = lista.map(|l| l.sessoes.clone()).unwrap_or_default();
            move || {
                let agora = chrono::Utc::now().timestamp();
                let criterio = criterio(busca.get(), periodo.get(), aba.get());
                let visiveis = sessoes::filtrar(&sessoes, &criterio, agora);
                let escolhida = selecao
                    .get()
                    .into_iter()
                    .next()
                    .and_then(|i| visiveis.get(i).copied());
                // Com uma sessão marcada, o atalho: as fotos dela. Sem, a escolha livre, de
                // qualquer sessão (o compilado para o Instagram).
                match escolhida {
                    Some(sessao) => Self::abrir_projecao(
                        &c,
                        &p,
                        &sessao.titulo,
                        Origem::Sessao(sessao.id.clone()),
                    ),
                    None => Self::abrir_escolha(&c, &escolha, Vec::new(), String::new()),
                }
            }
        };
        let espaco = self
            .compartilhado
            .espaco()
            .unwrap_or_else(|| "0 bytes nesta máquina".to_owned());
        let cabecalho = HStack::new((
            SidebarTrigger::new(self.barra.clone()),
            Divider::vertical(),
            // Uma linha só, como a da sessão aberta: o PageHeader compacto quebrava as ações
            // para baixo do título, e a linha de 56 as cortava por cima do traço (fase 0). A
            // descrição não cabia ao lado dos três botões e saiu, como na sessão aberta.
            Text::new("Sessões fotográficas").style(TextStyle::Headline),
            Badge::new("Beta").tone(Tone::Neutral),
            Spacer::new(),
            {
                let espaco_da_janela = self.espaco.clone();
                Button::new(format!("Espaço · {espaco}"))
                    .style(ButtonStyle::Secondary)
                    .size(ButtonSize::Small)
                    .icon(IconName::HardDrive)
                    .on_click(move || espaco_da_janela.abrir())
            },
            Button::new("Retenção")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .disabled(true),
            Button::new("Projeção da sessão")
                .size(ButtonSize::Small)
                .icon(IconName::Video)
                .on_click(abrir),
        ))
        .spacing(8.0)
        .align(Align::Center)
        .height(56.0)
        .padding((0.0, 16.0));
        Box::new(cabecalho)
    }

    fn barra_de_rodape(&self) -> impl View + use<> {
        let relator = self.relator.clone();
        let centro = match (self.projecao.get(), self.escolha.get(), self.sessao.get()) {
            (Some(t), _, _) => t.no_rodape(),
            (None, Some(e), _) => e.no_rodape(),
            (None, None, Some(s)) => s.no_rodape(),
            (None, None, None) => "Interface RavenRS · Beta".to_owned(),
        };
        StatusBar::new()
            .left((
                StatusBar::action(format!("VintageLightbox · versão {}", crate::VERSAO))
                    .icon(IconName::Sparkles),
                StatusBar::text("Nada na fila de envio"),
            ))
            .center((StatusBar::text(centro),))
            .center_tone(Tone::Neutral)
            .right((StatusBar::action("Relatar problema")
                .icon(IconName::CircleAlert)
                .on_click(move || relator.open()),))
    }

    fn sem_sessao(&self) -> AnyView {
        let toasts = self.toasts.clone();
        Box::new(
            VStack::new((
                EmptyState::new("Entre pelo VintageLightbox para usar a Beta").action(
                    Button::new("Voltar ao VintageLightbox")
                        .icon(IconName::ArrowLeft)
                        .on_click(move || Self::voltar(&toasts)),
                ),
            ))
            .align(Align::Center)
            .justify(Justify::Center)
            .grow(1.0),
        )
    }

    fn mensagem(&self, titulo: &str, descricao: String) -> AnyView {
        Box::new(
            VStack::new((EmptyState::new(titulo).description(descricao),))
                .align(Align::Center)
                .justify(Justify::Center)
                .grow(1.0),
        )
    }

    fn sessoes(&self, lista: &Lista) -> AnyView {
        let agora = chrono::Utc::now().timestamp();
        let criterio = criterio(self.busca.get(), self.periodo.get(), self.aba.get());
        let visiveis = sessoes::filtrar(&lista.sessoes, &criterio, agora);
        // As contagens das abas: o mesmo recorte de busca e período, sem a situação.
        let sem_situacao = Criterio {
            situacao: None,
            ..criterio.clone()
        };
        let do_periodo = sessoes::filtrar(&lista.sessoes, &sem_situacao, agora);
        let mut situacoes = Tabs::new(self.aba.binding())
            .variant(TabsVariant::Segmented)
            .item(format!("Todas {}", do_periodo.len()));
        for situacao in Situacao::TODAS {
            let quantas = do_periodo
                .iter()
                .filter(|s| s.situacao(agora) == situacao)
                .count();
            situacoes = situacoes.item(format!("{} {quantas}", situacao.rotulo()));
        }
        let soma = sessoes::somar_totais(&visiveis);
        let estudio = lista
            .estudio
            .as_ref()
            .map(|e| format!(" · {}", e.nome))
            .unwrap_or_default();
        let hoje = self.periodo.clone();
        let limpar = (self.busca.clone(), self.periodo.clone(), self.aba.clone());
        let barra = HStack::new((
            Button::new("Nova sessão")
                .icon(IconName::Plus)
                .disabled(true),
            TextField::new(self.busca.binding())
                .placeholder("Título, e-mail ou telefone…")
                .icon(IconName::Search)
                .width(380.0),
            Button::new("Hoje")
                .style(ButtonStyle::Secondary)
                .icon(IconName::CalendarCheck)
                .on_click(move || hoje.set(Some(crate::periodo::so_hoje(crate::periodo::hoje())))),
            crate::periodo::campo(self.periodo.binding(), crate::periodo::hoje()),
            Button::new("Limpar")
                .style(ButtonStyle::Ghost)
                .on_click(move || {
                    limpar.0.set(String::new());
                    limpar.1.set(None);
                    limpar.2.set(0);
                }),
            Spacer::new(),
            Button::new("Gráficos")
                .style(ButtonStyle::Secondary)
                .icon(IconName::ChartColumn)
                .disabled(true),
        ))
        .spacing(8.0)
        .align(Align::Center);
        let vendas = if soma.caixa.vendas == 0 {
            "nenhuma venda no PDV".to_owned()
        } else if soma.caixa.vendas == 1 {
            "1 venda no PDV".to_owned()
        } else {
            format!("{} vendas no PDV", soma.caixa.vendas)
        };
        let cartoes = Grid::new(
            2,
            (
                Card::new(
                    Stat::new(
                        format!("Caixa, no recorte{estudio}"),
                        dinheiro::formatar(soma.caixa.liquido_centavos),
                    )
                    .caption(vendas),
                ),
                Card::new(
                    Stat::new(
                        format!("Pós-venda, no recorte{estudio}"),
                        dinheiro::formatar(soma.pos_venda),
                    )
                    .caption("fotos que o cliente voltou e comprou pela galeria")
                    .value_tone(Tone::Success),
                )
                .tone(Tone::Success),
            ),
        )
        .spacing(16.0);
        let recorte = Text::new(format!(
            "Somando as {} sessões deste recorte, não o total.",
            visiveis.len()
        ))
        .style(TextStyle::Callout)
        .foreground(Semantic::InkMuted);
        let rodape = Text::new(format!(
            "{} de {} sessões",
            visiveis.len(),
            lista.sessoes.len()
        ))
        .style(TextStyle::Callout)
        .foreground(Semantic::InkMuted);
        // Duplo clique (ou Enter) na linha abre a sessão, como no app de sempre (#73).
        let abrir = {
            let (c, porta, aberta) = (
                self.compartilhado.clone(),
                self.porta.clone(),
                self.sessao.clone(),
            );
            let sessoes: Vec<SessaoFotografica> = visiveis.iter().map(|s| (*s).clone()).collect();
            move |indice: usize| {
                if let Some(sessao) = sessoes.get(indice) {
                    Self::abrir_sessao(&c, &porta, &aberta, &sessao.id, &sessao.titulo);
                }
            }
        };
        let tabela = grade(&visiveis, agora)
            .selection(self.selecao.binding())
            .on_row_activate(abrir);
        // As situações numa linha própria, com a largura inteira: na barra de cima elas
        // encavalavam no "Limpar" e cortavam o "Gráficos".
        let situacoes = VStack::new((situacoes,)).align(Align::Start);
        Box::new(
            VStack::new((barra, situacoes, cartoes, recorte, tabela, rodape))
                .spacing(16.0)
                .padding(24.0)
                .align(Align::Stretch)
                .grow(1.0),
        )
    }

    fn conteudo(&self, carga: &Carga) -> AnyView {
        if let Some(tela) = self.projecao.get() {
            tela.avisos(&self.toasts);
            return tela.corpo();
        }
        if let Some(tela) = self.escolha.get() {
            return tela.corpo();
        }
        if let Some(tela) = self.sessao.get() {
            tela.avisos(&self.toasts);
            return tela.corpo();
        }
        self.espaco.avisos(&self.toasts);
        match carga {
            Carga::Lendo => self.mensagem("Lendo as sessões…", String::new()),
            Carga::SemSessao => self.sem_sessao(),
            Carga::Falhou(erro) => self.mensagem("Não foi possível ler as sessões", erro.clone()),
            Carga::Pronta(lista) => self.sessoes(lista),
        }
    }
}

/// O diálogo dos dados do cliente da sessão aberta, por cima de tudo; nada sem sessão.
struct DialogoDaSessao(Option<TelaDaSessao>);

impl View for DialogoDaSessao {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        match &self.0 {
            Some(tela) => cx.child(&VStack::new((
                tela.dialogo_do_cliente(),
                tela.dialogo_do_balcao(),
            ))),
            None => cx.empty(),
        }
    }
}

/// 🖥️ A tela do cliente da sessão aberta (#90): a pergunta do monitor e a janela. Fechar a
/// sessão fecha a janela, porque a vista deixa de pedi-la.
struct ClienteDaSessao(Option<TelaDaSessao>);

impl View for ClienteDaSessao {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        let Some(tela) = &self.0 else {
            return cx.empty();
        };
        let cliente = tela.cliente.clone();
        let quadro = if cliente.aberta.get() {
            tela.quadro_do_cliente()
        } else {
            crate::cliente::Quadro::default()
        };
        cx.child(&VStack::new((
            crate::cliente::PerguntaDoMonitor(cliente.clone()),
            crate::cliente::JanelaDoCliente {
                tela: cliente,
                quadro,
            },
        )))
    }
}

/// O filtro da lista: a busca, o período e a aba da situação (0 é "Todas").
fn criterio(busca: String, periodo: Option<DateRange>, aba: usize) -> Criterio {
    Criterio {
        busca,
        situacao: aba
            .checked_sub(1)
            .and_then(|i| Situacao::TODAS.get(i).copied()),
        periodo: crate::periodo::faixa(periodo),
    }
}

/// O disco de quando não há disco ligado (testes): nada medido, nada a limpar.
#[derive(Debug, Default)]
struct SemDisco;

impl PortaDoEspaco for SemDisco {
    fn medir(&self) -> Medidas {
        Medidas::default()
    }
    fn limpar(
        &self,
        _: u32,
        _: &(dyn Fn(infrastructure::fotos_locais::Andamento) + Send + Sync),
    ) -> Result<String, String> {
        Ok("Nada saiu: não havia o que limpar.".to_owned())
    }
}

/// A linha de uma sessão, nas 13 colunas.
fn linha(s: &SessaoFotografica, agora: i64) -> Vec<Value> {
    let contato = [s.email.as_deref(), s.whatsapp.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let caixa = match sessoes::estado_no_caixa(s.caixa.as_ref(), s.fotos.levadas_no_balcao) {
        EstadoNoCaixa::NaoSei => "?".to_owned(),
        EstadoNoCaixa::NadaACobrar => "—".to_owned(),
        EstadoNoCaixa::FecharVenda => "Fechar venda".to_owned(),
        EstadoNoCaixa::Cobrado {
            liquido_centavos, ..
        } => dinheiro::formatar(liquido_centavos),
    };
    let fotolivro = match sessoes::estado_do_fotolivro(s.fotolivro.as_ref(), s.caixa.as_ref()) {
        EstadoDoFotolivro::NaoSei => "?",
        EstadoDoFotolivro::SemVenda => "—",
        EstadoDoFotolivro::NaoEnviado => "não enviado",
        EstadoDoFotolivro::Enviado { .. } => "enviado, não aberto",
        EstadoDoFotolivro::Aberto { .. } => "aberto",
    };
    let enviado = sessoes::primeiro_envio_do_fotolivro(s.fotolivro.as_ref())
        .map(data_hora_br)
        .unwrap_or_else(|| "—".to_owned());
    let dinheiro_ou_traco =
        |valor: Option<i64>| valor.map_or_else(|| "—".to_owned(), dinheiro::formatar);
    vec![
        Value::Text(s.titulo.clone()),
        Value::Text(contato),
        Value::Text(s.situacao(agora).rotulo().to_owned()),
        Value::Number(f64::from(s.fotos.levadas_no_balcao)),
        Value::Number(f64::from(s.fotos.disponiveis)),
        Value::Number(f64::from(s.fotos.compradas)),
        Value::Text(dinheiro_ou_traco(s.totais.map(|t| t.balcao))),
        Value::Text(caixa),
        Value::Text(dinheiro_ou_traco(s.totais.map(|t| t.pos_venda))),
        Value::Text(fotolivro.to_owned()),
        Value::Text(enviado),
        Value::Text(data_hora_br(&s.criada_em_iso)),
        Value::Empty,
    ]
}

/// "12/12/2026 14:05", no fuso da máquina.
pub fn data_hora_br(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%d/%m/%Y %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| iso.to_owned())
}

/// A tabela: `DataGrid` / Empty, bare.
fn grade(visiveis: &[&SessaoFotografica], agora: i64) -> DataGrid {
    let colunas = COLUNAS.iter().map(|(titulo, largura, direita)| {
        let coluna = GridColumn::text(*titulo).width(*largura);
        if *direita {
            coluna.align(CellAlign::End)
        } else {
            coluna
        }
    });
    let dados = GridData::new(visiveis.iter().map(|s| linha(s, agora)).collect());
    DataGrid::new(dados, colunas)
        .empty_text(LISTA_VAZIA)
        .toolbar(false)
        .search_panel(false)
        .filter_row(false)
        .footer(false)
}

impl Component for Beta {
    fn body(&self) -> impl View {
        let carga = self.compartilhado.carga();
        let conta = match &carga {
            Carga::Pronta(lista) => lista.conta.clone(),
            _ => None,
        };
        let lista = match &carga {
            Carga::Pronta(lista) => Some(lista.as_ref()),
            _ => None,
        };
        let principal = VStack::new((
            self.cabecalho(lista),
            Divider::horizontal(),
            self.conteudo(&carga),
        ))
        .spacing(0.0)
        .align(Align::Stretch)
        .grow(1.0);
        Localized::new(
            Labels::pt_br(),
            VStack::new((
                Bomba(self.compartilhado.clone()),
                Transferencia(self.sessao.get()),
                self.gravador.clone(),
                HStack::new((self.barra_lateral(conta.as_ref()), principal))
                    .spacing(0.0)
                    .align(Align::Stretch)
                    .grow(1.0),
                self.barra_de_rodape(),
                self.relator.clone(),
                self.espaco.dialogo(),
                DialogoDaSessao(self.sessao.get()),
                ClienteDaSessao(self.sessao.get()),
                Toaster::new(self.toasts.clone()).bottom_inset(StatusBar::HEIGHT),
            ))
            .spacing(0.0)
            .align(Align::Stretch)
            .grow(1.0),
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_linha_tem_as_13_colunas_do_app() {
        let s = SessaoFotografica {
            id: "g1".into(),
            titulo: "Família Silva".into(),
            email: Some("a@b.c".into()),
            whatsapp: None,
            criada_em_iso: "2026-12-12T13:00:00Z".into(),
            expira_em: None,
            user_id: None,
            fotos: sessoes::ContagemDeFotos::default(),
            totais: None,
            caixa: None,
            fotolivro: None,
            sem_estudio: false,
            local: biblioteca_core::local::LocalDaSessao::Estudio,
            como_conheceu: None,
            parceiro: None,
        };
        let linha = linha(&s, 0);
        assert_eq!(linha.len(), COLUNAS.len());
        assert_eq!(linha[0], Value::Text("Família Silva".into()));
        assert_eq!(
            linha[7],
            Value::Text("?".into()),
            "caixa sem resposta da API"
        );
    }

    #[test]
    fn a_aba_da_situacao_e_o_periodo_viram_o_criterio_do_app() {
        assert_eq!(criterio(String::new(), None, 0).situacao, None, "Todas");
        for (aba, situacao) in Situacao::TODAS.iter().enumerate() {
            assert_eq!(
                criterio(String::new(), None, aba + 1).situacao,
                Some(*situacao)
            );
        }
        assert_eq!(criterio(String::new(), None, 9).situacao, None);
        let hoje = crate::periodo::so_hoje(chrono::NaiveDate::from_ymd_opt(2026, 12, 16).unwrap());
        let filtro = criterio("Silva".into(), Some(hoje), 4);
        assert_eq!(filtro.situacao, Some(Situacao::Vencida));
        assert_eq!(filtro.periodo.unwrap().de, "2026-12-16");
        assert_eq!(filtro.busca, "Silva");
    }
}
