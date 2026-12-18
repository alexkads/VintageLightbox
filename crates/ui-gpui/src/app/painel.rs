//! A moldura do painel: o menu lateral, o cabeçalho, o menu da conta e o canto
//! dos envios. É o layout do dashboard do site, desenhado aqui com as mesmas
//! medidas.
//!
//! # O que vem de onde no site
//!
//! | Peça | Site | Aqui |
//! |---|---|---|
//! | Menu lateral recolhível, começando recolhido | `MenuLateral` + `SidebarProvider defaultOpen={false}` | [`Aplicativo::menu_lateral`] |
//! | Só "Sessões fotográficas" e "Caixa", em "Operação" | `MENU_DO_APP` | [`MENU`] |
//! | Faixa de 56 px com o botão do menu e o assunto da página | `CabecalhoDoDashboard` + `NoCabecalho` | [`Aplicativo::cabecalho`] |
//! | A galeria não tem essa faixa: o botão do menu vai para a barra dela | `eAGaleriaDeUmaSessao` | `Detalhe`, pedido `AlternarMenu` |
//! | Conta, tema (Claro, Escuro, Sistema) e Sair | `MenuDoUsuario` | [`Aplicativo::menu_da_conta`] |
//! | "Backup de arquivos" (no site, em "Conteúdo") | `navegacao.ts` | no menu da conta, e não no lateral |
//! | "N envios na fila" e "N envios recusados", no canto | `FilaDeEnviosDoApp` | [`Aplicativo::canto_dos_envios`] |
//!
//! 🔑 **O que não está pronto no app não aparece nele**: o menu tem só as
//! seções que o app já atende, e nenhuma a mais.

use biblioteca_core::acesso::Acesso;
use biblioteca_core::local::{self, CaixaDeCadaLocal, LocalDaSessao};
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarItem, SidebarMenuItem,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme, Icon, Selectable as _};
use gpui_kit::{
    canvas, div, prelude::*, px, AnyElement, Context, DismissEvent, Entity, Focusable as _,
    FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString,
    Subscription, Window,
};

use super::{Aplicativo, Tela};
use crate::estilo;
use crate::pos_venda::porta::{PedidoJson, Recado};
use crate::recursos::Icone;
use crate::tema::{self, Escolha};

/// `--sidebar-width` do shadcn: 16rem.
pub(super) const LARGURA_ABERTO: f32 = 256.;
/// `--sidebar-width-icon`: 3rem.
pub(super) const LARGURA_RECOLHIDO: f32 = 48.;
/// `h-14` do cabeçalho do dashboard.
pub(super) const ALTURA_DO_CABECALHO: f32 = 56.;

/// Quem está logado, lido de `/auth/me`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conta {
    pub nome: Option<String>,
    pub email: String,
    /// O `role` do cadastro (`ADMIN`, `USER`…). Só serve para esconder o que
    /// o backend recusaria — quem autoriza é ele.
    pub papel: Option<String>,
    /// A foto do perfil (a do Google, para quem entra por ele) — a coluna
    /// `avatar` de `users`, a mesma que o menu do site mostra.
    pub avatar: Option<String>,
    /// 🔐 O que a conta pode e em quais estúdios — o `acesso` do `/auth/me`,
    /// dos perfis de acesso cadastrados no site (11/out/2026). `None` na API de
    /// antes deles: aí nada se esconde. Só desenho; quem autoriza é o backend.
    pub acesso: Option<Acesso>,
}

/// O `acesso` do `/auth/me`. Sem o campo `permissoes`, não é um acesso: é a
/// API de antes dos perfis, e a tela segue como era.
fn acesso_da_resposta(usuario: &serde_json::Value) -> Option<Acesso> {
    let acesso = usuario.get("acesso")?;
    let textos = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .map(|lista| {
                lista
                    .iter()
                    .filter_map(|i| i.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let perfil = acesso.get("perfil").filter(|p| !p.is_null());
    Some(Acesso {
        admin: acesso
            .get("admin")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        perfil: perfil
            .and_then(|p| p.get("nome"))
            .and_then(|n| n.as_str())
            .map(str::to_string),
        perfil_ativo: perfil
            .and_then(|p| p.get("ativo"))
            .and_then(|a| a.as_bool())
            .unwrap_or(true),
        permissoes: textos(acesso.get("permissoes")?),
        // `null` é "todos os estúdios"; uma lista é o perfil de alguns.
        estudios: acesso.get("estudios").filter(|e| e.is_array()).map(textos),
        // 📍 O local da sessão (18/out/2026). Ausente (API anterior), o
        // padrão: estúdio, caixa separado, nada escondido.
        local_padrao: acesso
            .get("local_padrao")
            .and_then(|v| v.as_str())
            .and_then(LocalDaSessao::ler)
            .unwrap_or_default(),
        pode_mudar_local: acesso
            .get("pode_mudar_local")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        // 📍 Ausente (API anterior): solta — as outras razões a tela confere.
        lista_no_local_padrao: acesso
            .get("lista_no_local_padrao")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        locais_ocultos: acesso
            .get("locais_ocultos")
            .map(textos)
            .unwrap_or_default()
            .iter()
            .filter_map(|t| LocalDaSessao::ler(t))
            .collect(),
        caixas: acesso
            .get("caixas")
            .map(textos)
            .map(|lista| lista.iter().filter_map(|t| local::ler_caixa(t)).collect())
            .unwrap_or_else(|| vec![Some(LocalDaSessao::Estudio), Some(LocalDaSessao::Externo)]),
        caixa_de_cada_local: acesso
            .get("caixa_de_cada_local")
            .map(|mapa| {
                let de = |chave: &str, padrao| {
                    mapa.get(chave)
                        .and_then(|v| v.as_str())
                        .and_then(local::ler_caixa)
                        .unwrap_or(padrao)
                };
                CaixaDeCadaLocal {
                    estudio: de("estudio", Some(LocalDaSessao::Estudio)),
                    externo: de("externo", Some(LocalDaSessao::Externo)),
                }
            })
            .unwrap_or_default(),
    })
}

impl Conta {
    /// A conta na resposta de `/auth/me`, esteja ela no topo ou dentro de
    /// `user`/`data` — o servidor já respondeu nos quatro formatos.
    pub fn da_resposta(valor: &serde_json::Value) -> Option<Conta> {
        let usuario = ["", "/user", "/data", "/data/user"]
            .iter()
            .filter_map(|p| valor.pointer(p))
            .find(|v| v.get("email").is_some())?;
        let email = usuario.get("email")?.as_str()?.to_string();
        let nome = ["nome", "name"]
            .iter()
            .find_map(|c| usuario.get(*c).and_then(|v| v.as_str()))
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string);
        let papel = usuario
            .get("role")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let avatar = usuario
            .get("avatar")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|a| a.starts_with("https://") || a.starts_with("http://"))
            .map(str::to_string);
        Some(Conta {
            nome,
            email,
            papel,
            avatar,
            acesso: acesso_da_resposta(usuario),
        })
    }

    /// 🔐 A conta tem esta capacidade (`biblioteca_core::acesso`)? Sem o
    /// `acesso` na resposta, tem: quem recusa é o backend.
    pub fn pode(&self, permissao: &str) -> bool {
        biblioteca_core::acesso::pode(self.acesso.as_ref(), permissao)
    }

    /// 🗑️ É o SuperAdmin — o único que exclui e restaura sessão?
    pub fn e_super_admin(&self) -> bool {
        biblioteca_core::exclusao::e_super_admin(&self.email, self.papel.as_deref())
    }

    /// O nome, ou o e-mail quando não há nome (como o site).
    pub fn exibido(&self) -> &str {
        self.nome.as_deref().unwrap_or(&self.email)
    }

    /// A letra do retrato.
    pub fn inicial(&self) -> String {
        self.exibido()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "U".into())
    }
}

/// Uma seção do menu lateral.
struct ItemDoMenu {
    tela: Tela,
    titulo: &'static str,
    icone: Icone,
    /// 🔐 A capacidade que a seção pede (`biblioteca_core::acesso`), a mesma do
    /// item do menu do site. `None` = não é do site: a ferramenta é desta
    /// máquina (recuperar cartão).
    exige: Option<&'static str>,
}

/// 🧭 Uma seção desenhada no `Sidebar` do gpui-kit: o `SidebarMenuItem` do
/// kit, com o nome para os testes (`menu-<título>`) e o selo do chatbot por
/// cima — o item do kit, recolhido, só desenha o ícone, e o selo de mensagens
/// novas tem de continuar à vista com o menu fechado.
///
/// 📏 A altura é a do item lateral do template (`h-8` no `nova`), e entre um
/// item e outro vai o `gap-1` do `SidebarMenu` do site: o grupo do kit não
/// separa os filhos, e os destaques encostavam um no outro.
#[derive(Clone)]
struct SecaoDoMenu {
    titulo: &'static str,
    selo: Option<(String, gpui_kit::Hsla)>,
    recolhida: bool,
    primeira: bool,
    item: SidebarMenuItem,
}

impl gpui_kit::component::Collapsible for SecaoDoMenu {
    fn collapsed(mut self, recolhida: bool) -> Self {
        self.recolhida = recolhida;
        self
    }

    fn is_collapsed(&self) -> bool {
        self.recolhida
    }
}

impl SidebarItem for SecaoDoMenu {
    fn render(
        self,
        id: impl Into<gpui_kit::ElementId>,
        window: &mut Window,
        cx: &mut gpui_kit::App,
    ) -> impl IntoElement {
        let titulo = self.titulo;
        let recolhida = self.recolhida;
        let tooltip_do_kit = self
            .item
            .min_h(px(crate::tema::medidas().item_lateral.altura))
            .collapsed(recolhida);
        div()
            .relative()
            .when(!self.primeira, |d| d.mt(px(4.)))
            .debug_selector(move || format!("menu-{titulo}"))
            .child(tooltip_do_kit.render(id, window, cx))
            .when_some(self.selo, |d, (texto, cor)| {
                let selo = div()
                    .id("menu-selo-do-chatbot")
                    .debug_selector(|| "menu-selo-do-chatbot".into())
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(16.))
                    .h(px(16.))
                    .px(px(4.))
                    .rounded_full()
                    .bg(cor)
                    .text_color(gpui_kit::white())
                    .text_xs()
                    .child(texto);
                d.child(if recolhida {
                    div().absolute().top(px(-2.)).right(px(-2.)).child(selo)
                } else {
                    div().absolute().top(px(8.)).right(px(8.)).child(selo)
                })
            })
    }
}

/// As seções que o app tem, em "Operação".
///
/// 📦 O "Backup de arquivos" não está aqui: fica no menu da conta (dono,
/// 2026-09-25: *"não é tão utilizado no dia a dia"*). O menu lateral é o que o
/// balcão usa o dia inteiro.
const MENU: [ItemDoMenu; 5] = [
    ItemDoMenu {
        tela: Tela::Sessoes,
        titulo: "Sessões fotográficas",
        icone: Icone::Camera,
        exige: Some(biblioteca_core::acesso::OPERAR_O_BALCAO),
    },
    ItemDoMenu {
        tela: Tela::Caixa,
        titulo: "Caixa",
        icone: Icone::Calculator,
        exige: Some(biblioteca_core::acesso::CAIXA),
    },
    // 💬 O bot de atendimento — `/dashboard/chatbot`, com o nome e o ícone do
    // menu do site (`navegacao.ts`).
    ItemDoMenu {
        tela: Tela::Chatbot,
        titulo: "Chatbot",
        icone: Icone::Inbox,
        exige: Some(biblioteca_core::acesso::CONVERSAS),
    },
    // 📅 A agenda — `/dashboard/agendamentos`, o nome e o ícone do site.
    ItemDoMenu {
        tela: Tela::Agenda,
        titulo: "Agendamentos",
        icone: Icone::CalendarDays,
        exige: Some(biblioteca_core::acesso::AGENDA),
    },
    // 💾 O cartão formatado ou apagado sem querer (dono, 29/set/2026: *"é um
    // problema recorrente no meu estúdio e não quero mais depender de software
    // de terceiros"*). Só no app — o site não lê cartão.
    ItemDoMenu {
        tela: Tela::Recuperacao,
        titulo: "Recuperar cartão",
        icone: Icone::HardDrive,
        exige: None,
    },
];

impl Tela {
    /// A seção do menu que fica acesa nesta tela. Tudo o que nasce na lista de
    /// sessões (a galeria, a revelação, a retenção) acende "Sessões".
    fn secao(self) -> Tela {
        match self {
            Tela::Caixa => Tela::Caixa,
            Tela::Backup => Tela::Backup,
            Tela::Chatbot => Tela::Chatbot,
            Tela::Agenda => Tela::Agenda,
            Tela::Recuperacao => Tela::Recuperacao,
            _ => Tela::Sessoes,
        }
    }

    /// Se a tela tem a faixa do cabeçalho. A galeria tem a barra dela.
    pub(super) fn tem_cabecalho(self) -> bool {
        !matches!(self, Tela::Revelacao | Tela::Sessao | Tela::NovaSessao)
    }
}

impl Aplicativo {
    /// Troca de tela pelo menu, pelo cabeçalho ou pela barra de uma tela.
    ///
    /// 🔑 **Sair da galeria é sair da sessão**, como mudar de rota no site: a
    /// grade, a fila e as teclas de triagem deixam de valer para o ensaio que
    /// estava aberto. A revelação e a impressão são de dentro da galeria, e
    /// não passam por aqui.
    pub fn ir_para(&mut self, tela: Tela, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_da_conta = None;
        // 🔐 A seção não é do perfil de acesso da conta: o menu já não a
        // mostra, e o atalho de teclado não leva a uma tela em que tudo
        // responderia "sem permissão".
        if self.tela_fechada(tela) {
            return;
        }
        // ⏰ O portão do caixa do dia segura as outras telas.
        if self.portao_recusa(tela.secao(), cx) {
            cx.notify();
            return;
        }
        // 💬 O chatbot só relê com a tela na frente; escondido, ele só acende
        // as novidades e avisa.
        if (self.tela == Tela::Chatbot) != (tela == Tela::Chatbot) {
            let visivel = tela == Tela::Chatbot;
            self.chatbot.update(cx, |t, cx| t.mostrar(visivel, cx));
        }
        if (self.tela == Tela::Agenda) != (tela == Tela::Agenda) {
            let visivel = tela == Tela::Agenda;
            self.agenda.update(cx, |t, cx| t.mostrar(visivel, cx));
        }
        // 🎞️ O menu lateral também está na Revelação: sair dela por ele grava
        // o pendente, e a guia da sessão guarda a Revelação para voltar nela.
        // Para a galeria da mesma sessão é só sair: a guia fica na frente.
        if tela == Tela::Sessao {
            self.largar_a_revelacao(cx);
        } else {
            self.estacionar_a_revelacao(cx);
        }
        if tela != Tela::Sessao && self.sessao_aberta.is_some() {
            self.sair_da_sessao(cx);
        }
        match tela {
            Tela::Sessoes => self.sessoes.update(cx, |t, cx| t.recarregar(cx)),
            Tela::Caixa => self.caixa.update(cx, |t, cx| t.abrir(cx)),
            Tela::Retencao => self.retencao.update(cx, |t, cx| t.abrir(window, cx)),
            Tela::NovaSessao => self.nova_sessao.update(cx, |t, cx| t.abrir(window, cx)),
            // 🔑 **A sessão chega aqui, e não na entrada.** Listar o acervo na
            // hora do login gastaria um pedido por abertura do app para uma
            // tela que quase nunca se abre; e a conta pode trocar sem o app
            // fechar. Aqui a tela recebe a conta de agora e lê a raiz.
            Tela::Backup => {
                if let Some(sessao) = self.sessao.clone() {
                    self.backup
                        .update(cx, |t, cx| t.com_sessao(sessao, window, cx));
                }
            }
            // 💾 O cartão costuma ser plugado depois do susto: a lista é
            // pedida a cada visita.
            Tela::Recuperacao => {
                if let Some(painel) = self.recuperacao.clone() {
                    painel.update(cx, |t, cx| t.listar(cx));
                }
            }
            _ => {}
        }
        self.tela = tela;
        window.focus(&self.foco, cx);
        cx.notify();
    }

    /// 💾 A tela de recuperação, com a margem e a largura das outras telas de
    /// formulário.
    pub(super) fn tela_de_recuperacao(&self) -> AnyElement {
        let Some(painel) = self.recuperacao.clone() else {
            return div().into_any_element();
        };
        v_flex()
            .flex_1()
            .min_h(px(0.))
            .px(px(24.))
            .py(px(16.))
            .child(
                v_flex()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .max_w(px(720.))
                    .child(painel),
            )
            .into_any_element()
    }

    pub fn menu_lateral_aberto(&self) -> bool {
        self.menu_aberto
    }

    /// O `Ctrl/Cmd+B` e o botão do cabeçalho.
    pub fn alternar_menu_lateral(&mut self, cx: &mut Context<Self>) {
        self.menu_aberto = !self.menu_aberto;
        cx.notify();
    }

    pub fn alternar_menu_da_conta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_da_conta.take().is_none() {
            self.menu_da_conta = Some(self.montar_menu_da_conta(window, cx));
        }
        cx.notify();
    }

    pub fn menu_da_conta_aberto(&self) -> bool {
        self.menu_da_conta.is_some()
    }

    pub fn escolha_de_tema(&self) -> Escolha {
        self.escolha_de_tema
    }

    /// Claro, Escuro, Sistema, Matrix, Cyberpunk, Lightroom ou Âmbar Rouge — e a escolha fica para a
    /// próxima abertura.
    pub fn escolher_tema(&mut self, escolha: Escolha, window: &mut Window, cx: &mut Context<Self>) {
        self.escolha_de_tema = escolha;
        tema::guardar_escolha(&self.arquivo_do_tema, escolha);
        tema::aplicar(escolha, Some(window), cx);
        cx.notify();
    }

    /// O sistema trocou de claro para escuro (ou o contrário).
    pub(super) fn seguir_o_sistema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.escolha_de_tema == Escolha::Sistema {
            tema::aplicar(Escolha::Sistema, Some(window), cx);
            cx.notify();
        }
    }

    /// O "Sair" do menu da conta: esquece a sessão e volta para a capa.
    pub fn sair_da_conta(&mut self, cx: &mut Context<Self>) {
        self.menu_da_conta = None;
        // 🔐 O perfil de acesso é da conta que sai.
        crate::acesso_da_conta::definir_estudios_restritos(false);
        crate::acesso_da_conta::definir_acesso(None);
        self.sessoes
            .update(cx, |t, cx| t.definir_acesso(false, false, cx));
        self.largar_a_revelacao(cx);
        if self.sessao_aberta.is_some() {
            self.sair_da_sessao(cx);
        }
        // As guias são da conta que sai: a próxima não herda os clientes dela.
        self.guias.esvaziar();
        self.guardar_guias();
        // 🔁 E onde ela estava também: a próxima entrada começa na lista.
        self.esquecer_onde_estavamos();
        let (canal, _) = std::sync::mpsc::channel();
        self.publicador.sair(canal);
        crate::telemetria::conta_saiu();
        // Os fluxos do chatbot eram da conta que saiu.
        self.chatbot.update(cx, |t, cx| {
            t.mostrar(false, cx);
            t.sair(cx);
        });
        self.agenda.update(cx, |t, cx| {
            t.mostrar(false, cx);
            t.sair(cx);
        });
        // 📡 O fluxo da lista de sessões também.
        self.sessoes.update(cx, |t, cx| t.sair(cx));
        self.sessao = None;
        self.conta = None;
        self.retrato = None;
        self._retrato = None;
        self.sessoes
            .update(cx, |t, cx| t.definir_super_admin(false, cx));
        self.tela = Tela::Sessoes;
        cx.notify();
    }

    /// O servidor encerrou a sessão desta conta — mexeram no perfil de acesso,
    /// no papel ou na senha dela, ou um administrador a encerrou pela ficha. O
    /// app sai como no "Sair" e a entrada diz por quê.
    pub fn sessao_encerrada_pelo_servidor(&mut self, motivo: &str, cx: &mut Context<Self>) {
        if self.sessao.is_none() {
            return;
        }
        eprintln!("🔒 [Conta] o servidor encerrou a sessão ({motivo}): saindo");
        self.sair_da_conta(cx);
        let frase = crate::telemetria::frase_do_encerramento(motivo);
        self.entrada
            .update(cx, |entrada, cx| entrada.avisar(frase, cx));
    }

    pub fn conta(&self) -> Option<&Conta> {
        self.conta.as_ref()
    }

    /// Pede `/auth/me` para o menu da conta dizer quem está logado.
    pub(super) fn carregar_conta(&mut self, cx: &mut Context<Self>) {
        let Some(sessao) = self.sessao.clone() else {
            return;
        };
        self.publicador.pedir_json(
            sessao,
            PedidoJson::ler("conta", "/auth/me"),
            self.recados_da_conta.0.clone(),
        );
        self._conta = Some(cx.spawn(async move |raiz, cx| {
            for _ in 0..300 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let Ok(chegou) = raiz.update(cx, |raiz, cx| raiz.colher_conta(cx)) else {
                    return;
                };
                if chegou {
                    return;
                }
            }
        }));
    }

    /// 🖼️ **A foto do perfil**, como no menu do site. Baixada uma vez por
    /// entrada, numa thread: o cliente é bloqueante e a interface não espera.
    /// Falhou (a URL do Google expira quando a pessoa troca a foto, ou a rede
    /// caiu), fica a inicial — o `AvatarFallback` do site.
    fn baixar_o_retrato(&mut self, cx: &mut Context<Self>) {
        self.retrato = None;
        let Some(endereco) = self.conta.as_ref().and_then(|c| c.avatar.clone()) else {
            self._retrato = None;
            return;
        };
        let baixando = cx
            .background_executor()
            .spawn(async move { retrato_de(&endereco) });
        self._retrato = Some(cx.spawn(async move |raiz, cx| {
            let Some(retrato) = baixando.await else {
                return;
            };
            let _ = raiz.update(cx, |raiz, cx| {
                raiz.retrato = Some(retrato);
                cx.notify();
            });
        }));
    }

    pub(crate) fn colher_conta(&mut self, cx: &mut Context<Self>) -> bool {
        let mut chegou = false;
        while let Ok(recado) = self.recados_da_conta.1.try_recv() {
            if let Recado::Json {
                rotulo: "conta",
                resultado,
            } = recado
            {
                chegou = true;
                match resultado {
                    Ok(valor) => {
                        self.conta = Conta::da_resposta(&valor);
                        self.baixar_o_retrato(cx);
                        // 🗑️ A lixeira da lista só aparece para o SuperAdmin,
                        // e só agora se sabe quem entrou.
                        let pode = self.conta.as_ref().is_some_and(Conta::e_super_admin);
                        self.sessoes
                            .update(cx, |t, cx| t.definir_super_admin(pode, cx));
                        // 🔐 E os estúdios do perfil de acesso dela.
                        let acesso = self.conta.as_ref().and_then(|c| c.acesso.clone());
                        // 📍 O local da sessão e os caixas leem daqui.
                        crate::acesso_da_conta::definir_acesso(acesso.clone());
                        // ⏰ O portão do caixa do dia: quem opera o caixa, o dono
                        // inclusive, fecha o vencido e abre o de hoje antes de
                        // qualquer tela — e a retomada espera ele soltar.
                        let passa = biblioteca_core::caixa::passa_pelo_portao(acesso.as_ref())
                            && !super::portao_do_caixa::desligado_no_teste();
                        self.retomada_espera_o_portao = passa;
                        self.caixa.update(cx, |t, cx| {
                            t.deixar_ignorar(pode, cx);
                            t.ligar_o_portao(passa, cx);
                        });
                        let (restritos, nenhum) = acesso
                            .map(|a| (a.estudios_restritos(), a.sem_estudio()))
                            .unwrap_or_default();
                        // As telas com seletor de estúdio leem daqui.
                        crate::acesso_da_conta::definir_estudios_restritos(restritos);
                        self.sessoes
                            .update(cx, |t, cx| t.definir_acesso(restritos, nenhum, cx));
                        // 🗂️ As guias da última abertura voltam, se forem
                        // desta conta — só agora se sabe quem entrou.
                        self.repor_guias();
                        // 🔁 E a tela, a guia da frente e a foto em que ela
                        // estava (`app/retomada.rs`) — com o portão, só
                        // depois de ele soltar.
                        if !passa {
                            self.decidir_a_retomada(cx);
                        }
                    }
                    Err(erro) => crate::telemetria::avisar!("⚠️ [Conta] /auth/me: {erro}"),
                }
                cx.notify();
            }
        }
        chegou
    }

    // ── O desenho ────────────────────────────────────────────────────────

    pub(super) fn largura_do_menu(&self) -> f32 {
        if self.menu_aberto {
            LARGURA_ABERTO
        } else {
            LARGURA_RECOLHIDO
        }
    }

    /// 🔐 A conta logada tem a capacidade que a seção pede? `None` = a seção
    /// não pede nenhuma. Sem conta carregada, tem — quem recusa é o backend.
    pub(crate) fn pode(&self, exige: Option<&str>) -> bool {
        match (exige, &self.conta) {
            (Some(permissao), Some(conta)) => conta.pode(permissao),
            _ => true,
        }
    }

    /// A seção do menu que mostra esta tela está fechada para a conta?
    pub(crate) fn tela_fechada(&self, tela: Tela) -> bool {
        // 📦 O backup mora no menu da conta, e não no lateral.
        if tela == Tela::Backup {
            return !self.pode(Some(biblioteca_core::acesso::ACERVO));
        }
        MENU.iter()
            .find(|item| item.tela == tela.secao())
            .is_some_and(|item| !self.pode(item.exige))
    }

    /// O menu lateral, aberto (256 px) ou recolhido em ícones (48 px).
    pub(super) fn menu_lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let aberto = self.menu_aberto;
        let secao = self.tela.secao();
        let selo = self.selo_do_chatbot_dados(cx);
        let itens: Vec<SecaoDoMenu> = MENU
            .iter()
            .filter(|item| item.tela != Tela::Recuperacao || self.recuperacao.is_some())
            // 🔐 Só as seções que o perfil de acesso da conta abre. Antes de o
            // `/auth/me` responder (`conta` vazia) o menu vem inteiro: a tela
            // não pisca escondendo e mostrando a cada abertura.
            .filter(|item| self.pode(item.exige))
            .enumerate()
            .map(|(posicao, item)| {
                let destino = item.tela;
                let raiz = cx.entity().downgrade();
                SecaoDoMenu {
                    titulo: item.titulo,
                    selo: (item.tela == Tela::Chatbot).then(|| selo.clone()).flatten(),
                    recolhida: !aberto,
                    primeira: posicao == 0,
                    item: SidebarMenuItem::new(item.titulo)
                        .icon(Icon::new(item.icone).size(px(16.)))
                        .active(item.tela == secao)
                        // ⏰ Com o portão de pé, só o Caixa abre.
                        .disable(self.portao_segura() && item.tela != Tela::Caixa)
                        .on_click(move |_, window, cx| {
                            let _ = raiz.update(cx, |raiz, cx| raiz.ir_para(destino, window, cx));
                        }),
                }
            })
            .collect();

        Sidebar::new("menu-lateral")
            .collapsed(!aberto)
            .w(px(LARGURA_ABERTO))
            .header(self.marca(cx))
            .footer(
                v_flex()
                    .w_full()
                    .child(crate::projecao::botao_da_barra(
                        aberto,
                        {
                            let raiz = cx.entity().downgrade();
                            move |cx| {
                                let Some(app) = raiz.upgrade() else { return };
                                let app = app.read(cx);
                                let sessoes = app.sessoes.read(cx);
                                let fontes = crate::projecao::Fontes {
                                    raiz: raiz.clone(),
                                    publicador: sessoes.publicador(),
                                    exportador: app.exportacao.read(cx).exportador(),
                                    sessoes: sessoes.sessoes_da_lista(),
                                    presets: app.revelacao.read(cx).lista_de_presets(),
                                };
                                let aberta = app
                                    .sessao_aberta
                                    .clone()
                                    .or_else(|| sessoes.aberta().map(str::to_owned));
                                crate::projecao::abrir(Some(fontes), aberta, cx);
                            }
                        },
                        cx,
                    ))
                    .children(crate::beta_ravenrs::botao_da_barra(aberto, cx))
                    .child(self.botao_da_conta(cx)),
            )
            .child(SidebarGroup::new("Operação").children(itens))
    }

    /// O selo do chatbot: quantas conversas têm mensagem nova, em verde, ou
    /// "!" em vermelho quando alguém pediu atendente.
    fn selo_do_chatbot_dados(&self, cx: &mut Context<Self>) -> Option<(String, gpui_kit::Hsla)> {
        let chatbot = self.chatbot.read(cx);
        let (novidades, esperando) = (chatbot.quantas_novidades(), chatbot.alguem_esperando());
        if novidades == 0 && !esperando {
            return None;
        }
        let cor: gpui_kit::Hsla = if esperando {
            gpui_kit::rgb(0xef4444).into()
        } else {
            gpui_kit::rgb(0x16a34a).into()
        };
        let texto = if novidades > 0 {
            novidades.to_string()
        } else {
            "!".into()
        };
        Some((texto, cor))
    }

    /// A marca no alto do menu: o `SidebarMenuButton size="lg"` do site, com
    /// a largura toda do menu (o `SidebarHeader` do kit). Leva à lista de
    /// sessões.
    fn marca(&self, cx: &mut Context<Self>) -> AnyElement {
        let tema = cx.theme();
        let quadrado = div()
            .flex_none()
            .size(px(32.))
            .rounded(crate::tema::canto(10.))
            .flex()
            .items_center()
            .justify_center()
            .bg(tema.sidebar_primary)
            .text_color(tema.sidebar_primary_foreground)
            .child(Icon::new(Icone::Camera).size(px(16.)));
        let acento = tema.sidebar_accent;
        let apagado = tema.sidebar_foreground.opacity(0.7);
        let ir = cx.listener(|raiz, _, window, cx| raiz.ir_para(Tela::Sessoes, window, cx));
        if self.menu_aberto {
            div()
                .id("menu-marca")
                .debug_selector(|| "menu-marca".into())
                .w_full()
                .cursor_pointer()
                .on_click(ir)
                .child(
                    SidebarHeader::new().child(quadrado).child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child("RecordarFotos"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(apagado)
                                    .truncate()
                                    .child("Painel administrativo"),
                            ),
                    ),
                )
                .into_any_element()
        } else {
            h_flex()
                .id("menu-marca")
                .debug_selector(|| "menu-marca".into())
                .size(px(32.))
                .rounded(crate::tema::canto(8.))
                .cursor_pointer()
                .hover(|s| s.bg(acento))
                .on_click(ir)
                .child(quadrado)
                .tooltip(|window, cx| Tooltip::new("RecordarFotos — sessões").build(window, cx))
                .into_any_element()
        }
    }

    fn retrato(&self, cx: &Context<Self>) -> AnyElement {
        if let Some(retrato) = self.retrato.clone() {
            return gpui_kit::img(retrato)
                .flex_none()
                .size(px(32.))
                .rounded(crate::tema::canto(8.))
                .object_fit(gpui_kit::ObjectFit::Cover)
                .into_any_element();
        }
        let tema = cx.theme();
        div()
            .flex_none()
            .size(px(32.))
            .rounded(crate::tema::canto(8.))
            .flex()
            .items_center()
            .justify_center()
            .bg(tema.sidebar_accent)
            // O contorno separa a inicial do pé aceso, que tem a mesma cor.
            .border_1()
            .border_color(tema.sidebar_border)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                self.conta
                    .as_ref()
                    .map(Conta::inicial)
                    .unwrap_or_else(|| "·".into()),
            )
            .into_any_element()
    }

    fn nome_e_email(&self, apagado: gpui_kit::Hsla) -> impl IntoElement {
        let (nome, email) = match &self.conta {
            Some(conta) => (conta.exibido().to_string(), conta.email.clone()),
            None => ("Conta RecordarFotos".to_string(), "carregando…".to_string()),
        };
        v_flex()
            .flex_1()
            .min_w(px(0.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(nome),
            )
            .child(div().text_xs().text_color(apagado).truncate().child(email))
    }

    /// A conta no pé do menu: o `NavUser` do site — retrato, nome, e-mail e
    /// as setas, na largura toda do menu (o `SidebarFooter` do kit, aceso
    /// enquanto o menu da conta está aberto). Recolhido, só o retrato.
    fn botao_da_conta(&self, cx: &mut Context<Self>) -> AnyElement {
        let tema = cx.theme();
        let acento = tema.sidebar_accent;
        let apagado = tema.sidebar_foreground.opacity(0.7);
        let aberto = self.menu_da_conta.is_some();
        let alternar = cx.listener(|raiz, _, window, cx| raiz.alternar_menu_da_conta(window, cx));
        if self.menu_aberto {
            div()
                .id("menu-conta")
                .debug_selector(|| "menu-conta".into())
                .w_full()
                .cursor_pointer()
                .on_click(alternar)
                .child(
                    SidebarFooter::new()
                        .selected(aberto)
                        .child(self.retrato(cx))
                        .child(self.nome_e_email(apagado))
                        .child(
                            Icon::new(Icone::ChevronsUpDown)
                                .size(px(16.))
                                .text_color(apagado),
                        ),
                )
                .into_any_element()
        } else {
            let nome = self
                .conta
                .as_ref()
                .map(|c| c.exibido().to_string())
                .unwrap_or_else(|| "Conta".into());
            h_flex()
                .id("menu-conta")
                .debug_selector(|| "menu-conta".into())
                .size(px(32.))
                .rounded(crate::tema::canto(8.))
                .cursor_pointer()
                .hover(|s| s.bg(acento))
                .when(aberto, |d| d.bg(acento))
                .on_click(alternar)
                .child(self.retrato(cx))
                .tooltip(move |window, cx| Tooltip::new(nome.clone()).build(window, cx))
                .into_any_element()
        }
    }

    /// A faixa de 56 px: o botão do menu, e o assunto da tela.
    pub(super) fn cabecalho(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tema = cx.theme();
        let (borda, fundo, frente) = (tema.border, tema.background, tema.foreground);
        // 🚨 **No Linux esta faixa é a barra de título.** O GNOME não decora
        // janela nenhuma (ver `crate::janela`), e sem isto ela não se move nem
        // maximiza com dois cliques — foi a queixa do dono no Fedora,
        // 17/set/2026. No macOS a chamada não muda nada.
        crate::janela::como_barra_de_titulo(h_flex(), "cabecalho-do-app", window, cx)
            .flex_none()
            .h(px(ALTURA_DO_CABECALHO))
            .px(px(16.))
            .gap(px(8.))
            .border_b_1()
            .border_color(borda)
            .bg(crate::janela::fundo_da_barra(fundo, window, cx))
            .child(self.botao_do_menu(cx))
            .child(div().w(px(1.)).h(px(16.)).mr(px(4.)).bg(borda))
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(8.))
                    .overflow_hidden()
                    .children(self.assunto_do_cabecalho(window, cx)),
            )
            // 🪟 **No Linux os botões de janela são estes.** Sem barra do
            // sistema, fechar e minimizar só existem se o app os desenhar; fora
            // do Linux a chamada não devolve nada.
            .child(crate::janela::controles_da_tela(
                "janela-app",
                frente,
                window,
                cx,
            ))
    }

    /// O botão que abre e recolhe o menu (`SidebarTrigger`). A galeria usa o
    /// mesmo, na barra dela.
    pub(crate) fn botao_do_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        estilo::botao_do_menu("botao-do-menu", cx).on_click(cx.listener(|raiz, _, _window, cx| {
            raiz.alternar_menu_lateral(cx);
        }))
    }

    fn assunto_do_cabecalho(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let tema = cx.theme();
        let apagado = tema.muted_foreground;
        let titulo = |texto: &'static str| {
            div()
                .flex_none()
                .mr(px(8.))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(texto)
        };
        match self.tela {
            Tela::Sessoes => Some(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(8.))
                    .child(titulo("Sessões fotográficas"))
                    .child(
                        div()
                            .min_w(px(0.))
                            .text_xs()
                            .text_color(apagado)
                            .truncate()
                            .child("O que cada cliente levou no balcão e o que ficou à venda."),
                    )
                    .child(
                        h_flex()
                            .ml_auto()
                            .flex_none()
                            .gap(px(8.))
                            .child(
                                estilo::botao_contorno("cab-espaco", cx)
                                    .debug_selector(|| "cab-espaco".into())
                                    .child(Icon::new(Icone::HardDrive).size(px(16.)))
                                    .child(div().font_weight(FontWeight::MEDIUM).child("Espaço"))
                                    .child(
                                        div()
                                            .text_color(apagado)
                                            .child(self.espaco_nesta_maquina()),
                                    )
                                    .on_click(cx.listener(|raiz, _, window, cx| {
                                        raiz.abrir_configuracoes_no_cache(window, cx);
                                    })),
                            )
                            .child(
                                estilo::botao_contorno("cab-retencao", cx)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Retenção")
                                    .on_click(cx.listener(|raiz, _, window, cx| {
                                        raiz.ir_para(Tela::Retencao, window, cx);
                                    })),
                            ),
                    )
                    .into_any_element(),
            ),
            Tela::Impressao => Some(
                h_flex()
                    .flex_1()
                    .gap(px(8.))
                    .child(titulo("Impressão"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(apagado)
                            .child("A folha sai com a foto revelada e enquadrada."),
                    )
                    .child(
                        estilo::botao_contorno("cab-voltar-da-impressao", cx)
                            .ml_auto()
                            .child(Icon::new(Icone::ArrowLeft).size(px(16.)))
                            .child("Voltar à galeria")
                            .on_click(cx.listener(|raiz, _, window, cx| {
                                raiz.voltar_para_biblioteca(window, cx);
                            })),
                    )
                    .into_any_element(),
            ),
            Tela::Biblioteca => Some(
                h_flex()
                    .gap(px(8.))
                    .child(titulo("Catálogo desta máquina"))
                    .into_any_element(),
            ),
            Tela::Recuperacao => Some(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(8.))
                    .child(titulo("Recuperar cartão"))
                    .child(
                        div()
                            .min_w(px(0.))
                            .text_xs()
                            .text_color(apagado)
                            .truncate()
                            .child("Fotos apagadas ou de um cartão formatado sem querer."),
                    )
                    .into_any_element(),
            ),
            // 🔑 **As telas com estado próprio montam o assunto delas**, e a
            // faixa só o recebe — desenhado no corpo, ele descia e deixava a
            // faixa vazia (03/10/2026).
            Tela::Caixa if !self.caixa.read(cx).flutuante() => Some(
                self.caixa
                    .update(cx, |tela, cx| tela.no_cabecalho(window, cx))
                    .into_any_element(),
            ),
            Tela::Chatbot => Some(
                self.chatbot
                    .update(cx, |tela, cx| tela.no_cabecalho(cx))
                    .into_any_element(),
            ),
            Tela::Agenda => Some(
                self.agenda
                    .update(cx, |tela, cx| tela.no_cabecalho(cx))
                    .into_any_element(),
            ),
            Tela::Backup => Some(
                self.backup
                    .update(cx, |tela, cx| tela.no_cabecalho(cx))
                    .into_any_element(),
            ),
            Tela::Retencao => Some(
                self.retencao
                    .update(cx, |tela, cx| tela.no_cabecalho(cx))
                    .into_any_element(),
            ),
            _ => None,
        }
    }

    /// "1,2 GB nesta máquina", do cache de prévias.
    fn espaco_nesta_maquina(&self) -> String {
        let bytes = self.previews.get_stats().total_size_bytes;
        format!(
            "{} nesta máquina",
            crate::configuracoes::formatar_bytes(bytes)
        )
    }

    /// O menu da conta: o `PopupMenu` do gpui-kit, aberto ao lado do botão
    /// dela. Aberto por estado da raiz (e não pelo `DropdownMenu`, que guarda
    /// o próprio) porque o roteiro e os testes o abrem por código; fechar é o
    /// `DismissEvent` do kit — clique fora, `Esc` ou um item escolhido.
    fn montar_menu_da_conta(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<PopupMenu>, Subscription) {
        let raiz = cx.entity().downgrade();
        let escolha = self.escolha_de_tema;
        let site = crate::pos_venda::config::ler().site();
        let (nome, email): (SharedString, SharedString) = match &self.conta {
            Some(conta) => (
                conta.exibido().to_string().into(),
                conta.email.clone().into(),
            ),
            None => ("Conta RecordarFotos".into(), "carregando…".into()),
        };
        let retrato = self.retrato.clone();
        let inicial: SharedString = self
            .conta
            .as_ref()
            .map(Conta::inicial)
            .unwrap_or_else(|| "·".into())
            .into();
        let perfil: Option<SharedString> = self
            .conta
            .as_ref()
            .and_then(|c| c.acesso.as_ref())
            .and_then(|a| a.rotulo())
            .map(Into::into);
        let com_backup = !self.tela_fechada(Tela::Backup);
        let antes = window.focused(cx);
        let menu = PopupMenu::build(window, cx, move |menu, _window, cx| {
            let tema = cx.theme();
            let (apagado, frente, fundo_do_retrato, perigo) = (
                tema.muted_foreground,
                tema.popover_foreground,
                tema.sidebar_accent,
                tema.danger,
            );
            let agir = |f: fn(&mut Aplicativo, &mut Window, &mut Context<Aplicativo>)| {
                let raiz = raiz.clone();
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
                    let _ = raiz.update(cx, |raiz, cx| f(raiz, window, cx));
                }
            };
            let tema_do_menu = |id: &'static str, icone: Icone, rotulo: &'static str, valor| {
                let raiz = raiz.clone();
                estilo::item_de_menu_com_icone(id, icone, rotulo, None)
                    .checked(escolha == valor)
                    .on_click(move |_, window, cx| {
                        let _ = raiz.update(cx, |raiz, cx| raiz.escolher_tema(valor, window, cx));
                    })
            };
            let (nome, email, retrato, inicial, perfil) = (
                nome.clone(),
                email.clone(),
                retrato.clone(),
                inicial.clone(),
                perfil.clone(),
            );
            let menu = match antes.clone() {
                Some(antes) => menu.action_context(antes),
                None => menu,
            };
            // `min-w-56` do `DropdownMenuContent` do site.
            menu.min_w(px(224.))
                .check_side(gpui_kit::component::Side::Right)
                // A conta, no alto: o retrato, o nome e o e-mail. É o
                // `DropdownMenuLabel` do site — não se clica nem se escolhe
                // pelas setas (`disabled`), e o nome fica na cor do menu.
                .item(
                    PopupMenuItem::element(move |_, _| {
                        h_flex()
                            .w_full()
                            .gap(px(8.))
                            .py(px(4.))
                            .child(match retrato.clone() {
                                Some(retrato) => gpui_kit::img(retrato)
                                    .flex_none()
                                    .size(px(32.))
                                    .rounded(crate::tema::canto(8.))
                                    .object_fit(gpui_kit::ObjectFit::Cover)
                                    .into_any_element(),
                                None => div()
                                    .flex_none()
                                    .size(px(32.))
                                    .rounded(crate::tema::canto(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(fundo_do_retrato)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(inicial.clone())
                                    .into_any_element(),
                            })
                            .child(
                                v_flex()
                                    .min_w(px(0.))
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(frente)
                                            .truncate()
                                            .child(nome.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(apagado)
                                            .truncate()
                                            .child(email.clone()),
                                    )
                                    // 🔐 O perfil de acesso da conta (ou
                                    // "Administrador"): diz por que uma
                                    // seção não está no menu.
                                    .when_some(perfil.clone(), |d, perfil| {
                                        d.child(
                                            div()
                                                .debug_selector(|| "conta-perfil-de-acesso".into())
                                                .text_xs()
                                                .text_color(apagado)
                                                .truncate()
                                                .child(perfil),
                                        )
                                    }),
                            )
                    })
                    .disabled(true),
                )
                .separator()
                .item(
                    estilo::item_de_menu_com_icone("conta-loja", Icone::Store, "Ver a loja", None)
                        .on_click(move |_, _, cx| {
                            cx.open_url(&format!("{}/loja", site.trim_end_matches('/')));
                        }),
                )
                // 📦 O acervo de arquivos no R2 — `/dashboard/backup` no
                // site, portado do `file-manager` do legado em 2026-09-18.
                // Aqui, e não no menu lateral: é de uso de vez em quando.
                // 🔐 Só para quem tem o acervo no perfil de acesso.
                .when(com_backup, |menu| {
                    menu.item(
                        estilo::item_de_menu_com_icone(
                            "conta-backup",
                            Icone::FolderOpen,
                            "Backup de arquivos",
                            None,
                        )
                        .on_click(agir(|raiz, window, cx| {
                            raiz.ir_para(Tela::Backup, window, cx)
                        })),
                    )
                })
                // ⚙️ As Configurações, abertas nos avisos sonoros (dono,
                // 03/out/2026: *"Deveria ficar aqui!"*) — o "Espaço" do
                // cabeçalho das sessões abre a mesma janela no cache.
                .item(
                    estilo::item_de_menu_com_icone(
                        "conta-configuracoes",
                        Icone::Settings,
                        "Configurações",
                        None,
                    )
                    .on_click(agir(|raiz, window, cx| {
                        raiz.abrir_configuracoes(window, cx)
                    })),
                )
                // 🔄 A procura da abertura é silenciosa; esta responde
                // sempre, na faixa do rodapé — inclusive "está em dia".
                .item(
                    estilo::item_de_menu_com_fim(
                        "conta-atualizacoes",
                        Icone::RefreshCw,
                        "Verificar atualizações",
                        concat!("v", env!("CARGO_PKG_VERSION")),
                    )
                    .on_click(agir(|raiz, _, cx| raiz.verificar_atualizacoes(cx))),
                )
                .separator()
                .label("Tema")
                .item(tema_do_menu(
                    "tema-claro",
                    Icone::Sun,
                    "Claro",
                    Escolha::Claro,
                ))
                .item(tema_do_menu(
                    "tema-escuro",
                    Icone::Moon,
                    "Escuro",
                    Escolha::Escuro,
                ))
                .item(tema_do_menu(
                    "tema-sistema",
                    Icone::Monitor,
                    "Sistema",
                    Escolha::Sistema,
                ))
                .item(tema_do_menu(
                    "tema-matrix",
                    Icone::SquareTerminal,
                    "Matrix",
                    Escolha::Matrix,
                ))
                .item(tema_do_menu(
                    "tema-cyberpunk",
                    Icone::Zap,
                    "Cyberpunk",
                    Escolha::Cyberpunk,
                ))
                .item(tema_do_menu(
                    "tema-lightroom",
                    Icone::Camera,
                    "Lightroom",
                    Escolha::Lightroom,
                ))
                .item(tema_do_menu(
                    "tema-ambar-rouge",
                    Icone::Sparkles,
                    "Âmbar Rouge",
                    Escolha::AmbarRouge,
                ))
                .separator()
                .item(
                    estilo::item_de_menu_com_icone(
                        "conta-sair",
                        Icone::LogOut,
                        "Sair",
                        Some(perigo),
                    )
                    .on_click(agir(|raiz, _, cx| raiz.sair_da_conta(cx))),
                )
        });
        window.focus(&menu.focus_handle(cx), cx);
        let fechou = cx.subscribe(&menu, |raiz, _, _: &DismissEvent, cx| {
            raiz.menu_da_conta = None;
            cx.notify();
        });
        (menu, fechou)
    }

    /// O menu da conta aberto ao lado do menu lateral, com o pé alinhado ao
    /// do botão da conta — o `side="right" align="end" sideOffset={4}` do
    /// site. O botão fica 12 px acima do rodapé (o `pb_3` do pé do kit).
    pub(super) fn menu_da_conta(&self, window: &Window) -> Option<impl IntoElement> {
        let (menu, _) = self.menu_da_conta.as_ref()?;
        let pe = window.viewport_size().height - px(12. + super::rodape::ALTURA_DO_RODAPE);
        Some(
            gpui_kit::deferred(
                gpui_kit::anchored()
                    .position_mode(gpui_kit::AnchoredPositionMode::Window)
                    .anchor(gpui_kit::Anchor::BottomLeft)
                    .position(gpui_kit::point(px(self.largura_do_menu() + 4.), pe))
                    .child(menu.clone()),
            )
            .with_priority(1),
        )
    }

    /// O canto de baixo: fotos subindo e o que o site recusou.
    ///
    /// 🔑 **Arrasta-se pela alça**, como o caixa — ver
    /// `app/canto_dos_envios.rs`. Nasce no pé, ao lado do menu, que é onde a
    /// tira desenha as primeiras fotos.
    pub(super) fn canto_dos_envios(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        use super::canto_dos_envios::{dentro_dos_limites, MARGEM};

        let subindo = self.sincronias_pendentes;
        let recusados = self.recusas.len();
        if subindo == 0 && recusados == 0 {
            return None;
        }
        let menu = self.largura_do_menu();
        let janela = window.viewport_size();
        // A área do canto é a da tela: sem o menu à esquerda e sem o rodapé.
        let rodape = super::rodape::ALTURA_DO_RODAPE;
        let area = (
            f32::from(janela.width) - menu,
            f32::from(janela.height) - rodape,
        );
        // Com a janela menor, o canto volta para dentro.
        let (x, y) = dentro_dos_limites(self.canto.posicao, self.canto.tamanho.get(), area);
        let tamanho = self.canto.tamanho.clone();
        let tema = cx.theme();
        let (fundo, borda, perigo, apagado) = (
            tema.background.opacity(0.95),
            tema.border,
            tema.danger,
            tema.muted_foreground,
        );
        let pilula = || {
            h_flex()
                .gap(px(8.))
                .px(px(12.))
                .py(px(8.))
                .rounded(crate::tema::canto(10.))
                .border_1()
                .bg(fundo)
                .shadow_lg()
                .text_xs()
        };
        let alca = h_flex()
            .id("canto-dos-envios-alca")
            .debug_selector(|| "canto-dos-envios-alca".into())
            .cursor_move()
            .px(px(4.))
            .py(px(8.))
            .rounded(crate::tema::canto(10.))
            .border_1()
            .border_color(borda)
            .bg(fundo)
            .shadow_lg()
            .child(
                Icon::new(Icone::GripVertical)
                    .size(px(14.))
                    .text_color(apagado),
            )
            .tooltip(|window, cx| Tooltip::new("Arraste para mudar de lugar").build(window, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|raiz, e: &MouseDownEvent, _window, cx| {
                    raiz.canto
                        .comecar((f32::from(e.position.x), f32::from(e.position.y)));
                    cx.notify();
                }),
            );
        // 🔑 **O arrasto escuta a janela inteira**, e não a alça: o ponteiro
        // sai de cima dela no primeiro pixel. É o mesmo desenho do caixa.
        let arrasto = self.canto.arrastando().then(|| {
            let fraca = cx.entity().downgrade();
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let para_mover = fraca.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, _, _, cx| {
                        if let Some(raiz) = para_mover.upgrade() {
                            raiz.update(cx, |raiz, cx| {
                                let ponto = (f32::from(e.position.x), f32::from(e.position.y));
                                if raiz.canto.arrastar(ponto, area) {
                                    cx.notify();
                                }
                            });
                        }
                    });
                    let para_soltar = fraca.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        if let Some(raiz) = para_soltar.upgrade() {
                            raiz.update(cx, |raiz, cx| {
                                if raiz.canto.soltar() {
                                    cx.notify();
                                }
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_full()
        });
        let canto = v_flex()
            .id("canto-dos-envios")
            .debug_selector(|| "canto-dos-envios".into())
            .absolute()
            .left(px(menu + MARGEM + x))
            .bottom(px(rodape + MARGEM - y))
            .gap(px(8.))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(alca)
                    .when(subindo > 0, |d| {
                        d.child(
                            pilula()
                                .border_color(borda)
                                .child(Icon::new(Icone::LoaderCircle).size(px(14.)))
                                .child(if subindo == 1 {
                                    "1 envio na fila".to_string()
                                } else {
                                    format!("{subindo} envios na fila")
                                }),
                        )
                    })
                    .when(recusados > 0, |d| {
                        d.child(
                            Button::new("recusas-botao")
                                .outline()
                                .h(px(34.))
                                .px(px(12.))
                                .rounded(crate::tema::canto(10.))
                                .bg(fundo)
                                .shadow_lg()
                                .text_xs()
                                .border_color(perigo.opacity(0.4))
                                .text_color(perigo)
                                .child(Icon::new(Icone::TriangleAlert).size(px(14.)))
                                .child(if recusados == 1 {
                                    "1 envio recusado".to_string()
                                } else {
                                    format!("{recusados} envios recusados")
                                })
                                .on_click(cx.listener(|raiz, _, _window, cx| {
                                    raiz.vendo_recusas = true;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(
                canvas(
                    move |limites, _, _| {
                        tamanho.set((
                            f32::from(limites.size.width),
                            f32::from(limites.size.height),
                        ))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        Some(div().absolute().inset_0().children(arrasto).child(canto))
    }
}

/// Baixa e decodifica a foto do perfil. **Bloqueia**: chamar fora da thread da
/// interface.
fn retrato_de(endereco: &str) -> Option<std::sync::Arc<gpui_kit::RenderImage>> {
    let cliente = cargo_packager_updater::reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .ok()?;
    let resposta = cliente.get(endereco).send().ok()?;
    if !resposta.status().is_success() {
        eprintln!(
            "⚠️ [Conta] a foto do perfil respondeu {}",
            resposta.status()
        );
        return None;
    }
    let bytes = resposta.bytes().ok()?;
    let imagem = image::load_from_memory(&bytes).ok()?;
    // 64 px bastam para um retrato de 32 em tela Retina.
    let imagem = imagem.thumbnail(64, 64);
    Some(crate::imagem::para_gpui(imagem))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// 🔐 O `acesso` dos perfis de acesso do site chega com a conta.
    #[test]
    fn o_acesso_da_conta_sai_do_auth_me() {
        let do_balcao = serde_json::json!({
            "email": "balcao@ex.com", "role": "USER",
            "acesso": {
                "admin": false,
                "perfil": {"id": "p1", "nome": "Balcão de Gramado", "ativo": true},
                "permissoes": ["OperateCounter"],
                "estudios": ["estudio-gramado"]
            }
        });
        let conta = Conta::da_resposta(&do_balcao).unwrap();
        let acesso = conta.acesso.as_ref().unwrap();
        assert_eq!(acesso.perfil.as_deref(), Some("Balcão de Gramado"));
        assert_eq!(
            acesso.estudios.as_deref(),
            Some(&["estudio-gramado".to_string()][..])
        );
        assert!(conta.pode(biblioteca_core::acesso::OPERAR_O_BALCAO));
        assert!(!conta.pode(biblioteca_core::acesso::CAIXA));

        // `estudios: null` é "todos": o administrador.
        let dono = serde_json::json!({
            "email": "dono@ex.com", "role": "ADMIN",
            "acesso": {"admin": true, "perfil": null, "permissoes": [], "estudios": null}
        });
        let conta = Conta::da_resposta(&dono).unwrap();
        assert!(conta.pode(biblioteca_core::acesso::CAIXA));
        assert!(!conta.acesso.as_ref().unwrap().estudios_restritos());
    }

    /// A API de antes dos perfis não manda `acesso`: nada some da tela.
    #[test]
    fn sem_acesso_na_resposta_a_conta_pode_tudo_na_tela() {
        let antiga = serde_json::json!({"email": "a@b.c", "role": "ADMIN"});
        let conta = Conta::da_resposta(&antiga).unwrap();
        assert_eq!(conta.acesso, None);
        assert!(conta.pode(biblioteca_core::acesso::CAIXA));
    }

    #[test]
    fn a_conta_sai_do_auth_me_em_qualquer_envelope() {
        let direto = serde_json::json!({"email": "a@b.c", "nome": "Alex S S Fonseca"});
        let conta = Conta::da_resposta(&direto).unwrap();
        assert_eq!(conta.exibido(), "Alex S S Fonseca");
        assert_eq!(conta.inicial(), "A");

        let dentro = serde_json::json!({"data": {"user": {"email": "x@y.z", "nome": "  "}}});
        let conta = Conta::da_resposta(&dentro).unwrap();
        assert_eq!(
            conta.exibido(),
            "x@y.z",
            "sem nome, vale o e-mail, como no site"
        );
        assert_eq!(conta.inicial(), "X");

        assert!(Conta::da_resposta(&serde_json::json!({"ok": true})).is_none());
    }

    #[test]
    fn a_foto_do_perfil_vem_do_avatar_e_so_se_for_endereco() {
        let com_foto = serde_json::json!({"user": {
            "email": "alexkads@gmail.com",
            "avatar": "https://lh3.googleusercontent.com/a/abc=s96-c"
        }});
        assert_eq!(
            Conta::da_resposta(&com_foto).unwrap().avatar.as_deref(),
            Some("https://lh3.googleusercontent.com/a/abc=s96-c")
        );
        for sem in [
            serde_json::json!({"email": "a@b.c"}),
            serde_json::json!({"email": "a@b.c", "avatar": null}),
            serde_json::json!({"email": "a@b.c", "avatar": "  "}),
            serde_json::json!({"email": "a@b.c", "avatar": "data:image/png;base64,AAAA"}),
        ] {
            assert_eq!(Conta::da_resposta(&sem).unwrap().avatar, None, "{sem}");
        }
    }

    #[test]
    fn o_papel_do_auth_me_decide_quem_e_super_admin() {
        let dono = serde_json::json!({"email": "alexkads@gmail.com", "role": "ADMIN"});
        assert!(Conta::da_resposta(&dono).unwrap().e_super_admin());
        let funcionario = serde_json::json!({"email": "caixa@loja.com", "role": "ADMIN"});
        assert!(!Conta::da_resposta(&funcionario).unwrap().e_super_admin());
        let sem_papel = serde_json::json!({"email": "alexkads@gmail.com"});
        assert!(!Conta::da_resposta(&sem_papel).unwrap().e_super_admin());
    }

    #[test]
    fn so_o_caixa_acende_o_caixa() {
        assert_eq!(Tela::Caixa.secao(), Tela::Caixa);
        for tela in [Tela::Sessoes, Tela::Sessao, Tela::Retencao, Tela::Revelacao] {
            assert_eq!(tela.secao(), Tela::Sessoes);
        }
        assert!(!Tela::Sessao.tem_cabecalho());
        assert!(Tela::Caixa.tem_cabecalho());
    }
}
