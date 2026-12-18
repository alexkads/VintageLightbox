//! A raiz: a moldura do painel (menu lateral e cabeçalho) e qual tela está
//! dentro dela.
//!
//! Nasceu com a Revelação, porque até a fase 1 só havia uma tela e a janela
//! podia abrir a Biblioteca direto. A partir de duas, alguém precisa saber qual
//! está no ar — e esse alguém não pode ser nenhuma das duas.
//!
//! 🎨 **A moldura é a do dashboard do site** desde 2026-09-17 (`painel.rs`):
//! até ali havia uma barra de botões no topo
//! (Sessões, Revelação, Impressão, Balcão, Segunda tela, Configurações), que o
//! site nunca teve. Os gestos dela continuam, cada um no lugar em que o site o
//! tem: a revelação e a tela do cliente na barra da galeria, o espaço do cache
//! no cabeçalho da lista.

mod atalhos_da_revelacao;
mod avisos;
mod barra_do_pe;
mod canto_dos_envios;
mod capturas;
/// 🖌️ A janela do editor em camadas, aberta pela tira da Revelação.
mod editor;
mod ejecao;
mod favoritas;
mod gestos_na_subida;
mod guias;
/// 🖥️ Em qual monitor a tela do cliente abre, quando há mais de um.
mod monitor_do_cliente;
mod painel;
pub(crate) mod portao_do_caixa;
pub mod resgate;
mod resolucao_cheia;
mod retomada;
pub mod rodape;
mod roteiro;
/// O que a raiz conta à bandeja (`crate::segundo_plano`).
mod segundo_plano;
mod vozes;
pub mod whatsapp_bloqueado;
pub use segundo_plano::Saida;

pub use painel::Conta;

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use adapters::view_models::PhotoViewModel;
use domain::entities::Preset;
use domain::value_objects::CropSettings;
use gpui_kit::component::{v_flex, ActiveTheme};
use gpui_kit::{
    actions, div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, SharedString,
    Task, Window,
};
use infrastructure::cache::preview_manager::PreviewManager;

use crate::agenda::{Agenda, PedidoDaAgenda};
use crate::atualizacao::faixa::{self, Pedido as PedidoDeAtualizacao};
use crate::atualizacao::porta::{Atualizador, AtualizadorDaWeb, Aviso};
use crate::balcao::tela::{Balcao, Evento as EventoDoBalcao};
use crate::biblioteca::acervo::Acervo;
use crate::biblioteca::colecoes::Colecoes;
use crate::biblioteca::marcacao::Marcador;
use crate::biblioteca::marcacao::REJEITADA_NO_CATALOGO;
use crate::biblioteca::tela::Biblioteca;
use crate::caixa::tela::{Caixa, PedidoDoCaixa};
use crate::chatbot::{Chatbot, PedidoDoChatbot};
use crate::cliente::{
    ao_nascer, area_da_janela, estado_ao_abrir, monitor_lembrado, Cliente, Estado, Lembranca,
    ParaRevelar,
};
use crate::configuracoes::Configuracoes;
use crate::entrada::{Entrada, Entrou};
use crate::exportacao::porta::Exportador;
use crate::exportacao::tela::{Exportacao, PedidoDaExportacao};
use crate::importacao::explorador::{Explorador, GeradorDeMiniaturas, Importador, SeletorDePasta};
use crate::importacao::tela::{Importacao, Importou};
use crate::impressao::tela::Impressao;
use crate::modal::Modal;
use crate::pos_venda::porta::Recado as PosVendaRecado;
use crate::pos_venda::porta::{Natureza, PedidoDeFoto, Publicador};
use crate::revelacao::persistencia::{self, Gravador};
use crate::revelacao::presets::GuardaDePresets;
use crate::revelacao::processador::Ajustes;
use crate::revelacao::reposicao::{APor, Recado as ReposicaoRecado, Repositor};
use crate::revelacao::sincronizacao;
use crate::revelacao::tela::{PedidoDaRevelacao, Revelacao};
use crate::sessoes::arquivos::SeletorDeFotos;
use crate::sessoes::detalhe::{Detalhe, FotoARevelar, Pedido as DetalhePedido};
use crate::sessoes::nova::tela::{NovaSessao, PedidoDaNova, PortasDaNova};
use crate::sessoes::retencao::{PedidoDaRetencao, Retencao};
use crate::sessoes::tela::{AvisoDaLista, Escolhida, FecharVendaPedida, NovaPedida, Sessoes};
use crate::tema;

/// As portas para o mundo de fora, num pacote só.
///
/// 🔑 **Existe porque `Aplicativo::novo` chegou a dez argumentos.** Cinco deles
/// eram `Arc<dyn …>` posicionais, todos do mesmo naipe — a ordem entre eles não é
/// óbvia para ninguém, e trocar dois de lugar compila e falha em tempo de
/// execução, no primeiro clique.
#[derive(Clone)]
pub struct Portas {
    pub gravador: Arc<dyn Gravador>,
    /// Quem sabe reler o catálogo depois que a importação o muda.
    pub acervo: Arc<dyn Acervo>,
    /// Quem grava os arquivos exportados.
    pub exportador: Arc<dyn Exportador>,
    /// Quem fala com o pós-venda do site — o vão que o projeto existe para fechar.
    pub publicador: Arc<dyn Publicador>,
    /// As coleções — o ensaio do cliente mora numa.
    pub colecoes: Arc<dyn Colecoes>,
    /// Quem monta o PDF da folha e o entrega ao disco ou à impressora.
    pub folha: Arc<dyn crate::impressao::porta::Folha>,
    pub marcador: Arc<dyn Marcador>,
    pub gerador: Arc<dyn GeradorDeMiniaturas>,
    /// Quem refaz o preview de uma foto catalogada a partir do arquivo.
    ///
    /// ⚠️ **Separado do [`Self::gerador`], que é da importação**: aquele gera
    /// miniatura de arquivo que ainda **não** está no catálogo, e grava sob a
    /// chave `import::<caminho>`. Este grava sob o id da foto. Juntar os dois
    /// numa porta só faria um deles escrever na chave do outro — e o sintoma
    /// seria a grade mostrar a foto certa no lugar errado.
    pub repositor: Arc<dyn Repositor>,
    pub guarda_de_presets: Arc<dyn GuardaDePresets>,
    /// Quem abre a janela do sistema para escolher `.lrtemplate` e `.xmp`.
    pub escolha_de_presets: Arc<dyn crate::revelacao::lightroom::EscolhaDePresets>,
    pub explorador: Arc<dyn Explorador>,
    pub importador: Arc<dyn Importador>,
    /// ⏏️ Os avisos de cartão ejetado (ou preso) ao fim da importação, que a
    /// raiz mostra por cima de qualquer tela.
    pub ejecao: crate::importacao::ejecao::Ejecoes,
    pub seletor: Arc<dyn SeletorDePasta>,
    /// Quem abre a janela **do sistema** para escolher as fotos da sessão.
    ///
    /// ⚠️ Separado do [`Self::seletor`], que escolhe **pastas** para a
    /// importação: são janelas diferentes do sistema, com filtros diferentes, e
    /// juntá-las numa porta só faria uma delas mentir sobre o que devolve.
    pub seletor_de_fotos: Arc<dyn SeletorDeFotos>,
    /// Quem descobre que há versão nova e a instala.
    ///
    /// 🔑 O app não passa por loja nenhuma — é baixado de
    /// `recordarfotos.com.br/vintageLightbox` — então **sem esta porta ninguém
    /// atualiza**: corrigir um defeito viraria pedir a cada fotógrafo que
    /// reinstale à mão, e o que acontece de verdade é a versão velha rodar por
    /// meses.
    pub atualizador: Arc<dyn Atualizador>,
    /// 📦 O acervo de arquivos no R2 — a tela `/dashboard/backup`.
    pub acervo_de_arquivos: Arc<dyn crate::backup::Acervo>,
    /// Quem abre a janela do sistema para escolher pasta ou arquivos do backup.
    ///
    /// ⚠️ **Separada do [`Self::seletor`] e do [`Self::seletor_de_fotos`]**: o
    /// primeiro só escolhe pasta de importação, e o segundo filtra por extensão
    /// de foto — e um backup guarda PDF, planilha e recibo junto com o RAW.
    pub escolha_do_backup: Arc<dyn crate::backup::EscolhaDoBackup>,
    /// 📡 Os fluxos de eventos da API (SSE) — o tempo real do chatbot.
    pub escuta: Arc<dyn crate::tempo_real::Escuta>,
    /// 🔔 O aviso do sistema operacional, para o operador com a janela atrás
    /// de outra ou na bandeja.
    pub avisador: Arc<dyn crate::tempo_real::Avisador>,
    /// 🔊 O alto-falante (som e voz) e a escolha de arquivo de som.
    pub sons: crate::sons::PortasDoSom,
}

actions!(
    vintagelightbox,
    [
        VoltarParaBiblioteca,
        Desfazer,
        Refazer,
        AlternarCorte,
        CopiarRevelacao,
        ColarRevelacao,
        ApagarFotos,
        AlternarOriginal,
        // As treze teclas de triagem da Biblioteca, mais as duas setas. São
        // ações sem dado porque o `actions!` só declara struct de unidade — o
        // valor de cada uma está na tabela de ligações, logo abaixo, que é onde
        // ele fica legível ao lado da tecla.
        Adiante,
        Atras,
        Acima,
        Abaixo,
        SemNota,
        UmaEstrela,
        DuasEstrelas,
        TresEstrelas,
        QuatroEstrelas,
        CincoEstrelas,
        CorVermelha,
        CorAmarela,
        CorVerde,
        CorAzul,
        Escolher,
        Rejeitar,
        Desmarcar,
        AlternarComprada,
        // 📸 `I`: esconde e mostra o QR do bot da sessão.
        AlternarQrDoBot,
        SelecionarTudo,
        LimparSelecao,
        // `Cmd/Ctrl+B`, o atalho do menu lateral do site.
        AlternarMenuLateral,
        // `⌘⇧F` / `Ctrl+Shift+F`: tela cheia na tela do cliente.
        TelaCheiaDoCliente,
        AlternarTelaCheiaDoApp,
        // As guias de sessão (`app/guias.rs`): as teclas do navegador.
        GuiaNova,
        FecharGuia,
        ProximaGuia,
        GuiaAnterior,
        Guia1,
        Guia2,
        Guia3,
        Guia4,
        Guia5,
        Guia6,
        Guia7,
        Guia8,
        UltimaGuia
    ]
);

/// O contexto de teclado da raiz.
///
/// Nomeado porque o `Esc` **não pode** ser global: o campo de busca da
/// Biblioteca usa `Esc` para se limpar, e uma ligação sem contexto roubaria a
/// tecla dele.
/// O arquivo onde fica o modo da tela do cliente.
///
/// 🔑 **Um arquivo, como o do caixa flutuante e o dos painéis da revelação**: é
/// preferência de quem opera aquela máquina, e não da galeria.
#[cfg(not(test))]
fn caminho_do_modo_do_cliente() -> std::path::PathBuf {
    infrastructure::paths::AppPaths::catalog_root().join("tela-do-cliente.json")
}

#[cfg(test)]
fn caminho_do_modo_do_cliente() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static PROXIMO: AtomicUsize = AtomicUsize::new(0);
    std::env::temp_dir().join(format!(
        "vlb-tela-do-cliente-teste-{}-{}.json",
        std::process::id(),
        PROXIMO.fetch_add(1, Ordering::SeqCst)
    ))
}

/// De quanto em quanto tempo, no máximo, o acervo é relido enquanto um lote
/// sobe. Duas vezes por segundo é o bastante para a grade acompanhar, e pouco o
/// bastante para o teclado continuar respondendo.
const RESPIRO_DA_RELEITURA: std::time::Duration = std::time::Duration::from_millis(450);

/// Quantos toasts cabem empilhados antes de os antigos caírem.
const MAXIMO_DE_TOASTS: usize = 3;

/// 🧑‍💼 Quanto tempo sem tecla nem clique (e sem nada em curso) faz o balcão
/// contar como parado — é quando a atualização automática pode compilar
/// (dono, 19/out/2026: a importação e a seleção com o cliente travavam
/// enquanto o balcão compilava a versão nova).
pub(crate) const BALCAO_PARADO: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// O `id` dos avisos da raiz na lista de notificações do kit: com ele, a raiz
/// tira o mais antigo quando passa de [`MAXIMO_DE_TOASTS`].
struct AvisoDaRaiz;

const CONTEXTO: &str = "Aplicativo";

/// O contexto da raiz **com nenhum campo de texto no caminho do foco**.
///
/// 🚨 **Não é a mesma coisa que `CONTEXTO`, e a diferença custou a letra `r`.**
/// O GPUI procura ligação em **todos os prefixos** do caminho de foco
/// (`KeyBindingContextPredicate::depth_of`), então uma ligação no contexto da
/// raiz continua casando enquanto se digita num campo de texto lá dentro — e
/// tecla que casa vira ação, **não vira letra**. Com `r` ligado ao recorte,
/// digitar "retrato" na busca escrevia `etato`: as duas letras sumiam, sem erro,
/// sem aviso, e a suspeita cai no campo de busca.
///
/// O `!Input` é o contexto do `InputState` do `gpui-component`
/// (`input::CONTEXT`), e o `Not` do predicado varre a pilha **inteira** — é o que
/// faz a ligação desaparecer enquanto o campo tem o foco.
///
/// ⚠️ **Vale para toda tecla sem modificador.** `Cmd+Z` não precisa disto
/// (`cmd` não produz letra), e `Esc` também não: o campo tem ligação **própria**
/// para ele, e o GPUI prefere a mais profunda. É a tecla solta que compete com o
/// texto.
const SEM_CAMPO_DE_TEXTO: &str = "Aplicativo && !Input";

pub fn init(cx: &mut gpui_kit::App) {
    crate::editor::init(cx);
    crate::entrada::init(cx);
    monitor_do_cliente::init(cx);
    cx.bind_keys([
        gpui_kit::KeyBinding::new("f11", AlternarTelaCheiaDoApp, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-cmd-f", AlternarTelaCheiaDoApp, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("escape", VoltarParaBiblioteca, Some(CONTEXTO)),
        // As mesmas teclas do legado (`keyboard.rs`): `Cmd+Z` e `Cmd+Shift+Z`.
        //
        // ⚠️ **A ordem importa.** O GPUI casa a ligação mais específica primeiro,
        // mas as duas são declaradas aqui juntas de propósito: separá-las em
        // chamadas diferentes deixaria fácil alguém acrescentar um `cmd-z` depois
        // do `cmd-shift-z` e engolir o refazer — que é o tipo de coisa que só
        // aparece quando alguém tenta refazer.
        gpui_kit::KeyBinding::new("cmd-shift-z", Refazer, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-z", Desfazer, Some(CONTEXTO)),
        // 🚨 **E com Ctrl, pelo mesmo motivo do `Cmd+A` lá embaixo**: este app
        // roda em Windows e Linux, onde desfazer é `Ctrl+Z` e mais nada. Com
        // só o `cmd-`, o gesto mais universal que existe não fazia nada fora do
        // Mac — e ninguem reclama de um desfazer que nao funciona, apenas para
        // de confiar no programa (dono, 2026-09-11).
        gpui_kit::KeyBinding::new("ctrl-shift-z", Refazer, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-z", Desfazer, Some(CONTEXTO)),
        // Copiar e colar revelação — as mesmas teclas do Lightroom.
        //
        // 🔑 **Levam `CONTEXTO` e não `SEM_CAMPO_DE_TEXTO`**, como o `Cmd+Z`:
        // com modificador não há disputa com quem está digitando, porque tecla
        // com `Cmd` não vira letra.
        gpui_kit::KeyBinding::new("cmd-shift-c", CopiarRevelacao, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-shift-v", ColarRevelacao, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-shift-c", CopiarRevelacao, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-shift-v", ColarRevelacao, Some(CONTEXTO)),
        // Apagar. 🚨 Vai em `SEM_CAMPO_DE_TEXTO` porque `Delete` e `Backspace`
        // apagam **letra** dentro de um campo de busca — e roubar a tecla de lá
        // faria digitar virar um pedido para tirar foto do catálogo.
        gpui_kit::KeyBinding::new("delete", ApagarFotos, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("backspace", ApagarFotos, Some(SEM_CAMPO_DE_TEXTO)),
        // `R` de "recortar", a mesma tecla do legado (`keyboard.rs`).
        gpui_kit::KeyBinding::new("r", AlternarCorte, Some(SEM_CAMPO_DE_TEXTO)),
        // O `\` (segurar para ver o antes) mora em `atalhos_da_revelacao`.
        // As teclas de triagem da Biblioteca, na tabela do `keyboard.rs` do
        // legado: setas para andar, `0`–`5` nota, `6`–`9` cor, `P`/`X`/`U`
        // sinalizador. **Todas** com `!Input`, porque todas são tecla solta —
        // sem isso, buscar `DSC_0512` daria nota 5, 1 e 2 em fotos diferentes
        // enquanto o número não aparecia no campo.
        gpui_kit::KeyBinding::new("right", Adiante, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("left", Atras, Some(SEM_CAMPO_DE_TEXTO)),
        // 🚨 **↑ e ↓ andam uma linha**, e faltavam: numa grade de 7 colunas,
        // chegar à foto de baixo custava sete ← ou →. É o que o Lightroom faz e
        // o que a mão espera de qualquer grade.
        gpui_kit::KeyBinding::new("up", Acima, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("down", Abaixo, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("0", SemNota, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("1", UmaEstrela, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("2", DuasEstrelas, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("3", TresEstrelas, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("4", QuatroEstrelas, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("5", CincoEstrelas, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("6", CorVermelha, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("7", CorAmarela, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("8", CorVerde, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("9", CorAzul, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("p", Escolher, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("x", Rejeitar, Some(SEM_CAMPO_DE_TEXTO)),
        gpui_kit::KeyBinding::new("u", Desmarcar, Some(SEM_CAMPO_DE_TEXTO)),
        // `B` de balcão: a foto que o cliente levou. Não é tecla do Lightroom —
        // é a única decisão deste fluxo que ele não tem onde guardar.
        gpui_kit::KeyBinding::new("b", AlternarComprada, Some(SEM_CAMPO_DE_TEXTO)),
        // 📸 `I` esconde e mostra o QR do bot da sessão (dono, 30/set/2026) —
        // aqui e na segunda tela. Sem campo de texto: ali é a letra.
        gpui_kit::KeyBinding::new("i", AlternarQrDoBot, Some(SEM_CAMPO_DE_TEXTO)),
        // `Cmd+A` e `Cmd+D`, da Biblioteca. Levam `CONTEXTO` e não
        // `SEM_CAMPO_DE_TEXTO`: com modificador não há disputa com o texto — e
        // o campo de busca tem o **próprio** `Cmd+A` (selecionar tudo no
        // campo), que o GPUI prefere por ser mais profundo. Ligá-los com
        // `!Input` tiraria o `Cmd+A` de dentro do campo sem ganhar nada.
        gpui_kit::KeyBinding::new("cmd-a", SelecionarTudo, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-d", LimparSelecao, Some(CONTEXTO)),
        // 🚨 **E com Ctrl também**, como a web (`e.ctrlKey || e.metaKey`): o
        // dono aperta Ctrl+A na tira da Revelação, e com `cmd-a` só o lote
        // nunca se formava — o botão "Sincronizar N" não aparecia e parecia
        // que a sincronização não existia (7/set/2026).
        gpui_kit::KeyBinding::new("ctrl-a", SelecionarTudo, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-d", LimparSelecao, Some(CONTEXTO)),
        // O menu lateral recolhe com `Cmd/Ctrl+B`, como o `SidebarProvider`.
        gpui_kit::KeyBinding::new("cmd-b", AlternarMenuLateral, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-b", AlternarMenuLateral, Some(CONTEXTO)),
        // 🔑 **Daqui, e não só de dentro dela** (dono, 22/set/2026: o Mac dele
        // não tem F1–F12). Quem aperta está na janela principal — a tela do
        // cliente fica virada para o outro lado e quase nunca tem o foco.
        gpui_kit::KeyBinding::new(
            crate::cliente::ATALHO_DA_TELA_CHEIA,
            TelaCheiaDoCliente,
            Some(CONTEXTO),
        ),
        // 🗂️ **As guias, com as teclas do navegador** — é de lá que vem quem
        // trabalha com uma aba por cliente. `Cmd` no Mac, `Ctrl` no resto, e
        // `Ctrl+Tab` nos dois, como no Chrome.
        gpui_kit::KeyBinding::new("cmd-t", GuiaNova, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-t", GuiaNova, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-w", FecharGuia, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-w", FecharGuia, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-tab", ProximaGuia, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-shift-tab", GuiaAnterior, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-shift-]", ProximaGuia, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-shift-[", GuiaAnterior, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-1", Guia1, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-2", Guia2, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-3", Guia3, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-4", Guia4, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-5", Guia5, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-6", Guia6, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-7", Guia7, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-8", Guia8, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("cmd-9", UltimaGuia, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-1", Guia1, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-2", Guia2, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-3", Guia3, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-4", Guia4, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-5", Guia5, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-6", Guia6, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-7", Guia7, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-8", Guia8, Some(CONTEXTO)),
        gpui_kit::KeyBinding::new("ctrl-9", UltimaGuia, Some(CONTEXTO)),
    ]);
    atalhos_da_revelacao::ligar(cx);
    // `VLB_TECLAS=1`: cada tecla no stderr, com a ação que ela resolveu — o
    // diagnóstico de layout (ABNT2, Brazilian Pro…) sem recompilar. Os
    // contextos no fim são o caminho do foco: atalho morto aparece ali.
    if std::env::var_os("VLB_TECLAS").is_some() {
        cx.observe_keystrokes(|evento, window, _cx| {
            eprintln!(
                "[tecla] {:?} → {} · foco em {:?}",
                evento.keystroke,
                evento.action.as_ref().map_or("nenhuma", |a| a.name()),
                window.context_stack()
            );
        })
        .detach();
    }
    crate::chatbot::ligar_teclas(cx);
    crate::agenda::ligar_teclas(cx);
}

/// Os nomes das quatro cores, como o banco os guarda.
///
/// ⚠️ **Roxo não tem tecla, e no legado também não** — o `color_labels.rs` de lá
/// oferece cinco cores no menu e o `keyboard.rs` liga só quatro. Acrescentar a
/// quinta seria feature nova (§7.1), ainda que a tecla `0` esteja "livre": ela
/// é a nota zero.
const VERMELHO: &str = "Red";
const AMARELO: &str = "Yellow";
const VERDE: &str = "Green";
const AZUL: &str = "Blue";

/// O que a segunda tela mostra no Comparar: por metade, o id, a nota e a
/// revelação — e qual das duas é a escolhida.
type ChaveDoPar = (
    Vec<(
        String,
        i32,
        Ajustes,
        CropSettings,
        Arc<ParametrosLocaisDoCliente>,
    )>,
    biblioteca_core::comparar::Lado,
);

/// A Revelação local que vai à segunda tela com cada foto.
type ParametrosLocaisDoCliente = infrastructure::gpu_adjustments::ParametrosLocais;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tela {
    Biblioteca,
    Revelacao,
    Impressao,
    /// As sessões fotográficas — a mesma tela que o site tem em
    /// `/dashboard/sessoes-fotograficas`.
    ///
    /// 🔑 **É tela, e não modal**, ao contrário da publicação: listar sessões é
    /// para onde se volta o dia inteiro, e um modal obrigaria a fechar a
    /// triagem a cada consulta.
    Sessoes,
    /// **Dentro** de uma sessão — a rota `[id]` da web.
    ///
    /// 🚨 É a família de tela em que o app passa a abrir depois do login, e isso
    /// é escolha: na web a sessão é **onde se trabalha**, e o desktop abria num
    /// catálogo global com as sessões de lado. Quem vinha de lá achava a coisa
    /// "muito aberta e estranha" — e estava certo.
    Sessao,
    /// O caixa do balcão — a rota `/dashboard/caixa`.
    Caixa,
    /// A política de retenção — `/dashboard/sessoes-fotograficas/configuracoes`.
    Retencao,
    /// O assistente de sete etapas — `/dashboard/sessoes-fotograficas/nova`.
    NovaSessao,
    /// O acervo de arquivos no R2 — `/dashboard/backup`.
    ///
    /// O porte do `dashboard.file-manager` do legado (paridade, `falta-storage`),
    /// com o nome que o dono pediu em 2026-09-18.
    Backup,
    /// 💬 O painel do bot de atendimento — `/dashboard/chatbot` (2026-09-25).
    Chatbot,
    /// 📅 A agenda dos ensaios — `/dashboard/agendamentos` (2026-09-25).
    Agenda,
    /// 💾 Recuperar as fotos de um cartão formatado ou apagado sem querer
    /// (2026-09-29). Só no app: ler o cartão setor por setor não se faz do
    /// navegador.
    Recuperacao,
}

impl Tela {
    /// O nome estável da tela na ferramenta de desempenho.
    pub fn nome_para_desempenho(self) -> &'static str {
        match self {
            Tela::Biblioteca => "biblioteca",
            Tela::Revelacao => "revelacao",
            Tela::Impressao => "impressao",
            Tela::Sessoes => "sessoes",
            Tela::Sessao => "sessao",
            Tela::Caixa => "caixa",
            Tela::Retencao => "retencao",
            Tela::NovaSessao => "nova_sessao",
            Tela::Backup => "backup",
            Tela::Chatbot => "chatbot",
            Tela::Agenda => "agenda",
            Tela::Recuperacao => "recuperacao",
        }
    }

    /// A volta de [`Self::nome_para_desempenho`] — é o nome que o
    /// `onde-estavamos.json` guarda (`app::retomada`).
    pub fn do_nome(nome: &str) -> Option<Tela> {
        Some(match nome {
            "biblioteca" => Tela::Biblioteca,
            "revelacao" => Tela::Revelacao,
            "impressao" => Tela::Impressao,
            "sessoes" => Tela::Sessoes,
            "sessao" => Tela::Sessao,
            "caixa" => Tela::Caixa,
            "retencao" => Tela::Retencao,
            "nova_sessao" => Tela::NovaSessao,
            "backup" => Tela::Backup,
            "chatbot" => Tela::Chatbot,
            "agenda" => Tela::Agenda,
            "recuperacao" => Tela::Recuperacao,
            _ => return None,
        })
    }
}

pub struct Aplicativo {
    pub(crate) biblioteca: Entity<Biblioteca>,
    pub(crate) revelacao: Entity<Revelacao>,
    /// A folha de impressão. Guarda o leiaute entre uma visita e outra: papel,
    /// margem e modelo são escolhas sobre o papel, não sobre a foto.
    impressao: Entity<Impressao>,
    /// O modal de importação. **Sempre existe**, e só aparece quando aberto: ele
    /// guarda a listagem, e recriá-lo a cada abertura jogaria fora o que o
    /// fotógrafo já marcou ao fechar o modal por engano.
    pub(crate) importacao: Entity<Importacao>,
    importando: bool,
    /// O modal de exportação — o único caminho do app até um arquivo no disco.
    exportacao: Entity<Exportacao>,
    _pedido_da_exportacao: gpui_kit::Subscription,
    exportando: bool,
    /// 📖 O PDF aberto no visualizador (`crate::pdf`) — o fotolivro que a
    /// exportação acabou de gravar. Com ele aberto, o diálogo da exportação
    /// sai da frente e volta, como estava, quando ele fecha.
    pdf: Option<Entity<crate::pdf::VisualizadorDePdf>>,
    /// O modal do pós-venda — o único caminho do app até o site.
    /// O balcão: o que o cliente acertou ao levar a foto na hora.
    pub(crate) balcao: Entity<Balcao>,
    /// Aberto ou não — e quem tinha o foco, para devolver ao fechar
    /// ([`crate::modal`]).
    no_balcao: Modal<()>,
    _pedido_do_balcao: gpui_kit::Subscription,
    /// A lista de sessões fotográficas.
    pub(crate) sessoes: Entity<Sessoes>,
    /// Dentro de uma sessão: cabeçalho, envio e a grade do site.
    pub(crate) detalhe: Entity<Detalhe>,
    /// O caixa do balcão.
    pub(crate) caixa: Entity<Caixa>,
    /// 🧾 O caixa flutuante da galeria — por cima da grade e da revelação.
    pub(crate) caixa_flutuante: Entity<Caixa>,
    /// ⏰ O portão do caixa do dia (#52, `app/portao_do_caixa.rs`): o último
    /// que a tela do caixa contou, o que espera a cobrança do painel terminar
    /// e a retomada que espera o portão soltar.
    pub(crate) portao_do_caixa: biblioteca_core::caixa::Portao,
    pub(crate) portao_pendente: Option<biblioteca_core::caixa::Portao>,
    pub(crate) retomada_espera_o_portao: bool,
    /// ⏱️ O painel de Desempenho, aberto pelo botão do rodapé.
    pub(crate) desempenho: Entity<crate::desempenho::painel::PainelDeDesempenho>,
    /// O rodapé se redesenha quando a janela de Desempenho abre ou fecha, ou
    /// a captura começa ou para.
    _desempenho_mudou: gpui_kit::Subscription,
    _pedido_do_caixa: gpui_kit::Subscription,
    /// A galeria foi aberta pelo caixa: a volta dela é para o caixa.
    veio_do_caixa: bool,
    /// A retenção do pós-venda.
    pub(crate) retencao: Entity<Retencao>,
    pub(crate) backup: Entity<crate::backup::Backup>,
    _pedido_da_retencao: gpui_kit::Subscription,
    /// 💬 O chatbot. Vive o tempo todo: escuta os cinco canais com a conta
    /// dentro, esteja a tela na frente ou não.
    pub(crate) chatbot: Entity<Chatbot>,
    _pedido_do_chatbot: gpui_kit::Subscription,
    /// 📅 A agenda. Vive o tempo todo, como o chatbot.
    pub(crate) agenda: Entity<Agenda>,
    _pedido_da_agenda: gpui_kit::Subscription,
    /// 💾 A recuperação de cartão, quando a montagem a liga
    /// ([`Aplicativo::ligar_recuperacao`]). Sem ela, o item do menu não aparece.
    pub(crate) recuperacao: Option<Entity<crate::recuperacao::tela::Recuperacao>>,
    _pedido_da_recuperacao: Option<gpui_kit::Subscription>,
    avisador: Arc<dyn crate::tempo_real::Avisador>,
    /// O assistente da nova sessão.
    pub(crate) nova_sessao: Entity<NovaSessao>,
    _pedidos_da_nova: Vec<gpui_kit::Subscription>,
    // ── A moldura (`painel.rs`) ───────────────────────────────────────────
    /// O menu lateral aberto (256 px) ou recolhido em ícones. Nasce recolhido,
    /// como no site (`defaultOpen={false}`).
    menu_aberto: bool,
    /// O menu da conta (tema e Sair) está aberto.
    /// O menu da conta aberto, e a escuta do fechar dele.
    menu_da_conta: Option<(
        Entity<gpui_kit::component::menu::PopupMenu>,
        gpui_kit::Subscription,
    )>,
    /// Quem está logado, de `/auth/me`.
    conta: Option<Conta>,
    /// A foto do perfil, baixada ao entrar. Sem ela, o retrato é a inicial.
    retrato: Option<std::sync::Arc<gpui_kit::RenderImage>>,
    _retrato: Option<gpui_kit::Task<()>>,
    recados_da_conta: (Sender<PosVendaRecado>, Receiver<PosVendaRecado>),
    _conta: Option<gpui_kit::Task<()>>,
    /// 🚨 A Meta está recusando as mensagens da casa (cobrança em aberto…): o
    /// trecho vermelho do rodapé (`app/whatsapp_bloqueado.rs`).
    whatsapp_bloqueado: Option<whatsapp_bloqueado::WhatsAppBloqueado>,
    /// Os detalhes do aviso, abertos sobre o rodapé.
    vendo_o_whatsapp: bool,
    recados_do_whatsapp: (Sender<PosVendaRecado>, Receiver<PosVendaRecado>),
    _whatsapp: Option<gpui_kit::Task<()>>,
    /// 📷 Os dados da captura das fotos, entre os balcões (`app/capturas.rs`).
    recados_das_capturas: (Sender<PosVendaRecado>, Receiver<PosVendaRecado>),
    _capturas: Option<gpui_kit::Task<()>>,
    capturas_a_caminho: usize,
    capturas: capturas::CapturasDoSite,
    /// 💛 As favoritas da Revelação no perfil da API (`app/favoritas.rs`).
    recados_das_favoritas: (Sender<PosVendaRecado>, Receiver<PosVendaRecado>),
    _favoritas: Option<gpui_kit::Task<()>>,
    favoritas_a_caminho: usize,
    /// O operador mexeu depois de a leitura sair: ela chega velha.
    favoritas_mexidas: bool,
    /// Claro, Escuro ou Sistema, e onde a escolha fica lembrada.
    escolha_de_tema: tema::Escolha,
    arquivo_do_tema: std::path::PathBuf,
    _aparencia: gpui_kit::Subscription,
    /// O que o site recusou nesta abertura, com a frase dele — o canto de
    /// "N envios recusados".
    recusas: Vec<String>,
    vendo_recusas: bool,
    /// 📴 A lista da fila de sincronização, aberta pelo selo do rodapé.
    pub(crate) vendo_a_fila: bool,
    /// Onde o canto dos envios foi largado — ver `app/canto_dos_envios.rs`.
    canto: canto_dos_envios::CantoDosEnvios,
    /// Quando (segundos unix) o site respondeu bem pela última vez — a linha
    /// "Último envio" da bandeja.
    ultimo_envio: Option<i64>,
    /// O roteiro de depuração (`VLB_ROTEIRO`).
    _roteiro: Option<gpui_kit::Task<()>>,
    /// 🚨 A inscrição no que a tela da sessão pede. Descartada, o botão de
    /// voltar e o clique para revelar param de responder — sem erro nenhum.
    _pedido_da_sessao: gpui_kit::Subscription,
    /// A barra da Revelação pedindo o que só esta raiz sabe fazer.
    _pedido_da_revelacao: gpui_kit::Subscription,
    /// A sessão escolhida para receber as fotos. `None` é "nenhuma aberta".
    sessao_aberta: Option<String>,
    /// 🗂️ As sessões abertas em guias (`app/guias.rs`). A da frente é
    /// `sessao_aberta`; as outras guardam o nome e a fila do "Salvar".
    guias: guias::Guias,
    arquivo_das_guias: Option<std::path::PathBuf>,
    /// 🔁 Onde o operador estava — volta depois de atualizar e de fechar
    /// (`app/retomada.rs`).
    retomada: retomada::Retomada,
    /// 🔁 O fim do app grava onde se estava e espera as gravações no ar.
    _ao_sair: gpui_kit::Subscription,
    /// O que a faixa das guias está fazendo agora: o alvo do botão direito,
    /// o nome sendo editado e a guia sendo arrastada.
    edicao_das_guias: guias::Edicao,
    /// As fotos que já estão **no site**, do ensaio aberto, na linguagem da
    /// grade.
    ///
    /// 🔑 **A grade é uma só, como na web**: as locais (ainda não enviadas) e as
    /// do acervo aparecem juntas. Separá-las em duas telas foi o que fez o app
    /// parecer que tinha dois lugares para a mesma coisa.
    fotos_do_site: Vec<PhotoViewModel>,
    /// Quem fala com o pós-venda do site. Guardado porque a classificação
    /// sobe e tira fotos fora do modal de publicação.
    publicador: Arc<dyn Publicador>,
    /// Por onde volta o resultado de subir/tirar uma foto classificada.
    sincronias: (Sender<PosVendaRecado>, Receiver<PosVendaRecado>),
    /// 📴 As respostas dos gestos que a fila de sincronização levou ao site
    /// depois — colhidas pelo mesmo caminho das de agora.
    ecos_da_fila: (Sender<PosVendaRecado>, Receiver<PosVendaRecado>),
    /// 📴 O que a fila tem, como o rodapé mostrou da última vez.
    pub(crate) situacao_da_fila: crate::sincronizacao::Situacao,
    _vigia_da_fila: Option<gpui_kit::Task<()>>,
    /// 🚨 A `Task` que espera o site responder. **Descartá-la a cancela**, e o
    /// sintoma seria a grade nunca reler o catálogo depois de uma foto subir —
    /// o id remoto estaria gravado no banco e ausente da tela.
    _sincronia: Option<gpui_kit::Task<()>>,
    /// Quantas respostas do site ainda são esperadas.
    ///
    /// 🚨 **Sem esta conta o laço parava na primeira.** Ele desligava assim que
    /// `colher_sincronia` dizia "chegou alguma coisa" — e num lote as respostas
    /// chegam **espalhadas no tempo**, uma por foto, cada uma depois de baixar,
    /// revelar e subir. Da segunda em diante ninguém as lia: a grade mostrava
    /// só a primeira revelada, e os erros das outras não apareciam em lugar
    /// nenhum. Era o "não está sincronizando" de 7/set/2026, e valia também
    /// para classificar trinta fotos de uma vez.
    ///
    /// 🚨 **Só envios.** É esta conta que a bandeja chama de "Subindo", que o
    /// canto mostra e que o G9 consulta; os downloads (cópia de trabalho,
    /// bruto) contam em `baixas` — ver `esperar_o_site`.
    sincronias_pendentes: usize,
    /// As fotos que receberam revelação nova aqui e cujo JPEG no site ainda é o
    /// de antes — a fila que o "Salvar na galeria" esvazia.
    ///
    /// 🚨 **Ela existe porque a foto do catálogo não tem depósito.** A que só
    /// existe no site guarda a revelação não enviada em
    /// `Gravador::guardadas_do_site`, que é tabela e sobrevive a fechar o app; a
    /// que foi importada aqui e depois subiu grava no catálogo, e lá não há
    /// coluna dizendo "isto ainda não foi para o site". Enquanto não houver,
    /// esta lista é o que sabe — e o que ela sabe morre com a sessão aberta.
    /// Fechar o app antes de salvar não perde ajuste nenhum (a revelação está
    /// gravada, e a foto reabre com ela); perde o **aviso** de que o cliente
    /// ainda vê o JPEG antigo.
    a_subir: Vec<(String, Ajustes, CropSettings)>,
    /// A revelação que saiu em cada envio do "Salvar na galeria", por id no site
    /// — no formato do depósito (`ajustes_em_json`).
    ///
    /// 🚨 **É o que impede o envio de apagar uma revelação mais nova.** A
    /// confirmação do servidor tirava a foto da fila e do depósito sem olhar:
    /// um "Zerar" ou "Sincronizar" feito enquanto ela subia sumia, e o site
    /// ficava com a revelação de antes sem nada pendente. O site só dá baixa
    /// se a revelação no depósito ainda for a que subiu (`registrar-salva.ts`).
    parametros_no_ar: std::collections::HashMap<String, String>,
    /// A revelação de um "Salvar" que pegou a foto **no ar** — ela sobe de novo,
    /// com esta, assim que a de antes responder. É o que o Worker do site faz:
    /// a mesma foto vai para o fim da fila com a revelação nova.
    reenviar_depois: std::collections::HashMap<String, (Ajustes, CropSettings)>,
    /// A revelação que **a galeria do site tem** de cada foto, por id no site —
    /// a da API, antes de o depósito local passar por cima
    /// (`aplicar_o_deposito_do_site`). É para onde o "Descartar" devolve a
    /// foto (`descartar_as_edicoes`).
    parametros_do_site: std::collections::HashMap<String, (Ajustes, persistencia::Corte)>,
    /// A Revelação local que está no JPEG da galeria, por id no site.
    ///
    /// ⚠️ **O site não guarda máscara nem retoque** — eles vão queimados no
    /// JPEG que sobe. O que se sabe é o que estava aqui quando a foto estava
    /// em dia com a galeria: a foto fora do depósito ao ler o site. A que já
    /// chegou pendente (de uma abertura anterior do app) fica sem registro, e
    /// o "Descartar" deixa a Revelação local dela como está.
    locais_no_site: std::collections::HashMap<String, Option<String>>,
    /// As fotos que este app **tirou do site** ao rejeitá-las (id remoto) —
    /// ver [`Self::largar_o_que_ia_para`].
    pub(crate) tiradas_do_site: std::collections::HashSet<String>,
    /// Quem refaz o preview que o cache perdeu, e por onde a resposta volta.
    repositor: Arc<dyn Repositor>,
    reposicoes: (Sender<ReposicaoRecado>, Receiver<ReposicaoRecado>),
    /// Quantas fotos ainda faltam voltar do disco.
    ///
    /// 🚨 **Sem esta conta o laço parava na primeira** — o mesmo defeito que
    /// `sincronias_pendentes` documenta, e aqui a lista é a tira inteira.
    reposicoes_pendentes: usize,
    /// As fotos já pedidas ao disco e que ainda não voltaram.
    ///
    /// 🚨 **A varredura roda a cada troca de foto, e o cache só muda quando a
    /// reposição termina.** Sem esta lembrança, andar cinco fotos pela seta
    /// enquanto a primeira ainda decodifica pediria as mesmas cinco outra vez, a
    /// cada tecla — o repositor trabalha em série, então a fila cresceria mais
    /// depressa do que anda, e a foto do palco ficaria atrás de dezenas de
    /// duplicatas dela mesma.
    reposicoes_pedidas: std::collections::HashSet<String>,
    /// As fotos do site (id remoto) cujo bruto já foi semeado a partir da cópia
    /// deste computador — ver [`Self::semear_os_trabalhos`]. Uma vez por foto.
    trabalhos_semeados: std::collections::HashSet<String>,
    /// 🚨 A `Task` que espera o disco responder. **Descartá-la a cancela**, e a
    /// foto ficaria em "Preparando…" com o preview já gravado no cache.
    _reposicao: Option<gpui_kit::Task<()>>,
    _reveladas: Option<gpui_kit::Task<()>>,
    /// O serviço da revelação padrão — a raiz o consulta para saber quando parar
    /// de colher.
    revelacao_padrao: Arc<crate::sessoes::revelacao_padrao::RevelacaoPadrao>,
    /// Os avisos que ainda não viraram toast — `(texto, é erro)`.
    ///
    /// 🚨 **Aviso de ação é toast, como no site** (`sonner`): "revelação salva
    /// na galeria" ia para a **faixa vermelha** da sessão, que é onde mora erro
    /// — o operador via um sucesso pintado de falha (achado do dono,
    /// 18/set/2026). A faixa fica para o que **persiste** (a tela sem conta, o
    /// site fora do ar); o que aconteceu agora passa e some.
    ///
    /// 🚨 **No alto e no meio, e não no canto** (dono, 18/set/2026: *"tem
    /// momentos que ele falta"*). A lista de notificações do `gpui-component`
    /// mora fixa no canto superior **direito** (`NotificationList::render`), que
    /// é exatamente onde ficam "Tela do cliente", "Baixar como…" e "Salvar na
    /// galeria e sair": cada aviso apagava os três botões por alguns segundos, e
    /// o que se via era o botão sumir sozinho. O `sonner` do site é
    /// `position="top-center"` (`app/layout.tsx`) — sobre o nome do arquivo, que
    /// não é clicável. Os avisos vão para a `Notification` do kit com
    /// `placement(TopCenter)`, e esta lista é o que está no ar — o kit a avisa
    /// pelo `on_close` quando um some.
    ///
    /// Cada um é `(id, texto, é erro)`.
    toasts: Vec<(usize, SharedString, bool)>,
    /// Os avisos que ainda não chegaram ao kit. Quem avisa não tem a `window`
    /// na mão; o `render` da raiz tem, e é ele que os entrega
    /// (`entregar_os_avisos`).
    avisos_a_entregar: Vec<(usize, SharedString, bool)>,
    /// Os avisos que passaram do limite e o kit ainda precisa tirar.
    avisos_a_tirar: Vec<usize>,
    /// O próximo id de toast. Nunca reaproveitado: dois avisos iguais em
    /// sequência são dois avisos.
    proximo_toast: usize,
    /// 🧪 Tudo o que já foi avisado, para os cenários — ver
    /// `avisos_dados_para_teste`.
    #[cfg(test)]
    avisos_dados: Vec<(String, bool)>,
    /// 🧪 As mensagens que viraram toast no canto de baixo — `(título,
    /// prévia, destino)`. Os campos da `Notification` do kit são privados, e
    /// é daqui que os cenários leem o que foi mostrado.
    #[cfg(test)]
    mensagens_dadas: Vec<(String, Option<String>, String)>,
    /// As predefinições que este app conhece — sistema e as do banco local.
    /// É delas que sai a revelação padrão da sessão aberta.
    presets_conhecidos: Vec<Preset>,
    /// O que este app **mandou subir sozinho** (C20), por id do catálogo: a
    /// curadoria que a foto tinha quando entrou na esteira, `(nota, rejeitada)`.
    ///
    /// 🚨 **É o que impede a foto de subir duas vezes** — a releitura do
    /// catálogo acontece a cada importação, e sem este registro toda releitura
    /// reenfileiraria o ensaio inteiro.
    ///
    /// 🔑 **E é o que fecha a corrida da curadoria.** Entre a foto entrar na
    /// esteira e a linha dela existir no site há segundos, e o operador
    /// classifica dentro deles: a nota vai para o catálogo e a foto sobe sem
    /// ela. Quando a linha do site aparece, [`Aplicativo::conciliar_o_que_subiu`]
    /// compara as duas pontas e manda a diferença — só nas fotos deste
    /// registro, que são as que este app acabou de criar. Nenhuma outra é
    /// tocada: sobrescrever o que o site sabe seria desfazer o trabalho de quem
    /// classificou por lá.
    /// O valor é o que foi mandado: a nota, a rejeição e a **levada no
    /// balcão** (a tecla `B`, que desde 21/set/2026 vale na foto que ainda
    /// sobe — dono: *"eu não posso impedir o atendente de fazer as
    /// marcações"*).
    subindo_sozinhas: std::collections::HashMap<String, (Option<u8>, bool, bool)>,
    /// O `5` e o `B` dados nas fotos de [`Self::subindo_sozinhas`], guardados
    /// na hora da tecla: a releitura que a conciliação usa pode ter sido lida
    /// antes de o catálogo gravá-los (#44).
    gestos_na_subida: gestos_na_subida::GestosNaSubida,
    /// A revelação que cada foto levou ao subir, pelo id local, até a
    /// conciliação compará-la com a do catálogo — ver
    /// [`Self::conciliar_os_parametros_que_subiu`].
    parametros_que_subiram: std::collections::HashMap<String, Option<String>>,
    /// As locais que já subiram: o id do site e a revelação que ele tem, pelo id
    /// local — ver [`Self::trazer_da_revelacao_as_que_subiram`].
    parametros_no_site_das_que_subiram:
        std::collections::HashMap<String, (String, Option<serde_json::Value>)>,
    /// As que terminaram de subir e cuja versão do site ainda não chegou à
    /// grade — ver `mostrar_as_locais_na_sessao`.
    recem_subidas: std::collections::HashSet<String>,
    /// As rejeitadas por um `X` desta máquina, até o catálogo confirmar a
    /// marca. A releitura pode chegar antes da gravação, e sem isto a passada
    /// de subida via a foto sem a marca e a punha de volta na fila (C21).
    rejeitadas_agora: std::collections::HashSet<String>,
    /// As que entraram com a revelação do Lightroom e ainda não apareceram numa
    /// leitura do catálogo — ver `revelar_as_que_vieram_reveladas`.
    reveladas_fora: Vec<String>,
    /// Quem cataloga o bruto que volta da nuvem e quem marca a cópia como
    /// rejeitada — ver `app::resgate`.
    importador: Arc<dyn crate::importacao::explorador::Importador>,
    marcador: Arc<dyn Marcador>,
    /// A tarefa do resgate da rejeição: uma foto de cada vez.
    _resgate: Option<gpui_kit::Task<()>>,
    /// Um resgate está rodando — o próximo espera em [`Self::resgates_na_fila`].
    resgatando: bool,
    resgates_na_fila: Vec<resgate::AFotoQueVolta>,
    /// 🧪 O desfecho do último resgate, para os cenários.
    ultimo_resgate: Option<resgate::Desfecho>,
    /// A revelação já aplicada a cada foto local, por id: `"<preset>|<proporção>"`.
    /// O mesmo registro do assistente, e pelo mesmo motivo — sem ele a revelação
    /// seria pedida de novo a cada releitura do catálogo.
    parametros_das_locais: std::collections::HashMap<String, String>,
    /// 🚨 A inscrição na escolha da sessão. Descartada, a tela marca a linha e
    /// o resto do app continua sem saber em qual galeria as fotos entram.
    _sessao_escolhida: gpui_kit::Subscription,
    /// A porta do app: entrar na conta do site. Não há outra.
    ///
    /// 🚨 **Enquanto [`Self::sessao`] é `None`, é só ela que aparece.** Foi a
    /// reversão pedida pelo dono em 6/set/2026 do princípio "o app tem de ser
    /// útil sozinho" — e a saída dela, o botão "trabalhar offline", caiu no
    /// mesmo dia: o propósito do app é a integração com o pós-venda, e sem
    /// conta não há ensaio a que as fotos pertençam. Trabalhar sem rede volta
    /// como **sincronização**, que guarda e concilia — não como um botão que
    /// desliga o site.
    entrada: Entity<Entrada>,
    /// A conta que entrou nesta abertura. `None` é "ainda na porta".
    sessao: Option<domain::services::pos_venda::Sessao>,
    /// 🚨 A inscrição na entrada da porta. Descartada, o app fica na tela de
    /// login para sempre — com o login funcionando e sem nada acontecendo.
    _escolha: gpui_kit::Subscription,
    /// As Configurações, no mesmo formato do modal de importação: elas são um
    /// lugar onde se entra e de onde se sai, e não uma quarta tela.
    configuracoes: Entity<Configuracoes>,
    /// 🧪 A Beta RavenRS (#51): o popup da abertura e a ida (`beta_ravenrs`).
    beta_ravenrs: Entity<crate::beta_ravenrs::BetaRavenrs>,
    configurando: bool,
    /// O aviso de sair com envio no ar, onde o sistema não tem bandeja
    /// (`app/segundo_plano.rs`).
    saida: Option<segundo_plano::Saida>,
    /// A pergunta "em qual monitor?", aberta pelo botão da tela do cliente
    /// quando há mais de um (`app/monitor_do_cliente.rs`).
    escolha_de_monitor: Modal<()>,
    /// O foco da pergunta: é por ele que `Enter`, `Esc` e `1`–`4` chegam.
    foco_da_escolha: gpui_kit::FocusHandle,
    /// A segunda tela, quando aberta. É uma **janela**, e não uma tela desta —
    /// as duas existem ao mesmo tempo, em monitores diferentes.
    cliente: Option<gpui_kit::WindowHandle<Cliente>>,
    /// 📸 O QR do bot que a segunda tela mostra — guardado para a janela que
    /// abrir depois de ele chegar.
    convite_no_cliente: Option<crate::sessoes::qr_do_bot::ConviteNaTela>,
    /// O último QR entregue à segunda tela — o `render` só manda quando muda.
    convite_entregue: Option<Option<crate::sessoes::qr_do_bot::ConviteNaTela>>,
    /// A tela do cliente abre como **janela arrastável**, e não tomando o
    /// monitor? Guardada em disco: quem contornou um monitor mal detectado uma
    /// vez não quer refazer o contorno a cada abertura.
    /// A inscrição no `J` da tela do cliente. Descartada, a tecla não faz nada
    /// e a janela fica presa no modo em que nasceu.
    /// O cache de previews, guardado para alimentar a segunda tela.
    previews: Arc<PreviewManager>,
    /// 🚨 A inscrição que mantém a segunda tela em dia. Descartada, ela para de
    /// acompanhar a seleção **sem erro nenhum** — a foto congela no que estava, e
    /// quem está do outro lado do monitor não tem como saber que congelou.
    _observador: gpui_kit::Subscription,
    /// 🧹 A limpeza das fotos anda em segundo plano e o rodapé mostra a barra
    /// (#25): cada andamento das Configurações redesenha a raiz, com o diálogo
    /// aberto ou fechado.
    _limpeza_no_rodape: gpui_kit::Subscription,
    /// O último fim de limpeza que já virou toast (o número das Configurações).
    fim_da_limpeza_avisado: u64,
    /// As outras duas telas que a segunda tela acompanha.
    _cliente_na_galeria: gpui_kit::Subscription,
    _cliente_na_revelacao: gpui_kit::Subscription,
    /// O que a segunda tela mostra agora: o id e se já foi com imagem. Evita
    /// refazer a imagem a cada notificação da mesma foto (a revelação notifica
    /// a cada milímetro de slider).
    no_cliente: Option<(
        String,
        Ajustes,
        CropSettings,
        Arc<ParametrosLocaisDoCliente>,
    )>,
    /// O par que a segunda tela mostra no Comparar (`⇧C`): as duas revelações e
    /// a escolhida. É o `no_cliente` das duas metades.
    par_no_cliente: Option<ChaveDoPar>,
    /// O que a segunda tela mostra na galeria da sessão: `(grade, fotos por
    /// linha)`. Preferência desta máquina, guardada com a lembrança da janela.
    modo_do_cliente: (bool, usize),
    /// A grade que a segunda tela recebeu por último — o `no_cliente` dela.
    grade_no_cliente: Option<crate::cliente::GradeParaOCliente>,
    /// A célula da grade que está mostrando a revelação ao vivo (a chave do
    /// item) — a foto aberta na Revelação, com a segunda tela em grade.
    celula_ao_vivo: Option<String>,
    /// Os pixels sem marca das fotos que a segunda tela mostra, guardados para
    /// a edição ao vivo não decodificar a foto a cada gesto.
    ///
    /// 🔑 **Três, e não uma**: no Comparar são duas no ar, e trocar a outra
    /// foto pela seta não pode jogar fora a escolhida.
    bruto_do_cliente: Vec<(String, Arc<Vec<u8>>, u32, u32)>,
    /// A foto cuja cópia de trabalho foi pedida para a segunda tela.
    cliente_pedindo: Option<String>,
    /// O adiamento da releitura do acervo — ver `pedir_releitura_do_acervo`.
    _releitura_agendada: Option<Task<()>>,
    /// O mesmo, para a galeria aberta.
    _releitura_da_galeria: Option<Task<()>>,

    /// Os relógios das repetições da esteira — um por foto que falhou e vai de
    /// novo.
    ///
    /// ⚠️ **Um `Vec`, e não um campo só**: guardar uma `Task` por vez cancelaria
    /// a espera anterior, e com três fotos falhando juntas (a rede caiu) duas
    /// repetições nunca aconteceriam. É a mesma razão dos relógios dos toasts.
    _repeticoes: Vec<Task<()>>,

    /// O aviso de que a tela do cliente foi fechada **por fora** — o `X` da
    /// barra, o `Esc` de dentro, o sistema.
    _cliente_fechou: Option<gpui_kit::Subscription>,
    /// 🖌️ As janelas do editor em camadas abertas, uma por foto.
    editores: editor::Editores,
    /// 📤 **A esteira de envios** — a fila com teto que sobe as fotos em
    /// segundo plano, e o que na web é o Worker. Ver `crate::envios`.
    esteira: crate::envios::Esteira,
    /// A barra fina do pé da janela — a leva lembrada entre os quadros. Ver
    /// [`barra_do_pe`].
    barra_do_pe: barra_do_pe::BarraDoPe,
    /// O lote do "Salvar na galeria e sair" que está **no ar**:
    /// `(total, respondidas, alguma falhou)`.
    ///
    /// 🔑 **Ele não prende mais a tela** (dono, 18/set/2026): o editor fecha no
    /// clique e o lote sobe em segundo plano. O que este contador faz é uma
    /// coisa só — saber quando o lote acabou, para avisar **uma vez** em vez de
    /// uma por foto.
    /// A tela só fecha quando todas responderem, e fica se alguma falhar —
    /// como o `salvarESair` do site.
    lote_no_ar: Option<(usize, usize, bool)>,
    /// Os downloads da Revelação (bruto e cópia de trabalho), fora da fila de envios.
    baixas: resolucao_cheia::Baixas,
    pub(crate) tela: Tela,
    /// A raiz precisa de foco próprio para as ações de teclado chegarem nela.
    /// Sem isto, `Esc` só funcionaria enquanto algum filho focável estivesse
    /// ativo — e a tela de Revelação não tem nenhum ainda.
    foco: FocusHandle,
    /// 🛟 A rede do foco ([`Aplicativo::foco_perdido`]).
    _rede_do_foco: gpui_kit::Subscription,
    /// Quantas vezes a rede apanhou um foco caído. Em teste é defeito: alguma
    /// sobreposição fechou sem passar pelo [`crate::modal::Modal`].
    pub(crate) focos_perdidos: usize,
    /// A conta acabou de entrar: o próximo desenho põe o foco na raiz. A
    /// entrada deixa o cursor no campo de e-mail, e a tela dela some.
    foco_ao_entrar: bool,
    /// Quem relê o catálogo quando a importação termina.
    acervo: Arc<dyn Acervo>,
    /// Quem grava — aqui usado pelo colar, que escreve em N fotos de uma vez.
    gravador: Arc<dyn Gravador>,
    /// A revelação copiada, esperando ser colada.
    ///
    /// 🔑 **São os 46 ajustes, e não o corte.** É o que o Lightroom faz, e o
    /// motivo é forte: colar o enquadramento de uma foto em outras 40 move o
    /// assunto de todas elas para onde ele estava só na primeira. Cor se repete
    /// numa sessão; composição não.
    area_de_transferencia: Option<Ajustes>,
    /// O canal por onde o acervo relido volta. A releitura é assíncrona: o
    /// `LibraryController` é `async` do tokio, e o GPUI não roda futuros dele.
    releituras: (Sender<Vec<PhotoViewModel>>, Receiver<Vec<PhotoViewModel>>),
    /// Os ids que a revelação padrão acabou de revelar, para as grades relerem.
    ///
    /// ⚠️ **Um canal, dois destinos.** `mpsc` tem um `Receiver` só, então quem
    /// colhe é a raiz e ela repassa ao assistente e à sessão — as duas mostram
    /// as mesmas fotos, e a que estiver fora de cena simplesmente não tem o que
    /// esquecer.
    reveladas: (Sender<String>, Receiver<String>),
    /// 🚨 A `Task` que espera a releitura chegar. **Descartá-la a cancela** — e
    /// o sintoma seria a grade nunca receber as fotos importadas, que é
    /// exatamente o defeito que esta ligação existe para consertar.
    _releitura: Option<gpui_kit::Task<()>>,
    /// Uma leitura do catálogo está no ar — a próxima espera por ela.
    ///
    /// 🚨 **Sem isto as leituras se empilhavam** durante a importação em
    /// segundo plano: cada foto copiada pedia uma varredura do catálogo
    /// inteiro, uma atrás da outra, e cada uma que voltava refazia as duas
    /// grades na thread que desenha. A tecla do operador entrava na fila
    /// atrás delas — era a classificação "travando" com o ensaio subindo.
    relendo: bool,
    /// Alguém pediu outra leitura enquanto uma estava no ar: ela sai quando
    /// a do ar voltar, e **uma só**, por mais pedidos que tenham chegado.
    reler_de_novo: bool,
    /// 🚨 A inscrição no fim da importação. Sem ela nada acusa: o lote entra no
    /// banco, o modal conta as fotos, e a grade continua vazia.
    _fim_da_importacao: gpui_kit::Subscription,
    /// Quem procura versão nova e a instala.
    atualizador: Arc<dyn Atualizador>,
    /// O que a faixa do rodapé mostra sobre a atualização.
    atualizacao: faixa::Estado,
    /// 🧑‍💼 A última tecla ou clique do operador — é por ela que se sabe se o
    /// balcão está parado (ver [`BALCAO_PARADO`]).
    ultima_atividade: std::time::Instant,
    /// A compilação no ar começou sozinha (e não por clique): só ela é
    /// interrompida quando o balcão volta ao trabalho.
    compilacao_automatica: bool,
    /// O pedido de interrupção já saiu — um por compilação.
    interrupcao_pedida: bool,
    /// 🚨 A atualização obrigatória instalada já mandou reabrir: uma vez só.
    reabrindo_a_obrigatoria: bool,
    _atividade_no_teclado: gpui_kit::Subscription,
    /// O canal por onde o resultado da procura e o da instalação voltam.
    avisos_de_versao: (Sender<Aviso>, Receiver<Aviso>),
    /// A rolagem da lista de versões do diálogo das novidades: "Mais antiga"
    /// leva a lista junto quando a escolhida sai da vista.
    rolagem_das_novidades: gpui_kit::ScrollHandle,
    /// 🚨 A `Task` que espera o aviso chegar. **Descartá-la a cancela**, e o
    /// sintoma seria a faixa nunca aparecer — versão nova publicada, ninguém
    /// sabendo.
    _atualizacao: Option<gpui_kit::Task<()>>,
    /// Recolhe o anúncio de versão que o servidor mandou pelo SSE
    /// (`telemetria`). `None` nos testes, onde a telemetria não é ligada.
    _anuncios_do_servidor: Option<gpui_kit::Task<()>>,
    /// ⏏️ Os avisos do cartão ejetado (`app/ejecao.rs`).
    _ejecoes: Option<gpui_kit::Task<()>>,
    /// O "Ejetando o cartão…" está aberto — o resultado o fecha.
    ejetando_na_tela: bool,
}

impl Aplicativo {
    pub fn novo(
        fotos: Vec<PhotoViewModel>,
        previews: Arc<PreviewManager>,
        presets: Vec<Preset>,
        portas: Portas,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // 🔊 Os avisos sonoros moram num `Global`: quem avisa (o caixa, a
        // agenda, esta raiz) chama `sons::soar` sem precisar de porta própria.
        cx.set_global(crate::sons::Sons::novo(
            portas.sons.clone(),
            crate::sons::preferencias::arquivo(),
        ));
        // 🔑 **A procura por versão nova começa aqui, na abertura**, e não no
        // primeiro clique em nada. É o único momento em que o operador não está
        // no meio de coisa nenhuma — depois disso ele está triando, e a hora de
        // avisar já passou. `procurar` devolve na hora; a resposta chega pelo
        // canal, e `esperar_aviso` é quem a recolhe.
        let avisos_de_versao = channel();
        portas.atualizador.procurar_por(
            avisos_de_versao.0.clone(),
            crate::atualizacao::porta::Gatilho::Abertura,
            None,
        );
        let atualizacao = Self::esperar_aviso(cx);
        let anuncios_do_servidor = Self::ouvir_os_anuncios(cx);
        // 🧑‍💼 Tecla em **qualquer** janela do app (a raiz, o editor, a tela
        // do cliente) é o balcão trabalhando. O clique da janela principal vem
        // pela raiz (`capture_any_mouse_down`, no `render`).
        let atividade_no_teclado =
            cx.observe_keystrokes(|raiz, _evento, _window, cx| raiz.marcar_atividade(cx));

        // O mesmo cache de previews da Biblioteca: a importação grava miniatura
        // com a chave `import::` na mesma tabela, e dois `PreviewManager` para o
        // mesmo arquivo seriam dois caches do mesmo lugar.
        let previews_para_importar = previews.clone();
        let previews_para_imprimir = previews.clone();
        let previews_do_cliente = previews.clone();
        let previews_do_detalhe = previews.clone();
        // 🔑 **O mesmo importador do modal.** A tela da sessão grava no mesmo
        // catálogo, com o mesmo caminho: o que muda é a porta de entrada, e não
        // o destino.
        let importador_do_detalhe = portas.importador.clone();
        // 🧭 O assistente da nova sessão importa para o mesmo catálogo, aplica
        // a revelação pelo mesmo gravador e lê as mesmas prévias.
        let reveladas: (Sender<String>, Receiver<String>) = channel();
        // 📸 A revelação padrão revelada em segundo plano (o `revelacao-padrao/` do
        // site). Nasce aqui, na raiz, porque atravessa telas: o assistente pede,
        // a sessão mostra, e a raiz repassa os avisos às duas.
        let revelacao_padrao = Arc::new(crate::sessoes::revelacao_padrao::RevelacaoPadrao::nova(
            previews.clone(),
            portas.gravador.clone(),
            reveladas.0.clone(),
        ));
        // A lista inteira fica com a raiz: é ela que resolve o `preset_padrao_id`
        // da galeria aberta quando uma foto nova entra na sessão.
        let presets_para_os_parametros = presets.clone();
        // 🔑 **O "Do cartão ou pasta…" é um componente só**, com as mesmas
        // portas nas duas telas que o mostram: a etapa 2 da nova sessão e o
        // modal "Importar fotos" da sessão (dono, 22/set/2026).
        let portas_da_origem = crate::sessoes::origem_das_fotos::PortasDaOrigem {
            explorador: portas.explorador.clone(),
            seletor_de_pasta: portas.seletor.clone(),
            gerador: portas.gerador.clone(),
            previews: previews.clone(),
        };
        let portas_da_nova = PortasDaNova {
            publicador: portas.publicador.clone(),
            seletor_de_fotos: portas.seletor_de_fotos.clone(),
            importador: portas.importador.clone(),
            acervo: portas.acervo.clone(),
            gravador: portas.gravador.clone(),
            previews: previews.clone(),
            revelacao_padrao: revelacao_padrao.clone(),
            origem: portas_da_origem.clone(),
            presets_do_sistema: presets.iter().filter(|p| p.is_system).cloned().collect(),
        };
        let previews_das_configuracoes = previews.clone();
        let configuracoes = cx.new(|_| {
            Configuracoes::nova(previews_das_configuracoes).com_acervo(portas.acervo.clone())
        });
        let limpeza_no_rodape = cx.observe(&configuracoes, |_raiz, _configuracoes, cx| cx.notify());
        // O mesmo seletor nativo da importação: escolher pasta é interação com
        // o sistema, e dois seletores seriam duas janelas do SO para a mesma
        // pergunta.
        let seletor_para_exportar = portas.seletor.clone();
        // O mesmo gravador da Revelação: colar escreve pelo caminho que já
        // existe, e dois gravadores seriam duas esperas de 500 ms sobre a mesma
        // foto.
        let gravador_para_colar = portas.gravador.clone();
        let seletor_para_imprimir = portas.seletor.clone();
        let biblioteca = cx.new(|cx| {
            Biblioteca::nova(
                fotos,
                previews.clone(),
                portas.marcador.clone(),
                portas.colecoes,
                window,
                cx,
            )
        });
        // 🚨 O dock é montado **depois** da entidade existir: os quatro painéis
        // guardam uma referência fraca a ela, e dentro do construtor ela ainda
        // não foi entregue ao `cx`.
        biblioteca.update(cx, |tela, cx| {
            let eu = cx.entity();
            tela.montar_o_dock(&eu, window, cx);
        });
        let revelacao = cx.new(|cx| {
            Revelacao::nova(
                previews,
                portas.gravador,
                portas.guarda_de_presets,
                portas.escolha_de_presets,
                presets,
                window,
                cx,
            )
        });

        // 🔑 A Revelação **pede** e não faz: exportar abre um modal com pasta
        // de destino e publicar fala com o pós-venda — as duas coisas valem
        // para a seleção inteira e moram aqui.
        // 🖥️ E a foto aberta na revelação.
        let cliente_na_revelacao = cx.observe(&revelacao, |raiz, _tela, cx| {
            raiz.atualizar_o_cliente(false, cx);
            // 🔁 A seta e a tira trocam a foto sem a raiz redesenhar: é por
            // aqui que a foto nova chega ao `onde-estavamos.json`.
            raiz.lembrar_onde_estamos(cx);
        });
        let pedido_da_revelacao = cx.subscribe_in(
            &revelacao,
            window,
            |raiz, _tela, pedido: &PedidoDaRevelacao, window, cx| {
                raiz.atender_a_revelacao(*pedido, window, cx);
            },
        );

        // 🚨 **`track_focus` rastreia; ele não dá foco.** Enquanto ninguém focou a
        // raiz, o caminho de foco fica vazio e **nenhuma ação de teclado dela é
        // alcançada** — o `Esc` da Revelação nunca funcionou, e o commit que o
        // trouxe deu por pronto porque o teste chamava `voltar_para_biblioteca`
        // direto, nunca a tecla. Tecla que não casa não falha: ela não faz nada.
        //
        // ⚠️ **Nenhum teste exige esta linha aqui**, e é de propósito: as teclas
        // da raiz só valem dentro da Revelação, e `revelar` refoca. Ela fica
        // porque a primeira tecla que a **Biblioteca** ganhar (as setas da grade,
        // no legado) nasceria morta sem foco desde a abertura — e o sintoma seria
        // idêntico ao que acabou de custar dois commits para aparecer.
        let foco = cx.focus_handle();
        window.focus(&foco, cx);
        // 🛟 **A rede**: o elemento focado sumiu e nada mais tem foco — um
        // diálogo fechou sem devolver. Sem ela, nenhuma tecla chega a ninguém
        // até o próximo clique.
        let rede_do_foco =
            cx.on_focus_lost(window, |raiz, window, cx| raiz.foco_perdido(window, cx));

        // A segunda tela acompanha a seleção da Biblioteca. `observe` dispara a
        // cada `notify` dela — que é exatamente quando a seleção pode ter mudado.
        let observador = cx.observe(&biblioteca, |raiz, _biblioteca, cx| {
            raiz.atualizar_o_cliente(false, cx);
        });

        // A porta do app. O mesmo `Publicador` do pós-venda: entrar é a mesma
        // chamada, e dois clientes HTTP para o mesmo site seriam dois lugares
        // onde a base da API pode divergir.
        let publicador_das_sessoes = portas.publicador.clone();
        let publicador_da_raiz = portas.publicador.clone();
        let publicador_do_balcao = portas.publicador.clone();
        let publicador_do_detalhe = portas.publicador.clone();
        let publicador_do_caixa = portas.publicador.clone();
        let publicador_da_retencao = portas.publicador.clone();
        let publicador_do_chatbot = portas.publicador.clone();
        let publicador_da_agenda = portas.publicador.clone();
        let entrada = cx.new(|cx| {
            Entrada::nova(
                portas.publicador,
                crate::pos_venda::config::ler(),
                window,
                cx,
            )
        });
        let escolha = cx.subscribe(&entrada, |raiz, _entrada, evento: &Entrou, cx| {
            raiz.entrar_na_conta(evento.0.clone(), cx);
        });

        let balcao = cx.new(|cx| Balcao::nova(publicador_do_balcao, window, cx));
        let pedido_do_balcao = cx.subscribe_in(
            &balcao,
            window,
            |raiz, _tela, evento: &EventoDoBalcao, window, cx| {
                let EventoDoBalcao::Fechar { gravou } = evento;
                if *gravou {
                    // A grade da sessão mostra a etiqueta do acerto: relê sem
                    // sair dela.
                    raiz.detalhe.update(cx, |tela, cx| tela.reler(cx));
                }
                raiz.fechar_balcao(window, cx);
            },
        );
        let sessoes = cx.new(|cx| {
            let mut tela = Sessoes::nova(publicador_das_sessoes, window, cx);
            // 📡 A lista se atualiza sozinha pelo fluxo das galerias.
            tela.com_escuta(portas.escuta.clone());
            tela
        });
        let sessao_escolhida = cx.subscribe(&sessoes, |raiz, _tela, evento: &Escolhida, cx| {
            raiz.entrar_na_sessao(evento.0.clone(), cx);
        });

        let detalhe = cx.new(|cx| {
            let mut tela = Detalhe::nova(
                publicador_do_detalhe,
                portas.seletor_de_fotos,
                importador_do_detalhe,
                previews_do_detalhe,
                cx,
            );
            // A gaveta do atendimento diz o **nome** do preset padrão, e não o
            // id: a lista é a mesma que a Revelação usa.
            tela.definir_presets(presets_para_os_parametros.clone());
            tela.definir_origem(portas_da_origem, cx);
            // 📸 O tempo real da sessão — o QR do bot acusa quem chegou.
            tela.com_escuta(portas.escuta.clone());
            tela
        });
        // 🔑 `subscribe_in`, e não `subscribe`: revelar precisa da janela — os
        // 42 sliders são espalhados com ela. Sem isso o pedido teria de ficar
        // guardado até o próximo quadro, e "clique que só responde no quadro
        // seguinte" é indistinguível de clique perdido.
        // 🖥️ A tela do cliente acompanha a foto em foco da galeria.
        let cliente_na_galeria = cx.observe(&detalhe, |raiz, _detalhe, cx| {
            raiz.nomear_a_guia_da_frente(cx);
            raiz.atualizar_o_cliente(false, cx);
        });
        let pedido_da_sessao = cx.subscribe_in(
            &detalhe,
            window,
            |raiz, _tela, pedido: &DetalhePedido, window, cx| {
                raiz.atender_a_sessao(pedido, window, cx);
            },
        );

        let desempenho = cx.new(|_| crate::desempenho::painel::PainelDeDesempenho::novo());
        let caixa = cx.new(|cx| Caixa::nova(publicador_do_caixa.clone(), window, cx));
        let caixa_flutuante = cx.new({
            let detalhe = detalhe.clone();
            |cx| Caixa::painel(publicador_do_caixa, detalhe, window, cx)
        });
        // O clique fora do cupom devolve as teclas à tela (`clique_fora`).
        caixa_flutuante.update(cx, |caixa, _| caixa.devolver_o_foco_a(foco.clone()));
        let pedido_do_caixa = cx.subscribe_in(
            &caixa,
            window,
            |raiz, _tela, pedido: &PedidoDoCaixa, window, cx| match pedido {
                PedidoDoCaixa::AbrirSessao(id) => {
                    raiz.entrar_na_sessao(id.clone(), cx);
                    raiz.veio_do_caixa = true;
                    window.focus(&raiz.foco, cx);
                }
                PedidoDoCaixa::Portao(portao) => raiz.receber_o_portao(*portao, window, cx),
            },
        );
        let nova_sessao = cx.new(|cx| NovaSessao::nova(portas_da_nova, window, cx));
        let pedidos_da_nova = vec![
            cx.subscribe_in(
                &nova_sessao,
                window,
                |raiz, _tela, pedido: &PedidoDaNova, window, cx| {
                    raiz.atender_a_nova_sessao(pedido.clone(), window, cx);
                },
            ),
            cx.subscribe_in(
                &sessoes,
                window,
                |raiz, _tela, _pedido: &NovaPedida, window, cx| {
                    raiz.ir_para(Tela::NovaSessao, window, cx);
                },
            ),
            // 💵 "Fechar venda" na coluna do caixa: vai para o Caixa **com a
            // sessão escolhida**, que é o `?sessao=` do site. O caminho de
            // volta já existe (`DetalhePedido::Voltar` com `veio_do_caixa`).
            cx.subscribe_in(
                &sessoes,
                window,
                |raiz, _tela, pedido: &FecharVendaPedida, window, cx| {
                    let id = pedido.0.clone();
                    raiz.caixa
                        .update(cx, |tela, cx| tela.escolher_sessao(Some(id), cx));
                    raiz.ir_para(Tela::Caixa, window, cx);
                },
            ),
            // 🗑️ "Sessão excluída" e as recusas do site: o toast, como o
            // `sonner` do site.
            cx.subscribe_in(
                &sessoes,
                window,
                |raiz, _tela, aviso: &AvisoDaLista, _window, cx| {
                    raiz.avisar_em_toast(aviso.texto.clone(), aviso.erro, cx);
                },
            ),
        ];
        let backup = cx.new(|cx| {
            crate::backup::Backup::novo(
                portas.acervo_de_arquivos.clone(),
                portas.escolha_do_backup.clone(),
                cx,
            )
        });
        let chatbot = {
            let escuta = portas.escuta.clone();
            let seletor = portas.seletor.clone();
            cx.new(|cx| Chatbot::novo(publicador_do_chatbot, escuta, seletor, window, cx))
        };
        let pedido_do_chatbot = cx.subscribe_in(
            &chatbot,
            window,
            |raiz, _tela, pedido: &PedidoDoChatbot, window, cx| {
                raiz.atender_o_chatbot(pedido.clone(), window, cx)
            },
        );
        let agenda = {
            let escuta = portas.escuta.clone();
            cx.new(|cx| Agenda::nova(publicador_da_agenda, escuta, window, cx))
        };
        let pedido_da_agenda = cx.subscribe_in(
            &agenda,
            window,
            |raiz, _tela, pedido: &PedidoDaAgenda, window, cx| {
                raiz.atender_a_agenda(pedido.clone(), window, cx)
            },
        );
        let avisador = portas.avisador.clone();
        let ejecoes = Self::ouvir_as_ejecoes(&portas.ejecao, window, cx);
        let retencao = cx.new(|cx| Retencao::nova(publicador_da_retencao, window, cx));
        let pedido_da_retencao = cx.subscribe_in(
            &retencao,
            window,
            |raiz, _tela, pedido: &PedidoDaRetencao, window, cx| match pedido {
                PedidoDaRetencao::Voltar => raiz.ir_para(Tela::Sessoes, window, cx),
            },
        );

        // 🎨 O tema segue o sistema quando a escolha é "Sistema".
        let arquivo_do_tema = tema::arquivo_da_escolha();
        let escolha_de_tema = tema::escolha_guardada(&arquivo_do_tema);
        let aparencia = cx.observe_window_appearance(window, |raiz, window, cx| {
            raiz.seguir_o_sistema(window, cx);
        });

        // 🔁 Fechar o app (menu, `⌘Q`, bandeja, aviso de saída, a janela
        // principal) passa por aqui: o retrato ganha o motivo e o último gesto
        // da Revelação vai ao banco antes de o processo acabar. O trabalho é
        // síncrono dentro do callback — o GPUI só espera o futuro por 200 ms.
        let ao_sair = cx.on_app_quit(|raiz, cx| {
            raiz.preparar_para_sair(retomada::Motivo::Fechou, cx);
            async {}
        });

        // O roteiro de depuração começa depois de a raiz existir.
        cx.defer_in(window, |raiz, window, cx| raiz.ligar_o_roteiro(window, cx));
        // 📴 E a vigia da fila de sincronização: o selo do rodapé e as
        // respostas do que subiu depois.
        cx.defer_in(window, |raiz, _window, cx| raiz.vigiar_a_fila(cx));

        let importacao = cx.new(|cx| {
            Importacao::nova(
                portas.explorador,
                portas.importador.clone(),
                portas.seletor,
                portas.gerador,
                previews_para_importar,
                cx,
            )
        });

        // 🚨 **O fio que faltava.** A importação grava no banco e a Biblioteca
        // carrega a lista uma vez, antes de a janela existir: sem esta
        // inscrição, o modal conta "65 importadas" e a grade atrás continua
        // exatamente como estava. Nada falha — e quem importou conclui que a
        // importação não funciona, com as 65 fotos já no banco e no disco.
        let fim_da_importacao = cx.subscribe(&importacao, |raiz, _, _: &Importou, cx| {
            raiz.reler_o_acervo(cx);
        });

        let exportacao =
            cx.new(|cx| Exportacao::nova(portas.exportador, seletor_para_exportar, cx));
        // "Cancelar"/"Concluir" fecham o modal; o fim do lote com o modal já
        // fechado vira toast — fechar não cancela, e o resultado não pode sumir.
        let pedido_da_exportacao = cx.subscribe_in(
            &exportacao,
            window,
            |raiz, _, pedido: &PedidoDaExportacao, window, cx| match pedido {
                PedidoDaExportacao::Fechar => raiz.fechar_exportacao(window, cx),
                PedidoDaExportacao::VerLivro(arquivo) => raiz.abrir_pdf(arquivo.clone(), cx),
                PedidoDaExportacao::Terminou { texto, falhou } => {
                    // 🔊 Exportar leva minutos: o fim avisa com som, com o
                    // modal aberto ou não. A falha é o som de falha.
                    let evento = if *falhou {
                        crate::sons::Evento::Falha
                    } else {
                        crate::sons::Evento::ExportacaoConcluida
                    };
                    crate::sons::soar(evento, "Exportação", texto, cx);
                    if !raiz.exportando {
                        let tipo = if *falhou {
                            crate::estilo::Toast::Erro
                        } else {
                            crate::estilo::Toast::Sucesso
                        };
                        let nota = crate::estilo::toast(texto.clone(), tipo, cx);
                        crate::estilo::mostrar_toast(nota, window, cx);
                    }
                }
            },
        );

        // 🖼️ O modo da segunda tela (foto ou grade) volta como ficou.
        let modo_do_cliente = {
            let lembranca = Lembranca::ler(&caminho_do_modo_do_cliente());
            (lembranca.grade, lembranca.fotos_por_linha())
        };
        detalhe.update(cx, |tela, cx| {
            tela.definir_modo_do_cliente(modo_do_cliente.0, modo_do_cliente.1, cx)
        });

        Self {
            biblioteca,
            revelacao,
            impressao: cx.new(|cx| {
                Impressao::nova(
                    previews_para_imprimir,
                    portas.folha,
                    seletor_para_imprimir,
                    window,
                    cx,
                )
            }),
            importacao,
            importando: false,
            exportacao,
            _pedido_da_exportacao: pedido_da_exportacao,
            exportando: false,
            pdf: None,
            entrada,
            sessao: None,
            _escolha: escolha,
            balcao,
            no_balcao: Modal::default(),
            _pedido_do_balcao: pedido_do_balcao,
            sessoes,
            detalhe,
            caixa,
            caixa_flutuante,
            portao_do_caixa: biblioteca_core::caixa::Portao::Livre,
            portao_pendente: None,
            retomada_espera_o_portao: false,
            desempenho: desempenho.clone(),
            _desempenho_mudou: cx.subscribe(
                &desempenho,
                |_, _, _: &crate::desempenho::painel::MudouOEstado, cx| cx.notify(),
            ),
            _pedido_do_caixa: pedido_do_caixa,
            veio_do_caixa: false,
            retencao,
            backup,
            _pedido_da_retencao: pedido_da_retencao,
            chatbot,
            _pedido_do_chatbot: pedido_do_chatbot,
            agenda,
            _pedido_da_agenda: pedido_da_agenda,
            recuperacao: None,
            _pedido_da_recuperacao: None,
            avisador,
            nova_sessao,
            _pedidos_da_nova: pedidos_da_nova,
            menu_aberto: false,
            menu_da_conta: None,
            conta: None,
            retrato: None,
            _retrato: None,
            recados_da_conta: channel(),
            _conta: None,
            whatsapp_bloqueado: None,
            vendo_o_whatsapp: false,
            recados_do_whatsapp: channel(),
            _whatsapp: None,
            recados_das_capturas: channel(),
            _capturas: None,
            capturas_a_caminho: 0,
            capturas: Default::default(),
            recados_das_favoritas: channel(),
            _favoritas: None,
            favoritas_a_caminho: 0,
            favoritas_mexidas: false,
            escolha_de_tema,
            arquivo_do_tema,
            _aparencia: aparencia,
            recusas: Vec::new(),
            vendo_recusas: false,
            vendo_a_fila: false,
            canto: canto_dos_envios::CantoDosEnvios::lembrado(),
            ultimo_envio: None,
            _roteiro: None,
            _pedido_da_sessao: pedido_da_sessao,
            _pedido_da_revelacao: pedido_da_revelacao,
            sessao_aberta: None,
            guias: guias::Guias::default(),
            arquivo_das_guias: guias::arquivo(),
            retomada: retomada::Retomada::nova(retomada::arquivo(), Some(window.window_handle())),
            _ao_sair: ao_sair,
            edicao_das_guias: guias::Edicao::default(),
            fotos_do_site: Vec::new(),
            publicador: publicador_da_raiz,
            sincronias: channel(),
            ecos_da_fila: channel(),
            situacao_da_fila: Default::default(),
            _vigia_da_fila: None,
            _sincronia: None,
            sincronias_pendentes: 0,
            a_subir: Vec::new(),
            parametros_no_ar: std::collections::HashMap::new(),
            reenviar_depois: std::collections::HashMap::new(),
            parametros_do_site: std::collections::HashMap::new(),
            locais_no_site: std::collections::HashMap::new(),
            tiradas_do_site: std::collections::HashSet::new(),
            repositor: portas.repositor,
            reposicoes: channel(),
            reposicoes_pendentes: 0,
            reposicoes_pedidas: std::collections::HashSet::new(),
            trabalhos_semeados: std::collections::HashSet::new(),
            _reposicao: None,
            _reveladas: None,
            revelacao_padrao,
            toasts: Vec::new(),
            #[cfg(test)]
            avisos_dados: Vec::new(),
            #[cfg(test)]
            mensagens_dadas: Vec::new(),
            proximo_toast: 0,
            avisos_a_entregar: Vec::new(),
            avisos_a_tirar: Vec::new(),
            presets_conhecidos: presets_para_os_parametros,
            subindo_sozinhas: std::collections::HashMap::new(),
            gestos_na_subida: gestos_na_subida::GestosNaSubida::default(),
            parametros_que_subiram: std::collections::HashMap::new(),
            parametros_no_site_das_que_subiram: std::collections::HashMap::new(),
            recem_subidas: std::collections::HashSet::new(),
            rejeitadas_agora: std::collections::HashSet::new(),
            reveladas_fora: Vec::new(),
            importador: portas.importador.clone(),
            marcador: portas.marcador.clone(),
            _resgate: None,
            resgatando: false,
            resgates_na_fila: Vec::new(),
            ultimo_resgate: None,
            parametros_das_locais: std::collections::HashMap::new(),
            _sessao_escolhida: sessao_escolhida,
            configuracoes,
            beta_ravenrs: crate::beta_ravenrs::BetaRavenrs::nova(cx.entity().downgrade(), cx),
            configurando: false,
            saida: None,
            escolha_de_monitor: Modal::default(),
            foco_da_escolha: cx.focus_handle(),
            cliente: None,
            convite_no_cliente: None,
            convite_entregue: None,
            previews: previews_do_cliente,
            _observador: observador,
            _limpeza_no_rodape: limpeza_no_rodape,
            fim_da_limpeza_avisado: 0,
            _cliente_na_galeria: cliente_na_galeria,
            _cliente_na_revelacao: cliente_na_revelacao,
            no_cliente: None,
            par_no_cliente: None,
            modo_do_cliente,
            grade_no_cliente: None,
            celula_ao_vivo: None,
            bruto_do_cliente: Vec::new(),
            cliente_pedindo: None,
            lote_no_ar: None,
            esteira: crate::envios::Esteira::default(),
            barra_do_pe: Default::default(),
            _repeticoes: Vec::new(),
            _cliente_fechou: None,
            editores: Default::default(),
            _releitura_agendada: None,
            _releitura_da_galeria: None,
            baixas: resolucao_cheia::Baixas::nova(),
            tela: Tela::Biblioteca,
            foco,
            _rede_do_foco: rede_do_foco,
            focos_perdidos: 0,
            foco_ao_entrar: false,
            acervo: portas.acervo,
            gravador: gravador_para_colar,
            area_de_transferencia: None,
            releituras: channel(),
            reveladas,
            _releitura: None,
            relendo: false,
            reler_de_novo: false,
            _fim_da_importacao: fim_da_importacao,
            atualizador: portas.atualizador,
            atualizacao: faixa::Estado::default(),
            ultima_atividade: cx.background_executor().now(),
            compilacao_automatica: false,
            interrupcao_pedida: false,
            reabrindo_a_obrigatoria: false,
            _atividade_no_teclado: atividade_no_teclado,
            avisos_de_versao,
            rolagem_das_novidades: gpui_kit::ScrollHandle::new(),
            _atualizacao: Some(atualizacao),
            _anuncios_do_servidor: anuncios_do_servidor,
            _ejecoes: ejecoes,
            ejetando_na_tela: false,
        }
    }

    /// Recolhe os avisos de atualização e os põe na faixa.
    ///
    /// ⚠️ **O laço acaba.** Sem nada em andamento ele morre na primeira
    /// resposta e desiste depois de 60 s — a procura é acessória, e um laço
    /// eterno acordaria a cada 200 ms pelo resto da sessão para não dizer nada.
    /// Com a compilação rodando ele segue enquanto ela durar, e morre no fim.
    fn esperar_aviso(cx: &mut Context<Self>) -> gpui_kit::Task<()> {
        cx.spawn(async move |raiz, cx| {
            let mut ociosas = 0u32;
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(200))
                    .await;
                let Ok(continua) = raiz.update(cx, |raiz, cx| {
                    let mut chegou = false;
                    while let Ok(aviso) = raiz.avisos_de_versao.1.try_recv() {
                        chegou = true;
                        raiz.contar_ao_servidor(&aviso);
                        // 🔊 A compilação é sozinha; o que pede o operador é
                        // a versão pronta, esperando ele reabrir o app.
                        if let Aviso::Instalada(versao) = &aviso {
                            crate::sons::soar(
                                crate::sons::Evento::NovaVersao,
                                "Nova versão",
                                versao,
                                cx,
                            );
                        }
                        // 🔑 **Tudo automático**, mas com o balcão parado:
                        // a faixa passa a esperar, e quem começa a compilação
                        // é a vigia do balcão (`vigiar_o_balcao`).
                        raiz.atualizacao.receber(aviso);
                    }
                    if chegou {
                        cx.notify();
                    }
                    (
                        raiz.atualizacao.instalando,
                        raiz.atualizacao.verificando,
                        chegou,
                    )
                }) else {
                    return;
                };
                match continua {
                    (true, _, _) => ociosas = 0,
                    (false, _, true) => return,
                    (false, verificando, false) => {
                        ociosas += 1;
                        // 🔑 A verificação pedida não pode morrer calada: a
                        // faixa diria "Procurando…" para sempre. Ela espera
                        // mais que a da abertura (o updater tenta cada
                        // endereço por 15 s) e, no fim, diz que não deu.
                        if verificando && ociosas >= 600 {
                            let _ = raiz.update(cx, |raiz, cx| {
                                raiz.atualizacao.receber(Aviso::SemResposta(
                                    "o servidor demorou demais para responder".into(),
                                ));
                                cx.notify();
                            });
                            return;
                        }
                        if !verificando && ociosas >= 300 {
                            return;
                        }
                    }
                }
            }
        })
    }

    /// O anúncio do servidor (`versao_nova`, pelo SSE) vira a procura de sempre.
    ///
    /// 🔑 **O servidor diz que há versão; quem decide como atualizar é o app**
    /// (`atualizacao::compilar::decidir`), com todas as regras dele — pacote ou
    /// compilação, a espera depois de uma falha, a trava de dois instaladores.
    /// O anúncio só faz a procura acontecer agora, e não na próxima abertura:
    /// é o que faz o balcão que nunca fecha o app receber a versão nova.
    ///
    /// Um olhar por segundo num `Mutex`: nada de rede, e só com a telemetria
    /// ligada (os testes não a ligam, e um laço eterno lá nunca pararia).
    fn ouvir_os_anuncios(cx: &mut Context<Self>) -> Option<gpui_kit::Task<()>> {
        if !crate::telemetria::ligada() {
            return None;
        }
        // 🕐 **Uma procura a cada hora**, como o `start_polling` do Zed: a
        // rede de segurança para o anúncio que se perde (o fluxo caído na
        // hora, o Mac dormindo). A da abertura já foi feita no `novo`.
        const A_CADA_HORA: u32 = 60 * 60;
        let mut segundos = 0u32;
        Some(cx.spawn(async move |raiz, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            segundos = segundos.wrapping_add(1);
            // 🧑‍💼 A compilação automática só com o balcão parado.
            if raiz
                .update(cx, |raiz, cx| raiz.vigiar_o_balcao(cx))
                .is_err()
            {
                break;
            }
            // ⏰ A virada do caixa com o app aberto (`app/portao_do_caixa.rs`).
            if raiz
                .update(cx, |raiz, cx| raiz.vigiar_o_portao(cx))
                .is_err()
            {
                break;
            }
            // 🎙️ Os alertas da API e as quedas da conexão, em voz (`vozes`).
            if raiz
                .update(cx, |raiz, cx| raiz.vigiar_as_vozes(cx))
                .is_err()
            {
                break;
            }
            // 🔒 O servidor encerrou a sessão desta conta: sai agora.
            if let Some(motivo) = crate::telemetria::tomar_encerramento() {
                if raiz
                    .update(cx, |raiz, cx| {
                        raiz.sessao_encerrada_pelo_servidor(&motivo, cx)
                    })
                    .is_err()
                {
                    break;
                }
                continue;
            }
            let anuncio = crate::telemetria::tomar_anuncio();
            let de_hora = segundos.is_multiple_of(A_CADA_HORA);
            if anuncio.is_none() && !de_hora {
                continue;
            }
            let vivo = raiz.update(cx, |raiz, cx| {
                // A de hora em hora só procura enquanto nenhuma versão chegou à
                // faixa: não mexe na que falhou nem na que foi dispensada.
                if anuncio.is_none() && raiz.atualizacao.versao.is_some() {
                    return;
                }
                let ocupada = raiz.atualizacao.instalando
                    || raiz.atualizacao.verificando
                    || matches!(raiz.atualizacao.aviso, Some(Aviso::Instalada(_)));
                if ocupada {
                    return;
                }
                let canal = raiz.avisos_de_versao.0.clone();
                use crate::atualizacao::porta::Gatilho;
                match anuncio {
                    // 📡 O anúncio vale por si (`novidades::a_mais_nova`).
                    Some(anunciada) => {
                        eprintln!(
                            "📡 [Atualização] o servidor anunciou a {}: procurando",
                            anunciada.versao
                        );
                        raiz.atualizador
                            .procurar_por(canal, Gatilho::Anuncio, Some(anunciada));
                    }
                    None => raiz.atualizador.procurar_por(canal, Gatilho::Hora, None),
                }
                raiz._atualizacao = Some(Self::esperar_aviso(cx));
            });
            if vivo.is_err() {
                return;
            }
        }))
    }

    /// O que a faixa mostrou, contado ao servidor — é o que responde "ele viu
    /// o aviso?" no painel dos computadores.
    fn contar_ao_servidor(&mut self, aviso: &Aviso) {
        match aviso {
            Aviso::Disponivel { versao, .. }
                if self.atualizacao.relatada.as_deref() != Some(versao.versao.as_str()) =>
            {
                self.atualizacao.relatada = Some(versao.versao.clone());
                crate::telemetria::reagir(&versao.versao, "exibida", None);
            }
            Aviso::Instalada(versao) => crate::telemetria::reagir(versao, "instalada", None),
            Aviso::Interrompida => {
                if let Some(v) = &self.atualizacao.versao {
                    crate::telemetria::reagir(
                        &v.versao,
                        "depois",
                        Some("compilação interrompida: o balcão voltou ao trabalho".into()),
                    );
                }
            }
            Aviso::Falhou(motivo) => {
                let versao = self
                    .atualizacao
                    .versao
                    .as_ref()
                    .map(|v| v.versao.clone())
                    .unwrap_or_default();
                crate::telemetria::reagir(&versao, "falhou", Some(motivo.clone()));
                crate::telemetria::erro("atualizacao", motivo);
            }
            _ => {}
        }
    }

    /// "Verificar atualizações", do menu da conta: pergunta agora, e responde
    /// na faixa **mesmo quando não há nada novo** — houve um clique esperando.
    ///
    /// ⚠️ Com uma instalação andando, ou uma já feita esperando o "Reabrir",
    /// não pergunta de novo: a faixa já diz o que importa.
    fn verificar_atualizacoes(&mut self, cx: &mut Context<Self>) {
        let ocupada = self.atualizacao.instalando
            || self.atualizacao.verificando
            || matches!(self.atualizacao.aviso, Some(Aviso::Instalada(_)));
        if !ocupada {
            self.atualizacao.verificando = true;
            self.atualizacao.aviso = None;
            // Pedir de novo é querer ver a versão que se dispensou antes.
            self.atualizacao.dispensada = None;
            self.atualizacao.novidades_abertas = false;
            self.atualizador.procurar_por(
                self.avisos_de_versao.0.clone(),
                crate::atualizacao::porta::Gatilho::Pedida,
                None,
            );
            self._atualizacao = Some(Self::esperar_aviso(cx));
        }
        cx.notify();
    }

    /// Roda o instalador para a versão anunciada.
    /// 🧑‍💼 O operador mexeu: tecla ou clique.
    fn marcar_atividade(&mut self, cx: &mut Context<Self>) {
        self.ultima_atividade = cx.background_executor().now();
    }

    /// O balcão está no meio de alguma coisa, mexa o operador ou não: cópia de
    /// fotos, envio ao site, revelação das importadas ou o editor aberto.
    ///
    /// ⚠️ **A tela do cliente não entra**: ela fica aberta o dia inteiro em
    /// alguns balcões (a retomada a reabre), e contá-la seguraria a versão nova
    /// para sempre. O atendimento com o cliente na frente é tecla e clique, e
    /// isso a inatividade já pega.
    pub(crate) fn trabalho_em_curso(&self, cx: &gpui_kit::App) -> bool {
        self.importando
            || self.copia_da_barra_do_pe(cx).is_some()
            || self.sincronias_pendentes > 0
            || self._reveladas.is_some()
            || self.editores.algum_aberto()
    }

    /// 🧑‍💼 **Parado** = nada em curso e [`BALCAO_PARADO`] sem tecla nem clique.
    pub(crate) fn balcao_parado(&self, cx: &gpui_kit::App) -> bool {
        let agora = cx.background_executor().now();
        !self.trabalho_em_curso(cx)
            && agora.saturating_duration_since(self.ultima_atividade) >= BALCAO_PARADO
    }

    /// A versão que a atualização já instalou e que espera o "Reabrir": é a
    /// Beta dela que se prepara (#70).
    pub(crate) fn versao_instalada_a_espera(&self) -> Option<String> {
        match &self.atualizacao.aviso {
            Some(Aviso::Instalada(versao)) => Some(versao.clone()),
            _ => None,
        }
    }

    /// 🧑‍💼 A vigia da compilação automática, uma vez por segundo
    /// (`ouvir_os_anuncios`): começa quando o balcão para, e interrompe quando
    /// ele volta ao trabalho. A compilação pedida no botão segue até o fim — o
    /// operador escolheu a hora.
    ///
    /// Em 18/10 a compilação começava no anúncio, no meio do expediente, e os
    /// balcões do Canela compilaram o dia inteiro por cima da importação.
    pub(crate) fn vigiar_o_balcao(&mut self, cx: &mut Context<Self>) {
        if !self.atualizacao.instalando {
            self.compilacao_automatica = false;
            self.interrupcao_pedida = false;
        }
        let parado = self.balcao_parado(cx);
        // 🚨 A emergência não espera o balcão parar para compilar, nem é
        // interrompida quando ele volta; e, instalada, reabre sozinha assim que
        // ele para (a retomada devolve o operador aonde estava).
        let obrigatoria = self.atualizacao.obrigatoria();
        if obrigatoria
            && parado
            && matches!(self.atualizacao.aviso, Some(Aviso::Instalada(_)))
            && !self.reabrindo_a_obrigatoria
        {
            self.reabrindo_a_obrigatoria = true;
            if let Some(v) = &self.atualizacao.versao {
                crate::telemetria::reagir(
                    &v.versao,
                    "reabrir",
                    Some("atualização obrigatória: reabriu sozinha com o balcão parado".into()),
                );
            }
            self.atender(PedidoDeAtualizacao::Reabrir, cx);
            return;
        }
        if self.atualizacao.esperando_o_balcao
            && !self.atualizacao.instalando
            && (parado || obrigatoria)
        {
            if let Some(v) = &self.atualizacao.versao {
                crate::telemetria::reagir(
                    &v.versao,
                    "atualizar",
                    Some("a compilação começou sozinha: o balcão estava parado".into()),
                );
            }
            self.compilacao_automatica = true;
            self.comecar_a_compilar();
            self._atualizacao = Some(Self::esperar_aviso(cx));
            cx.notify();
        } else if self.atualizacao.instalando
            && self.compilacao_automatica
            && !self.interrupcao_pedida
            && !parado
            && !obrigatoria
        {
            self.interrupcao_pedida = true;
            self.atualizador.interromper();
        }
    }

    fn comecar_a_compilar(&mut self) {
        let Some(versao) = self.atualizacao.versao.clone() else {
            return;
        };
        self.atualizacao.instalando = true;
        self.atualizacao.esperando_o_balcao = false;
        self.atualizacao.etapa = None;
        self.atualizacao.aviso = Some(Aviso::Disponivel {
            versao: versao.clone(),
            automatico: true,
        });
        self.atualizador
            .compilar(versao.versao, self.avisos_de_versao.0.clone());
    }

    /// O que cada botão da faixa faz.
    fn atender(&mut self, pedido: PedidoDeAtualizacao, cx: &mut Context<Self>) {
        use crate::atualizacao::porta::JeitoDeAtualizar;
        let jeito = self.atualizacao.versao.as_ref().map(|v| v.jeito);
        match pedido {
            PedidoDeAtualizacao::Instalar | PedidoDeAtualizacao::TentarDeNovo
                if jeito == Some(JeitoDeAtualizar::Compilar) =>
            {
                if let Some(v) = &self.atualizacao.versao {
                    crate::telemetria::reagir(&v.versao, "atualizar", Some("clicou".into()));
                }
                self.atualizacao.novidades_abertas = false;
                // O clique escolheu a hora: esta não se interrompe.
                self.compilacao_automatica = false;
                self.comecar_a_compilar();
                self._atualizacao = Some(Self::esperar_aviso(cx));
            }
            PedidoDeAtualizacao::Instalar | PedidoDeAtualizacao::TentarDeNovo => {
                if let Some(v) = &self.atualizacao.versao {
                    crate::telemetria::reagir(&v.versao, "atualizar", Some("clicou".into()));
                }
                // A faixa troca para "Baixando…" **antes** de o download
                // começar: sem isto, um clique num pacote de 60 MB não muda
                // nada na tela por meio minuto, e o gesto seguinte é clicar de
                // novo — duas instalações da mesma versão em paralelo.
                self.atualizacao.novidades_abertas = false;
                self.atualizacao.instalando = true;
                self.atualizador.instalar(self.avisos_de_versao.0.clone());
                self._atualizacao = Some(Self::esperar_aviso(cx));
            }
            // 🔁 Os dois reabrir saem com `exit(0)`: onde se estava e o
            // último gesto vão para o disco antes. Se voltarem (não acharam o
            // app instalado), o app segue como estava.
            PedidoDeAtualizacao::Reabrir if jeito == Some(JeitoDeAtualizar::Compilar) => {
                self.preparar_para_sair(retomada::Motivo::Atualizou, cx);
                crate::atualizacao::compilar::reabrir_o_instalado();
                self.voltar_a_lembrar();
            }
            PedidoDeAtualizacao::Reabrir => {
                self.preparar_para_sair(retomada::Motivo::Atualizou, cx);
                AtualizadorDaWeb::reabrir();
                self.voltar_a_lembrar();
            }
            PedidoDeAtualizacao::Dispensar => {
                // 🔑 Guardar **a versão**, e não um booleano: dispensar a 0.2.0
                // não pode calar a 0.3.0, que pode ser justamente a correção
                // que ele precisa. E some só nesta abertura — na próxima o
                // aviso volta.
                if let Some(Aviso::Disponivel { versao, .. }) = &self.atualizacao.aviso {
                    crate::telemetria::reagir(&versao.versao, "depois", None);
                    self.atualizacao.dispensada = Some(versao.versao.clone());
                } else {
                    self.atualizacao.aviso = None;
                }
            }
            PedidoDeAtualizacao::VerNovidades => {
                self.atualizacao.novidades_abertas = true;
                self.atualizacao.em_vista = None;
                self.buscar_historico_de_novidades(cx);
            }
            PedidoDeAtualizacao::VerEstaVersao => {
                self.atualizacao.desta_versao_aberta = true;
                self.atualizacao.em_vista = None;
            }
            PedidoDeAtualizacao::FecharNovidades => {
                self.atualizacao.novidades_abertas = false;
                self.atualizacao.desta_versao_aberta = false;
                self.atualizacao.em_vista = None;
            }
            PedidoDeAtualizacao::VerVersao(indice) => {
                self.atualizacao.ver_versao(indice);
                self.rolagem_das_novidades.scroll_to_item(indice);
            }
            PedidoDeAtualizacao::CopiarComando => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                    crate::atualizacao::novidades::COMANDO_DO_INSTALADOR.into(),
                ));
                self.avisar_em_toast("Comando copiado.".into(), false, cx);
            }
            PedidoDeAtualizacao::BaixarInstalador => {
                cx.open_url(crate::atualizacao::novidades::INSTALADOR_DO_WINDOWS)
            }
            PedidoDeAtualizacao::Verificar => self.verificar_atualizacoes(cx),
        }
        cx.notify();
    }

    /// As cópias em curso, `(total, prontas)`, somadas para a barra do pé.
    pub(crate) fn copia_da_barra_do_pe(&self, cx: &gpui_kit::App) -> Option<(usize, usize)> {
        let nova = self.nova_sessao.read(cx).copia_em_curso();
        let espelhada = nova
            .as_ref()
            .and_then(|(_, para)| *para)
            .is_some_and(|para| self.sessao_aberta.as_deref() == Some(para));
        // A cópia que o assistente continua depois de criar a sessão aparece
        // também na barra da sessão aberta (`mostrar_a_copia`): é a mesma, e
        // contá-la duas vezes dobraria o total.
        let da_sessao = (!espelhada)
            .then(|| self.detalhe.read(cx).importacao())
            .flatten()
            .filter(|i| !i.terminou())
            .map(|i| (i.total, i.prontas()));
        match (nova.map(|(c, _)| c), da_sessao) {
            (Some(a), Some(b)) => Some((a.0 + b.0, a.1 + b.1)),
            (a, b) => a.or(b),
        }
    }

    /// A barra fina do pé da janela enquanto a importação anda — cópia e
    /// subida, em qualquer tela. Ver [`barra_do_pe`].
    ///
    /// 🔑 **Nenhum observador novo**: nenhuma tela daqui é `cached`, então a
    /// cópia que avisa a própria tela já redesenha a raiz, e a esteira avisa
    /// a raiz a cada resposta.
    fn barra_do_pe(&mut self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let copia = self.copia_da_barra_do_pe(cx);
        let (quadro, acabou_agora) =
            self.barra_do_pe
                .quadro(copia, self.esteira.progresso(), std::time::Instant::now());
        if acabou_agora {
            // O quadro cheio precisa de um redesenho para sumir, e ninguém
            // mais vai pedir um: a leva acabou justamente por nada mais andar.
            cx.spawn(async move |raiz, cx| {
                cx.background_executor()
                    .timer(barra_do_pe::FIM_A_VISTA)
                    .await;
                let _ = raiz.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let quadro = quadro?;
        let cor = if !quadro.terminou {
            cx.theme().warning
        } else if quadro.houve_falha {
            cx.theme().danger
        } else {
            cx.theme().success
        };
        Some(
            div()
                .id("barra-do-pe")
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(3.))
                .bg(cx.theme().foreground.opacity(0.08))
                .child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(quadro.fracao.clamp(0., 1.)))
                        .bg(cor),
                )
                .into_any_element(),
        )
    }

    /// 📚 Busca o histórico de novidades do `main` fora da thread da tela: o
    /// binário só conhece as versões até a dele, e as do meio entre a aberta
    /// e a anunciada vêm de lá. Enquanto não chega, o diálogo mostra o que
    /// tem.
    fn buscar_historico_de_novidades(&mut self, cx: &mut Context<Self>) {
        if !self.atualizacao.precisa_do_historico() {
            return;
        }
        self.atualizacao.buscando_historico = true;
        let atualizador = self.atualizador.clone();
        cx.spawn(async move |raiz, cx| {
            let historico = cx
                .background_executor()
                .spawn(async move { atualizador.historico() })
                .await;
            let _ = raiz.update(cx, |app, cx| {
                app.atualizacao.buscando_historico = false;
                if !historico.is_empty() {
                    app.atualizacao.historico_do_main = historico;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// O diálogo "Novidades da versão X", quando pedido.
    fn novidades_da_versao(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let agir = cx.listener(|este, pedido: &PedidoDeAtualizacao, _window, cx| {
            este.atender(*pedido, cx);
        });
        let (miolo, rodape) = faixa::desenhar_novidades(
            &self.atualizacao,
            &self.rolagem_das_novidades,
            cx,
            Arc::new(move |pedido, window, app| agir(&pedido, window, app)),
        )?;
        crate::dialogo::desenhar_conteudo(
            Some(miolo),
            Some(rodape),
            crate::dialogo::Jeito::dialogo(820.),
            |app, _window, cx| app.atender(PedidoDeAtualizacao::FecharNovidades, cx),
            window,
            cx,
        )
    }

    /// Pede o catálogo de novo e entrega à Biblioteca quando ele chegar.
    ///
    /// ⚠️ **A espera é um laço curto, e ele acaba.** Um laço eterno acordaria a
    /// cada 100ms pelo resto da sessão; este morre na primeira resposta, e
    /// desiste depois de 30s — uma releitura que não volta deixa a grade como
    /// estava, que é o pior desfecho aceitável (ver [`Acervo::recarregar`]).
    /// Pede uma releitura do acervo **agrupada** — no máximo uma por
    /// [`RESPIRO_DA_RELEITURA`].
    ///
    /// 🚨 **Uma releitura por resposta travava a Biblioteca** (dono,
    /// 18/set/2026: *"funcionou, mas o usuário não consegue operar a biblioteca
    /// durante a atualização das fotos"*). Cada resposta do site marcava o
    /// acervo como mudado, e reler é varrer o catálogo inteiro e refazer a
    /// grade — com 200 fotos subindo são 200 varreduras na thread que desenha.
    ///
    /// 🔑 **O gesto do operador não espera o envio.** Agrupando, a grade se
    /// atualiza umas duas vezes por segundo enquanto o lote sobe, e o teclado e
    /// o mouse continuam respondendo: é o mesmo princípio do `mudando` da tela
    /// da sessão, que já separava "trabalhar" de "esperar a rede".
    fn pedir_releitura_do_acervo(&mut self, cx: &mut Context<Self>) {
        if self._releitura_agendada.is_some() {
            return;
        }
        self._releitura_agendada = Some(cx.spawn(async move |raiz, cx| {
            cx.background_executor().timer(RESPIRO_DA_RELEITURA).await;
            let _ = raiz.update(cx, |raiz, cx| {
                raiz._releitura_agendada = None;
                raiz.reler_o_acervo(cx);
            });
        }));
    }

    /// A releitura do catálogo com a revelação que o gravador já sabe por cima.
    ///
    /// 🚨 **O disco anda atrás do espelho.** Quem grava (a Revelação, a
    /// revelação padrão) escreve no espelho na hora e no disco por uma tarefa do
    /// tokio; durante a importação, cada foto copiada pede uma releitura. Uma
    /// leitura que começava antes de a gravação chegar ao disco terminava
    /// depois dela e trocava a cópia da grade pela de antes — e a Revelação
    /// abria a foto sem a revelação padrão que o catálogo já tinha (visto contra
    /// a pilha local, 24/set/2026). É a mesma regra do depósito das do site
    /// (`aplicar_o_deposito_do_site`): o que ainda não chegou ao disco ganha
    /// dele.
    fn com_o_espelho_do_gravador(&self, fotos: &mut [PhotoViewModel]) {
        for foto in fotos {
            if let Some((ajustes, corte)) = self.gravador.parametros_de(&foto.id) {
                persistencia::na_foto(foto, ajustes, corte);
            }
        }
    }

    /// Pede uma releitura da **galeria aberta**, agrupada como a do acervo.
    ///
    /// 🚨 **Relê, não entra de novo** (dono, 18/set/2026: *"da forma que ficou
    /// eu não tenho a galeria liberada para ir mostrando as fotos para o
    /// cliente e isso deixa a UX muito ruim"*). `entrar` é o gesto de **abrir
    /// outra sessão**: ele esvazia grade, miniaturas e seleção de propósito,
    /// para que a sessão anterior não fique por baixo da nova. Usá-lo aqui
    /// fazia a galeria piscar em branco a cada foto que subia — e o operador,
    /// que está mostrando as fotos ao cliente ao lado, perdia a seleção e o
    /// lugar onde estava. `reler` pede a mesma galeria e troca só o que o site
    /// respondeu, traduzindo a seleção por id.
    fn pedir_releitura_da_galeria(&mut self, cx: &mut Context<Self>) {
        if self._releitura_da_galeria.is_some() {
            return;
        }
        self._releitura_da_galeria = Some(cx.spawn(async move |raiz, cx| {
            cx.background_executor().timer(RESPIRO_DA_RELEITURA).await;
            let _ = raiz.update(cx, |raiz, cx| {
                raiz._releitura_da_galeria = None;
                if raiz.sessao_aberta.is_some() {
                    raiz.detalhe.update(cx, |tela, cx| tela.reler(cx));
                }
            });
        }));
    }

    fn reler_o_acervo(&mut self, cx: &mut Context<Self>) {
        // 🔑 **Uma leitura no ar por vez.** A que for pedida enquanto esta
        // anda sai quando ela voltar — e já vê o que mudou no meio.
        if self.relendo {
            self.reler_de_novo = true;
            return;
        }
        self.relendo = true;
        {
            // ⚠️ No teste, o acervo de mentira lê aqui mesmo; o de verdade
            // lê numa tarefa do tokio e isto custa quase nada.
            let _t = crate::regua::trecho("raiz: pedir a leitura do catálogo");
            self.acervo.recarregar(self.releituras.0.clone());
        }

        self._releitura = Some(cx.spawn(async move |raiz, cx| {
            for _ in 0..300 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let Ok(chegou) = raiz.update(cx, |raiz, cx| {
                    // A mais nova, se sobrou alguma de uma espera que desistiu:
                    // uma leitura velha por cima desfaria o que a mão fez.
                    let Some(mut fotos) = raiz.releituras.1.try_iter().last() else {
                        return false;
                    };
                    let _t = crate::regua::trecho("raiz: aplicar a leitura do catálogo");
                    raiz.com_o_espelho_do_gravador(&mut fotos);
                    raiz.revelar_as_que_vieram_reveladas(&fotos, cx);
                    // 🔑 **A tela da sessão recebe as locais deste ensaio.**
                    // Sem isto a foto importada ficaria gravada e invisível —
                    // o mesmo desfecho de não ter importado. Antes das do
                    // site entrarem na lista: a partir daí não dá mais para
                    // separar quem é quem.
                    raiz.mostrar_as_locais_na_sessao(&fotos, cx);
                    // 📷 E o que o catálogo sabe da captura delas vai ao site.
                    raiz.capturas_do_catalogo_relido(&fotos, cx);
                    // 🔑 As do site entram na mesma lista — a grade é uma só.
                    let mut todas = fotos;
                    todas.extend(raiz.fotos_do_site.iter().cloned());
                    raiz.biblioteca
                        .update(cx, |tela, cx| tela.trocar_acervo(todas, cx));
                    raiz.acabou_a_leitura(cx);
                    cx.notify();
                    true
                }) else {
                    return;
                };
                if chegou {
                    return;
                }
            }
            // Desistiu: a grade fica como estava, e a próxima leitura é livre.
            let _ = raiz.update(cx, |raiz, cx| raiz.acabou_a_leitura(cx));
        }));
    }

    /// A leitura do ar voltou (ou desistiu): a pedida no meio sai agora,
    /// **agrupada** — o respiro é o que deixa a tecla passar entre duas.
    fn acabou_a_leitura(&mut self, cx: &mut Context<Self>) {
        self.relendo = false;
        if std::mem::take(&mut self.reler_de_novo) {
            self.pedir_releitura_do_acervo(cx);
        }
    }

    /// O que o assistente da nova sessão pede.
    fn atender_a_nova_sessao(
        &mut self,
        pedido: PedidoDaNova,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match pedido {
            PedidoDaNova::Voltar => self.ir_para(Tela::Sessoes, window, cx),
            PedidoDaNova::Criada(id) => {
                // A lista também precisa da sessão nova quando o operador voltar.
                self.sessoes.update(cx, |tela, cx| tela.recarregar(cx));
                self.entrar_na_sessao(id, cx);
                window.focus(&self.foco, cx);
            }
            // ⚠️ **Agrupada**: durante a cópia em segundo plano isto chega a
            // cada troca do catálogo, e reler é varrer o catálogo inteiro.
            PedidoDaNova::CatalogoMudou => self.pedir_releitura_do_acervo(cx),
            PedidoDaNova::AlternarMenu => self.alternar_menu_lateral(cx),
            PedidoDaNova::RevelandoParametros => self.esperar_as_reveladas(cx),
            // 🔑 A cópia que continua depois de criar aparece na barra da
            // sessão — o operador classifica vendo quantas ainda faltam.
            PedidoDaNova::CopiaDaSessao { galeria, andamento } => {
                if self.sessao_aberta.as_deref() == Some(galeria.as_str()) {
                    self.detalhe
                        .update(cx, |tela, cx| tela.mostrar_a_copia(andamento, cx));
                }
            }
        }
    }

    /// Entrega à tela da sessão as fotos **deste ensaio que só existem aqui**.
    ///
    /// 🚨 **A que já subiu fica de fora.** Ela existe dos dois lados — linha no
    /// SQLite e linha no site —, e mandar as duas mostraria a mesma foto duas
    /// vezes na grade, com estados diferentes. Vale a do site: é a que tem nota,
    /// preço e negociação.
    ///
    /// 🔑 **A nota não atravessa.** Uma foto local com nota é uma que ainda não
    /// terminou de subir; na grade da sessão ela entra como não classificada,
    /// que é o que o recorte "Sem nota" existe para encontrar.
    fn mostrar_as_locais_na_sessao(&mut self, fotos: &[PhotoViewModel], cx: &mut Context<Self>) {
        let _t = crate::regua::trecho("raiz: separar as locais da sessão");
        let Some(galeria) = self.sessao_aberta.clone() else {
            return;
        };
        // 🚨 **A posição é contada no ensaio inteiro, e não só entre as que
        // ainda não subiram** (20/set/2026). O `enumerate` vinha depois dos dois
        // filtros: a terceira foto ainda local ganhava `ordem = 2` mesmo sendo a
        // décima do ensaio, e como a do site traz a ordem do disparo, as duas
        // escalas discordavam — a grade intercalava errado. Contar antes do
        // filtro de "já subiu" põe as duas na mesma régua: a do acervo, que é a
        // da fotografia (`find_all`).
        // 🚨 **A que acabou de subir continua como local até a do site chegar**
        // (21/set/2026): sumir de um lado antes de aparecer do outro deixava a
        // tecla do operador sem foto onde cair. `subiu_como` diz à tela para
        // quem o gesto vai.
        let no_site: std::collections::HashSet<&str> = self
            .fotos_do_site
            .iter()
            .filter_map(|f| f.pos_venda_foto_id.as_deref())
            .collect();
        // ⚡ **Uma passada só pelo catálogo** (25/set/2026). Cada lembrança
        // varria o catálogo inteiro (`retain` + `any`): com o R2 despejando
        // fotos, eram dezenas de varreduras de 20 mil linhas por releitura,
        // na thread que desenha — o custo crescia justo durante o envio.
        let (ainda_subindo, ainda_sem_marca) = if self.recem_subidas.is_empty()
            && self.rejeitadas_agora.is_empty()
        {
            Default::default()
        } else {
            let mut subindo = std::collections::HashSet::new();
            let mut sem_marca = std::collections::HashSet::new();
            for f in fotos {
                if self.recem_subidas.contains(&f.id)
                    && f.pos_venda_foto_id
                        .as_deref()
                        .is_none_or(|remoto| !no_site.contains(remoto))
                {
                    subindo.insert(f.id.as_str());
                }
                if self.rejeitadas_agora.contains(&f.id) && f.flag != Some(REJEITADA_NO_CATALOGO) {
                    sem_marca.insert(f.id.as_str());
                }
            }
            (subindo, sem_marca)
        };
        self.recem_subidas
            .retain(|id| ainda_subindo.contains(id.as_str()));
        // A marca chegou ao catálogo: a lembrança já não é necessária.
        self.rejeitadas_agora
            .retain(|id| ainda_sem_marca.contains(id.as_str()));
        let subidas: std::collections::HashMap<String, String> = fotos
            .iter()
            .filter(|f| self.recem_subidas.contains(&f.id))
            .filter_map(|f| Some((f.id.clone(), f.pos_venda_foto_id.clone()?)))
            .collect();
        let locais: Vec<biblioteca_core::acervo::Foto> = fotos
            .iter()
            .filter(|f| f.sessao_id.as_deref() == Some(galeria.as_str()))
            .enumerate()
            .filter(|(_, f)| f.pos_venda_foto_id.is_none() || subidas.contains_key(&f.id))
            .map(|(i, f)| {
                let mut foto = local_para_a_grade(f, i as i64);
                foto.rejeitada |= self.rejeitadas_agora.contains(&f.id);
                foto
            })
            .collect();
        self.detalhe.update(cx, |tela, cx| {
            tela.definir_subidas(subidas);
            tela.definir_locais(locais, cx)
        });
        self.aplicar_os_parametros_da_sessao(fotos, &galeria, cx);
        self.conciliar_o_que_subiu(fotos, cx);
        self.subir_o_que_falta_do_ensaio(fotos, &galeria, cx);
        // 📍 Onde cada foto está, para o selo do canto — depois da subida, que
        // é quem acabou de pôr fotos na fila.
        let copia_aqui = fotos
            .iter()
            .filter(|f| f.sessao_id.as_deref() == Some(galeria.as_str()))
            .filter_map(|f| f.pos_venda_foto_id.clone())
            .collect();
        let subindo = self.subindo_sozinhas.keys().cloned().collect();
        self.detalhe
            .update(cx, |tela, cx| tela.definir_lugares(copia_aqui, subindo, cx));
        self.semear_os_trabalhos(fotos, &galeria, cx);
    }

    /// 🚨 **A foto que subiu deste computador continuava dependendo da rede para
    /// ser vista.** Quando ela passa a ser do site, a Revelação, a prévia do
    /// "Sincronizar" e a tela do cliente procuram o bruto em
    /// `trabalho:site:<id>` — e essa chave só existia depois de baixar a cópia de
    /// trabalho do servidor, com o JPEG e o preview do mesmo arquivo aqui, sob o
    /// id do catálogo (visto rodando o app com o cartão da D3100, 27/set/2026:
    /// a foto recém-enviada abria em "não tem preview no cache", e depois do
    /// "Sincronizar 48" a grade ficou em Sépia até a fila baixar 47 cópias).
    ///
    /// 🔑 O preview local é o mesmo bruto, de pé e maior (2560 px contra os
    /// 2048 da cópia do site). Copiá-lo é um `INSERT … SELECT` por foto, em
    /// segundo plano, e nunca sobrescreve a cópia que o site já tenha mandado.
    fn semear_os_trabalhos(
        &mut self,
        fotos: &[PhotoViewModel],
        galeria: &str,
        cx: &mut Context<Self>,
    ) {
        let novos: Vec<(String, String)> = fotos
            .iter()
            .filter(|f| f.sessao_id.as_deref() == Some(galeria))
            .filter(|f| crate::biblioteca::tela::e_copia_local(f))
            .filter_map(|f| Some((f.id.clone(), f.pos_venda_foto_id.clone()?)))
            .filter(|(_, no_site)| self.trabalhos_semeados.insert(no_site.clone()))
            .collect();
        if novos.is_empty() {
            return;
        }
        let previews = self.previews.clone();
        cx.background_executor()
            .spawn(async move {
                for (local, no_site) in novos {
                    previews.copiar_se_faltar(
                        &local,
                        &persistencia::chave_do_trabalho(&format!(
                            "{}{no_site}",
                            persistencia::PREFIXO_DO_SITE
                        )),
                        domain::services::PreviewType::Large,
                    );
                }
            })
            .detach();
    }

    /// O bruto de **uma** foto do site, semeado agora da cópia deste
    /// computador — a do palco, que não pode esperar a semeadura de fundo.
    /// Devolve se a chave passou a existir.
    fn semear_o_trabalho_de(&mut self, no_site: &str, cx: &mut Context<Self>) -> bool {
        let chave =
            persistencia::chave_do_trabalho(&format!("{}{no_site}", persistencia::PREFIXO_DO_SITE));
        let Some(local) = self.biblioteca.read(cx).id_local_do_site(no_site) else {
            return false;
        };
        self.previews
            .copiar_se_faltar(&local, &chave, domain::services::PreviewType::Large)
            || self
                .previews
                .tem(&chave, domain::services::PreviewType::Large)
    }

    /// **O ensaio inteiro sobe, em segundo plano** — contrato C20.
    ///
    /// # 🔄 A regra virou em 2026-09-20, e este método é a virada
    ///
    /// Até aqui quem mandava a foto ao site era a **nota**: classificar era a
    /// porta da nuvem (a travessia do zero → `subir_classificada`), e a sem nota
    /// ficava só no disco. O dono trocou: *"as fotos não classificadas também
    /// vão subir para o CloudFlare, mas durante o processo de classificação, ou
    /// seja continua em segundo plano"*. O operador classifica com o cliente na
    /// frente e, quando termina, o trabalho já está lá.
    ///
    /// 🚨 **Quem segura uma foto aqui é a rejeição** (C21), e nada mais. A
    /// rejeitada não entra na esteira; a que já entrou sai dela pelo
    /// [`crate::envios::Esteira::tirar_da_fila`].
    ///
    /// ⚠️ **A revelação padrão da sessão vem primeiro.** Subir antes dela faria o
    /// BRUTO chegar ao acervo com os PARÂMETROS neutros e o cliente veria a
    /// foto crua — o contrário do que o preset do ensaio existe para fazer
    /// (C1, C5). Enquanto a fila da revelação anda, esta passada não enfileira
    /// nada: [`Self::colher_reveladas`] chama de novo quando ela seca.
    fn subir_o_que_falta_do_ensaio(
        &mut self,
        fotos: &[PhotoViewModel],
        galeria: &str,
        cx: &mut Context<Self>,
    ) {
        if self.sessao().is_none() || self.revelacao_padrao.progresso().andando() {
            return;
        }
        let faixa = self.detalhe.read(cx).faixa().map(str::to_string);
        let mut entraram = 0;
        // 🚨 **A posição é contada no ensaio inteiro, e não só entre as que
        // ainda não subiram** (20/set/2026, pedido do dono: *"tem que ser tudo
        // na ordem da fotografia"*). Esta passada roda de novo a cada
        // importação, e com o `enumerate` depois do filtro de "já subiu" a leva
        // seguinte recomeçava do `0` — colidindo com as ordens que a primeira já
        // tinha mandado ao site, que ordena por `ordem, criada_em`. Contando
        // antes do filtro, a régua é a do acervo, que vem na ordem do disparo
        // (`find_all`), e ela atravessa as passadas.
        for (ordem, foto) in fotos
            .iter()
            .filter(|f| f.sessao_id.as_deref() == Some(galeria))
            .enumerate()
            .filter(|(_, f)| f.pos_venda_foto_id.is_none())
        {
            if self.subindo_sozinhas.contains_key(&foto.id)
                || foto.flag == Some(REJEITADA_NO_CATALOGO)
                || self.rejeitadas_agora.contains(&foto.id)
            {
                continue;
            }
            let nota = u8::try_from(foto.rating)
                .ok()
                .filter(|n| (1..=5).contains(n));
            // 🚨 **A sem nota também sobe** (C20): o ensaio inteiro vai em segundo
            // plano durante a classificação. O `0` do catálogo nunca atravessa
            // como nota — `PublicarNoPosVendaUseCase` só deixa passar 1–5.
            self.esteira
                .empurrar(crate::envios::Trabalho::Classificada {
                    galeria: galeria.to_string(),
                    foto: Box::new(crate::pos_venda::porta::FotoClassificada {
                        foto_id: foto.id.clone(),
                        ordem: ordem as u32,
                        // 🔑 `None`: quem sobe não escolheu leva nenhuma, e o
                        // estado sai da tecla `B` de cada foto, depois.
                        estado: (foto.comprada && nota.is_none())
                            .then_some(domain::services::pos_venda::EstadoNoBalcao::Disponivel),
                        nota,
                        // 🧾 A faixa escolhida na barra de envio da sessão.
                        produto_id: faixa.clone(),
                    }),
                });
            // 🛒 A levada sem nota seria recusada pelo servidor — e com ela a
            // foto inteira. A tela já não deixa marcar assim; se a nota saiu
            // depois do `B`, a foto sobe à venda e a levada espera a nota.
            let levada = foto.comprada && nota.is_some();
            self.subindo_sozinhas
                .insert(foto.id.clone(), (nota, false, levada));
            entraram += 1;
        }
        if entraram == 0 {
            return;
        }
        self.esperar_o_site(PedidoDeFoto::SubirClassificada, entraram, cx);
        self.despachar_os_envios(cx);
    }

    /// A curadoria que mudou **enquanto a foto subia** alcança o site.
    ///
    /// 🚨 **Sem isto a nota se perde calada.** A foto entra na esteira no
    /// instante em que é importada, e o operador classifica segundos depois:
    /// quando o gesto chega, a foto ainda é local — a nota vai para o catálogo —
    /// e a subida já levou o que tinha, que era nada. A grade releria e a foto
    /// apareceria sem estrelas, com o operador jurando tê-las dado.
    ///
    /// 🔑 **Só as fotos que este app acabou de subir** ([`Self::subindo_sozinhas`]).
    /// Conciliar o acervo inteiro faria o catálogo desta máquina vencer o que o
    /// site sabe — e apagaria a classificação feita no painel da web.
    fn conciliar_o_que_subiu(&mut self, fotos: &[PhotoViewModel], cx: &mut Context<Self>) {
        self.conciliar_os_parametros_que_subiu(fotos, cx);
        if self.subindo_sozinhas.is_empty() {
            return;
        }
        let Some(sessao) = self.sessao().cloned() else {
            return;
        };
        let mut pedidos = 0;
        for foto in fotos {
            let Some(no_site) = foto.pos_venda_foto_id.as_deref() else {
                continue;
            };
            let Some((nota_enviada, rejeicao_enviada, levada_enviada)) =
                self.subindo_sozinhas.remove(&foto.id)
            else {
                continue;
            };
            let nota_lida = u8::try_from(foto.rating)
                .ok()
                .filter(|n| (1..=5).contains(n));
            let rejeitada = foto.flag == Some(REJEITADA_NO_CATALOGO);
            // 🔑 A subida lê o `B` do catálogo na hora de sair, e o operador
            // pode tê-lo apertado depois: a diferença vai aqui. O gesto
            // guardado na hora da tecla vence a releitura, que pode ter sido
            // lida antes de o catálogo gravá-lo (#44).
            let (nota, levada) =
                self.gestos_na_subida
                    .conciliar(&foto.id, nota_lida, foto.comprada);
            let mudanca = domain::services::pos_venda::MudancaDaFoto {
                nota: (nota != nota_enviada).then_some(nota.map(i16::from)),
                rejeitada: (rejeitada != rejeicao_enviada).then_some(rejeitada),
                estado: (levada != levada_enviada).then_some(if levada {
                    domain::services::pos_venda::EstadoNoBalcao::LevadaNoBalcao
                } else {
                    domain::services::pos_venda::EstadoNoBalcao::Disponivel
                }),
                ..Default::default()
            };
            if mudanca.vazia() {
                continue;
            }
            self.publicador.negociar(
                sessao.clone(),
                no_site.to_string(),
                mudanca,
                self.sincronias.0.clone(),
            );
            pedidos += 1;
        }
        if pedidos > 0 {
            self.esperar_o_site(PedidoDeFoto::Negociar, pedidos, cx);
        }
    }

    /// A **revelação** que mudou enquanto a foto subia alcança o site — a
    /// irmã de [`Self::conciliar_o_que_subiu`], que cuida da nota.
    ///
    /// 🚨 **Sem isto a revelação se desfaz sozinha** (dono, 24/set/2026:
    /// *"gravo a edição, aparece uma barra verde e desfaz a minha edição"*). O
    /// ensaio sobe enquanto o operador revela (C20): a subida lê a foto, revela
    /// e manda — segundos —, e o ajuste feito nessa janela vai só para o
    /// catálogo. Quando a subida responde, a foto passa a ser a do site, com a
    /// revelação que o site recebeu; a grade e a Revelação a mostram assim, e o
    /// que o operador fez some — a foto volta a ser a que acabou de importar.
    ///
    /// 🔑 **A régua é a revelação que de fato subiu** (`ClassificadaSubiu`), e
    /// não um palpite sobre quando a subida leu o catálogo. Diferente da de
    /// agora, a de agora vai para o depósito — a tela a mostra na hora — e sobe
    /// como revelação, pelo mesmo caminho do "Salvar na galeria". A revelação
    /// de uma foto que ainda só está no disco sempre subiu sozinha, com ela;
    /// esta é a mesma promessa para o ajuste que perdeu a partida.
    fn conciliar_os_parametros_que_subiu(
        &mut self,
        fotos: &[PhotoViewModel],
        cx: &mut Context<Self>,
    ) {
        if self.parametros_que_subiram.is_empty() || self.sessao().is_none() {
            return;
        }
        let mut lote = Vec::new();
        for foto in fotos {
            // ⚠️ A linha do site ainda não chegou ao catálogo: a revelação que
            // subiu espera a próxima releitura.
            let Some(no_site) = foto.pos_venda_foto_id.clone() else {
                continue;
            };
            let Some(subiu) = self.parametros_que_subiram.remove(&foto.id) else {
                continue;
            };
            let ajustes = persistencia::da_foto(foto);
            let corte = persistencia::corte_da_foto(foto);
            let enquadramento = persistencia::para_crop_settings(&corte);
            // 🚨 **Comparadas no JSON que sobe, e não nos campos.** O catálogo
            // guarda o corte intocado como ausente, e a revelação que sobe o
            // escreve inteiro: comparar os campos acusaria diferença em toda
            // foto com revelação, e o ensaio inteiro subiria duas vezes.
            let agora = (!ajustes.sem_efeito() || enquadramento != CropSettings::default())
                .then(|| crate::pos_venda::porta::ajustes_em_json(&ajustes, &enquadramento));
            let a_que_subiu =
                subiu.and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
            // A Revelação ainda pode estar aberta na cópia local: a revelação
            // que o site tem fica lembrada para a saída dela.
            self.parametros_no_site_das_que_subiram
                .insert(foto.id.clone(), (no_site.clone(), agora.clone()));
            // 🚨 Pela revelação, e não pelo texto: o corte em `f32` e em `f64`
            // difere em 1 ulp — ver `mesmos_parametros`.
            let igual = match (&agora, &a_que_subiu) {
                (Some(agora), Some(subiu)) => {
                    crate::pos_venda::porta::mesmos_parametros(agora, subiu)
                }
                (None, None) => true,
                _ => false,
            };
            if igual {
                continue;
            }
            // O depósito primeiro: é ele que a galeria relida respeita, e a
            // foto do site abre com o que o operador fez enquanto a subida
            // corre.
            self.gravador.gravar(
                format!("{}{no_site}", persistencia::PREFIXO_DO_SITE),
                ajustes,
                corte,
            );
            self.enfileirar_para_subir(no_site.clone(), ajustes, enquadramento.clone());
            self.levar_a_previa_local_ao_site(&foto.id, &no_site, cx);
            lote.push((no_site, ajustes, enquadramento));
        }
        if lote.is_empty() {
            return;
        }
        let fotos_do_site = std::mem::take(&mut self.fotos_do_site);
        self.absorver_as_do_site(fotos_do_site, cx);
        self.mandar_as_revelacoes(lote, cx);
        self.recontar_o_que_falta_subir(cx);
    }

    /// 🚨 **A foto que subiu durante o "Sincronizar" aparecia com o efeito de
    /// antes.** Sincronizada enquanto ainda era local, a prévia do efeito novo
    /// nasceu sob o id do catálogo (`revelada:<id>`); ao terminar de subir ela
    /// passa a ser desenhada como foto do site, que procura `revelada:site:<id>`
    /// — e caía na imagem da galeria, feita com a revelação antiga. Visto rodando
    /// o app com o cartão da D3100 (27/set/2026): P&B sincronizado em 48, e a
    /// sessão mostrando Sépia nas que subiram no meio, até o lote terminar.
    ///
    /// 🔑 A prévia local é o que o operador fez; ela vale para o id do site até
    /// a revelação nova chegar lá (`PreviaLocalVencida`).
    fn levar_a_previa_local_ao_site(&mut self, local: &str, no_site: &str, cx: &mut Context<Self>) {
        use domain::services::PreviewType;
        let de = persistencia::chave_da_revelada(local);
        if !self.previews.tem(&de, PreviewType::Thumbnail) {
            return;
        }
        let para =
            persistencia::chave_da_revelada(&format!("{}{no_site}", persistencia::PREFIXO_DO_SITE));
        // A prévia de lá, se houver, é de uma revelação anterior a esta.
        self.previews.apagar(&para);
        for tipo in [PreviewType::Thumbnail, PreviewType::Large] {
            self.previews.copiar_se_faltar(&de, &para, tipo);
        }
        self.detalhe
            .update(cx, |tela, _| tela.revelada_chegou(no_site));
    }

    /// O ajuste feito na Revelação **depois** de a foto local terminar de
    /// subir vai para a foto do site.
    ///
    /// 🚨 **A Revelação não troca a foto aberta no meio do trabalho.** A foto
    /// terminou de subir com a tira aberta nela: a tela continua com a cópia
    /// local, e cada ajuste daí em diante cai na linha local do catálogo — que
    /// já não é a que a grade mostra nem a que o "Salvar" leva. Achado rodando
    /// o app contra a pilha local (24/set/2026): a foto subiu às 39,07 s, o
    /// ajuste chegou às 40,49 s, e o servidor ficou com a revelação da
    /// importação. A conciliação da subida não o via, porque já tinha passado.
    ///
    /// 🔑 Na saída e no "Salvar", a revelação que a Revelação tem de cada local
    /// que já subiu é comparada com a do site: diferente, vai para o depósito e
    /// para a fila do "Salvar" — o mesmo destino de um ajuste feito na foto do
    /// site.
    fn trazer_da_revelacao_as_que_subiram(&mut self, cx: &mut Context<Self>) {
        if self.parametros_no_site_das_que_subiram.is_empty() {
            return;
        }
        let revelacao = self.revelacao.read(cx);
        // 🚨 **Só as que esta Revelação gravou**: a cópia das outras na tira é
        // velha, e levá-la ao site desfaria a revelação padrão aplicada depois.
        let na_revelacao: Vec<(String, Ajustes, persistencia::Corte)> = revelacao
            .acervo()
            .iter()
            .filter(|f| revelacao.gravadas().contains(&f.id))
            .filter(|f| self.parametros_no_site_das_que_subiram.contains_key(&f.id))
            .map(|f| {
                (
                    f.id.clone(),
                    persistencia::da_foto(f),
                    persistencia::corte_da_foto(f),
                )
            })
            .collect();
        let mut mudou = false;
        for (local, ajustes, corte) in na_revelacao {
            let enquadramento = persistencia::para_crop_settings(&corte);
            let agora = (!ajustes.sem_efeito() || enquadramento != CropSettings::default())
                .then(|| crate::pos_venda::porta::ajustes_em_json(&ajustes, &enquadramento));
            let Some((no_site, no_site_agora)) =
                self.parametros_no_site_das_que_subiram.get_mut(&local)
            else {
                continue;
            };
            // Pela revelação, e não pelo texto — ver `mesmos_parametros`.
            let igual = match (&*no_site_agora, &agora) {
                (Some(la), Some(aqui)) => crate::pos_venda::porta::mesmos_parametros(la, aqui),
                (None, None) => true,
                _ => false,
            };
            if igual {
                continue;
            }
            *no_site_agora = agora;
            let no_site = no_site.clone();
            self.gravador.gravar(
                format!("{}{no_site}", persistencia::PREFIXO_DO_SITE),
                ajustes,
                corte,
            );
            self.enfileirar_para_subir(no_site.clone(), ajustes, enquadramento);
            // 🚨 A prévia do efeito novo nasceu sob o id local (a tira ainda
            // tinha a foto como local); a grade a desenha pelo id do site.
            self.levar_a_previa_local_ao_site(&local, &no_site, cx);
            mudou = true;
        }
        if mudou {
            let fotos_do_site = std::mem::take(&mut self.fotos_do_site);
            self.absorver_as_do_site(fotos_do_site, cx);
            self.recontar_o_que_falta_subir(cx);
        }
    }

    /// Entra numa sessão — o mesmo gesto que abre a rota `[id]` na web.
    ///
    ///
    /// 🗂️ **Toda entrada abre (ou encontra) a guia da sessão.** Com outra sessão
    /// à frente, esta é a troca de guia: a de antes sai com a fila dela
    /// estacionada, e a que entra retoma a sua.
    pub fn entrar_na_sessao(&mut self, galeria_id: String, cx: &mut Context<Self>) {
        let anterior = self.sessao_aberta.clone();
        let trocou = anterior.as_deref() != Some(galeria_id.as_str());
        if trocou && anterior.is_some() {
            self.deixar_a_sessao(cx);
        }
        self.guias.abrir(&galeria_id, anterior.as_deref());
        // A Revelação guardada só volta pela guia (`ir_para_a_guia`, que a
        // tira antes de chegar aqui). Entrar pela lista ou pelo caixa abre a
        // grade, e a guardada, que ficaria velha, sai.
        self.guias.tirar_revelacao(&galeria_id);
        if trocou {
            self.a_subir = self.guias.retomar(&galeria_id);
        }
        self.guardar_guias();
        self.sessao_aberta = Some(galeria_id.clone());
        // 🚨 **A grade passa a ser a do ensaio.** É o modelo da web: dentro da
        // sessão é que se revela e se escolhe com o cliente, e a grade tem de
        // mostrar as fotos dele — não as de todos os clientes juntos.
        self.biblioteca.update(cx, |tela, cx| {
            tela.escopar_na_sessao(Some(galeria_id.clone()), cx)
        });
        self.detalhe
            .update(cx, |tela, cx| tela.entrar(galeria_id, cx));
        self.tela = Tela::Sessao;
        // 🚨 **O ensaio de ontem também sobe** (C20): quem importou sem rede,
        // ou fechou o app no meio, tem fotos do ensaio paradas no disco — e
        // nenhuma importação nova viria buscá-las.
        self.tentar_subir_o_ensaio(cx);
        cx.notify();
    }

    /// As fotos do site do ensaio aberto entraram: a grade se refaz com elas.
    ///
    /// 🔑 **A ordem é a do site**, e as locais vêm antes: é o que a web faz
    /// ordenando pela `ordem`, e o efeito é o mesmo — a foto que sobe não pula
    /// de lugar na tela.
    pub fn absorver_as_do_site(&mut self, fotos: Vec<PhotoViewModel>, cx: &mut Context<Self>) {
        self.fotos_do_site = fotos;
        self.aplicar_o_deposito_do_site();

        // 🚨 **Entram na hora, e não na próxima releitura.** A releitura do
        // catálogo anda por relógio; esperar por ela deixaria a grade sem as
        // fotos que o site acabou de responder — e o operador, olhando uma
        // sessão que parece vazia.
        let locais: Vec<PhotoViewModel> = self
            .biblioteca
            .read(cx)
            .todas_as_fotos()
            .into_iter()
            // As do site anteriores saem: elas vêm de novo, e ficar com as duas
            // versões duplicaria a foto na grade.
            .filter(|f| f.pos_venda_foto_id.is_none())
            .collect();
        let mut todas = locais;
        todas.extend(self.fotos_do_site.iter().cloned());
        self.biblioteca
            .update(cx, |tela, cx| tela.trocar_acervo(todas, cx));

        // E o catálogo é relido assim mesmo: o que mudou no banco desde a última
        // leitura entra junto quando chegar.
        //
        // ⚠️ **Agrupada**, como todas as outras: durante um lote esta função é
        // chamada a cada resposta da galeria, e reler é varrer o catálogo
        // inteiro na thread que desenha. As fotos do site já entraram na grade
        // logo acima — a releitura só traz o que mudou por fora, e pode esperar
        // o respiro.
        self.pedir_releitura_do_acervo(cx);
    }

    /// Escreve, sobre o que a API respondeu, a revelação que **ainda não
    /// subiu** — o depósito local ganha da galeria.
    ///
    /// 🔑 **É a mesma regra do editor do site** (`editor.tsx`: o que está no
    /// depósito e não está sincronizado é o que volta para os sliders). A foto
    /// que o operador revelou ontem e não salvou tem de abrir hoje como ele a
    /// deixou; abrir com o que o servidor tem seria mostrar o trabalho de
    /// anteontem e chamar isso de "a foto".
    ///
    /// ⚠️ **Só o que está no depósito é tocado.** A foto sem linha lá abre com a
    /// revelação da API, que é a verdade dela — e é o caso da grande maioria.
    fn aplicar_o_deposito_do_site(&mut self) {
        let guardadas = self.gravador.guardadas_do_site();
        if guardadas.is_empty() {
            return;
        }
        for (no_site, ajustes) in guardadas {
            let Some(foto) = self
                .fotos_do_site
                .iter_mut()
                .find(|f| f.pos_venda_foto_id.as_deref() == Some(no_site.as_str()))
            else {
                continue;
            };
            // JSON estragado não apaga a revelação da API: ele é ignorado, e a
            // foto abre com o que o servidor tem — que é pior que o depósito e
            // muito melhor que o neutro.
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&ajustes) else {
                continue;
            };
            let (ajustes, corte) = persistencia::de_json(&json);
            persistencia::na_foto(foto, ajustes, corte);
        }
    }

    /// Sai do ensaio: a grade volta a ser o catálogo, e nada mais trabalha.
    pub fn sair_da_sessao(&mut self, cx: &mut Context<Self>) {
        self.deixar_a_sessao(cx);
        self.biblioteca
            .update(cx, |tela, cx| tela.escopar_na_sessao(None, cx));
        self.tela = Tela::Sessoes;
        cx.notify();
    }

    /// A sessão da frente sai — para a lista, para outra tela ou para outra
    /// guia. A grade e a tela ficam com quem chamou.
    fn deixar_a_sessao(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.sessao_aberta.take() {
            self.nomear_a_guia(&id, cx);
            // A fila é do ensaio que estava aberto: levá-la para o próximo
            // mandaria ao site fotos de outro cliente no primeiro "Salvar na
            // galeria" de lá. Ela fica **estacionada na guia**, e volta com ela.
            self.guias
                .estacionar(&id, std::mem::take(&mut self.a_subir));
        }
        self.a_subir.clear();
        self.veio_do_caixa = false;
        self.fotos_do_site.clear();
    }

    /// O que a tela da sessão pede — ela não troca de tela nem abre a Revelação.
    pub(crate) fn atender_a_sessao(
        &mut self,
        pedido: &DetalhePedido,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match pedido {
            // 🔑 **A volta é para de onde se veio**, como o "Voltar para o
            // caixa" da galeria do site (`?daRota=caixa`): o caixa continua com
            // a mesma sessão escolhida.
            DetalhePedido::Voltar => {
                if self.veio_do_caixa {
                    let aberta = self.sessao_aberta.clone();
                    self.caixa
                        .update(cx, |tela, cx| tela.escolher_sessao(aberta, cx));
                    self.ir_para(Tela::Caixa, window, cx);
                } else {
                    self.ir_para(Tela::Sessoes, window, cx);
                }
            }
            DetalhePedido::AlternarMenu => self.alternar_menu_lateral(cx),
            // 🤝 **O diálogo recebe os ids do site**, e não uma seleção da
            // Biblioteca: a foto que subiu pela web não está no catálogo local,
            // e passar pela Biblioteca a deixava de fora sem aviso.
            DetalhePedido::Negociar {
                alvos,
                fora,
                abertura,
            } => {
                if !self.pode_trabalhar() {
                    return;
                }
                let (alvos, fora, abertura) = (alvos.clone(), *fora, abertura.clone());
                self.no_balcao.abrir((), window, cx);
                self.balcao
                    .update(cx, |tela, cx| tela.abrir(alvos, fora, abertura, window, cx));
                cx.notify();
            }
            // 🗑️ "Apagar" no painel da foto: o mesmo `DELETE` de zerar a
            // classificação, e a grade relê depois que o site confirma.
            DetalhePedido::DescartarEdicao(ids) => {
                self.descartar_as_edicoes(ids.clone(), window, cx);
            }
            // 🗑️ "Excluir", confirmado com a frase: cada foto sai do site e
            // do catálogo daqui.
            //
            // 🚨 **O id do site não serve ao catálogo.** O "Apagar" de antes
            // mandava o id **de lá** a quem procura a foto pelo id **daqui**
            // (`remover_do_site`), e o operador via "foto não está mais no
            // catálogo" (dono, 02/10/2026). A cópia local de uma foto do site
            // se acha pelo id remoto, aqui, onde o catálogo está.
            //
            // 🔑 **A cópia sai também da esteira**: a que ainda não subiu
            // subiria segundos depois de excluída.
            DetalhePedido::ExcluirFotos(alvos) => {
                let Some(sessao) = self.sessao.clone() else {
                    return;
                };
                if alvos.is_empty() {
                    return;
                }
                for alvo in alvos {
                    let local = alvo.local.clone().or_else(|| {
                        alvo.no_site
                            .as_deref()
                            .and_then(|no_site| self.biblioteca.read(cx).id_local_do_site(no_site))
                    });
                    if let Some(local) = &local {
                        self.esteira.tirar_da_fila(local);
                        self.subindo_sozinhas.remove(local);
                        self.gestos_na_subida.esquecer(local);
                        self.recem_subidas.remove(local);
                    }
                    self.publicador.excluir_da_sessao(
                        sessao.clone(),
                        alvo.no_site.clone(),
                        local,
                        self.sincronias.0.clone(),
                    );
                }
                self.esperar_o_site(PedidoDeFoto::TirarDoSite, alvos.len(), cx);
            }
            // 🚨 **A rejeição da foto que ainda não subiu mora no catálogo**
            // (C21): quem grava é a Biblioteca, e a marca é a mesma bandeira do
            // Lightroom. Rejeitar também **tira da fila** o que ainda não saiu —
            // senão a foto subiria segundos depois de o operador a recusar.
            DetalhePedido::Rejeitar { ids, rejeitada } => {
                let (ids, rejeitada) = (ids.clone(), *rejeitada);
                let codigo = if rejeitada { REJEITADA_NO_CATALOGO } else { 0 };
                self.biblioteca
                    .update(cx, |tela, cx| tela.sinalizar_ids(&ids, codigo, cx));
                // 🔑 A grade da sessão desenha as locais **da última releitura**:
                // sem pedir outra, a marca ficava gravada e invisível — e o
                // segundo `X` decidia sobre o estado velho.
                self.pedir_releitura_do_acervo(cx);
                if rejeitada {
                    for id in &ids {
                        self.esteira.tirar_da_fila(id);
                        self.subindo_sozinhas.remove(id);
                        self.gestos_na_subida.esquecer(id);
                        self.rejeitadas_agora.insert(id.clone());
                    }
                } else {
                    for id in &ids {
                        self.rejeitadas_agora.remove(id);
                    }
                }
            }
            // ❌ O `X` em fotos da nuvem: cada uma volta para cá antes de a
            // nuvem a perder — ver `app::resgate`.
            DetalhePedido::RejeitarDaNuvem(fotos) => {
                self.rejeitar_da_nuvem(fotos.clone(), cx);
            }
            DetalhePedido::Imprimir(ids) => {
                let ids = ids.clone();
                self.biblioteca
                    .update(cx, |tela, cx| tela.selecionar_ids(&ids, cx));
                self.imprimir(window, cx);
            }
            DetalhePedido::Revelar { fotos, inicial } => {
                self.revelar_da_sessao(fotos, *inicial, window, cx);
            }
            DetalhePedido::TelaDoCliente => self.alternar_cliente(cx),
            DetalhePedido::ModoDoCliente { grade, por_linha } => {
                self.definir_modo_do_cliente(*grade, *por_linha, cx)
            }
            DetalhePedido::PoliticaDeRetencao => self.ir_para(Tela::Retencao, window, cx),
            DetalhePedido::Exportar(ids) => self.exportar_da_sessao(ids, None, cx),
            DetalhePedido::EnviarPorWhatsApp(ids) => {
                self.exportar_da_sessao(ids, Some(crate::exportacao::tela::Destino::WhatsApp), cx)
            }
            // 🔑 **A importação da sessão grava no catálogo local**, e as fotos
            // só aparecem depois desta releitura — a porta do acervo é daqui.
            // Chega a cada foto importada: agrupada, como as outras.
            DetalhePedido::CatalogoMudou => self.pedir_releitura_do_acervo(cx),
            // 🔑 **A Biblioteca é quem classifica**, mesmo quando o gesto veio
            // da grade da sessão: ela é a dona do catálogo.
            //
            // 🔄 **E classificar não sobe mais nada** (C22): a nota é curadoria,
            // e quem leva a foto ao site é `subir_o_que_falta_do_ensaio`.
            // 🛒 A tecla `B` na foto que ainda sobe: a marca vai para o
            // catálogo — a mesma coluna do `B` da Biblioteca — e sobe com ela
            // (`EstadoNoBalcao::da_foto`); o que mudar no meio da subida,
            // `conciliar_o_que_subiu` leva depois.
            DetalhePedido::Levar { ids, levada } => {
                let (ids, levada) = (ids.clone(), *levada);
                for id in ids
                    .iter()
                    .filter(|id| self.subindo_sozinhas.contains_key(*id))
                {
                    self.gestos_na_subida.levar(id, levada);
                }
                self.biblioteca
                    .update(cx, |tela, cx| tela.marcar_comprada_ids(&ids, levada, cx));
                self.pedir_releitura_do_acervo(cx);
            }
            DetalhePedido::Classificar { ids, nota } => {
                let (ids, nota) = (ids.clone(), *nota);
                for id in ids
                    .iter()
                    .filter(|id| self.subindo_sozinhas.contains_key(*id))
                {
                    self.gestos_na_subida.classificar(id, nota);
                }
                self.biblioteca
                    .update(cx, |tela, cx| tela.classificar_ids(&ids, nota, cx));
                // 🔑 Idem: a estrela só aparece na grade da sessão depois de
                // uma releitura, e a nota não move arquivo para provocá-la.
                self.pedir_releitura_do_acervo(cx);
            }
            // 🔑 A miniatura nova do site chegou: agora sim a prévia local sai
            // — sem a janela em que a grade mostrava a imagem antiga.
            DetalhePedido::PreviaLocalVencida(foto_no_site) => {
                let no_acervo = format!("{}{foto_no_site}", persistencia::PREFIXO_DO_SITE);
                self.esquecer_a_previa_local(&no_acervo, cx);
            }
            DetalhePedido::MiniaturaPronta(chave) => {
                let chave = chave.clone();
                self.reler_a_grade_do_cliente(cx);
                self.biblioteca
                    .update(cx, |tela, cx| tela.esquecer_miniatura(&chave, cx));
                // 🚨 **A tira da Revelação desenha as mesmas fotos, com memória
                // própria** (dono, 18/set/2026: *"a galeria em filmstrip não foi
                // atualizada, mas a tela do cliente sim"*). A tela do cliente
                // lê o preview grande no momento de mostrar; a tira guarda a
                // miniatura convertida, e sem este recado ela continuaria com a
                // de antes do envio até o operador trocar de foto.
                self.revelacao
                    .update(cx, |tela, cx| tela.miniatura_reposta(&chave, cx));
            }
            DetalhePedido::FotosDoSite(fotos) => {
                let sessao = self.sessao_aberta.clone();
                let convertidas: Vec<PhotoViewModel> = fotos
                    .iter()
                    .map(|f| do_site_para_a_grade(f, sessao.clone()))
                    .collect();
                self.lembrar_o_que_o_site_tem(&convertidas);
                self.absorver_as_do_site(convertidas, cx);
                // 📷 Os dados da câmera vão e vêm pelo site (`app/capturas.rs`).
                self.sincronizar_capturas(cx);
                // As pendentes são contadas sobre as fotos desta sessão: com
                // elas na mão, a grade já abre dizendo quais não foram salvas.
                self.recontar_o_que_falta_subir(cx);
                // O site respondeu (a nota recusada volta, a levada de outro
                // balcão chega): a tira acompanha a grade.
                self.sincronizar_a_tira(None, cx);
            }
            // ⚠️ O `Toast` de alerta do shadcn, no canto de baixo à direita —
            // longe dos botões do alto e das mensagens de cliente (embaixo, à
            // esquerda). O mesmo `id` troca o aviso em vez de empilhar: apertar
            // `0` três vezes é um aviso só.
            DetalhePedido::Avisar(texto) => {
                use gpui_kit::component::WindowExt as _;
                window.push_notification(
                    gpui_kit::component::notification::Notification::warning(texto.clone())
                        .id::<AvisoDoGesto>()
                        .placement(gpui_kit::Anchor::BottomRight),
                    cx,
                );
            }
            // ❌ O gesto que o site recusou: o toast vermelho do alto.
            DetalhePedido::Falhou(texto) => self.avisar_falha(texto.to_string(), cx),
            // ✅ O gesto que deu certo: o toast verde do alto.
            DetalhePedido::Sucesso(texto) => self.avisar_em_toast(texto.to_string(), false, cx),
            // 📸 O cliente chegou pelo bot: o toast e, com o app escondido, o
            // aviso do sistema — quem está no caixa precisa saber.
            DetalhePedido::ClienteNoBot(texto) => {
                crate::sons::soar(crate::sons::Evento::ClienteNoQr, texto, "", cx);
                self.avisar_em_toast(texto.to_string(), false, cx);
                if !window.is_window_active() {
                    let (cliques, _) = std::sync::mpsc::channel();
                    self.avisador.avisar(
                        crate::tempo_real::Aviso {
                            titulo: "Cliente no bot".into(),
                            corpo: texto.to_string(),
                            destino: "sessao".into(),
                        },
                        cliques,
                    );
                }
            }
            // 📸 O QR da sessão na segunda tela.
            DetalhePedido::ConviteNaTela(convite) => {
                self.convite_no_cliente = convite.clone();
                cx.notify();
            }
        }
    }

    /// Entra na Revelação com **a sessão na tira**, aberta em `inicial`.
    ///
    /// 🔑 **A lista inteira vai junto**, como nos dois botões da web
    /// (`abrir-revelacao.tsx`): a tira, as setas e os botões do editor percorrem
    /// o ensaio, e "a próxima" é a próxima do ensaio — sem voltar à grade a cada
    /// foto. Até 7/set/2026 a sessão mandava **uma** foto, e a Revelação abria
    /// com uma tira de uma.
    ///
    /// 🚨 **A grade tem duas famílias, e tratá-las igual foi o defeito de
    /// 8/set/2026 repetido uma tela adiante.** A foto do site entra como
    /// `PhotoViewModel` sem caminho e com o id remoto (`site:…`), e daí o passo
    /// 11 busca a cópia de trabalho no storage. A foto que **só está no disco**
    /// entra como ela é no catálogo: id cru, caminho do arquivo, revelação já
    /// gravada.
    ///
    /// Antes disto, toda foto da sessão virava foto do site: o id do catálogo
    /// ganhava `site:` na frente, o caminho era zerado, e a Revelação ia pedir
    /// à nuvem uma cópia de trabalho de uma foto que nunca subiu. Abria em "não
    /// tem preview no cache" — com o JPEG e o preview no disco, a um passo — e
    /// com a tira inteira preta, porque a miniatura dela também mora sob o id
    /// cru. Foi o que o dono viu com as 21 fotos importadas do ensaio.
    ///
    /// ⚠️ **O id `site:` não colide com o do catálogo**, e é isso que faz as
    /// duas famílias caberem na mesma tira: são espaços de nome diferentes, e
    /// misturá-los faria a Revelação gravar ajustes numa foto que ninguém abriu.
    fn revelar_da_sessao(
        &mut self,
        fotos: &[FotoARevelar],
        inicial: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 🚨 A mesma guarda de `revelar`: logado e sem sessão, nada trabalha.
        if !self.pode_trabalhar() {
            return;
        }
        let sessao_id = self.sessao_aberta.clone();
        let do_catalogo = self.biblioteca.read(cx).todas_as_fotos();
        let capturas_do_catalogo: std::collections::HashMap<&str, &adapters::view_models::Captura> =
            do_catalogo
                .iter()
                // 🔑 Só a linha do catálogo: a mesma foto está na lista duas
                // vezes (a do disco e a do site), e a do site, sem EXIF,
                // apagaria a outra do mapa.
                .filter(|f| !f.path.is_empty())
                .filter_map(|f| Some((f.pos_venda_foto_id.as_deref()?, &f.captura)))
                .collect();
        let acervo: Vec<PhotoViewModel> = fotos
            .iter()
            .map(|foto| {
                // 🔑 **A local vale pela linha do catálogo**, e não por uma
                // cópia montada aqui: é ela que carrega o caminho do arquivo, a
                // revelação já gravada e o id sob o qual as previews estão no
                // cache. Recriá-la à mão perderia os três de uma vez.
                if foto.no_disco {
                    if let Some(local) = do_catalogo.iter().find(|f| f.id == foto.id) {
                        return local.clone();
                    }
                }
                let id = format!("{}{}", persistencia::PREFIXO_DO_SITE, foto.id);
                let mut do_site = self
                    .fotos_do_site
                    .iter()
                    .find(|da_grade| da_grade.id == id)
                    .cloned()
                    .unwrap_or_else(|| PhotoViewModel {
                        id,
                        name: foto.arquivo.clone(),
                        pos_venda_foto_id: Some(foto.id.clone()),
                        sessao_id: sessao_id.clone(),
                        ..Default::default()
                    });
                // 📷 A foto que já subiu vem do site, que não guarda o EXIF;
                // quando ela foi importada neste computador, os dados da
                // captura (ISO, abertura…) estão na linha do catálogo — é o
                // que a linha sob o histograma mostra.
                if let Some(captura) = capturas_do_catalogo.get(foto.id.as_str()) {
                    do_site.captura = (*captura).clone();
                } else if let Some(captura) = self.captura_do_site(&foto.id) {
                    // Importada em outro balcão: o que o site guardou dela.
                    do_site.captura = captura.clone();
                }
                do_site
            })
            .collect();
        if acervo.is_empty() {
            return;
        }
        // 🔑 A foto do palco, quando é do site e subiu deste computador, abre
        // com o bruto daqui — sem passar pelo "não tem preview no cache"
        // enquanto a semeadura de fundo não chega nela.
        if let Some(no_site) = acervo
            .get(inicial)
            .filter(|f| persistencia::so_existe_no_site(f))
            .and_then(|f| f.pos_venda_foto_id.clone())
        {
            self.semear_o_trabalho_de(&no_site, cx);
        }
        // Os pixels do storage são pedidos por `AbriuOutraFoto`, que o
        // `abrir_no_acervo` emite — o mesmo caminho da seta e da tira.
        // 🔑 O recorte e as marcadas da grade entram na tira — o estado é um
        // só, como no site (`selecaoAoAbrir`).
        let (recorte, marcadas) = {
            let detalhe = self.detalhe.read(cx);
            (detalhe.filtro(), detalhe.marcadas())
        };
        crate::desempenho::operacao(crate::desempenho::Operacao::AberturaDaRevelacao);
        self.revelacao.update(cx, |tela, cx| {
            tela.abrir_no_acervo(acervo, inicial, window, cx);
            tela.herdar_da_sessao(recorte, &marcadas, cx);
        });
        self.sincronizar_a_tira(None, cx);
        self.tela = Tela::Revelacao;
        self.recontar_o_que_falta_subir(cx);
        // O foco volta para a raiz a cada troca de tela — ver `revelar`.
        window.focus(&self.foco, cx);
        cx.notify();
    }

    /// De onde vêm os pixels que faltam — a decisão, antes de ir buscá-los.
    ///
    /// 🔑 **Duas origens, e a foto diz qual é a dela.** Com `path` preenchido o
    /// original está neste disco e o que faltou foi o **cache** (apagado nas
    /// Configurações, catálogo copiado sem o `Previews.lrdata`, importação que
    /// gravou a foto e não o preview) — refazer é ler o arquivo. Sem `path` a
    /// foto só existe no site, e o bruto dela vem da cópia de trabalho: é o
    /// passo 11, que já existia.
    ///
    /// 🚨 **A local não tinha saída nenhuma até aqui.** A Revelação dizia "não
    /// tem preview no cache" e parava — com o JPEG de 6 MB no disco, a um
    /// decode de distância. O beco sem saída era o defeito, não a ausência.
    fn repor_os_pixels(&mut self, cx: &mut Context<Self>) {
        // 🔑 **A tira entra mesmo com o palco cheio.** Quando "Limpar
        // miniaturas" leva só as pequenas, a foto aberta desenha e a tira fica
        // uma fileira de retângulos pretos — sem isto, ninguém repõe nunca,
        // porque a única pergunta feita era sobre o palco.
        let a_repor: Vec<APor> = self
            .revelacao
            .read(cx)
            .fotos_a_repor()
            .into_iter()
            .filter(|foto| !self.reposicoes_pedidas.contains(&foto.foto_id))
            .collect();
        if !a_repor.is_empty() {
            self.refazer_o_cache_do_disco(a_repor, cx);
        }

        let revelacao = self.revelacao.read(cx);
        if revelacao.tem_pixels() {
            return;
        }
        // Sem arquivo neste disco, os pixels só existem no storage: passo 11.
        // Com arquivo, a reposição acima já está a caminho, e a foto do palco é
        // a primeira da fila.
        if revelacao.foto_aberta().is_some_and(|f| f.path.is_empty()) {
            self.buscar_os_pixels_na_nuvem(cx);
        }
    }

    /// Manda refazer o cache das fotos que o disco ainda tem.
    ///
    /// ⚠️ **Fora da thread da interface, sempre.** Decodificar um JPEG de 6 MB
    /// custa dezenas de milissegundos, e um `--release` esconde o quanto: em
    /// `debug` são 57× mais (`CLAUDE.md`), o bastante para a janela travar
    /// visivelmente — e aqui não é uma foto, é a tira inteira.
    fn refazer_o_cache_do_disco(&mut self, a_repor: Vec<APor>, cx: &mut Context<Self>) {
        // Só o palco tem frase a mostrar. Se ele já está desenhado, a reposição
        // é da tira e acontece em silêncio, célula a célula.
        if !self.revelacao.read(cx).tem_pixels() {
            self.revelacao
                .update(cx, |tela, cx| tela.avisar_que_os_pixels_vem_vindo(cx));
        }
        self.reposicoes_pendentes += a_repor.len();
        self.reposicoes_pedidas
            .extend(a_repor.iter().map(|foto| foto.foto_id.clone()));
        self.repositor.repor(a_repor, self.reposicoes.0.clone());
        self.esperar_a_reposicao(cx);
    }

    /// Espera o disco responder — **uma foto de cada vez, até a última**.
    ///
    /// 🚨 **O laço não pode morrer na primeira resposta.** É a mesma lição de
    /// `esperar_a_sincronia`, e aqui ela vale ainda mais: as respostas chegam
    /// espalhadas no tempo por construção, uma por decodificação, e desligar na
    /// primeira deixaria a tira acender uma célula e parar.
    ///
    /// 🚨 **Sem teto: o laço só para quando a conta zera** — o mesmo conserto
    /// de `esperar_a_sincronia`. Havia um (60 s por foto esperada, contado a
    /// partir do último pedido), e o repositor trabalha em série: uma tira longa
    /// num disco lento passava dele, e as respostas de depois ficavam no canal
    /// sem ninguém para lê-las até a próxima reposição religar o laço. Nesse
    /// meio-tempo a bandeja dizia "refazendo N", a célula ficava sem miniatura
    /// e a foto, presa em `reposicoes_pedidas`, não era pedida de novo (apontado
    /// pelo estresse, 17/set/2026). O repositor responde cada foto, com a imagem
    /// ou com `Falhou`, e só para quando a janela morre — que é quando este
    /// laço para também.
    /// 🚨 **A revelação padrão da sessão vale para quem chega depois.**
    ///
    /// A etapa 2 do assistente escolhe a predefinição e a proporção, e elas
    /// ficam **na galeria** (`preset_padrao_id`, `proporcao_padrao`). Quem
    /// importa mais fotos **dentro** da sessão — o botão "Importar fotos" da
    /// tela do ensaio — espera o mesmo visual, e era o que não acontecia: a
    /// revelação só era aplicada às fotos do rascunho, e a leva seguinte entrava
    /// crua. Na web as duas portas caem no mesmo agendador, que lê a revelação da
    /// **galeria** (`revelacao-padrao/agendador.ts`).
    ///
    /// 🔑 **Só as que ainda não subiram.** A foto do site já tem a revelação dela
    /// gravada lá; reaplicar aqui seria escrever por cima do que o operador fez
    /// no editor.
    fn aplicar_os_parametros_da_sessao(
        &mut self,
        fotos: &[PhotoViewModel],
        galeria: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(aberta) = self.detalhe.read(cx).aberta() else {
            return;
        };
        let (preset_id, proporcao) = (
            aberta.galeria.preset_padrao_id.clone(),
            aberta.galeria.proporcao_padrao.clone(),
        );
        if preset_id.is_none() && proporcao.is_none() {
            return;
        }
        // `sistema:<chave>` é o que o assistente grava, e o app o resolve
        // sozinho. Um id do servidor não está na lista local: a foto fica com o
        // corte, que é o que dá para honrar sem inventar ajustes.
        let preset = preset_id.as_deref().and_then(|id| {
            crate::sessoes::nova::parametros::presets_da_sessao(
                &self.presets_conhecidos,
                Vec::new(),
            )
            .into_iter()
            .find(|p| p.id == id)
            .map(|p| p.preset)
        });
        let ajustes = crate::sessoes::nova::parametros::ajustes_dos_parametros(preset.as_ref());
        let chave = format!("{preset_id:?}|{proporcao:?}");
        let mut pediu = false;
        for foto in fotos {
            if foto.sessao_id.as_deref() != Some(galeria) || foto.pos_venda_foto_id.is_some() {
                continue;
            }
            if self.parametros_das_locais.get(&foto.id) == Some(&chave) {
                continue;
            }
            self.parametros_das_locais
                .insert(foto.id.clone(), chave.clone());
            // A base é o que a foto tem agora — do espelho do gravador, que
            // anda na hora, e senão do catálogo relido.
            let base = self.gravador.parametros_de(&foto.id).unwrap_or((
                persistencia::da_foto(foto),
                persistencia::corte_da_foto(foto),
            ));
            self.revelacao_padrao
                .pedir(foto.id.clone(), ajustes, proporcao.clone(), base);
            pediu = true;
        }
        if pediu {
            self.esperar_as_reveladas(cx);
        }
    }

    /// 🧪 Os avisos que estão em toast **agora**, na ordem.
    #[cfg(test)]
    pub(crate) fn avisos_para_teste(&self) -> Vec<(String, bool)> {
        self.toasts
            .iter()
            .map(|(_, texto, erro)| (texto.to_string(), *erro))
            .collect()
    }

    /// 🧪 O lote do "Salvar na galeria" que está no ar.
    #[cfg(test)]
    pub(crate) fn lote_no_ar_para_teste(&self) -> Option<(usize, usize, bool)> {
        self.lote_no_ar
    }

    /// 🧪 Todos os avisos desde a abertura — inclusive os que já sumiram.
    ///
    /// 🔑 **Existe porque o toast some sozinho** (5 s, o do kit), e a espera de um cenário
    /// passa desse tempo: afirmar sobre `avisos_para_teste` depois de duas
    /// esperas mediria o autohide, e não o aviso.
    #[cfg(test)]
    pub(crate) fn avisos_dados_para_teste(&self) -> Vec<(String, bool)> {
        self.avisos_dados.clone()
    }

    /// 🧪 O modal das Configurações, para ler a aba aberta.
    #[cfg(test)]
    pub(crate) fn configuracoes_para_teste(&self) -> Entity<Configuracoes> {
        self.configuracoes.clone()
    }

    /// 🧪 As mensagens do chatbot e da agenda que viraram toast no canto de
    /// baixo, desde a abertura.
    #[cfg(test)]
    pub(crate) fn mensagens_dadas_para_teste(&self) -> Vec<(String, Option<String>, String)> {
        self.mensagens_dadas.clone()
    }

    /// 🧪 Quantas fotos a revelação padrão já pegou — o que o e2e afirma.
    #[cfg(test)]
    pub(crate) fn revelacao_padrao_pedida(&self) -> usize {
        self.revelacao_padrao.progresso().total
    }

    /// 🧪 A revelação padrão ainda anda?
    #[cfg(test)]
    pub(crate) fn revelacao_padrao_andando(&self) -> bool {
        self.revelacao_padrao.progresso().andando()
    }

    /// Acompanha a revelação padrão enquanto ela anda.
    ///
    /// 🔑 **Nasce do evento e morre com o trabalho**, como `esperar_a_reposicao`:
    /// um laço eterno para colher um canal que fica vazio a maior parte do dia
    /// seria custo por nada. O `RevelandoParametros` o liga a cada lote pedido; se
    /// já estiver ligado, o `is_some` o deixa em paz.
    fn esperar_as_reveladas(&mut self, cx: &mut Context<Self>) {
        if self._reveladas.is_some() {
            return;
        }
        self._reveladas = Some(cx.spawn(async move |raiz, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(150))
                .await;
            let Ok(acabou) = raiz.update(cx, |raiz, cx| raiz.colher_reveladas(cx)) else {
                return;
            };
            if acabou {
                let _ = raiz.update(cx, |raiz, _| raiz._reveladas = None);
                return;
            }
        }));
    }

    /// Repassa às grades as fotos que a revelação revelou. Devolve se acabou.
    pub(crate) fn colher_reveladas(&mut self, cx: &mut Context<Self>) -> bool {
        let mut chegou = false;
        let mut de_fora = std::collections::HashMap::new();
        while let Ok(foto_id) = self.reveladas.1.try_recv() {
            chegou = true;
            // 🔑 **A revelação que o serviço gravou chega à Revelação**, que pode
            // estar com esta foto aberta — e com um ajuste feito em cima da
            // revelação de antes (ver `Revelacao::parametros_mudaram_por_fora`).
            if let Some(parametros) = self.gravador.parametros_de(&foto_id) {
                self.revelacao.update(cx, |tela, cx| {
                    tela.parametros_mudaram_por_fora(&foto_id, parametros, cx)
                });
                de_fora.insert(foto_id.clone(), parametros);
            }
            // As duas telas mostram as mesmas fotos; a que não tiver esta na mão
            // não tem o que esquecer, e o `remove` não custa nada.
            self.nova_sessao
                .update(cx, |tela, _| tela.revelada_chegou(&foto_id));
            // 🚨 **A grade fala o id do site sem o prefixo do acervo.** Avisada
            // com `site:<id>`, ela esquecia uma chave que não tem e continuava
            // mostrando a imagem da galeria: depois do "Sincronizar 48" em P&B,
            // as fotos que já tinham subido ficavam em Sépia na sessão por um
            // a dois minutos, até o site terminar — com a tira da Revelação já
            // em P&B (visto rodando o app com o cartão da D3100, 27/set/2026).
            // É a conversão que `esquecer_a_previa_local` já fazia.
            let na_grade = persistencia::id_no_site(&foto_id)
                .unwrap_or(&foto_id)
                .to_string();
            self.detalhe
                .update(cx, |tela, _| tela.revelada_chegou(&na_grade));
            // 🔑 **A tira da Revelação também mostra estas fotos.** Ela é a
            // tela onde o "Sincronizar N" acontece, e era justamente onde o
            // efeito não aparecia.
            self.revelacao
                .update(cx, |tela, cx| tela.miniatura_reposta(&foto_id, cx));
        }
        // 🚨 **E à grade, que é de onde a Revelação abre a foto local.** Sem
        // isto, a foto aberta depois do aviso vinha da cópia de antes da
        // revelação padrão, e o primeiro ajuste gravava o neutro por cima (visto
        // contra a pilha local, 24/set/2026: o serviço gravou às 29,86 s, a
        // Revelação abriu a foto às 33,29 s com o contraste 1,0).
        self.escrever_na_grade(&de_fora, cx);
        if chegou {
            cx.notify();
        }
        // 🔑 **Só para quando a fila secou E o canal está vazio.** Parar pelo
        // progresso sozinho descartaria o último aviso, e a última foto do lote
        // ficaria com a miniatura velha até alguém rolar a grade.
        let acabou = !chegou && !self.revelacao_padrao.progresso().andando();
        // 🚨 **A subida do ensaio esperava por isto** (C20): enquanto a revelação
        // padrão andava, `subir_o_que_falta_do_ensaio` não enfileirava nada,
        // para o BRUTO não chegar ao acervo sem os PARÂMETROS do ensaio. Secou
        // a fila, o ensaio vai.
        if acabou {
            self.tentar_subir_o_ensaio(cx);
        }
        acabou
    }

    /// Relê as locais do catálogo e manda ao site o que falta do ensaio (C20).
    ///
    /// 🔑 **O mesmo gesto por dois caminhos**: a releitura do catálogo (depois
    /// de importar) já traz a lista na mão; aqui ela é buscada, para os pontos
    /// em que a lista não passa por perto — entrar na sessão e o fim da revelação
    /// padrão.
    fn tentar_subir_o_ensaio(&mut self, cx: &mut Context<Self>) {
        let Some(galeria) = self.sessao_aberta.clone() else {
            return;
        };
        let fotos = self.biblioteca.read(cx).todas_as_fotos();
        self.subir_o_que_falta_do_ensaio(&fotos, &galeria, cx);
    }

    fn esperar_a_reposicao(&mut self, cx: &mut Context<Self>) {
        self._reposicao = Some(cx.spawn(async move |raiz, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(100))
                .await;
            let Ok(acabou) = raiz.update(cx, |raiz, cx| {
                raiz.colher_reposicao(cx);
                raiz.reposicoes_pendentes == 0
            }) else {
                return;
            };
            if acabou {
                return;
            }
        }));
    }

    /// Drena o que o disco respondeu, e pinta o que chegou.
    pub(crate) fn colher_reposicao(&mut self, cx: &mut Context<Self>) -> bool {
        let mut chegou = false;
        while let Ok(recado) = self.reposicoes.1.try_recv() {
            chegou = true;
            self.reposicoes_pendentes = self.reposicoes_pendentes.saturating_sub(1);
            // Respondida, sai da lembrança: se ela voltar a faltar (o cache
            // apagado de novo), a varredura seguinte pode pedi-la outra vez.
            self.reposicoes_pedidas.remove(match &recado {
                ReposicaoRecado::Reposta { foto_id, .. } => foto_id,
                ReposicaoRecado::Falhou { foto_id, .. } => foto_id,
            });
            match recado {
                ReposicaoRecado::Reposta { foto_id, imagem } => {
                    // 🔑 **O mesmo `receber_pixels` do passo 11**, e não um
                    // caminho paralelo: é ele que confere se a foto ainda é a
                    // do palco. Uma reposição que termina depois de a seta ter
                    // andado pintaria a foto errada — e ficaria bonita, que é o
                    // que torna esse defeito caro.
                    //
                    // `false` é o caso comum aqui, e não é falha: são as fotos
                    // da tira, que ninguém está olhando de perto. Elas só
                    // precisam que a célula releia o cache.
                    let era_do_palco = self
                        .revelacao
                        .update(cx, |tela, cx| tela.receber_pixels(&foto_id, *imagem, cx));
                    if !era_do_palco {
                        self.revelacao
                            .update(cx, |tela, cx| tela.miniatura_reposta(&foto_id, cx));
                    }
                }
                ReposicaoRecado::Falhou { foto_id, erro } => {
                    // 🔑 **O disco falhou, mas pode haver cópia no site.** É a
                    // foto que já subiu e cujo arquivo daqui saiu de baixo —
                    // movida para outro disco, cartão desmontado, pasta
                    // renomeada. Ela tem `path` (por isso veio parar aqui) e tem
                    // id no site, então o passo 11 ainda responde.
                    //
                    // ⚠️ **Só quando o palco está vazio, e só para a foto dele.**
                    // A tira também passa por aqui, e uma rede por miniatura
                    // que faltou transformaria "abriu numa pasta antiga" em
                    // duzentos downloads.
                    let e_o_palco_vazio = {
                        let revelacao = self.revelacao.read(cx);
                        !revelacao.tem_pixels()
                            && revelacao.foto_aberta().is_some_and(|f| f.id == foto_id)
                    };
                    // 🚨 **Não achou saída, a tela para de prometer.** Ela volta
                    // a dizer "não tem preview no cache", que passou a ser a
                    // verdade — um "Preparando…" eterno é pior do que a frase
                    // seca, porque quem lê continua esperando.
                    //
                    // ⚠️ E só a falha **da foto do palco** apaga a promessa: a
                    // dele é a primeira da fila, então uma da tira falhando
                    // enquanto ele espera não é motivo para desistir por ele.
                    if e_o_palco_vazio && !self.buscar_os_pixels_na_nuvem(cx) {
                        self.revelacao
                            .update(cx, |tela, cx| tela.desistir_dos_pixels(cx));
                    }
                    self.avisar_falha(erro, cx);
                }
            }
        }
        chegou
    }

    /// O passo 11 do fluxo: os pixels que só existem no storage.
    ///
    /// 🔑 **Só quando não há nada local.** A cópia de trabalho do site custa uma
    /// ida à rede por foto; pedir sempre transformaria a revelação em série —
    /// que é como se revela um casamento — em duzentos downloads que o disco já
    /// tinha respondido.
    ///
    /// ⚠️ **E só depois de a Revelação ter tentado abrir.** É ela quem sabe se o
    /// cache local tinha alguma coisa; perguntar antes seria adivinhar.
    ///
    /// Devolve se o download foi mesmo pedido — quem chama precisa saber, para
    /// não deixar a tela em "Preparando…" esperando o que ninguém foi buscar.
    fn buscar_os_pixels_na_nuvem(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(sessao) = self.sessao().cloned() else {
            return false;
        };
        let revelacao = self.revelacao.read(cx);
        if revelacao.tem_pixels() {
            return false;
        }
        let Some(foto) = revelacao.foto_aberta() else {
            return false;
        };
        let (Some(no_site), local) = (foto.pos_venda_foto_id.clone(), foto.id.clone()) else {
            return false;
        };

        // 🔑 **A cópia deste computador antes da rede.** A foto que subiu daqui
        // tem o bruto no catálogo; baixá-lo do site era segundos de "não tem
        // preview no cache" — ver `semear_os_trabalhos`.
        if self.semear_o_trabalho_de(&no_site, cx) {
            let previews = self.previews.clone();
            let chave = persistencia::chave_do_trabalho(&local);
            let pronta = cx.background_executor().spawn(async move {
                previews
                    .get_preview(&chave)
                    .ok_or_else(|| "a cópia deste computador não abriu".to_string())
            });
            cx.spawn(async move |raiz, cx| {
                let imagem = pronta.await;
                let _ = raiz.update(cx, |raiz, cx| raiz.entregar_a_copia(local, imagem, cx));
            })
            .detach();
            return true;
        }
        self.pedir_a_copia_de_trabalho(sessao, local, no_site, cx);
        true
    }

    /// Despacha um gesto de triagem para **a grade que está na frente**.
    ///
    /// 🚨 **São duas grades, e nunca as duas ao mesmo tempo**: a do ensaio, que
    /// mostra o que está no site, e a Biblioteca, que é o catálogo desta
    /// máquina. As teclas da legenda
    /// (`1`–`5`, `P`, `Ctrl+A`, `Ctrl+D`, setas) valem nas duas — o que muda é
    /// quem responde.
    fn na_grade(
        &mut self,
        cx: &mut Context<Self>,
        na_sessao: impl FnOnce(&mut Detalhe, &mut Context<Detalhe>),
        na_biblioteca: impl FnOnce(&mut Biblioteca, &mut Context<Biblioteca>),
    ) {
        match self.tela {
            Tela::Sessao => self.detalhe.update(cx, na_sessao),
            Tela::Biblioteca => self.biblioteca.update(cx, na_biblioteca),
            // 🔑 **A tira classifica como a galeria** (dono, 27/set/2026: *"os
            // dois estão em sintonia"*): a nota, o `P` e o `X` valem para as
            // marcadas da tira, se a aberta está entre elas, ou só para a
            // aberta (`Revelacao::alvos_dos_atalhos`). No Comparar (`⇧C`),
            // para a foto escolhida. Sempre pelas regras e avisos da sessão, e
            // sem mexer na seleção dela (`Detalhe::nas_fotos`).
            Tela::Revelacao if self.sessao_aberta.is_some() => {
                let revelacao = self.revelacao.read(cx);
                let alvos = match revelacao.escolhida_no_comparar() {
                    Some(id) => vec![id],
                    None => revelacao.alvos_dos_atalhos(),
                };
                if alvos.is_empty() {
                    return;
                }
                self.detalhe
                    .update(cx, |tela, cx| tela.nas_fotos(&alvos, cx, na_sessao));
                self.sincronizar_a_tira(Some(&alvos), cx);
            }
            _ => {}
        }
    }

    /// A tira da Revelação copia da grade da sessão a nota e a situação destas
    /// fotos (`None`: de todas as da tira) — as duas mostram o mesmo.
    pub(super) fn sincronizar_a_tira(&mut self, ids: Option<&[String]>, cx: &mut Context<Self>) {
        if self.sessao_aberta.is_none() {
            return;
        }
        let todas;
        let ids = match ids {
            Some(ids) => ids,
            None => {
                todas = self.revelacao.read(cx).ids_na_grade();
                &todas
            }
        };
        let da_grade = self.detalhe.read(cx).classificacoes(ids);
        self.revelacao
            .update(cx, |tela, cx| tela.reclassificar(&da_grade, cx));
    }

    /// O passo 6 do fluxo: **o cliente paga no balcão**.
    ///
    /// ⚠️ **Leva a seleção, e não a grade inteira** — ao contrário de publicar.
    /// Negociação é acerto sobre fotos específicas; aplicá-la ao que estivesse
    /// visível daria cortesia a duzentas fotos por um filtro mal escolhido.
    pub fn abrir_balcao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 🚨 **Logado, nada acontece fora de uma sessão.** A guarda fica aqui, e
        // não só no botão: atalho de teclado chega antes de botão, e foi assim
        // que a nota caiu numa grade que ninguém estava vendo.
        if !self.pode_trabalhar() {
            return;
        }
        let fotos = self.biblioteca.read(cx).fotos_selecionadas();
        if fotos.is_empty() {
            return;
        }
        self.no_balcao.abrir((), window, cx);
        self.balcao
            .update(cx, |tela, cx| tela.abrir_para(fotos, window, cx));
        cx.notify();
    }

    pub fn fechar_balcao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 🔑 O foco volta para quem o tinha — a grade da sessão, a tira.
        self.no_balcao.fechar(window, cx);
        // O que foi registrado mudou a foto no site, e a grade mostra o selo do
        // que está lá: reler é o que faz a mudança aparecer.
        self.reler_o_acervo(cx);
        cx.notify();
    }

    /// 🛟 **A rede do foco.** O GPUI chama isto quando o elemento focado some
    /// da árvore e nada mais tem foco. O foco vai para a tela da frente, onde
    /// moram os atalhos dela.
    ///
    /// ⚠️ É rede, não caminho: a sobreposição que fecha pelo
    /// [`crate::modal::Modal`] devolve o foco **para onde ele estava** (a foto
    /// da tira, o campo da busca), e a rede só sabe a tela. Por isso cada
    /// queda é contada, e os testes de ponta a ponta recusam seguir com ela.
    fn foco_perdido(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focos_perdidos += 1;
        eprintln!(
            "⚠️ [Foco] caiu num elemento que sumiu — devolvido à tela {:?}",
            self.tela
        );
        let foco = self.foco_da_tela(cx);
        window.focus(&foco, cx);
    }

    /// Antes de a conta entrar, o foco mora num campo da porta.
    #[cfg(test)]
    pub(crate) fn foco_na_porta(&self, window: &Window, cx: &App) -> bool {
        self.sessao.is_none() && self.entrada.read(cx).tem_foco(window, cx)
    }

    /// O foco da raiz — tudo o que a janela principal desenha está dentro dele.
    #[cfg(test)]
    pub(crate) fn foco_da_raiz(&self) -> &FocusHandle {
        &self.foco
    }

    /// Quem recebe as teclas da tela da frente.
    fn foco_da_tela(&self, cx: &App) -> FocusHandle {
        match self.tela {
            Tela::Caixa if !self.caixa.read(cx).flutuante() => self.caixa.read(cx).foco(),
            Tela::NovaSessao => gpui_kit::Focusable::focus_handle(self.nova_sessao.read(cx), cx),
            Tela::Backup => self.backup.read(cx).foco(),
            Tela::Agenda => self.agenda.read(cx).foco.clone(),
            _ => self.foco.clone(),
        }
    }

    pub fn no_balcao(&self) -> bool {
        self.no_balcao.esta_aberto()
    }

    /// Espera a resposta de `quantas` pedidos do mesmo tipo, na conta certa.
    ///
    /// 🚨 **Só envio conta como envio** ([`PedidoDeFoto::natureza`]): é a conta
    /// das sincronias que a bandeja chama de "Subindo", que o canto mostra como
    /// "N envios na fila" e que o G9 consulta para não deixar o app sair. Um
    /// download ali fazia as três mentirem (achado pelo estresse, 17/set/2026).
    fn esperar_o_site(&mut self, pedido: PedidoDeFoto, quantas: usize, cx: &mut Context<Self>) {
        match pedido.natureza() {
            Natureza::Envio => self.esperar_a_sincronia(quantas, cx),
            Natureza::Leitura => self.esperar_as_baixas(quantas, cx),
        }
    }

    /// Espera o site responder e relê o catálogo quando alguma foto muda de
    /// lado — é o que traz o id remoto para a tela.
    ///
    /// `quantas` é o número de pedidos que acabaram de sair. Ele **soma** ao que
    /// já estava pendente, e o laço só desliga quando a conta zera: quem manda
    /// dez fotos espera dez respostas, e não uma.
    ///
    /// 🚨 **Sem teto: o laço só para quando a conta zera.** Havia um — 30 s
    /// por resposta esperada —, e ele prendia o contador: o `reqwest` da API
    /// espera até 180 s **por pedido**, e salvar uma foto são três deles
    /// (original, bilhete, JPEG). A resposta que chegava depois do teto ficava
    /// no canal sem ninguém para lê-la, e com ela o botão parado em "Salvando
    /// 0/1", o salvar recusando clique novo e o G9 segurando a janela escondida
    /// para sempre (achado pelo estresse, 17/set/2026). Toda porta de verdade
    /// responde cada pedido — com sucesso ou `Falhou` —, então esperar é
    /// seguro, e custa uma pergunta a cada 100 ms.
    fn esperar_a_sincronia(&mut self, quantas: usize, cx: &mut Context<Self>) {
        self.sincronias_pendentes += quantas;
        self._sincronia = Some(cx.spawn(async move |raiz, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(100))
                .await;
            let Ok(acabou) = raiz.update(cx, |raiz, cx| {
                raiz.colher_sincronia(cx);
                raiz.sincronias_pendentes == 0
            }) else {
                return;
            };
            if acabou {
                return;
            }
        }));
    }

    /// 📴 **A vigia da fila de sincronização**, a cada segundo enquanto o app
    /// estiver aberto: passa à colheita as respostas do que a fila levou ao
    /// site, e acende o selo do rodapé quando a rede cai ou a fila muda.
    ///
    /// 🔑 Um segundo, e não um quadro: o selo é aviso, e o que sobe pela fila
    /// não tem pressa de tela — tem pressa de não se perder.
    fn vigiar_a_fila(&mut self, cx: &mut Context<Self>) {
        let Some(fila) = crate::sincronizacao::a_do_app() else {
            return;
        };
        fila.mandar_ecos_para(self.ecos_da_fila.0.clone());
        self._vigia_da_fila = Some(cx.spawn(async move |raiz, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            if raiz.update(cx, |raiz, cx| raiz.olhar_a_fila(cx)).is_err() {
                return;
            }
        }));
    }

    fn olhar_a_fila(&mut self, cx: &mut Context<Self>) {
        // As respostas entram pelo canal de sempre, e a conta cresce junto:
        // sem isso a colheita contaria um eco como a resposta de um pedido
        // de agora, e pararia antes dela.
        let mut chegaram = 0;
        while let Ok(recado) = self.ecos_da_fila.1.try_recv() {
            // 📸 A sessão criada sem rede chegou ao site: o QR do bot já existe.
            let criada = match &recado {
                PosVendaRecado::Criada(galeria) => Some(galeria.id.clone()),
                PosVendaRecado::Json {
                    rotulo: "fila",
                    resultado: Ok(valor),
                } => valor
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                _ => None,
            };
            if let Some(id) = criada {
                self.detalhe
                    .update(cx, |tela, cx| tela.sessao_chegou_ao_site(&id, cx));
            }
            // ❌ A rejeição da nuvem feita sem rede chegou ao site: o resgate.
            if let PosVendaRecado::ResgateDaRejeitada {
                foto_no_site,
                arquivo,
                parametros,
                galeria_id,
            } = &recado
            {
                let (ajustes, corte) = crate::revelacao::persistencia::de_json(parametros);
                self.resgatar(
                    vec![crate::app::resgate::AFotoQueVolta {
                        no_site: foto_no_site.clone(),
                        arquivo: arquivo.clone(),
                        ajustes,
                        corte,
                        galeria: galeria_id.clone(),
                    }],
                    cx,
                );
                continue;
            }
            let _ = self.sincronias.0.send(recado);
            chegaram += 1;
        }
        if chegaram > 0 {
            self.esperar_a_sincronia(chegaram, cx);
        }
        let Some(fila) = crate::sincronizacao::a_do_app() else {
            return;
        };
        let agora = fila.situacao();
        let antes = self.situacao_da_fila;
        if agora == antes {
            return;
        }
        // 💾 O disco recusou guardar: o aviso que pede o operador agora.
        if agora.sem_disco && !antes.sem_disco {
            crate::sons::soar(
                crate::sons::Evento::Falha,
                "Disco cheio",
                "libere espaço para o app guardar o trabalho",
                cx,
            );
            self.avisar_em_toast(
                "O disco está cheio: o que foi feito sem internet ainda não está guardado neste \
                 computador. Libere espaço e não feche o app — ele guarda sozinho em seguida."
                    .into(),
                true,
                cx,
            );
        }
        // A rede caiu, ou voltou: um aviso só, na transição.
        match (
            antes.sem_rede_desde.is_some(),
            agora.sem_rede_desde.is_some(),
        ) {
            (false, true) => {
                crate::sons::soar(
                    crate::sons::Evento::Falha,
                    "Sem internet",
                    "o trabalho continua e fica guardado",
                    cx,
                );
                self.avisar_em_toast(
                    "Sem internet: o trabalho continua. Tudo fica guardado e sobe quando a rede voltar."
                        .into(),
                    false,
                    cx,
                );
            }
            (true, false) => {
                let texto = if agora.pendentes > 0 {
                    format!(
                        "A internet voltou: enviando {} alteração(ões) guardadas.",
                        agora.pendentes
                    )
                } else {
                    "A internet voltou.".to_string()
                };
                self.avisar_em_toast(texto, false, cx);
            }
            _ => {}
        }
        // 🔁 **A fila esvaziou, ou o site recusou um gesto**: a sessão aberta
        // e o caixa releem — o que a tela mostrava somado da fila passa a vir
        // do site, e o gesto recusado deixa de aparecer como feito.
        if (antes.pendentes > 0 && agora.pendentes == 0) || agora.conflitos > antes.conflitos {
            self.pedir_releitura_da_galeria(cx);
            self.caixa.update(cx, |caixa, cx| caixa.reler_se_aberto(cx));
            self.caixa_flutuante
                .update(cx, |caixa, cx| caixa.reler_se_aberto(cx));
        }
        if agora.conflitos > antes.conflitos {
            self.avisar_em_toast(
                "O site recusou uma alteração guardada sem internet — veja em Sincronização, no rodapé."
                    .into(),
                true,
                cx,
            );
        }
        self.situacao_da_fila = agora;
        cx.notify();
    }

    /// Drena o que o site respondeu. Devolve se não há mais o que esperar.
    pub(crate) fn colher_sincronia(&mut self, cx: &mut Context<Self>) -> bool {
        let _t = crate::regua::trecho("raiz: respostas do site");
        let mut mudou = false;
        while let Ok(recado) = self.sincronias.1.try_recv() {
            // A conciliação só conta respostas: o id da negociada não é dela.
            let recado = recado.sem_o_id();
            // 🔑 **Todo recado fecha o pedido que o gerou.** É a conta que
            // mantém o laço de pé até a última foto do lote responder — e o
            // `saturating_sub` é o que impede uma resposta a mais (um recado
            // que ninguém pediu) de a fazer dar a volta.
            self.sincronias_pendentes = self.sincronias_pendentes.saturating_sub(1);
            // 📤 **Uma resposta chegou, e ela tem nome**: a esteira abre a vaga
            // daquele trabalho e manda o próximo. Quem reabastece é a resposta,
            // nunca o relógio — e o que não é dela (uma negociação, um "tirar
            // do site") não mexe na conta.
            let desfecho = match &recado {
                PosVendaRecado::ClassificadaSubiu { foto_id, .. } => {
                    self.esteira.respondeu(foto_id, false)
                }
                PosVendaRecado::RevelacaoSalva { foto_no_site } => {
                    self.esteira.respondeu(foto_no_site, false)
                }
                // 📴 O site não respondeu e o envio ficou na fila: a vaga da
                // esteira abre, sem falha — quem repete agora é a fila.
                PosVendaRecado::GuardadoParaDepois { alvo, .. } => {
                    self.esteira.respondeu(alvo, false)
                }
                // A foto foi tirada do site por uma rejeição: não há o que
                // repetir — ver `largar_o_que_ia_para`.
                PosVendaRecado::EnvioFalhou { alvo, .. } if self.tiradas_do_site.contains(alvo) => {
                    self.esteira.respondeu(alvo, false)
                }
                // 🌪️ A piscada da rede (sem resposta, 5xx) ganha mais fôlego
                // que a recusa de regra — ver `envios::TENTATIVAS_NA_PISCADA`.
                PosVendaRecado::EnvioFalhou { alvo, frase } => self.esteira.respondeu_falha(
                    alvo,
                    infrastructure::pos_venda::http::erro_passageiro(frase),
                ),
                _ => crate::envios::Desfecho::NaoEraMeu,
            };
            let vai_repetir = self.cuidar_da_repeticao(&desfecho, cx);
            if self.esteira.andando() {
                self.despachar_os_envios(cx);
            }
            match recado {
                PosVendaRecado::Sincronizou => {
                    self.ultimo_envio = Some(chrono::Utc::now().timestamp());
                    // 🧾 **O caixa aberto relê quando a gravação volta** (#44).
                    // A conciliação (`conciliar_o_que_subiu`) manda o `B` dado
                    // durante a subida por fora da grade: a grade já mostrava
                    // o `B` desde a tecla, o retrato dela não muda quando o
                    // site grava, e o caixa flutuante — que relê pelo retrato —
                    // ficava com o cupom de antes, cobrando menos fotos do que
                    // o cliente leva (e2e `vender_com_as_fotos_ainda_subindo`).
                    // Aqui o site já gravou: a releitura traz o valor novo.
                    self.caixa.update(cx, |caixa, cx| caixa.reler_se_aberto(cx));
                    self.caixa_flutuante
                        .update(cx, |caixa, cx| caixa.reler_se_aberto(cx));
                    mudou = true
                }
                PosVendaRecado::Excluiu => {
                    self.ultimo_envio = Some(chrono::Utc::now().timestamp());
                    self.pedir_releitura_da_galeria(cx);
                    mudou = true
                }
                // 🔑 O mesmo desfecho do `Sincronizou`, com nome: o catálogo
                // mudou e a grade relê. O nome serviu à esteira, acima.
                PosVendaRecado::ClassificadaSubiu {
                    foto_id,
                    parametros,
                } => {
                    self.parametros_que_subiram
                        .insert(foto_id.clone(), parametros);
                    self.recem_subidas.insert(foto_id);
                    self.ultimo_envio = Some(chrono::Utc::now().timestamp());
                    // 🚨 **A galeria também relê.** A releitura do acervo tira
                    // a foto das locais (ela ganhou id remoto); sem reler o
                    // site, ela não entra do outro lado — e a grade da sessão
                    // esvaziava a cada foto que subia, com as teclas sem ter
                    // onde cair (dono, 21/set/2026: *"não estou conseguindo
                    // classificar e nem sinalizar"*).
                    self.pedir_releitura_da_galeria(cx);
                    mudou = true
                }
                // 🔑 O revelado entrou no lugar do original: a sessão relê,
                // e é a releitura que troca a miniatura da grade pela foto
                // revelada. Sem ela o operador salvaria e continuaria vendo o
                // "antes" — o pior desfecho, porque parece que não salvou.
                PosVendaRecado::RevelacaoSalva { foto_no_site }
                    if self.parametros_mudaram_no_envio(&foto_no_site) =>
                {
                    // 🚨 **A revelação mudou enquanto a foto subia** — um "Zerar"
                    // ou "Sincronizar" no meio do envio. O servidor tem a de
                    // antes; a nova fica pendente (fila, depósito e prévia
                    // local), e o próximo "Salvar" a leva. Dar baixa aqui era
                    // perdê-la em silêncio.
                    self.reenviar_se_pedido(&foto_no_site, cx);
                    self.detalhe
                        .update(cx, |tela, cx| tela.revelada_subiu(&foto_no_site, cx));
                    self.ultimo_envio = Some(chrono::Utc::now().timestamp());
                    self.recontar_o_que_falta_subir(cx);
                    self.pedir_releitura_da_galeria(cx);
                    self.contar_o_salvar(false, cx);
                    mudou = true;
                }
                PosVendaRecado::RevelacaoSalva { foto_no_site } => {
                    // 🔑 **Subiu: sai do depósito.** A partir daqui a revelação
                    // desta foto é a do servidor, e deixá-la também aqui faria
                    // a abertura seguinte preferir uma cópia que ninguém mais
                    // atualiza — a foto voltaria ao que era antes do envio no
                    // dia em que a galeria mudasse por outra tela.
                    self.a_subir.retain(|(ja, _, _)| ja != &foto_no_site);
                    // E das guias de trás: a resposta pode chegar depois de o
                    // operador trocar de guia.
                    self.guias.deu_baixa(&foto_no_site);
                    // 🔑 **A prévia local sai junto.** Ela existia porque o
                    // servidor ainda não tinha a revelação; agora tem, e é ele
                    // quem manda — uma cópia local que ninguém mais atualiza
                    // faria a grade mostrar para sempre a revelação deste
                    // momento. É o `apagarPreviaLocal` da web.
                    // ⚠️ **Mas só quando a miniatura nova chegar** — quem avisa
                    // é a grade (`PreviaLocalVencida`), pela função de sempre
                    // (`esquecer_a_previa_local`). Apagar aqui deixava a grade
                    // na miniatura antiga da galeria até o download terminar.
                    // 🚨 **A miniatura da grade é a de antes do envio** (dono,
                    // 18/set/2026: *"não travou, mas não fez a atualização das
                    // miniaturas"*). A foto no site é a revelada agora;
                    // `revelada_subiu` esquece a guardada **e** pede a nova —
                    // só a desta foto.
                    self.detalhe
                        .update(cx, |tela, cx| tela.revelada_subiu(&foto_no_site, cx));
                    self.gravador.esquecer_do_site(foto_no_site);
                    self.ultimo_envio = Some(chrono::Utc::now().timestamp());
                    self.recontar_o_que_falta_subir(cx);
                    // ⚠️ **Uma releitura da galeria por foto é uma ida à rede
                    // por foto** — com um lote de vinte, vinte aberturas
                    // completas enquanto o operador tenta trabalhar. A releitura
                    // é agrupada pelo mesmo motivo da do acervo.
                    self.pedir_releitura_da_galeria(cx);
                    // 🚨 **Quem avisa é o fim do lote, e não cada foto**: com
                    // vinte no ar seriam vinte toasts, e o operador já está com
                    // o próximo cliente.
                    self.contar_o_salvar(false, cx);
                    mudou = true;
                }
                // 🚨 **A falha de um envio, com o nome de quem falhou.**
                //
                // ⚠️ **Enquanto a esteira vai repetir, a tela não diz nada**: um
                // 502 que passa na segunda tentativa não é notícia para quem
                // está com o cliente na frente, e um toast por tentativa seria
                // três interrupções por foto de rede ruim. O que o operador
                // precisa saber é o que **ficou para trás**, e isso vem abaixo.
                // 🔑 O envio que já estava no ar quando a rejeição tirou a foto
                // do site: o 404 dele é o desfecho esperado, e não recusa.
                PosVendaRecado::EnvioFalhou { alvo, .. }
                    if self.tiradas_do_site.contains(&alvo) =>
                {
                    self.parametros_no_ar.remove(&alvo);
                    self.subindo_sozinhas.remove(&alvo);
                    self.gestos_na_subida.esquecer(&alvo);
                    self.tirar_do_lote_do_salvar(cx);
                    self.recontar_o_que_falta_subir(cx);
                }
                PosVendaRecado::EnvioFalhou { alvo, frase } => {
                    if vai_repetir {
                        continue;
                    }
                    // A revelação que falhou não está mais no ar; a de um
                    // "Salvar" feito enquanto ela subia ainda tem a vez dela.
                    self.parametros_no_ar.remove(&alvo);
                    self.reenviar_se_pedido(&alvo, cx);
                    // Uma falha definitiva não pode bloquear uma nova
                    // tentativa depois que o operador corrigir a causa —
                    // especialmente ao classificar uma foto que falhou sem
                    // nota durante a importação assíncrona.
                    self.subindo_sozinhas.remove(&alvo);
                    self.gestos_na_subida.esquecer(&alvo);
                    self.contar_o_salvar(true, cx);
                    // 🔑 **Nada some em silêncio** (G7): a recusa fica no
                    // canto até alguém olhar, além do aviso na tela — e
                    // agora com o **nome do arquivo**, que é o que permite ao
                    // operador achar a foto e repetir o gesto nela.
                    let recusa = format!(
                        "{}: {frase}",
                        self.nome_no_site(&alvo, cx).unwrap_or_else(|| alvo.clone())
                    );
                    crate::telemetria::avisar!("⚠️ [Envio] recusado — {recusa}");
                    self.recusas.push(recusa.clone());
                    self.avisar_falha(recusa, cx);
                }
                // 📴 Guardado para depois: nada falhou e nada subiu. A foto
                // segue "No disco", a revelação segue no depósito, e o selo do
                // rodapé conta o que espera a rede.
                PosVendaRecado::GuardadoParaDepois { alvo, .. } => {
                    self.parametros_no_ar.remove(&alvo);
                    self.subindo_sozinhas.remove(&alvo);
                    self.gestos_na_subida.esquecer(&alvo);
                    self.tirar_do_lote_do_salvar(cx);
                    self.recontar_o_que_falta_subir(cx);
                    mudou = true;
                }
                PosVendaRecado::Falhou(erro) => {
                    self.contar_o_salvar(true, cx);
                    // 🔑 **Nada some em silêncio** (G7): a recusa fica no
                    // canto até alguém olhar, além do aviso na tela.
                    self.recusas.push(erro.clone());
                    self.avisar_falha(erro, cx);
                }
                // Os outros recados são de quem os pediu: esta raiz só sincroniza.
                _ => {}
            }
        }
        if mudou {
            // 🔑 A releitura é o que traz o id remoto para a tela. Sem ela a foto
            // está no site e a grade não sabe — e o próximo gesto que dependa
            // disso (tirar do storage, negociar) não teria em quem cair.
            //
            // ⚠️ **Agrupada**: uma por resposta travava a Biblioteca no meio de
            // um lote grande. Ver `pedir_releitura_do_acervo`.
            self.pedir_releitura_do_acervo(cx);
        }
        // Uma só rodada de colheita por resposta: quem manda mais fotos religa
        // o laço.
        mudou
    }

    /// A cópia de trabalho do passo 11 chegou — para a Revelação, para a tela
    /// do cliente, ou para as duas.
    ///
    /// Chega pelo canal dos downloads (`resolucao_cheia`), e não pelo das
    /// sincronias: baixar não é enviar.
    /// A cópia de trabalho de uma foto do site chegou: decodificar e guardar
    /// **em segundo plano**, e só a entrega fica na thread da interface.
    ///
    /// 🚨 **Decodificar e gravar aqui travava a tela** (dono, 2026-09-22: *"com
    /// a tela do cliente aberta, resolvi mexer a exposição no modo revelação"* —
    /// e o GNOME disse que o app não respondia). Cada cópia de 2048 px é um JPEG
    /// para decodificar e um `save_preview` que recodifica e escreve no SQLite:
    /// ~300 ms por foto, medidos pelo vigia, em série, a cada troca de foto
    /// durante o arrasto. Numa máquina mais lenta isso passa do limite em que o
    /// sistema pergunta se o app morreu.
    pub(super) fn receber_a_copia_de_trabalho(
        &mut self,
        foto_id: String,
        bytes: Vec<u8>,
        cx: &mut Context<Self>,
    ) {
        let previews = self.previews.clone();
        let chave = persistencia::chave_do_trabalho(&foto_id);
        let pronta = cx.background_executor().spawn(async move {
            let imagem = image::load_from_memory(&bytes).map_err(|e| e.to_string());
            // 🔑 **Vai para o cache antes de ir para a tela.** É o que faz a
            // seta de volta não pagar outro download: o L1 responde na hora e
            // o L2 (SQLite) atravessa o fechar do app. A chave é a do bruto,
            // separada da miniatura da galeria — ver
            // `persistencia::chave_do_trabalho`. ⚠️ Falha de gravação não
            // impede de mostrar: o cache é acelerador.
            if let Ok(imagem) = &imagem {
                let _ = previews.save_preview(&chave, imagem);
            }
            imagem
        });
        cx.spawn(async move |raiz, cx| {
            let imagem = pronta.await;
            let _ = raiz.update(cx, |raiz, cx| raiz.entregar_a_copia(foto_id, imagem, cx));
        })
        .detach();
    }

    /// A cópia decodificada e guardada: à Revelação e à tela do cliente.
    fn entregar_a_copia(
        &mut self,
        foto_id: String,
        imagem: Result<image::DynamicImage, String>,
        cx: &mut Context<Self>,
    ) {
        // 🚨 Decodificar pode falhar — resposta truncada, formato que o
        // `image` não lê. Falhar aqui deixa a foto como estava (vazia), que é o
        // mesmo desfecho de não ter pedido: ruim, e honesto.
        let imagem = match imagem {
            Ok(imagem) => imagem,
            Err(erro) => {
                self.biblioteca.update(cx, |tela, cx| {
                    tela.avisar(format!("a foto do site não abriu: {erro}"), cx)
                });
                return;
            }
        };
        // 🖥️ A segunda tela pode estar esperando esta cópia.
        let para_o_cliente = self.cliente_pedindo.as_deref() == Some(foto_id.as_str());
        if crate::depuracao::vigia::ligado() {
            eprintln!(
                "[cliente] chegou a cópia de {foto_id} (a tela do cliente espera {:?})",
                self.cliente_pedindo
            );
        }
        // A seta pode ter andado enquanto o download vinha: não é erro, é o
        // motivo de o id vir junto.
        let _aproveitou = self
            .revelacao
            .update(cx, |tela, cx| tela.receber_pixels(&foto_id, imagem, cx));
        if para_o_cliente {
            self.cliente_pedindo = None;
            self.atualizar_o_cliente(false, cx);
        }
    }

    pub fn tela(&self) -> Tela {
        self.tela
    }

    /// Quantas respostas do site ainda faltam — é o que mantém o laço de pé.
    #[cfg(test)]
    pub(crate) fn sincronias_pendentes(&self) -> usize {
        self.sincronias_pendentes
    }

    /// Por onde o site responde — para o estresse mandar recados que ninguém
    /// pediu (um eco atrasado) e conferir que o contador não dá a volta.
    #[cfg(test)]
    pub(crate) fn canal_da_sincronia_para_teste(&self) -> Sender<PosVendaRecado> {
        self.sincronias.0.clone()
    }

    /// Leva a foto selecionada na Biblioteca para a Revelação.
    ///
    /// A seleção é **copiada**, e não compartilhada: as duas telas escolhem
    /// fotos por razões diferentes — na Biblioteca escolher é comparar, na
    /// Revelação é editar. Um estado só faria mudar de foto na grade trocar,
    /// silenciosamente, a foto que está sendo editada.
    ///
    /// Sem seleção não faz nada, e o botão que chama isto fica desligado — a
    /// Revelação vazia não responde nenhuma pergunta.
    pub fn revelar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 🚨 **Logado, nada acontece fora de uma sessão.** A guarda fica aqui, e
        // não só no botão: atalho de teclado chega antes de botão, e foi assim
        // que a nota caiu numa grade que ninguém estava vendo.
        if !self.pode_trabalhar() {
            return;
        }
        let Some(foto) = self.biblioteca.read(cx).foto_selecionada() else {
            return;
        };
        // A lista que a grade estava mostrando vai junto: é ela que as setas e o
        // filmstrip da Revelação percorrem. A posição é a da foto escolhida
        // **dentro dela** — e não o índice no acervo, que com filtro ativo
        // apontaria para outra foto.
        let acervo = self.biblioteca.read(cx).fotos_visiveis();
        let posicao = acervo
            .iter()
            .position(|outra| outra.id == foto.id)
            .unwrap_or(0);

        // 📸 Passo 11 — os pixels do storage, quando o cache não tem o bruto —
        // é pedido por `AbriuOutraFoto`, que `abrir_no_acervo` emite.
        crate::desempenho::operacao(crate::desempenho::Operacao::AberturaDaRevelacao);
        self.revelacao.update(cx, |tela, cx| {
            tela.abrir_no_acervo(acervo, posicao, window, cx)
        });
        self.tela = Tela::Revelacao;
        self.recontar_o_que_falta_subir(cx);
        // 🚨 O foco volta para a raiz a cada troca de tela, e não só na abertura.
        // Quem usou o campo de busca deixou o foco **nele** — e ele para de ser
        // renderizado ao entrar na Revelação. O caminho de foco fica apontando um
        // elemento que não está mais na tela, e as teclas da raiz somem: buscar
        // uma foto antes de revelar desligaria o `Cmd+Z`, sem nenhuma pista da
        // relação entre as duas coisas.
        window.focus(&self.foco, cx);
        cx.notify();
    }

    /// Leva para a folha de impressão o que a Biblioteca está mostrando.
    ///
    /// 🔑 **O acervo que vai é o filtrado, e a foto selecionada é quem começa a
    /// coleção** — as duas coisas são o que o legado faz ao entrar no módulo de
    /// impressão. Sem seleção o botão fica desligado, como o da Revelação: uma
    /// folha vazia não responde nenhuma pergunta, e os botões de coleção lá
    /// dentro só valem depois de a tela existir.
    pub fn imprimir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 🚨 Logado, nada acontece fora de uma sessão — ver `pode_trabalhar`.
        if !self.pode_trabalhar() {
            return;
        }
        let escolhidas = self.biblioteca.read(cx).ids_selecionados();
        if escolhidas.is_empty() {
            return;
        }
        let acervo = self.biblioteca.read(cx).fotos_visiveis();

        self.impressao
            .update(cx, |tela, cx| tela.abrir(acervo, escolhidas, cx));
        self.tela = Tela::Impressao;
        // O mesmo motivo da Revelação: o foco pode ter ficado no campo de busca,
        // que para de ser renderizado aqui — e as teclas da raiz sumiriam.
        window.focus(&self.foco, cx);
        cx.notify();
    }

    /// Sair da Revelação **grava o que estiver pendente**.
    ///
    /// 🚨 Sem isto, arrastar um slider e apertar `Esc` dentro dos 500 ms de
    /// espera perderia o ajuste: a tela sai, a espera continua contando, e quem
    /// olha a Biblioteca não tem como saber que a última coisa que fez não foi
    /// guardada. É a terceira porta — as outras duas são a própria espera e a
    /// troca de foto.
    /// Volta para a grade — que é a do ensaio quando há um.
    ///
    /// 🔑 **São quatro telas** (decisão do dono, 6/set/2026): a lista de
    /// sessões, a sessão (onde se escolhe com o cliente e se negocia), a
    /// revelação e a impressão. "Biblioteca" não é uma delas: ela é a grade
    /// **dentro** da sessão — o catálogo desta máquina, recortado pelo ensaio
    /// que está aberto.
    pub fn voltar_para_biblioteca(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sair_da_revelacao(cx);
        window.focus(&self.foco, cx);
    }

    /// A volta, sem a janela na mão — é o que o fim do salvar usa.
    fn sair_da_revelacao(&mut self, cx: &mut Context<Self>) {
        let aberta = self.revelacao.update(cx, |tela, _cx| {
            tela.gravar_o_que_estiver_pendente();
            // A prévia local da foto que estava aberta — é ela que a grade da
            // sessão mostra até a revelação subir. Ver
            // `Revelacao::guardar_a_revelada_no_cache`.
            tela.guardar_a_revelada_no_cache();
            tela.foto_aberta().map(|f| f.id.clone())
        });
        self.trazer_da_revelacao_as_que_subiram(cx);
        // 🚨 **E a grade precisa saber que ela mudou** (dono, 18/set/2026:
        // *"quando eu mando sincronizar os efeitos na revelação e volto para a
        // galeria, a primeira foto não é atualizada"*). A foto do palco não
        // entra no lote do "Sincronizar" — ela já está com a revelação, e o laço
        // a pula —, então ninguém avisava a grade a respeito dela. A prévia
        // acabou de ser gravada acima; o que faltava era o recado.
        if let Some(id) = aberta {
            let na_grade = persistencia::id_no_site(&id).unwrap_or(&id).to_string();
            self.detalhe
                .update(cx, |tela, _| tela.revelada_chegou(&na_grade));
        }
        self.guardar_os_parametros_do_site(cx);
        // A grade da sessão diz quais ficaram "não salvas" — os gestos da
        // Revelação mudaram o depósito sem ninguém recontar.
        self.recontar_o_que_falta_subir(cx);
        // E de volta: o recorte e as marcadas da tira ficam na grade da sessão.
        //
        // 🚨 **Só vindo da Revelação.** Da impressão (o "Voltar" do cabeçalho)
        // a tira não tem nada a dizer, e copiá-la trocava o recorte e a
        // seleção da grade pelos de uma revelação que já tinha acabado.
        if self.sessao_aberta.is_some() && self.tela == Tela::Revelacao {
            let (recorte, marcadas) = {
                let revelacao = self.revelacao.read(cx);
                (revelacao.recorte(), revelacao.marcadas_na_grade())
            };
            self.detalhe.update(cx, |tela, cx| {
                tela.filtrar(recorte, cx);
                tela.marcar_ids(&marcadas, cx);
            });
        }
        self.tela = if self.sessao_aberta.is_some() {
            Tela::Sessao
        } else {
            Tela::Biblioteca
        };
        self.atualizar_o_cliente(true, cx);
        cx.notify();
    }

    /// Manda para o site os próximos trabalhos da esteira — até `EM_VOO` no ar.
    ///
    /// 🔑 **É a única porta de saída dos envios com imagem**: o passo 3 e o
    /// "Salvar na galeria" empurram trabalhos, e quem decide *quando* eles saem
    /// é a esteira. Ver `crate::envios`.
    fn despachar_os_envios(&mut self, cx: &mut Context<Self>) {
        let Some(sessao) = self.sessao().cloned() else {
            return;
        };
        let canal = self.sincronias.0.clone();
        self.esteira
            .despachar(self.publicador.as_ref(), &sessao, &canal);
        cx.notify();
    }

    /// Uma resposta do lote do "Salvar e sair" chegou.
    ///
    /// 🔑 **A tela já saiu** — o lote sobe em segundo plano (ver
    /// [`Self::salvar_na_galeria`]). O que sobra para cá é contar, e dizer no
    /// fim o que aconteceu: uma frase por **lote**, e não uma por foto. Com
    /// vinte fotos, vinte toasts seriam vinte interrupções para o operador que
    /// já está com o próximo cliente.
    fn contar_o_salvar(&mut self, falhou: bool, cx: &mut Context<Self>) {
        let Some((_, feitas, falha)) = self.lote_no_ar.as_mut() else {
            return;
        };
        *feitas += 1;
        *falha |= falhou;
        self.fechar_o_lote_se_acabou(cx);
    }

    /// Uma foto saiu do lote do "Salvar" sem resposta a dar — a que o operador
    /// rejeitou enquanto esperava a vez. O lote fica menor, e não "falhou".
    fn tirar_do_lote_do_salvar(&mut self, cx: &mut Context<Self>) {
        let Some((total, _, _)) = self.lote_no_ar.as_mut() else {
            return;
        };
        *total = total.saturating_sub(1);
        self.fechar_o_lote_se_acabou(cx);
    }

    fn fechar_o_lote_se_acabou(&mut self, cx: &mut Context<Self>) {
        let Some((total, feitas, falha)) = self.lote_no_ar else {
            return;
        };
        if feitas < total {
            return;
        }
        self.lote_no_ar = None;
        // ⚠️ **Falha não vira toast aqui**: cada recusa já foi para o canto dos
        // envios com a frase do site, que é onde o operador a encontra depois.
        // Um toast a mais diria a mesma coisa num lugar que some.
        if !falha && total > 0 {
            let texto = if total == 1 {
                "revelação salva na galeria".to_string()
            } else {
                format!("{total} revelações salvas na galeria")
            };
            crate::sons::soar(
                crate::sons::Evento::RevelacoesSalvas,
                "Fotos salvas",
                &texto,
                cx,
            );
            self.avisar_onde_esta_olhando(texto, cx);
        }
    }

    /// 🚨 **A foto rejeitada saiu do site, e o que ia para ela ficava na fila.**
    ///
    /// Visto rodando o app (27/set/2026): "Sincronizar 48", "Salvar na galeria",
    /// e o `X` numa das fotos enquanto o lote esperava a vez. A rejeição a
    /// tirou do site — certo —, mas a revelação dela continuou na fila, bateu
    /// três vezes num 404 e virou **"1 envio recusado"** em vermelho, com
    /// ocorrência na telemetria, para um gesto certo do operador.
    ///
    /// 🔑 **Cada resposta que deixa de vir é descontada** — do contador do
    /// canto (e do G9, que segura a janela) e do lote do "Salvar". Tirar da
    /// fila sem descontar deixaria o app esperando para sempre.
    pub(crate) fn largar_o_que_ia_para(&mut self, no_site: &str, cx: &mut Context<Self>) {
        self.tiradas_do_site.insert(no_site.to_string());
        self.a_subir.retain(|(ja, _, _)| ja != no_site);
        self.gravador.esquecer_do_site(no_site.to_string());
        let mut sem_resposta = 0;
        if self.esteira.tirar_da_fila(no_site) {
            sem_resposta += 1;
        }
        if self.reenviar_depois.remove(no_site).is_some() {
            sem_resposta += 1;
        }
        for _ in 0..sem_resposta {
            self.sincronias_pendentes = self.sincronias_pendentes.saturating_sub(1);
            self.tirar_do_lote_do_salvar(cx);
        }
        self.recontar_o_que_falta_subir(cx);
        cx.notify();
    }

    /// Traz de volta, para as fotos do site que a raiz guarda, o que a
    /// Revelação ajustou nelas.
    ///
    /// 🚨 **A foto do site não tem linha no catálogo**: o id dela é
    /// `site:<uuid>`, e `save_edits` responde `PhotoNotFound` — calado, porque o
    /// `Gravador` não devolve `Result`. Então o único lugar em que a revelação
    /// dela existe é a cópia em memória, e a cópia da Revelação morre quando a
    /// tela fecha. Sem isto, revelar uma foto do site e apertar Esc perdia tudo:
    /// a próxima abertura remontava o acervo a partir de `fotos_do_site`, que
    /// veio da API.
    ///
    /// ⚠️ **O disco é a outra metade, e é o `Gravador` quem cuida dela**: cada
    /// gesto numa foto do site vai para `revelacoes_do_site`, no mesmo SQLite do
    /// catálogo. Isto aqui é o espelho da tela; aquilo é o que atravessa o
    /// fechar do app.
    fn guardar_os_parametros_do_site(&mut self, cx: &mut Context<Self>) {
        self.levar_os_parametros_para_a_grade(cx);
        if self.fotos_do_site.is_empty() {
            return;
        }
        let parametros: Vec<(String, Ajustes, persistencia::Corte)> = self
            .revelacao
            .read(cx)
            .acervo()
            .iter()
            .filter(|f| persistencia::so_existe_no_site(f))
            .map(|f| {
                (
                    f.id.clone(),
                    persistencia::da_foto(f),
                    persistencia::corte_da_foto(f),
                )
            })
            .collect();
        for (id, ajustes, corte) in parametros {
            if let Some(foto) = self.fotos_do_site.iter_mut().find(|f| f.id == id) {
                persistencia::na_foto(foto, ajustes, corte);
            }
        }
    }

    /// Escreve na grade a revelação que a Revelação deixou em cada foto.
    ///
    /// 🚨 **A tela do cliente lê a foto em foco da grade** (`foto_para_o_cliente`),
    /// e a grade guardava a cópia de antes da revelação: sair do editor fazia o
    /// cliente, que acabou de ver a foto revelada, ver de novo a foto crua — até
    /// a próxima releitura do catálogo, que a foto do site nem tem. Achado pelo
    /// cenário de ponta a ponta da tela do cliente (2026-09-17).
    fn levar_os_parametros_para_a_grade(&mut self, cx: &mut Context<Self>) {
        let parametros: std::collections::HashMap<String, (Ajustes, persistencia::Corte)> = self
            .revelacao
            .read(cx)
            .acervo()
            .iter()
            .map(|f| {
                (
                    f.id.clone(),
                    (persistencia::da_foto(f), persistencia::corte_da_foto(f)),
                )
            })
            .collect();
        self.escrever_na_grade(&parametros, cx);
    }

    /// Escreve revelações na cópia do catálogo que a grade guarda — e de onde a
    /// Revelação abre as fotos locais (`revelar_da_sessao`).
    fn escrever_na_grade(
        &mut self,
        parametros: &std::collections::HashMap<String, (Ajustes, persistencia::Corte)>,
        cx: &mut Context<Self>,
    ) {
        if parametros.is_empty() {
            return;
        }
        let mut mudou = false;
        let todas: Vec<PhotoViewModel> = self
            .biblioteca
            .read(cx)
            .todas_as_fotos()
            .into_iter()
            .map(|mut foto| {
                if let Some((ajustes, corte)) = parametros.get(&foto.id) {
                    let antes = (
                        persistencia::da_foto(&foto),
                        persistencia::corte_da_foto(&foto),
                    );
                    if antes != (*ajustes, *corte) {
                        persistencia::na_foto(&mut foto, *ajustes, *corte);
                        mudou = true;
                    }
                }
                foto
            })
            .collect();
        if mudou {
            self.biblioteca
                .update(cx, |tela, cx| tela.trocar_acervo(todas, cx));
        }
    }

    /// Atende os botões da barra da Revelação que não são dela.
    ///
    /// 🔑 **São os dois últimos botões do editor do site**: o "Baixar" (aqui,
    /// "Baixar como…", que abre a exportação — dono, 10/out/2026) e o "Salvar
    /// na galeria e sair". Valem para a foto aberta, que na Revelação **é** a
    /// seleção — foi ela que trouxe o operador até aqui.
    pub(crate) fn atender_a_revelacao(
        &mut self,
        pedido: PedidoDaRevelacao,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match pedido {
            PedidoDaRevelacao::Sair => self.voltar_para_biblioteca(window, cx),
            PedidoDaRevelacao::TelaDoCliente => self.alternar_cliente(cx),
            PedidoDaRevelacao::ModoDoCliente { grade, por_linha } => {
                self.definir_modo_do_cliente(grade, por_linha, cx)
            }
            PedidoDaRevelacao::SalvarNaGaleria => self.salvar_na_galeria(window, cx),
            PedidoDaRevelacao::Sincronizar => self.sincronizar_revelacao(window, cx),
            PedidoDaRevelacao::ZerarAsMarcadas => self.zerar_as_marcadas(cx),
            PedidoDaRevelacao::Descartar => {
                let ids = self
                    .revelacao
                    .update(cx, |tela, _cx| tela.levar_a_descartar());
                self.descartar_as_edicoes(ids, window, cx);
            }
            // "Baixar como…" da barra (a foto aberta) e "Baixar como… (N)" do
            // menu da tira: a exportação com os alvos dele.
            PedidoDaRevelacao::BaixarComo => {
                let fotos = self.revelacao.update(cx, |tela, _cx| tela.levar_a_baixar());
                if self.pode_trabalhar() && !fotos.is_empty() {
                    self.abrir_a_exportacao(fotos, cx);
                }
            }
            // 📸 Passo 11 a cada troca de foto, e não só na abertura: se o
            // cache local não tem o bruto e a foto está no site, os pixels vêm
            // de lá. A pergunta é feita **depois** de a Revelação abrir a
            // foto, porque é ela quem sabe se sobrou vazio.
            PedidoDaRevelacao::AbriuOutraFoto => {
                self.repor_os_pixels(cx);
                self.medir_o_original(cx);
                // 🚨 **A que saiu acabou de ir para o depósito** (`mostrar`
                // grava antes de trocar): sem recontar, ela ficava fora do
                // "Descartar todas", sem o ponto oco na tira e fora do número
                // do "Salvar" — visto rodando o app, 27/set/2026.
                self.recontar_o_que_falta_subir(cx);
            }
            PedidoDaRevelacao::QueroOBruto => self.pedir_o_bruto(cx),
            PedidoDaRevelacao::EditarFoto => self.editar_a_foto_pedida(cx),
            PedidoDaRevelacao::ExcluirEdicao => self.excluir_a_edicao_pedida(cx),
            PedidoDaRevelacao::GuardarFavoritas => self.guardar_favoritas(cx),
        }
    }

    /// Leva os ajustes da foto aberta para as outras marcadas na tira — o
    /// "Sincronizar" do Lightroom e do site (pedido do dono, 2026-09-05).
    ///
    /// # O que acontece com cada marcada
    ///
    /// A **revelação** dela recebe os grupos escolhidos na caixa e vai para o
    /// catálogo; o que não foi escolhido fica como estava, e o enquadramento
    /// só viaja se o operador o ligou (`sincronizacao::mesclar`). É o que
    /// `colar_revelacao` já fazia sem flags — e com a mesma regra: **cada
    /// foto conserva o próprio corte**, porque gravar sem reenviá-lo apaga o
    /// enquadramento.
    ///
    /// # 🚨 Ele copia parâmetros, e não revela nada
    ///
    /// Até 2026-09-11 a foto que já estava no site era **revelada e subida**
    /// aqui mesmo: baixar o original em resolução cheia, decodificar 24 MP,
    /// codificar um JPEG e enviá-lo — por foto. Sincronizar sete custava
    /// minutos, e o dono estranhou com razão: *"não faz sentido, é somente uma
    /// casca de parâmetros que é passado"*. A web foi corrigida no mesmo dia
    /// (`sincronizar` em `editor.tsx`), e o gesto tem de custar o mesmo nas
    /// duas.
    ///
    /// O trabalho pesado não sumiu — mudou para onde ele é inevitável: o
    /// "Salvar na galeria", que agora sobe a aberta **e** as que ficaram no
    /// depósito (`Gravador::guardadas_do_site`). Até lá a revelação está gravada,
    /// a tira e a grade já mostram o resultado, e o cliente continua vendo o
    /// JPEG de antes — que é exatamente o que "ainda não salvei" significa.
    pub fn sincronizar_revelacao(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // 🚨 Logado, nada acontece fora de uma sessão — ver `pode_trabalhar`.
        if !self.pode_trabalhar() {
            return;
        }
        // O gesto a meio caminho fecha antes: a revelação que viaja é a que o
        // operador está vendo, inclusive o arrasto de meio segundo atrás.
        self.revelacao
            .update(cx, |tela, _cx| tela.gravar_o_que_estiver_pendente());

        let (aberta, ajustes, corte, escolha, alvos) = {
            let revelacao = self.revelacao.read(cx);
            (
                revelacao.foto_aberta().cloned(),
                revelacao.ajustes(),
                revelacao.corte(),
                revelacao.escolha_da_sincronizacao(),
                revelacao.alvos_da_sincronizacao(),
            )
        };
        let Some(aberta) = aberta else {
            return;
        };
        if alvos.len() < 2 || !escolha.tem_algo() {
            return;
        }

        let mut gravadas: Vec<(String, Ajustes, persistencia::Corte)> = Vec::new();
        for alvo in &alvos {
            // A aberta já está no banco com o que está na tela: reescrevê-la
            // aqui seria gravar o que o autosave acabou de gravar.
            if alvo.id == aberta.id {
                continue;
            }
            let finais = sincronizacao::mesclar(persistencia::da_foto(alvo), ajustes, &escolha);
            let corte_final = if escolha.enquadramento {
                corte
            } else {
                persistencia::corte_da_foto(alvo)
            };
            // 🚨 **Só a revelação.** Para a que só existe no site isto a põe no
            // depósito; para a do catálogo, no catálogo. Nos dois casos o que
            // está no servidor continua sendo o JPEG de antes — e é por isso
            // que o aviso abaixo diz onde elas estão.
            self.gravador.gravar(alvo.id.clone(), finais, corte_final);
            gravadas.push((alvo.id.clone(), finais, corte_final));

            // A que já tem lugar na galeria entra na fila de envio.
            if let Some(no_site) = alvo.pos_venda_foto_id.clone() {
                self.enfileirar_para_subir(
                    no_site,
                    finais,
                    persistencia::para_crop_settings(&corte_final),
                );
            }
        }

        // 🔑 As cópias da tira e a grade ficaram velhas: sem isto a seta
        // seguinte abriria a foto sincronizada com os sliders de antes.
        self.revelacao
            .update(cx, |tela, cx| tela.aplicar_sincronizadas(&gravadas, cx));
        // 🚨 **E as miniaturas, senão nada muda na tela** (dono, 18/set/2026:
        // *"não atualiza o filmstrip da revelação, dá a sensação de que não
        // aconteceu nada"*). O "Sincronizar" copia só a revelação — o JPEG do
        // servidor continua o de antes —, então a única coisa que pode mostrar
        // o efeito antes de salvar é a prévia local. É o que a web faz desde
        // 11/set/2026 (`usar-previas-reveladas.ts`), pelo mesmo relato.
        for (id, ajustes_dela, corte_dela) in &gravadas {
            self.pedir_a_previa_dos_parametros(id, *ajustes_dela, *corte_dela, cx);
        }
        self.esperar_as_reveladas(cx);
        self.reler_o_acervo(cx);
        self.recontar_o_que_falta_subir(cx);
        self.avisar_onde_esta_olhando(
            format!(
                "{} foto(s) receberam estes ajustes — elas sobem quando você salvar na galeria",
                gravadas.len()
            ),
            cx,
        );
        cx.notify();
    }

    /// Devolve ao neutro as fotos marcadas na tira — o "Zerar tudo" em lote.
    ///
    /// 🔑 **É o caminho do [`Self::sincronizar_revelacao`], com o neutro no
    /// lugar da revelação da foto aberta**: grava, atualiza as cópias da tira e
    /// enfileira para subir. A que está no palco não vem por aqui — a tela já a
    /// zerou pelo histórico, para o `Cmd+Z` desfazer.
    ///
    /// ⚠️ **O enquadramento de cada uma fica**, como no gesto de uma foto só:
    /// "não gostei do tratamento" e "errei o corte" são coisas diferentes, e
    /// gravar sem reenviar o corte o apagaria.
    pub fn zerar_as_marcadas(&mut self, cx: &mut Context<Self>) {
        // 🚨 Logado, nada acontece fora de uma sessão — ver `pode_trabalhar`.
        if !self.pode_trabalhar() {
            return;
        }
        let alvos = self.revelacao.read(cx).outras_a_zerar();
        if alvos.is_empty() {
            return;
        }

        // O neutro no processo do Lightroom, como o "Zerar" da foto aberta
        // (`redefinir_ajustes`): no neutro os dois processos dão a mesma foto.
        let neutro = Ajustes {
            processo: 1.0,
            ..Ajustes::default()
        };
        let mut gravadas: Vec<(String, Ajustes, persistencia::Corte)> = Vec::new();
        for alvo in &alvos {
            // 🔑 O enquadramento também volta ao inteiro, como no site ("Zerar
            // N fotos" zera tudo, inclusive o corte de cada uma).
            let corte = persistencia::Corte {
                x: Some(0.),
                y: Some(0.),
                largura: Some(1.),
                altura: Some(1.),
                rotacao: Some(0),
                angulo: Some(0.),
                espelho_h: Some(false),
                espelho_v: Some(false),
                perspectiva: Some(Default::default()),
                restringir: Some(true),
            };
            self.gravador.gravar(alvo.id.clone(), neutro, corte);
            gravadas.push((alvo.id.clone(), neutro, corte));
            if let Some(no_site) = alvo.pos_venda_foto_id.clone() {
                self.enfileirar_para_subir(
                    no_site,
                    neutro,
                    persistencia::para_crop_settings(&corte),
                );
            }
        }

        self.revelacao
            .update(cx, |tela, cx| tela.aplicar_sincronizadas(&gravadas, cx));
        // 🚨 **As prévias das zeradas viram o neutro** — senão o gesto muda o
        // banco e não muda a tela (dono, 18/set/2026). Apagá-las não bastava:
        // na foto do site, sem prévia a tira volta à imagem da galeria, que
        // ainda tem a revelação até o "Salvar" (dono, 21/set/2026). É o que a web
        // faz — a miniatura neutra refeita pelo Worker.
        for (id, ajustes_dela, corte_dela) in &gravadas {
            self.pedir_a_previa_dos_parametros(id, *ajustes_dela, *corte_dela, cx);
        }
        self.esperar_as_reveladas(cx);
        self.reler_o_acervo(cx);
        self.recontar_o_que_falta_subir(cx);
        self.avisar_onde_esta_olhando(
            format!(
                "{} foto(s) voltaram ao neutro — elas sobem quando você salvar na galeria",
                gravadas.len()
            ),
            cx,
        );
        cx.notify();
    }

    /// A foto que entrou com a revelação do Lightroom ganha a miniatura revelada.
    ///
    /// 🚨 **Sem isto a importação parecia não ter trazido a revelação.** Os
    /// PARÂMETROS entram no catálogo com a foto, mas a grade desenha a
    /// miniatura revelada do cache — e ela só nascia quando alguém abria a foto
    /// na Revelação. A grade mostrava o bruto, e quem importou o DNG revelado
    /// concluía que o trabalho do Lightroom tinha ficado para trás.
    ///
    /// ⚠️ A que ainda não está na leitura (a releitura saiu antes de a foto ser
    /// gravada) espera a próxima.
    fn revelar_as_que_vieram_reveladas(
        &mut self,
        fotos: &[PhotoViewModel],
        cx: &mut Context<Self>,
    ) {
        self.reveladas_fora.extend(self.importador.reveladas_fora());
        if self.reveladas_fora.is_empty() {
            return;
        }
        let pendentes = std::mem::take(&mut self.reveladas_fora);
        for id in pendentes {
            match fotos.iter().find(|f| f.id == id) {
                Some(foto) => {
                    let (ajustes, corte) = (
                        persistencia::da_foto(foto),
                        persistencia::corte_da_foto(foto),
                    );
                    self.pedir_a_previa_dos_parametros(&id, ajustes, corte, cx);
                }
                None => self.reveladas_fora.push(id),
            }
        }
    }

    /// Pede a prévia local desta revelação — a do "Sincronizar" e a do "Zerar".
    ///
    /// 🔑 **A foto do site precisa da cópia de trabalho** (o bruto reduzido): é
    /// dela que a prévia nasce, e não da imagem da galeria, que já traz a
    /// revelação antiga. Ela só está no cache das fotos já abertas na Revelação;
    /// para as outras, o download sai aqui, e o serviço espera por ele.
    fn pedir_a_previa_dos_parametros(
        &mut self,
        foto_id: &str,
        ajustes: Ajustes,
        corte: persistencia::Corte,
        cx: &mut Context<Self>,
    ) {
        if let (Some(no_site), Some(sessao)) = (persistencia::id_no_site(foto_id), self.sessao()) {
            let chave = persistencia::chave_do_trabalho(foto_id);
            if !self
                .previews
                .tem(&chave, domain::services::PreviewType::Large)
            {
                let (sessao, no_site) = (sessao.clone(), no_site.to_string());
                self.pedir_a_copia_de_trabalho(sessao, foto_id.to_string(), no_site, cx);
            }
        }
        self.revelacao_padrao
            .pedir_a_miniatura(foto_id.to_string(), ajustes, corte);
    }

    /// A prévia revelada local desta foto não vale mais: sai do cache e as três
    /// telas que a mostram relêem.
    ///
    /// 🔑 **Uma função só para os dois sentidos.** Ela nasce quando a Revelação
    /// grava (`guardar_a_revelada_no_cache`) e morre em três situações: a foto
    /// subiu (o servidor passou a ser mais novo), a revelação voltou ao neutro, ou
    /// o lote foi zerado. Nas três, quem desenha precisa ser avisado — senão a
    /// tela continua mostrando o que já não existe.
    pub(crate) fn esquecer_a_previa_local(&mut self, foto_id: &str, cx: &mut Context<Self>) {
        self.previews
            .apagar(&persistencia::chave_da_revelada(foto_id));
        self.revelacao
            .update(cx, |tela, cx| tela.miniatura_reposta(foto_id, cx));
        // A grade fala o id **do site**, sem o prefixo do acervo.
        let na_grade = persistencia::id_no_site(foto_id)
            .unwrap_or(foto_id)
            .to_string();
        self.detalhe
            .update(cx, |tela, _| tela.revelada_chegou(&na_grade));
        self.nova_sessao
            .update(cx, |tela, _| tela.revelada_chegou(&na_grade));
        // A grade da segunda tela desenha a mesma imagem: relê, e reenvia se a
        // chave mudou (a prévia local passou a existir).
        if self.grade_no_cliente.is_some() {
            self.reler_a_grade_do_cliente(cx);
            self.atualizar_o_cliente(false, cx);
        }
    }

    /// Abre ou fecha a segunda tela — a janela que se vira para o cliente.
    ///
    /// 🔑 **É uma janela de verdade, e não um painel da principal.** Ela mora no
    /// outro monitor, sem barra de título e sem controle nenhum: o que o cliente
    /// vê é a foto, e nada mais. `Esc` dentro dela fecha; o botão daqui também.
    ///
    /// ⚠️ **Sem seleção não abre.** Uma segunda tela preta não diz ao cliente
    /// que nada foi escolhido — diz que o programa quebrou.
    pub fn alternar_cliente(&mut self, cx: &mut Context<Self>) {
        // 🚨 Logado, nada acontece fora de uma sessão — ver `pode_trabalhar`.
        if !self.pode_trabalhar() {
            return;
        }
        if let Some(janela) = self.cliente.take() {
            // Fechar é remover a janela. Se ela já não existe (o `Esc` de dentro
            // dela chegou primeiro), o `update` devolve erro e não há o que
            // fazer além de esquecer o handle — que é o que o `take` já fez.
            let _ = janela.update(cx, |_cliente, window, _cx| window.remove_window());
            self.grade_no_cliente = None;
            self.detalhe
                .update(cx, |tela, cx| tela.definir_cliente_aberta(false, cx));
            return;
        }

        // 🔑 **A foto é a de onde o operador está**: a em foco da galeria (ou a
        // primeira dela), a aberta na revelação, a selecionada no catálogo.
        // Até 2026-09-17 só a do catálogo contava, e na galeria o botão "Tela
        // do cliente" não fazia nada.
        if self.foto_para_o_cliente(cx).is_none() {
            return;
        }

        // 🔑 **Com mais de um monitor, quem diz onde é o operador** (dono,
        // 03/out/2026). No GNOME o app não posiciona janela, e a tela nascia
        // no monitor do operador — arrastada à mão a cada cliente. A pergunta
        // vem com o monitor da última vez marcado: `Enter` confirma.
        let telas = cx.displays();
        match telas.as_slice() {
            [] => {}
            [unica] => {
                let unica = unica.id();
                self.abrir_cliente_em(unica, None, cx);
            }
            _ => {
                self.escolha_de_monitor.abrir_sem_janela(());
                cx.notify();
            }
        }
    }

    /// A retomada: o monitor da última vez, **sem perguntar**, se ele ainda
    /// estiver plugado. Quem reabre o app com a tela do cliente aberta quer
    /// tudo como estava, e não uma pergunta antes da primeira foto.
    pub(crate) fn reabrir_cliente(&mut self, cx: &mut Context<Self>) {
        // Já aberta: o `alternar_cliente` do fim a fecharia.
        if self.cliente.is_some() {
            return;
        }
        let lembrado = Lembranca::ler(&caminho_do_modo_do_cliente()).monitor;
        let telas: Vec<(gpui_kit::DisplayId, Option<String>)> = cx
            .displays()
            .iter()
            .map(|tela| (tela.id(), tela.uuid().ok().map(|uuid| uuid.to_string())))
            .collect();
        match monitor_lembrado(&telas, lembrado.as_deref()) {
            Some(id) if telas.len() > 1 => self.abrir_cliente_em(id, None, cx),
            _ => self.alternar_cliente(cx),
        }
    }

    /// Abre a segunda tela **neste monitor**.
    ///
    /// `do_app` é o monitor da janela principal, quando quem chama sabe (a
    /// escolha o lê da janela). 🚨 No Wayland o GPUI não tem monitor principal
    /// (`primary_display()` é `None`): sem o `do_app`, todo monitor pareceria
    /// "próprio", inclusive o do operador.
    pub(crate) fn abrir_cliente_em(
        &mut self,
        escolhida: gpui_kit::DisplayId,
        do_app: Option<gpui_kit::DisplayId>,
        cx: &mut Context<Self>,
    ) {
        self.escolha_de_monitor.fechar_depois(cx);
        // A escolha fica na tela enquanto o operador pensa: a sessão pode ter
        // fechado, ou a tela ter sido aberta por outro caminho, nesse meio-tempo.
        if !self.pode_trabalhar()
            || self.cliente.is_some()
            || self.foto_para_o_cliente(cx).is_none()
        {
            cx.notify();
            return;
        }
        let arquivo = caminho_do_modo_do_cliente();
        let lembranca = Lembranca::ler(&arquivo);
        let principal = do_app.or_else(|| cx.primary_display().map(|tela| tela.id()));

        // 🔑 **Uma janela só, sempre com barra, e a tela cheia é um estado
        // dela** — o desenho do darktable (dono, 22/set/2026). Até aqui havia
        // dois modos: "monitor", sem barra e presa, e "janela". No GNOME o app
        // não escolhe monitor, e a tela sem barra nascia onde o compositor
        // queria, sem como sair de lá. Agora ela volta como estava (monitor,
        // lugar, tamanho, tela cheia ou não), e `F` dentro dela alterna a tela
        // cheia no monitor onde ela estiver.
        let monitor_proprio = Some(escolhida) != principal;
        let area = cx
            .displays()
            .iter()
            .find(|tela| tela.id() == escolhida)
            .map(|tela| area_da_janela(tela.bounds(), lembranca.limites()))
            // Sem os limites do monitor não há como posicionar nada — e uma
            // janela de tamanho zero é pior que uma no meio da tela.
            .unwrap_or_else(|| {
                gpui_kit::Bounds::centered(
                    None,
                    gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(720.)),
                    cx,
                )
            });
        let pedido = estado_ao_abrir(
            lembranca.estado,
            monitor_proprio,
            cfg!(target_os = "macos"),
            !monitor_proprio,
        );
        // 🚨 No Wayland só a tela cheia cai no monitor pedido — ver `ao_nascer`.
        let estado = ao_nascer(pedido, monitor_proprio, cx.compositor_name() == "Wayland");

        let opcoes = gpui_kit::WindowOptions {
            app_id: Some(crate::menu::APP_ID.into()),
            // 🚨 **No Mac, maximizar, e nunca uma janela do tamanho da tela**
            // (dono, 18/set/2026): `Display::bounds()` inclui a barra de menu,
            // o sistema empurra a janela para baixo e a legenda sumia pelo
            // rodapé. `Maximized` vira `zoom()`, que usa a área visível. O
            // `Bounds` é o tamanho de volta à janela.
            window_bounds: Some(match estado {
                Estado::Janela => gpui_kit::WindowBounds::Windowed(area),
                Estado::Maximizada => gpui_kit::WindowBounds::Maximized(area),
                Estado::TelaCheia => gpui_kit::WindowBounds::Fullscreen(area),
            }),
            display_id: Some(escolhida),
            titlebar: Some(gpui_kit::TitlebarOptions {
                title: Some("Tela do cliente".into()),
                ..Default::default()
            }),
            is_movable: true,
            is_resizable: true,
            is_minimizable: false,
            window_background: gpui_kit::WindowBackgroundAppearance::Opaque,
            window_decorations: crate::janela::decoracoes_ao_abrir(),
            ..Default::default()
        };

        let previews = self.previews.clone();
        match cx.open_window(opcoes, |window, cx| {
            cx.new(|cx| Cliente::novo(Some(arquivo), window, cx).com_previews(previews))
        }) {
            Ok(janela) => {
                if let Ok(entidade) = janela.update(cx, |_cliente, _window, cx| cx.entity()) {
                    // 🚨 **A janela pode ser fechada por fora** (dono,
                    // 18/set/2026: *"quando fecho a janela do cliente o botão
                    // não detecta essa ação"*). O `X` da barra e o `Esc` de
                    // dentro tiram a janela sem passar por `alternar_cliente`,
                    // e o botão continuava dizendo "Fechar a tela do cliente" —
                    // e o clique nele, achando que fechava, abria de novo.
                    // Quando a janela some, a entidade dela é liberada: é esse
                    // o aviso.
                    self._cliente_fechou =
                        Some(cx.observe_release(&entidade, |raiz, _cliente, cx| {
                            raiz.a_tela_do_cliente_fechou(cx)
                        }));
                }
                self.cliente = Some(janela);
                self.detalhe
                    .update(cx, |tela, cx| tela.definir_cliente_aberta(true, cx));
                // 📸 A janela nova ainda não tem o QR: o próximo `render` manda.
                self.convite_entregue = None;
                self.no_cliente = None;
                self.grade_no_cliente = None;
                self.atualizar_o_cliente(true, cx);
            }
            // Abrir janela é pedido ao sistema, e ele pode recusar. Sem monitor
            // não há segunda tela — e derrubar o app por causa disso seria trocar
            // "o botão não fez nada" por "perdi a triagem inteira".
            Err(erro) => {
                crate::telemetria::avisar!("⚠️  Não foi possível abrir a segunda tela: {erro}")
            }
        }
        cx.notify();
    }

    /// A segunda tela sumiu sem passar por aqui — o botão tem de saber.
    ///
    /// 🔑 **Um só lugar guarda "a tela está aberta"**, e são dois: o handle da
    /// janela e o que a barra da sessão desenha. Quando eles discordam, o botão
    /// mente — e o clique seguinte faz o contrário do que ele promete.
    pub(crate) fn a_tela_do_cliente_fechou(&mut self, cx: &mut Context<Self>) {
        if self.cliente.is_none() {
            return;
        }
        self.cliente = None;
        self.no_cliente = None;
        self.grade_no_cliente = None;
        self.detalhe
            .update(cx, |tela, cx| tela.definir_cliente_aberta(false, cx));
        cx.notify();
    }

    /// O operador escolheu o que a segunda tela mostra na galeria: a foto em
    /// foco ou a grade numerada, e quantas fotos por linha.
    ///
    /// 🔑 **Guardado com a lembrança da janela** (`tela-do-cliente.json`): é
    /// preferência de quem opera aquela máquina, e volta na próxima abertura.
    pub(crate) fn definir_modo_do_cliente(
        &mut self,
        grade: bool,
        por_linha: usize,
        cx: &mut Context<Self>,
    ) {
        let por_linha = biblioteca_core::grade_do_cliente::por_linha_valido(por_linha);
        if self.modo_do_cliente == (grade, por_linha) {
            return;
        }
        self.modo_do_cliente = (grade, por_linha);
        let arquivo = caminho_do_modo_do_cliente();
        let mut lembranca = Lembranca::ler(&arquivo);
        lembranca.grade = grade;
        lembranca.por_linha = Some(por_linha);
        lembranca.gravar(&arquivo);
        self.detalhe.update(cx, |tela, cx| {
            tela.definir_modo_do_cliente(grade, por_linha, cx)
        });
        self.atualizar_o_cliente(true, cx);
        cx.notify();
    }

    /// `(grade, fotos por linha)` — o modo da segunda tela na galeria.
    #[cfg(test)]
    pub(crate) fn modo_do_cliente(&self) -> (bool, usize) {
        self.modo_do_cliente
    }

    /// A grade que a segunda tela recebeu por último — é o que os cenários de
    /// ponta a ponta conferem.
    #[cfg(test)]
    pub(crate) fn grade_no_cliente(&self) -> Option<&crate::cliente::GradeParaOCliente> {
        self.grade_no_cliente.as_ref()
    }

    /// Uma imagem do cache mudou: a grade da segunda tela relê a página.
    fn reler_a_grade_do_cliente(&mut self, cx: &mut Context<Self>) {
        let (Some(janela), true) = (self.cliente, self.grade_no_cliente.is_some()) else {
            return;
        };
        // ⚠️ Adiado: a janela do cliente é outra, e pode estar no meio do
        // próprio quadro.
        cx.defer(move |cx| {
            let _ = janela.update(cx, |cliente, _w, cx| cliente.reler_as_imagens_da_grade(cx));
        });
    }

    /// Leva a grade da galeria à segunda tela — se ela mudou (ou se `forcar`).
    fn grade_para_o_cliente(
        &mut self,
        janela: gpui_kit::WindowHandle<Cliente>,
        forcar: bool,
        cx: &mut Context<Self>,
    ) {
        let grade = self
            .detalhe
            .update(cx, |tela, _| tela.grade_para_o_cliente());
        if !forcar && self.grade_no_cliente.as_ref() == Some(&grade) {
            return;
        }
        self.grade_no_cliente = Some(grade.clone());
        self.no_cliente = None;
        self.celula_ao_vivo = None;
        self.par_no_cliente = None;
        if janela
            .update(cx, |cliente, _window, cx| cliente.mostrar_grade(grade, cx))
            .is_err()
        {
            self.cliente = None;
            self.grade_no_cliente = None;
            self.detalhe
                .update(cx, |tela, cx| tela.definir_cliente_aberta(false, cx));
            cx.notify();
        }
    }

    /// A grade na segunda tela **com o operador na Revelação**: a mesma da
    /// galeria, com o foco na foto aberta. Devolve a chave da célula dela —
    /// `None` se a aberta não está na grade, ou se a janela já fechou.
    fn grade_da_revelacao_para_o_cliente(
        &mut self,
        janela: gpui_kit::WindowHandle<Cliente>,
        forcar: bool,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let aberta = self.revelacao.read(cx).foto_aberta().map(|f| f.id.clone());
        let do_site = aberta
            .as_deref()
            .map(|id| id.strip_prefix(persistencia::PREFIXO_DO_SITE).unwrap_or(id));
        // O recorte é o da tira da Revelação — é lá que o operador filtra.
        let recorte = self.revelacao.read(cx).recorte();
        let (grade, chave) = self.detalhe.update(cx, |tela, _| {
            tela.grade_para_o_cliente_com(do_site, Some(recorte))
        });
        let saiu_do_par = self.par_no_cliente.take().is_some();
        if forcar || saiu_do_par || self.grade_no_cliente.as_ref() != Some(&grade) {
            self.grade_no_cliente = Some(grade.clone());
            // A célula mudou de dona, ou a tela vinha do Comparar: a revelação
            // vai de novo.
            if saiu_do_par || self.celula_ao_vivo != chave {
                self.no_cliente = None;
            }
            self.celula_ao_vivo = chave.clone();
            let ao_vivo = chave.clone();
            if janela
                .update(cx, |cliente, _window, cx| {
                    cliente.mostrar_grade_com(grade, ao_vivo.as_deref(), cx)
                })
                .is_err()
            {
                self.cliente = None;
                self.grade_no_cliente = None;
                self.detalhe
                    .update(cx, |tela, cx| tela.definir_cliente_aberta(false, cx));
                cx.notify();
                return None;
            }
        }
        chave
    }

    pub fn cliente_aberto(&self) -> bool {
        self.cliente.is_some()
    }

    /// A janela da tela do cliente, para o teste desenhá-la e clicar nela.
    #[cfg(test)]
    pub fn janela_do_cliente_para_teste(&self) -> Option<gpui_kit::WindowHandle<Cliente>> {
        self.cliente
    }

    /// 📸 O QR do bot na segunda tela: o da sessão aberta (e da Revelação dela),
    /// e nada fora dela — o próximo cliente não pode ler o código do anterior.
    /// Manda só quando muda.
    fn entregar_o_convite_ao_cliente(&mut self, na_sessao: bool, cx: &mut Context<Self>) {
        let Some(janela) = self.cliente else {
            return;
        };
        let desejado = na_sessao.then(|| self.convite_no_cliente.clone()).flatten();
        if self.convite_entregue.as_ref() == Some(&desejado) {
            return;
        }
        self.convite_entregue = Some(desejado.clone());
        cx.defer(move |cx| {
            let _ = janela.update(cx, |cliente, _w, cx| cliente.definir_convite(desejado, cx));
        });
    }

    /// Tela cheia na tela do cliente, a partir da janela principal.
    ///
    /// ⚠️ **Adiado**: esta janela está no meio do próprio `update`, e a do
    /// cliente é outra — mexer nela depois do quadro não disputa nada.
    pub fn alternar_tela_cheia_do_cliente(&mut self, cx: &mut Context<Self>) {
        let Some(janela) = self.cliente else {
            return;
        };
        cx.defer(move |cx| {
            let _ = janela.update(cx, |cliente, window, cx| {
                cliente.alternar_tela_cheia(window, cx)
            });
        });
    }

    /// A foto que a segunda tela deve mostrar, conforme a tela da frente.
    fn foto_para_o_cliente(
        &self,
        cx: &Context<Self>,
    ) -> Option<(PhotoViewModel, Option<(usize, usize)>)> {
        match self.tela {
            Tela::Revelacao => {
                let revelacao = self.revelacao.read(cx);
                let foto = revelacao.foto_aberta()?.clone();
                let total = revelacao.acervo().len();
                Some((foto, Some((revelacao.posicao() + 1, total))))
            }
            Tela::Sessao => {
                let detalhe = self.detalhe.read(cx);
                let total = detalhe.total_visivel();
                let posicao = detalhe.posicao_em_foco().unwrap_or(0);
                let id = detalhe
                    .em_foco()
                    .or_else(|| detalhe.primeira_visivel())?
                    .id
                    .clone();
                // A grade da sessão fala o id do site; a foto do site mora na
                // Biblioteca com o prefixo, que é também a chave do cache.
                let com_prefixo = format!("{}{id}", persistencia::PREFIXO_DO_SITE);
                let foto = self
                    .biblioteca
                    .read(cx)
                    .todas_as_fotos()
                    .into_iter()
                    .find(|f| f.id == id || f.id == com_prefixo)?;
                Some((foto, Some((posicao + 1, total))))
            }
            _ => {
                let biblioteca = self.biblioteca.read(cx);
                Some((
                    biblioteca.foto_selecionada()?,
                    biblioteca.posicao_da_selecao(),
                ))
            }
        }
    }

    /// Leva à segunda tela a foto de agora, com a revelação de agora — se uma
    /// das duas mudou (ou se `forcar`).
    ///
    /// 🔑 **O cliente vê a edição acontecendo** (dono, 2026-09-11, no site):
    /// na revelação, cada gesto manda os ajustes da tela, e a janela do
    /// cliente revela com o motor dela. O motor descarta o pedido que ficou
    /// para trás, então arrastar um slider não empilha trabalho.
    fn atualizar_o_cliente(&mut self, forcar: bool, cx: &mut Context<Self>) {
        let Some(janela) = self.cliente else {
            return;
        };
        // No Comparar (`⇧C`), a segunda tela mostra as duas.
        if self.tela == Tela::Revelacao {
            if let Some(par) = self.revelacao.read(cx).fotos_do_comparar() {
                self.comparar_no_cliente(janela, par, forcar, cx);
                return;
            }
        }
        // 🖼️ Na galeria da sessão, com o modo grade: a página numerada.
        if self.tela == Tela::Sessao && self.modo_do_cliente.0 {
            self.grade_para_o_cliente(janela, forcar, cx);
            return;
        }
        // 🎛️ **Na Revelação a grade continua** (dono, 12/out/2026: *"se
        // estiver em grade o cliente precisa ver a foto sendo editada na
        // grade"*). Até ali a tela voltava à foto única ao entrar na
        // Revelação. Agora a página fica, com o foco na foto aberta, e a
        // célula dela mostra a revelação a cada gesto — o resto do caminho
        // abaixo é o mesmo da foto única, só o destino muda.
        let na_grade = if self.tela == Tela::Revelacao && self.modo_do_cliente.0 {
            match self.grade_da_revelacao_para_o_cliente(janela, forcar, cx) {
                Some(chave) => Some(chave),
                // A aberta não está na grade (o recorte a escondeu): não há
                // célula para ela, e a página fica como está.
                None => return,
            }
        } else {
            None
        };
        // Saiu do Comparar ou da grade: a foto única vai de novo, mesmo que
        // seja a mesma.
        let saiu_da_grade = na_grade.is_none() && self.grade_no_cliente.take().is_some();
        if na_grade.is_none() {
            self.celula_ao_vivo = None;
        }
        let forcar = forcar || self.par_no_cliente.take().is_some() || saiu_da_grade;
        let _inicio = std::time::Instant::now();
        let _cronometro = CronometroAoSair("atualizar_o_cliente", _inicio);
        let Some((foto, posicao)) = self.foto_para_o_cliente(cx) else {
            if crate::depuracao::vigia::ligado() {
                eprintln!("[cliente] sem foto para mostrar (tela {:?})", self.tela);
            }
            return;
        };
        let na_revelacao = self.tela == Tela::Revelacao
            && self.revelacao.read(cx).foto_aberta().map(|f| &f.id) == Some(&foto.id);
        let (ajustes, corte) = if na_revelacao {
            self.revelacao.read(cx).parametros_para_o_cliente()
        } else {
            (
                persistencia::da_foto(&foto),
                persistencia::para_crop_settings(&persistencia::corte_da_foto(&foto)),
            )
        };
        let locais = if na_revelacao {
            self.revelacao.read(cx).locais()
        } else {
            self.revelacao.read(cx).locais_da(&foto)
        };
        let chave = (foto.id.clone(), ajustes, corte.clone(), locais.clone());
        if crate::depuracao::vigia::ligado() {
            eprintln!(
                "[cliente] entrada: {} exp={} igual={} tela={:?} na_revelacao={na_revelacao}",
                foto.id,
                ajustes.exposure,
                self.no_cliente.as_ref() == Some(&chave),
                self.tela
            );
        }
        if !forcar && self.no_cliente.as_ref() == Some(&chave) {
            return;
        }
        let Some((pixels, largura, altura)) = self.bruto_para_o_cliente(&foto, cx) else {
            return;
        };
        self.no_cliente = Some(chave);
        if crate::depuracao::vigia::ligado() {
            eprintln!("[cliente] revelar {}", foto.id);
        }
        let pedido = ParaRevelar {
            foto,
            posicao,
            pixels,
            largura,
            altura,
            ajustes,
            corte,
            locais,
        };
        // 🚨 O `update` falha quando a janela **já foi fechada** — pelo `Esc` de
        // dentro dela, que a raiz não tem como saber que aconteceu.
        let resposta = janela.update(cx, |cliente, _window, cx| match na_grade {
            Some(chave) => cliente.revelar_na_grade(pedido, chave, cx),
            None => cliente.revelar(pedido, cx),
        });
        if let Err(erro) = &resposta {
            if crate::depuracao::vigia::ligado() {
                eprintln!("[cliente] ESQUECIDA: o update da janela falhou — {erro:#}");
            }
        }
        let viva = resposta.is_ok();
        if !viva {
            self.cliente = None;
            self.detalhe
                .update(cx, |tela, cx| tela.definir_cliente_aberta(false, cx));
            cx.notify();
        }
    }

    /// Leva o par do Comparar à segunda tela — se ele mudou (ou se `forcar`).
    ///
    /// 🔑 **A aberta vai com a revelação da tela**, como na foto única; a outra,
    /// com a do catálogo — a mesma com que a Revelação a mostra ao lado.
    fn comparar_no_cliente(
        &mut self,
        janela: gpui_kit::WindowHandle<Cliente>,
        (esquerda, direita, ativa): (usize, usize, biblioteca_core::comparar::Lado),
        forcar: bool,
        cx: &mut Context<Self>,
    ) {
        let (fotos, total) = {
            let revelacao = self.revelacao.read(cx);
            let total = revelacao.acervo().len();
            #[allow(clippy::type_complexity)]
            let fotos: Option<
                Vec<(
                    usize,
                    PhotoViewModel,
                    Ajustes,
                    CropSettings,
                    Arc<ParametrosLocaisDoCliente>,
                )>,
            > = [esquerda, direita]
                .into_iter()
                .map(|posicao| {
                    let foto = revelacao.acervo().get(posicao)?.clone();
                    let (ajustes, corte, locais) = if posicao == revelacao.posicao() {
                        let (a, c) = revelacao.parametros_para_o_cliente();
                        (a, c, revelacao.locais())
                    } else {
                        (
                            persistencia::da_foto(&foto),
                            persistencia::para_crop_settings(&persistencia::corte_da_foto(&foto)),
                            revelacao.locais_da(&foto),
                        )
                    };
                    Some((posicao, foto, ajustes, corte, locais))
                })
                .collect();
            (fotos, total)
        };
        let Some(fotos) = fotos else {
            return;
        };
        let chave: ChaveDoPar = (
            fotos
                .iter()
                .map(|(_, foto, ajustes, corte, locais)| {
                    (
                        foto.id.clone(),
                        foto.rating,
                        *ajustes,
                        corte.clone(),
                        locais.clone(),
                    )
                })
                .collect(),
            ativa,
        );
        if !forcar && self.par_no_cliente.as_ref() == Some(&chave) {
            return;
        }
        let mut pedidos = Vec::new();
        for (posicao, foto, ajustes, corte, locais) in fotos {
            // A cópia de trabalho ainda não veio: foi pedida, e a raiz volta
            // aqui quando ela chegar.
            let Some((pixels, largura, altura)) = self.bruto_para_o_cliente(&foto, cx) else {
                return;
            };
            pedidos.push(ParaRevelar {
                foto,
                posicao: Some((posicao + 1, total)),
                pixels,
                largura,
                altura,
                ajustes,
                corte,
                locais,
            });
        }
        self.par_no_cliente = Some(chave);
        self.no_cliente = None;
        self.grade_no_cliente = None;
        let direita = pedidos.pop();
        let esquerda = pedidos.pop();
        let (Some(esquerda), Some(direita)) = (esquerda, direita) else {
            return;
        };
        let resposta = janela.update(cx, |cliente, _window, cx| {
            cliente.comparar(esquerda, direita, ativa, cx)
        });
        if resposta.is_err() {
            self.cliente = None;
            self.detalhe
                .update(cx, |tela, cx| tela.definir_cliente_aberta(false, cx));
            cx.notify();
        }
    }

    /// Os pixels **sem marca** desta foto, para a segunda tela.
    ///
    /// 🚨 **A foto do site não usa a prévia do cache**: aquela é a da galeria,
    /// com a marca d'água. Usa a cópia de trabalho (`trabalho:`), a mesma que a
    /// revelação abre; se ela ainda não veio, é pedida, e a tela do cliente
    /// continua na foto anterior até ela chegar. A foto do disco usa o preview
    /// do arquivo, que nunca teve marca.
    fn bruto_para_o_cliente(
        &mut self,
        foto: &PhotoViewModel,
        cx: &mut Context<Self>,
    ) -> Option<(Arc<Vec<u8>>, u32, u32)> {
        if let Some((_, pixels, largura, altura)) =
            self.bruto_do_cliente.iter().find(|(id, ..)| *id == foto.id)
        {
            return Some((pixels.clone(), *largura, *altura));
        }
        let inicio = std::time::Instant::now();
        let do_site = persistencia::id_no_site(&foto.id).is_some();
        let imagem = if do_site {
            self.previews
                .get_preview(&persistencia::chave_do_trabalho(&foto.id))
        } else {
            self.previews.get_preview(&foto.id)
        };
        let Some(imagem) = imagem else {
            if crate::depuracao::vigia::ligado() {
                eprintln!(
                    "[cliente] sem a cópia de {} — pedindo {:?}",
                    foto.id, self.cliente_pedindo
                );
            }
            if do_site && self.cliente_pedindo.as_deref() != Some(foto.id.as_str()) {
                if let (Some(sessao), Some(no_site)) =
                    (self.sessao().cloned(), foto.pos_venda_foto_id.clone())
                {
                    self.cliente_pedindo = Some(foto.id.clone());
                    self.pedir_a_copia_de_trabalho(sessao, foto.id.clone(), no_site, cx);
                }
            }
            return None;
        };
        let rgba = imagem.to_rgba8();
        let (largura, altura) = (rgba.width(), rgba.height());
        let pixels = Arc::new(rgba.into_raw());
        crate::depuracao::vigia::cronometrar("bruto_para_o_cliente (ler + decodificar)", inicio);
        self.bruto_do_cliente
            .insert(0, (foto.id.clone(), pixels.clone(), largura, altura));
        self.bruto_do_cliente.truncate(3);
        Some((pixels, largura, altura))
    }

    /// Abre as Configurações, relendo o cache na hora.
    ///
    /// 🔑 **O número é lido ao abrir, e não guardado**: entre uma abertura e
    /// outra o cache cresce a cada foto revelada, e mostrar o retrato de ontem
    /// faria o "Limpar tudo" prometer um espaço que não é o que vai sair.
    pub fn abrir_configuracoes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abrir_configuracoes_na_aba(0, window, cx);
    }

    /// O "Espaço" do cabeçalho das sessões: a mesma janela, já no cache.
    pub fn abrir_configuracoes_no_cache(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abrir_configuracoes_na_aba(1, window, cx);
    }

    fn abrir_configuracoes_na_aba(
        &mut self,
        aba: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.configurando = true;
        let publicador = self.publicador.clone();
        let sessao = self.sessao().cloned();
        self.configuracoes.update(cx, |tela, cx| {
            tela.preparar(window, cx);
            tela.ligar_conta(publicador, sessao, window, cx);
            tela.ir_para_a_aba(aba, cx);
            tela.atualizar(cx);
        });
        window.focus(&self.foco, cx);
        cx.notify();
    }

    pub fn fechar_configuracoes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.configurando = false;
        window.focus(&self.foco, cx);
        cx.notify();
    }

    pub fn configurando(&self) -> bool {
        self.configurando
    }

    /// 💾 Liga a tela "Recuperar cartão" do menu lateral (montagem no `main`,
    /// como [`Self::definir_edicoes`]).
    ///
    /// 🔑 **É tela do menu, e não botão da importação** (dono, 29/set/2026): o
    /// cartão formatado é problema recorrente do estúdio, e quem precisa dele
    /// não está necessariamente importando — está no susto, procurando onde
    /// fica.
    pub fn ligar_recuperacao(
        &mut self,
        porta: Arc<dyn crate::recuperacao::porta::Recuperador>,
        seletor: Arc<dyn SeletorDePasta>,
        cx: &mut Context<Self>,
    ) {
        use crate::recuperacao::tela::{Pedido, Recuperacao};
        let painel = cx.new(|_cx| Recuperacao::nova(porta, seletor));
        self._pedido_da_recuperacao = Some(cx.subscribe(
            &painel,
            |raiz, _painel, pedido: &Pedido, cx| match pedido {
                Pedido::Importar { pasta, fotos } => {
                    raiz.levar_recuperadas(pasta.clone(), *fotos, cx)
                }
            },
        ));
        self.recuperacao = Some(painel);
    }

    /// 💾 "Importar N fotos" no fim da recuperação.
    ///
    /// 🚨 **Tudo entra numa sessão** (regra de 6/set): a recuperação não sabe
    /// de qual cliente é o cartão. A pasta vira a primeira opção do "Do cartão
    /// ou pasta…" ([`crate::recuperacao::PastaRecuperada`]) e o app vai para a
    /// lista de sessões.
    fn levar_recuperadas(&mut self, pasta: String, fotos: usize, cx: &mut Context<Self>) {
        cx.set_global(crate::recuperacao::PastaRecuperada {
            caminho: pasta,
            fotos,
        });
        self.tela = Tela::Sessoes;
        self.sessoes.update(cx, |t, cx| t.recarregar(cx));
        self.avisar_em_toast(
            "Abra a sessão do cliente: em Importar fotos › Do cartão ou pasta…, as fotos \
             recuperadas são a primeira opção."
                .into(),
            false,
            cx,
        );
        cx.notify();
    }

    /// Abre o modal de importação sobre a Biblioteca.
    /// Abre a importação. Dentro de um ensaio, o lote entra **nele**.
    pub fn importar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 🚨 **Logado, nada acontece fora de uma sessão.** A guarda fica aqui, e
        // não só no botão: atalho de teclado chega antes de botão, e foi assim
        // que a nota caiu numa grade que ninguém estava vendo.
        if !self.pode_trabalhar() {
            return;
        }
        self.importando = true;
        // 🚨 **O lote entra no ensaio aberto.** Sem este carimbo a foto chega ao
        // catálogo sem dono e não aparece na grade da sessão que a importou — e
        // o sintoma é "a importação não funcionou".
        let sessao = self.sessao_aberta.clone();
        self.importacao
            .update(cx, |tela, cx| tela.importar_para_a_sessao(sessao, cx));
        // Cartões e recentes são pedidos a cada abertura: um cartão plugado
        // depois de o app subir não apareceria numa lista buscada uma vez só.
        self.importacao
            .update(cx, |tela, cx| tela.pedir_origens(cx));
        // 🚨 O foco vai para o modal: as cinco teclas dele (`Enter`, `espaço`,
        // `⌘A`, setas) só chegam a quem está focado, e `track_focus` rastreia sem
        // conceder. Foi o que deixou o `Esc` da Revelação morto por dois commits.
        self.importacao
            .update(cx, |tela, cx| tela.focar(window, cx));
        cx.notify();
    }

    /// Copia a revelação da foto selecionada.
    ///
    /// 🔑 **Lê o que está gravado na foto, e não o que a Revelação tem na tela.**
    /// Assim copiar funciona da Biblioteca, sem abrir foto nenhuma — que é onde
    /// quem revela 800 fotos está quando decide repetir um ajuste.
    pub fn copiar_revelacao(&mut self, cx: &mut Context<Self>) {
        let Some(foto) = self.biblioteca.read(cx).foto_selecionada() else {
            return;
        };
        self.area_de_transferencia = Some(persistencia::da_foto(&foto));
        cx.notify();
    }

    /// Cola a revelação copiada em toda a seleção.
    ///
    /// 🚨 **Cada foto conserva o próprio corte.** `SavePhotoEditsUseCase` recebe
    /// os oito campos de corte e a entidade faz atribuição direta, sem mesclar:
    /// gravar sem reenviá-los **apaga o enquadramento**. Colar em 40 fotos
    /// apagaria o enquadramento de 40 — sem erro, sem aviso, e sem desfazer.
    pub fn colar_revelacao(&mut self, cx: &mut Context<Self>) {
        let Some(ajustes) = self.area_de_transferencia else {
            return;
        };

        let alvos = {
            let biblioteca = self.biblioteca.read(cx);
            let selecionadas = biblioteca.fotos_selecionadas();
            if selecionadas.is_empty() {
                biblioteca.foto_selecionada().into_iter().collect()
            } else {
                selecionadas
            }
        };
        if alvos.is_empty() {
            return;
        }

        for foto in &alvos {
            self.gravador
                .gravar(foto.id.clone(), ajustes, persistencia::corte_da_foto(foto));
        }

        // 🔑 O acervo em memória ficou velho: as `PhotoViewModel` da grade ainda
        // têm os ajustes anteriores, e abrir a Revelação numa foto colada
        // mostraria o estado de antes. Reler é o que existe para isso.
        self.reler_o_acervo(cx);
        cx.notify();
    }

    /// Se há revelação copiada — o que liga o "Colar" na barra.
    pub fn tem_revelacao_copiada(&self) -> bool {
        self.area_de_transferencia.is_some()
    }

    /// Abre a exportação com a seleção da Biblioteca.
    ///
    /// 🔑 **Leva `fotos_visiveis` quando não há seleção múltipla**, e a seleção
    /// quando há — é a mesma regra da Impressão. Exportar sem ter escolhido nada
    /// é o pedido mais provável de quem acabou de filtrar por ★★★★★.
    pub fn exportar(&mut self, cx: &mut Context<Self>) {
        // 🚨 **Logado, nada acontece fora de uma sessão.** A guarda fica aqui, e
        // não só no botão: atalho de teclado chega antes de botão, e foi assim
        // que a nota caiu numa grade que ninguém estava vendo.
        if !self.pode_trabalhar() {
            return;
        }
        let biblioteca = self.biblioteca.read(cx);
        let selecionadas = biblioteca.fotos_selecionadas();
        let fotos = if selecionadas.is_empty() {
            biblioteca.fotos_visiveis()
        } else {
            selecionadas
        };

        self.abrir_a_exportacao(fotos, cx);
    }

    /// Abre a exportação com as fotos que a grade da sessão mandou — as
    /// marcadas dela, e não a seleção da Biblioteca, que nada tem a ver.
    ///
    /// 💬 `destino` é o "Enviar por WhatsApp…" do menu das fotos: a mesma
    /// tela, aberta já no combo das conversas.
    fn exportar_da_sessao(
        &mut self,
        ids: &[String],
        destino: Option<crate::exportacao::tela::Destino>,
        cx: &mut Context<Self>,
    ) {
        if !self.pode_trabalhar() {
            return;
        }
        let fotos = self.biblioteca.read(cx).fotos_dos_ids(ids);
        if fotos.is_empty() {
            return;
        }
        self.abrir_a_exportacao(fotos, cx);
        if destino.is_some() {
            self.exportacao
                .update(cx, |tela, cx| tela.escolher_destino_inicial(destino, cx));
        }
    }

    /// Abre o modal de exportação para estas fotos, com o que a porta precisa
    /// para a foto do site: a conta e o bruto que estiver neste disco.
    fn abrir_a_exportacao(&mut self, fotos: Vec<PhotoViewModel>, cx: &mut Context<Self>) {
        let sessao = self.sessao().cloned();
        let copias: std::collections::HashMap<String, std::path::PathBuf> = {
            let biblioteca = self.biblioteca.read(cx);
            fotos
                .iter()
                .filter(|f| persistencia::so_existe_no_site(f))
                .filter_map(|f| {
                    let no_site = f.pos_venda_foto_id.clone()?;
                    let caminho = biblioteca.caminho_local_do_site(&no_site)?;
                    Some((no_site, caminho))
                })
                .collect()
        };
        // 📖 A sessão aberta vira a capa e os links do fotolivro.
        let livro = self
            .detalhe
            .read(cx)
            .aberta()
            .map(|a| crate::exportacao::tela::InfoDoLivro {
                titulo: a.galeria.titulo.clone(),
                galeria_id: Some(a.galeria.id.clone()),
                data_iso: a.galeria.criada_em_iso.clone(),
            })
            .unwrap_or_default();
        // 💬 O WhatsApp da sessão aberta vem escolhido no combo "Enviar para".
        let whatsapp = self
            .detalhe
            .read(cx)
            .aberta()
            .and_then(|a| a.galeria.whatsapp.clone());
        self.exportacao.update(cx, |tela, cx| {
            tela.abrir_para(fotos, sessao, copias, cx);
            tela.definir_livro(livro);
            tela.definir_whatsapp(whatsapp, None, cx);
        });
        self.exportando = true;
        cx.notify();
    }

    /// Fecha o modal. ⚠️ **Não cancela o lote em curso** — a `Task` de colheita
    /// vive na entidade da exportação, que continua existindo. Fechar por engano
    /// no meio de 400 fotos não pode interromper as 400.
    pub fn fechar_exportacao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.exportando = false;
        window.focus(&self.foco, cx);
        cx.notify();
    }

    pub fn exportando(&self) -> bool {
        self.exportando
    }

    /// 📖 Abre um PDF no visualizador, por cima do que estiver na tela.
    pub fn abrir_pdf(&mut self, arquivo: std::path::PathBuf, cx: &mut Context<Self>) {
        self.pdf = Some(cx.new(|cx| crate::pdf::VisualizadorDePdf::abrir(arquivo, cx)));
        cx.notify();
    }

    pub fn fechar_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pdf = None;
        window.focus(&self.foco, cx);
        cx.notify();
    }

    /// O PDF aberto no visualizador, se houver.
    pub fn pdf(&self) -> Option<&Entity<crate::pdf::VisualizadorDePdf>> {
        self.pdf.as_ref()
    }

    /// **Salvar na galeria e sair** — o botão do editor, no fluxo do site.
    ///
    /// 🚨 **Não abre modal nenhum, e é essa a correção.** Até 7/set/2026 este
    /// gesto abria "Publicar no pós-venda", que **cria galeria nova**: quem
    /// entrava na revelação a partir de uma sessão levava na cara um formulário
    /// pedindo título, e-mail e produto de uma galeria que já existia — com a
    /// frase "nenhum produto no catálogo" por cima. A rota
    /// `/dashboard/sessoes-fotograficas/{id}/revelacao` não tem esse popup: lá o
    /// botão grava o revelado **na foto que já é da galeria**, e volta.
    ///
    /// # A foto que ainda não subiu
    ///
    /// Ela não vai para o site — é a mesma regra do editor da web
    /// (`salvarNaAreaTemporaria`), e o motivo é do dono: foto sem classificação
    /// indica que o cliente não gostou. O que este caminho faz é gravar os
    /// ajustes; ela sobe já revelada quando ganhar nota.
    ///
    /// # E as que o "Sincronizar" deixou pendentes
    ///
    /// 🔑 **Sobem aqui, junto.** Desde 2026-09-11 o "Sincronizar" copia só a
    /// revelação (ver [`Self::sincronizar_revelacao`]), e este é o momento em que
    /// revelar é inevitável: o que estiver no depósito e for desta sessão entra
    /// no mesmo lote da aberta. Sem isto, sincronizar seria um botão que grava
    /// numa gaveta que ninguém esvazia — e o cliente continuaria vendo o JPEG
    /// de antes sem ninguém perceber.
    ///
    /// # Por que sai antes de o site responder
    ///
    /// Porque o que se perderia é nada: os ajustes já foram para o banco local,
    /// e uma falha volta como aviso na tela da sessão — de onde o operador abre
    /// a foto e salva de novo. Segurar o editor aberto por uma ida à rede de
    /// segundos, no meio de uma revelação em série, custaria mais do que
    /// protege.
    pub fn salvar_na_galeria(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 🚨 Logado, nada acontece fora de uma sessão — ver `pode_trabalhar`.
        if !self.pode_trabalhar() {
            return;
        }

        let Some(foto) = self
            .revelacao
            .read(cx)
            .foto_aberta()
            .map(|f| (f.id.clone(), f.pos_venda_foto_id.clone()))
        else {
            return;
        };
        let (ajustes, corte, pode_revelar) = {
            let revelacao = self.revelacao.read(cx);
            (
                revelacao.ajustes(),
                revelacao.enquadramento(),
                revelacao.pode_revelar(),
            )
        };
        let (_local, no_site) = foto;

        // 🔄 **Com um lote no ar, o novo "Salvar" soma a ele** (2026-09-21).
        // Antes ele voltava calado: a revelação nova de uma foto que ainda
        // esperava na esteira não subia, e o operador achava que tinha salvo.
        // O site enfileira do mesmo jeito (`naFilaDeAcoes`).
        // O que está pendente vai para o banco **antes** do envio: os mesmos
        // ajustes que sobem ficam gravados aqui. A tela só fecha quando o lote
        // responder (`contar_o_salvar`).
        self.revelacao.update(cx, |tela, _cx| {
            tela.gravar_o_que_estiver_pendente();
            // 🔑 A prévia da foto aberta **antes** de a revelação dela ir ao
            // site: `trazer_da_revelacao_as_que_subiram` a leva para o id do
            // site, e a de antes deste ajuste levaria o efeito velho.
            tela.guardar_a_revelada_no_cache();
        });
        self.guardar_os_parametros_do_site(cx);
        self.trazer_da_revelacao_as_que_subiram(cx);

        if self.sessao().is_none() {
            return;
        }

        // A aberta primeiro, quando ela é do site; e em seguida as que o
        // "Sincronizar" deixou só com a revelação, das duas procedências.
        let mut lote: Vec<(String, Ajustes, CropSettings)> = Vec::new();
        // 🚨 **Nunca a comprada** — o `if (podeRevelar) salvar()` do site. Ela
        // não se revela, mas as pendentes atrás dela sobem assim mesmo.
        if let Some(no_site) = no_site.clone().filter(|_| pode_revelar) {
            lote.push((no_site, ajustes, corte));
        }
        // 🚨 **A fila não é esvaziada aqui, e sim quando a foto chega.** Quem a
        // tira é o `RevelacaoSalva`, e a que falhou fica — senão um lote com
        // uma rede ruim no meio apagaria da lista a foto que não subiu, e o
        // número no botão diria que já não há o que salvar.
        for (outra, ajustes_dela, corte_dela) in self.a_subir.clone() {
            if lote.iter().any(|(ja, _, _)| ja == &outra) {
                continue;
            }
            lote.push((outra, ajustes_dela, corte_dela));
        }
        for (outra, json) in self.pendentes_do_site() {
            if lote.iter().any(|(ja, _, _)| ja == &outra) {
                continue;
            }
            let Ok(valor) = serde_json::from_str::<serde_json::Value>(&json) else {
                continue;
            };
            let (ajustes_dela, corte_dela) = persistencia::de_json(&valor);
            lote.push((
                outra,
                ajustes_dela,
                persistencia::para_crop_settings(&corte_dela),
            ));
        }

        if lote.is_empty() {
            self.voltar_para_biblioteca(window, cx);
            self.avisar_onde_esta_olhando(
                "revelação guardada — ela sobe revelada quando a foto for classificada".into(),
                cx,
            );
            return;
        }

        let no_lote = lote.len();
        let quantas = self.mandar_as_revelacoes(lote, cx);
        // 🚨 **O editor fecha agora, e o lote sobe atrás** (dono, 18/set/2026:
        // *"precisa acontecer em segundo plano e não pode travar o fluxo,
        // devendo continuar na tela de sessão de fotos; esse comportamento é
        // assim na WEB"*).
        //
        // 🔑 **É o `salvarESairNaVez` do site**: ele grava a intenção, manda o
        // lote para o Worker e chama `aoFechar()` na mesma linha, com o aviso
        // *"Revelando em segundo plano. Pode continuar com o cliente"*. Segurar
        // o editor por uma ida à rede de segundos, no meio de uma revelação em
        // série com o cliente na frente, custa mais do que protege — e o que se
        // perderia numa falha é nada: a revelação já está no banco local, a foto
        // continua no depósito e a recusa aparece no canto dos envios.
        //
        // ⚠️ **O envio continua contado** (`Natureza::Envio`): ele aparece em
        // "Subindo N", e fechar a janela com envio pendente só a esconde (G9).
        // 🪟 E sai como o "Voltar": com o foco na tela da sessão. Só sair deixava
        // o foco no botão "Salvar na galeria", que some com a Revelação — e as
        // teclas da grade dependiam da rede da raiz (achado pelo e2e do ciclo
        // de vida, 03/out/2026).
        self.voltar_para_biblioteca(window, cx);
        self.avisar_onde_esta_olhando(
            match quantas {
                // 🚨 Todas já subiam com esta revelação: dizer "0 fotos na fila"
                // logo depois de sincronizar 48 parecia que nada foi salvo
                // (visto rodando o app, 27/set/2026).
                0 if no_lote == 1 => {
                    "esta foto já está subindo — pode continuar com o cliente".into()
                }
                0 => format!("as {no_lote} fotos já estão subindo — pode continuar com o cliente"),
                1 => "revelando em segundo plano — pode continuar com o cliente".into(),
                _ => format!("{quantas} fotos na fila — pode continuar com o cliente"),
            },
            cx,
        );
    }

    /// Empurra revelações na esteira e conta as respostas que virão — o miolo
    /// do "Salvar na galeria", e o que leva a revelação que perdeu a subida.
    ///
    /// Devolve quantas respostas novas o lote vai receber.
    fn mandar_as_revelacoes(
        &mut self,
        lote: Vec<(String, Ajustes, CropSettings)>,
        cx: &mut Context<Self>,
    ) -> usize {
        let mut quantas = 0;
        for (no_site, ajustes, corte) in lote {
            let json = crate::pos_venda::porta::ajustes_em_json(&ajustes, &corte).to_string();
            let entrada = self.esteira.empurrar(crate::envios::Trabalho::Revelacao {
                foto_no_site: no_site.clone(),
                ajustes: Box::new(ajustes),
                corte: corte.clone(),
            });
            // 🚨 **A que está no ar sobe de novo, com esta revelação, quando a de
            // antes responder** — senão o segundo "Salvar" deixava no site a
            // revelação do primeiro (visto rodando o app: zerar e salvar com o
            // lote de P&B subindo terminava com duas fotos em P&B).
            if entrada == crate::envios::Entrada::JaNoAr
                && !self.parametros_no_ar.get(&no_site).is_some_and(|no_ar| {
                    crate::pos_venda::porta::mesmos_parametros_em_texto(no_ar, &json)
                })
            {
                if self
                    .reenviar_depois
                    .insert(no_site.clone(), (ajustes, corte))
                    .is_none()
                {
                    // Uma resposta a mais virá: a do reenvio.
                    quantas += 1;
                }
                continue;
            }
            // 🔑 Só o que vai sair com **esta** revelação a registra: a que já
            // está no ar sobe a de antes, e é contra ela que a resposta confere.
            use crate::envios::Entrada;
            if matches!(entrada, Entrada::Nova | Entrada::Substituida) {
                self.parametros_no_ar.insert(no_site, json);
            }
            if entrada == Entrada::Nova {
                quantas += 1;
            }
        }
        match self.lote_no_ar.as_mut() {
            Some((total, _, _)) => *total += quantas,
            // Sem foto nova, nada a esperar: um lote de zero nunca terminaria.
            None if quantas > 0 => self.lote_no_ar = Some((quantas, 0, false)),
            None => {}
        }
        // ⚠️ **A conta da espera é o lote inteiro**, e não o que está em voo: o
        // contador do canto e o G9 falam de respostas, e todas virão.
        self.esperar_o_site(PedidoDeFoto::SalvarRevelacao, quantas, cx);
        self.despachar_os_envios(cx);
        quantas
    }

    /// Põe uma foto da galeria na fila de envio — a última revelação ganha.
    ///
    /// 🔑 **Uma entrada por foto.** Sincronizar duas vezes seguidas com ajustes
    /// diferentes mandaria a foto duas vezes ao site, a segunda desfazendo a
    /// primeira depois de dois downloads e dois JPEGs — e a ordem de chegada
    /// decidiria o que o cliente vê.
    /// A revelação desta foto hoje é outra que a que subiu? Tira o registro do
    /// envio de qualquer jeito — a resposta chegou.
    ///
    /// 🔑 A revelação de hoje é a da fila do "Salvar" (`a_subir`), senão a do
    /// depósito — a mesma ordem em que `salvar_na_galeria` monta o lote.
    /// Manda de novo a foto que um "Salvar" pegou no ar — ver
    /// [`Self::reenviar_depois`].
    fn reenviar_se_pedido(&mut self, foto_no_site: &str, cx: &mut Context<Self>) {
        let Some((ajustes, corte)) = self.reenviar_depois.remove(foto_no_site) else {
            return;
        };
        self.parametros_no_ar.insert(
            foto_no_site.to_string(),
            crate::pos_venda::porta::ajustes_em_json(&ajustes, &corte).to_string(),
        );
        self.esteira.empurrar(crate::envios::Trabalho::Revelacao {
            foto_no_site: foto_no_site.to_string(),
            ajustes: Box::new(ajustes),
            corte,
        });
        // ⚠️ A espera desta resposta já foi contada no "Salvar" que pediu o
        // reenvio — contar de novo deixava a bandeja em "2 fotos subindo" com
        // tudo já no site (visto rodando o app).
        self.despachar_os_envios(cx);
    }

    fn parametros_mudaram_no_envio(&mut self, foto_no_site: &str) -> bool {
        let Some(enviada) = self.parametros_no_ar.remove(foto_no_site) else {
            return false;
        };
        let atual = self
            .a_subir
            .iter()
            .find(|(id, _, _)| id == foto_no_site)
            .map(|(_, ajustes, corte)| {
                crate::pos_venda::porta::ajustes_em_json(ajustes, corte).to_string()
            })
            .or_else(|| {
                self.gravador
                    .guardadas_do_site()
                    .into_iter()
                    .find(|(id, _)| id == foto_no_site)
                    .map(|(_, json)| json)
            });
        atual.is_some_and(|atual| {
            !crate::pos_venda::porta::mesmos_parametros_em_texto(&atual, &enviada)
        })
    }

    /// Guarda o que a galeria tem de cada foto, na hora em que o site
    /// responde — ver [`Self::parametros_do_site`] e [`Self::locais_no_site`].
    fn lembrar_o_que_o_site_tem(&mut self, fotos: &[PhotoViewModel]) {
        let no_deposito: std::collections::HashSet<String> = self
            .gravador
            .guardadas_do_site()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        for foto in fotos {
            let Some(no_site) = foto.pos_venda_foto_id.clone() else {
                continue;
            };
            let parametros = (
                persistencia::da_foto(foto),
                persistencia::corte_da_foto(foto),
            );
            // A que nunca foi revelada no site não tem máscara lá.
            let nunca_revelada = persistencia::mesmos_parametros(
                parametros,
                (Ajustes::default(), persistencia::Corte::default()),
            );
            if !no_deposito.contains(&no_site) {
                let locais = self.gravador.locais_do_site(&no_site);
                self.locais_no_site.insert(no_site.clone(), locais);
            } else if nunca_revelada {
                self.locais_no_site.entry(no_site.clone()).or_insert(None);
            }
            self.parametros_do_site.insert(no_site, parametros);
        }
    }

    /// 🗑️ **Descartar**: estas fotos (ids no site) voltam ao que a galeria
    /// tem, e saem da fila do "Salvar" e do depósito.
    ///
    /// É o "Descartar a edição" da web (`grade.tsx`), pedido pelo dono em
    /// 27/set/2026: *"deixar como estava no servidor"*. A foto aberta na
    /// Revelação volta como passo de histórico (o `⌘Z` a traz de volta); as
    /// outras voltam só na memória e no disco.
    ///
    /// 🚨 **A que já está subindo fica.** O JPEG dela já saiu com a edição, e
    /// o site vai tê-la de qualquer jeito — descartar aqui deixaria o app
    /// mostrando uma coisa e a galeria outra. A que ainda espera a vez na
    /// esteira sai dela, com as contas descontadas como na rejeição
    /// (`largar_o_que_ia_para`).
    pub(crate) fn descartar_as_edicoes(
        &mut self,
        ids: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        let (aberta, na_revelacao) = {
            let revelacao = self.revelacao.read(cx);
            let aberta = revelacao
                .foto_aberta()
                .and_then(|f| f.pos_venda_foto_id.clone());
            let ids_na_revelacao: std::collections::HashMap<String, (String, String)> = revelacao
                .acervo()
                .iter()
                .filter_map(|f| {
                    f.pos_venda_foto_id
                        .clone()
                        .map(|no_site| (no_site, (f.id.clone(), f.name.clone())))
                })
                .collect();
            (aberta, ids_na_revelacao)
        };
        let mut descartadas: Vec<String> = Vec::new();
        let mut subindo = 0;
        let mut outras: Vec<(String, Ajustes, persistencia::Corte)> = Vec::new();
        for no_site in ids {
            // Esperando a vez: sai da esteira. No ar: fica.
            let na_fila = self.esteira.tirar_da_fila(&no_site);
            if !na_fila && self.parametros_no_ar.contains_key(&no_site) {
                subindo += 1;
                continue;
            }
            if na_fila {
                self.parametros_no_ar.remove(&no_site);
                self.sincronias_pendentes = self.sincronias_pendentes.saturating_sub(1);
                self.tirar_do_lote_do_salvar(cx);
            }
            let (ajustes, corte) = self
                .parametros_do_site
                .get(&no_site)
                .copied()
                .unwrap_or_default();
            let locais = self.locais_no_site.get(&no_site).cloned();
            let do_site = format!("{}{no_site}", persistencia::PREFIXO_DO_SITE);
            let (id, nome) = na_revelacao
                .get(&no_site)
                .cloned()
                .or_else(|| {
                    self.fotos_do_site
                        .iter()
                        .find(|f| f.pos_venda_foto_id.as_deref() == Some(no_site.as_str()))
                        .map(|f| (f.id.clone(), f.name.clone()))
                })
                .unwrap_or_else(|| (do_site, "a foto".into()));

            if aberta.as_deref() == Some(no_site.as_str()) {
                let parametros_locais = locais.clone().map(|texto| {
                    Arc::new(
                        texto
                            .and_then(|t| {
                                infrastructure::gpu_adjustments::ParametrosLocais::de_json(&t).ok()
                            })
                            .unwrap_or_default(),
                    )
                });
                self.revelacao.update(cx, |tela, cx| {
                    tela.assumir_os_parametros_do_site(
                        ajustes,
                        corte,
                        parametros_locais,
                        window,
                        cx,
                    )
                });
            } else {
                if let Some(locais) = locais {
                    if persistencia::id_no_site(&id).is_some()
                        && self.gravador.locais_do_site(&no_site) != locais
                    {
                        self.gravador.gravar_locais(id.clone(), locais);
                    }
                }
                outras.push((id.clone(), ajustes, corte));
            }
            // 🔑 A foto do catálogo não tem depósito: a revelação do site volta
            // para a linha dela.
            if persistencia::id_no_site(&id).is_none() {
                self.gravador.gravar(id.clone(), ajustes, corte);
            }
            self.a_subir.retain(|(ja, _, _)| ja != &no_site);
            self.gravador.esquecer_do_site(no_site.clone());
            if let Some(foto) = self
                .fotos_do_site
                .iter_mut()
                .find(|f| f.pos_venda_foto_id.as_deref() == Some(no_site.as_str()))
            {
                persistencia::na_foto(foto, ajustes, corte);
            }
            // A prévia local mostrava a edição: sem ela, a grade e a tira
            // voltam à imagem da galeria.
            self.esquecer_a_previa_local(&id, cx);
            descartadas.push(nome);
        }
        self.revelacao
            .update(cx, |tela, cx| tela.aplicar_descartadas(&outras, cx));
        // A grade relê as do site com o depósito novo.
        let fotos_do_site = std::mem::take(&mut self.fotos_do_site);
        self.absorver_as_do_site(fotos_do_site, cx);
        self.recontar_o_que_falta_subir(cx);
        let mut aviso = match descartadas.as_slice() {
            [] => String::new(),
            [uma] => format!("A revelação de {uma} foi descartada — ela fica como está na galeria"),
            varias => format!(
                "{} revelações descartadas — as fotos ficam como estão na galeria",
                varias.len()
            ),
        };
        if subindo > 0 {
            if !aviso.is_empty() {
                aviso.push_str(" · ");
            }
            aviso.push_str(&if subindo == 1 {
                "1 já estava subindo e foi para a galeria assim mesmo".to_string()
            } else {
                format!("{subindo} já estavam subindo e foram para a galeria assim mesmo")
            });
        }
        if !aviso.is_empty() {
            self.avisar_onde_esta_olhando(aviso, cx);
        }
        cx.notify();
    }

    fn enfileirar_para_subir(&mut self, no_site: String, ajustes: Ajustes, corte: CropSettings) {
        self.a_subir.retain(|(ja, _, _)| ja != &no_site);
        self.a_subir.push((no_site, ajustes, corte));
    }

    /// Reescreve o número no botão "Salvar na galeria" da Revelação.
    fn recontar_o_que_falta_subir(&mut self, cx: &mut Context<Self>) {
        let aberta = self
            .revelacao
            .read(cx)
            .foto_aberta()
            .and_then(|f| f.pos_venda_foto_id.clone());
        let mut ids: Vec<String> = self.a_subir.iter().map(|(id, _, _)| id.clone()).collect();
        ids.extend(self.pendentes_do_site().into_iter().map(|(id, _)| id));
        ids.sort_unstable();
        ids.dedup();
        let no_deposito = aberta
            .as_deref()
            .is_some_and(|aberta| ids.iter().any(|id| id == aberta));
        let outras = ids.len() - usize::from(no_deposito);
        let pendentes: std::collections::BTreeSet<String> = ids.into_iter().collect();
        // 📌 A grade da sessão marca as mesmas: "· não salva" no rodapé e o
        // "N edições não salvas" na barra, como a web.
        self.detalhe.update(cx, |tela, cx| {
            tela.definir_nao_salvas(pendentes.clone(), cx)
        });
        self.revelacao.update(cx, |tela, cx| {
            tela.definir_nao_salvas(outras, no_deposito, cx);
            // O ponto oco de cada miniatura da tira.
            tela.definir_pendentes(pendentes, cx);
        });
    }

    /// As revelações **desta sessão** que ainda não subiram, por id do site.
    ///
    /// 🔑 **O depósito é do app inteiro, e o lote é da galeria aberta.** Quem
    /// revelou ontem o ensaio de outro cliente e não salvou não pode ver aquelas
    /// fotos subirem porque hoje clicou em salvar aqui — é o mesmo recorte que o
    /// `salvarESair` da web faz ao filtrar por `fotos` em vez de pelo depósito.
    fn pendentes_do_site(&self) -> Vec<(String, String)> {
        self.gravador
            .guardadas_do_site()
            .into_iter()
            .filter(|(no_site, _)| {
                self.fotos_do_site
                    .iter()
                    .any(|f| f.pos_venda_foto_id.as_deref() == Some(no_site.as_str()))
            })
            .collect()
    }

    /// Põe o aviso na tela que está na frente.
    ///
    /// 🔑 A Biblioteca sempre teve `avisar`, e ela era o único destino — mas
    /// depois de salvar na galeria quem está olhando é a **sessão**, e o aviso
    /// caía numa tela que ninguém estava vendo.
    fn avisar_onde_esta_olhando(&mut self, texto: String, cx: &mut Context<Self>) {
        self.avisar_em_toast(texto, false, cx);
    }

    /// O mesmo, dito como falha — o toast vermelho do site.
    /// **A esteira vai repetir esta foto?** — e, se vai, agenda o recuo.
    ///
    /// 🚨 **Uma rede ruim não pode custar o trabalho do operador** (dono,
    /// 18/set/2026: *"essa rotina precisa ser um tanque de guerra!"*). Devolve
    /// `true` quando a foto vai de novo — e aí a tela não diz nada, porque não
    /// há o que dizer ainda.
    ///
    /// Duas contas andam junto com a repetição:
    ///
    /// - **mais uma resposta a esperar** (`esperar_a_sincronia(1)`): a tentativa
    ///   nova vai responder também, e sem somar aqui o contador do canto e o G9
    ///   zerariam com fotos ainda no ar;
    /// - **o despacho volta depois do recuo**: quem reabastece a esteira é a
    ///   resposta, e a tentativa que falhou já respondeu — sem este relógio a
    ///   foto ficaria na fila até outra resposta chegar, e a última do lote não
    ///   teria nenhuma.
    fn cuidar_da_repeticao(
        &mut self,
        desfecho: &crate::envios::Desfecho,
        cx: &mut Context<Self>,
    ) -> bool {
        let crate::envios::Desfecho::VaiRepetir { daqui_a, .. } = desfecho else {
            // A esteira parou: os relógios que sobraram não têm mais o que
            // despachar, e segurá-los seria vazar uma `Task` por foto do lote.
            if !self.esteira.andando() {
                self._repeticoes.clear();
            }
            return false;
        };
        let daqui_a = *daqui_a;
        self.esperar_a_sincronia(1, cx);
        self._repeticoes.push(cx.spawn(async move |raiz, cx| {
            cx.background_executor().timer(daqui_a).await;
            let _ = raiz.update(cx, |raiz, cx| raiz.despachar_os_envios(cx));
        }));
        true
    }

    /// O nome do arquivo de uma foto do site — o que o operador reconhece.
    ///
    /// 🔑 **Um id não serve de aviso**: `a3f1…-…` não diz qual foto ficou para
    /// trás, e o recado da recusa existe justamente para ele achar a foto e
    /// repetir o gesto nela.
    /// ⚠️ **Os dois lugares**: a foto pode estar na lista que veio da galeria
    /// aberta **ou** no acervo local (a que subiu daqui e ainda é uma linha do
    /// catálogo). Olhar só um deles devolvia o id cru justamente no caso mais
    /// comum do balcão — o lote que sai da Revelação.
    fn nome_no_site(&self, foto_no_site: &str, cx: &gpui_kit::App) -> Option<String> {
        self.fotos_do_site
            .iter()
            .find(|f| f.pos_venda_foto_id.as_deref() == Some(foto_no_site))
            .map(|f| f.name.clone())
            .or_else(|| self.biblioteca.read(cx).nome_no_site(foto_no_site))
    }

    fn avisar_falha(&mut self, texto: String, cx: &mut Context<Self>) {
        self.avisar_em_toast(texto, true, cx);
    }

    /// Põe o aviso na fila; o próximo `render` o entrega ao kit.
    ///
    /// 🔑 **Autohide**, como o `sonner` do site: o aviso conta o que acabou de
    /// acontecer, e ficar na tela depois disso é ruído que o operador aprende a
    /// ignorar. O tempo é o do kit (5 s).
    fn avisar_em_toast(&mut self, texto: String, erro: bool, cx: &mut Context<Self>) {
        // O erro do site chega cru; o toast mostra a frase (`erro_da_api`).
        let texto = if erro {
            crate::erro_da_api::legivel(&texto)
        } else {
            texto
        };
        // 🔊 Todo toast vermelho da raiz é uma falha que pede o operador.
        if erro {
            crate::sons::soar(crate::sons::Evento::Falha, "Falha", &texto, cx);
        }
        #[cfg(test)]
        self.avisos_dados.push((texto.clone(), erro));
        self.proximo_toast = self.proximo_toast.wrapping_add(1);
        let aviso = (self.proximo_toast, SharedString::from(texto), erro);
        self.toasts.push(aviso.clone());
        self.avisos_a_entregar.push(aviso);
        // ⚠️ **Nunca mais do que cabe na tela.** Uma esteira que falha em série
        // empilharia um aviso por foto; o site descarta os antigos do mesmo
        // jeito.
        while self.toasts.len() > MAXIMO_DE_TOASTS {
            let (velho, _, _) = self.toasts.remove(0);
            // O que nem chegou ao kit sai da fila; o que chegou, o kit tira.
            let na_fila = self.avisos_a_entregar.len();
            self.avisos_a_entregar.retain(|(id, _, _)| *id != velho);
            if self.avisos_a_entregar.len() == na_fila {
                self.avisos_a_tirar.push(velho);
            }
        }
        cx.notify();
    }

    /// Entrega ao kit os avisos da fila: no alto, no meio, por cima da tela.
    ///
    /// 🎨 **As cores do `richColors` do site**: verde para o que deu certo,
    /// vermelho para o que falhou — e não o cinza do popover, que faz um erro
    /// parecer um recado.
    ///
    /// 🚨 **Pelo `window.defer`**: a lista do kit mora no `Root`, que está no
    /// meio do quadro quando a raiz se desenha.
    fn entregar_os_avisos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        if self.avisos_a_entregar.is_empty() && self.avisos_a_tirar.is_empty() {
            return;
        }
        let tirar = std::mem::take(&mut self.avisos_a_tirar);
        let raiz = cx.entity().downgrade();
        let avisos: Vec<_> = std::mem::take(&mut self.avisos_a_entregar)
            .into_iter()
            .map(|(id, texto, erro)| {
                let tipo = if erro {
                    crate::estilo::Toast::Erro
                } else {
                    crate::estilo::Toast::Sucesso
                };
                let raiz = raiz.clone();
                crate::estilo::toast(texto, tipo, cx)
                    .id1::<AvisoDaRaiz>(id)
                    .on_close(move |_, cx| {
                        let _ = raiz.update(cx, |raiz, cx| {
                            raiz.toasts.retain(|(este, _, _)| *este != id);
                            cx.notify();
                        });
                    })
            })
            .collect();
        window.defer(cx, move |window, cx| {
            // Sem a raiz do kit (as janelas de teste de uma tela só) não há
            // lista onde pôr o aviso — e o `WindowExt` entraria em pânico.
            if window
                .root::<gpui_kit::component::Root>()
                .flatten()
                .is_none()
            {
                return;
            }
            for id in tirar {
                window.remove_notification1::<AvisoDaRaiz>(id, cx);
            }
            for aviso in avisos {
                window.push_notification(aviso, cx);
            }
        });
    }

    /// A porta foi respondida: o app passa a existir.
    ///
    /// 🔑 **A sessão desce para as telas aqui**, e não é pedida de novo em
    /// nenhuma delas: entrar duas vezes na mesma conta, na mesma abertura, é
    /// atrito puro.
    pub fn entrar_na_conta(
        &mut self,
        sessao: domain::services::pos_venda::Sessao,
        cx: &mut Context<Self>,
    ) {
        // 🪟 A entrada deixa o cursor no campo de e-mail; a tela dela some
        // agora, e o foco vai para a raiz no próximo desenho (aqui não há
        // janela) — e não cai num campo que deixou de existir.
        self.foco_ao_entrar = true;
        // A lista já pede as sessões: quem entrou vai querer ver em qual
        // galeria está trabalhando antes de qualquer outra coisa.
        self.sessoes
            .update(cx, |tela, cx| tela.definir_sessao(sessao.clone(), cx));
        self.balcao
            .update(cx, |tela, cx| tela.definir_sessao(sessao.clone(), cx));
        self.detalhe
            .update(cx, |tela, _cx| tela.definir_sessao(sessao.clone()));
        self.caixa
            .update(cx, |tela, _cx| tela.definir_sessao(sessao.clone()));
        self.retencao
            .update(cx, |tela, _cx| tela.definir_sessao(sessao.clone()));
        self.nova_sessao
            .update(cx, |tela, _cx| tela.definir_sessao(sessao.clone()));
        // 💬 O chatbot passa a escutar já: o aviso tem de chegar com o
        // operador em qualquer tela.
        self.chatbot
            .update(cx, |tela, cx| tela.definir_sessao(sessao.clone(), cx));
        self.agenda
            .update(cx, |tela, cx| tela.definir_sessao(sessao.clone(), cx));
        // 🔑 **Entrou: a primeira tela é a lista de sessões.** Na web é de
        // onde tudo parte, e abrir no catálogo global foi o que fez o app
        // parecer "aberto e estranho" para quem vinha de lá. 🔁 Quando o
        // `/auth/me` responde, a retomada leva para onde o operador estava ao
        // fechar ou atualizar (`app/retomada.rs`).
        self.tela = Tela::Sessoes;
        // 📡 O fluxo do aviso de versão e o envio dos relatos guardados — a
        // conta é o que autoriza falar com o servidor (`telemetria`).
        crate::telemetria::conta_entrou(sessao.clone());
        self.sessao = Some(sessao);
        self.carregar_conta(cx);
        self.carregar_favoritas(cx);
        // 🚨 A Meta recusando as mensagens da casa: o rodapé avisa.
        self.vigiar_o_whatsapp(cx);
        cx.notify();
    }

    /// A conta do site, quando o app já passou da porta.
    pub fn sessao(&self) -> Option<&domain::services::pos_venda::Sessao> {
        self.sessao.as_ref()
    }

    /// Se o app já passou da porta.
    pub fn entrou(&self) -> bool {
        self.sessao.is_some()
    }

    /// Fecha o modal, **sem** jogar a listagem fora.
    ///
    /// 🔑 Quem fecha por engano depois de marcar 300 fotos de um cartão não pode
    /// perder a marcação. A listagem só se perde ao escolher outra origem.
    pub fn fechar_importacao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.importando = false;
        // E o foco volta para a raiz, senão `Esc` e `Cmd+Z` param de funcionar
        // depois de a importação fechar — o mesmo buraco do campo de busca.
        window.focus(&self.foco, cx);
        cx.notify();
    }

    pub fn importando(&self) -> bool {
        self.importando
    }

    /// `Cmd+Z` e `Cmd+Shift+Z` só existem dentro da Revelação.
    ///
    /// 🔑 As ações moram no contexto da raiz, e não no da Revelação, porque a
    /// Revelação **não tem foco próprio** — a raiz é quem carrega o
    /// `FocusHandle`. Quando ela ganhar um (o crop overlay vai precisar), as duas
    /// ligações mudam de contexto junto e esta guarda some.
    ///
    /// ⚠️ Na Biblioteca elas não fazem nada, e é decisão: `Cmd+Z` ali seria
    /// "desfazer a última nota/sinalizador", que o legado não tem. Fazer com que
    /// desfizesse a revelação de uma foto que nem está na tela seria pior do que
    /// não fazer nada.
    fn ao_apagar_fotos(
        &mut self,
        _acao: &ApagarFotos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Na Revelação, o `Delete` é do retoque selecionado — nunca da foto.
        if self.tela == Tela::Revelacao {
            // No Enquadrar, com uma guia de perspectiva selecionada, é dela.
            self.revelacao.update(cx, |tela, cx| {
                // Depois do retoque, a máscara escolhida (como no Lightroom).
                if !tela.apagar_guia_selecionada(window, cx) && !tela.apagar_retoque_selecionado(cx)
                {
                    tela.apagar_mascara_selecionada(cx);
                }
            });
            return;
        }
        // 🗑️ Na sessão, `Delete` é o "Excluir" do painel: a foto da vez ou as
        // marcadas, com a frase no diálogo — nunca direto.
        if self.tela == Tela::Sessao {
            self.detalhe
                .update(cx, |tela, cx| tela.excluir_pela_tecla(window, cx));
            return;
        }
        // ⚠️ Só na Biblioteca. Na Revelação a tecla apagaria a foto que está
        // sendo revelada, deixando a tela com uma foto que já não existe.
        if self.tela != Tela::Biblioteca {
            return;
        }
        self.biblioteca
            .update(cx, |tela, cx| tela.pedir_para_apagar(cx));
    }

    fn ao_copiar_revelacao(
        &mut self,
        _acao: &CopiarRevelacao,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 🔑 Na Revelação não há `⌘⇧C` (o site não tem): lá ele copiaria a
        // seleção da Biblioteca, que não é a foto na tela.
        if self.tela == Tela::Revelacao {
            return;
        }
        self.copiar_revelacao(cx);
    }

    fn ao_colar_revelacao(
        &mut self,
        _acao: &ColarRevelacao,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tela == Tela::Revelacao {
            return;
        }
        self.colar_revelacao(cx);
    }

    /// A Revelação está no ar **e** não está no Comparar — onde desfazer,
    /// enquadrar e ver o antes mexeriam na aberta sem ela estar sozinha no palco.
    fn revelando_sozinha(&self, cx: &gpui_kit::App) -> bool {
        self.tela == Tela::Revelacao && !self.revelacao.read(cx).comparando()
    }

    fn ao_desfazer(&mut self, _acao: &Desfazer, window: &mut Window, cx: &mut Context<Self>) {
        if self.revelando_sozinha(cx) {
            self.revelacao
                .update(cx, |tela, cx| tela.desfazer(window, cx));
        }
    }

    fn ao_refazer(&mut self, _acao: &Refazer, window: &mut Window, cx: &mut Context<Self>) {
        if self.revelando_sozinha(cx) {
            self.revelacao
                .update(cx, |tela, cx| tela.refazer(window, cx));
        }
    }

    /// `R` entra e sai do modo de corte, e só dentro da Revelação.
    fn ao_alternar_corte(
        &mut self,
        _acao: &AlternarCorte,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.revelando_sozinha(cx) {
            self.revelacao
                .update(cx, |tela, cx| tela.alternar_corte(window, cx));
        }
    }

    /// `\` alterna entre a foto revelada e a original.
    fn ao_alternar_original(
        &mut self,
        _acao: &AlternarOriginal,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.revelando_sozinha(cx) {
            self.revelacao
                .update(cx, |tela, cx| tela.alternar_original(cx));
        }
    }

    /// As quinze teclas de triagem só valem na Biblioteca.
    ///
    /// 🔑 **Elas moram na raiz, e não na Biblioteca**, pela mesma razão que o
    /// `Cmd+Z` da Revelação: quem tem o `FocusHandle` é a raiz, e ação só é
    /// alcançada em quem está no **caminho do foco**. Uma ligação declarada no
    /// contexto da Biblioteca nasceria morta — o caminho vai da raiz até o nó
    /// focado, e a Biblioteca é filha dele, não ancestral.
    ///
    /// ⚠️ **Na Revelação elas não fazem nada, e é decisão.** O legado tria de lá
    /// também (`get_target_photos` aceita `Develop`), mas a Revelação nova não
    /// tem filmstrip nem seleção própria de acervo — dar nota lá exigiria
    /// escolher em qual foto, e a resposta certa depende de uma tela que ainda
    /// não existe. Fica registrado como pendente da fase 4.
    pub(crate) fn na_biblioteca(
        &mut self,
        cx: &mut Context<Self>,
        acao: impl FnOnce(&mut Biblioteca, &mut Context<Biblioteca>),
    ) {
        // A Biblioteca é o catálogo local; a grade do ensaio mostra o que está
        // no site, e quem despacha para ela é `na_grade`.
        if self.tela != Tela::Biblioteca {
            return;
        }
        self.biblioteca.update(cx, |tela, cx| acao(tela, cx));
    }

    /// Um passo na tela que está no ar.
    fn andar(&mut self, passo: i32, window: &mut Window, cx: &mut Context<Self>) {
        match self.tela {
            Tela::Biblioteca => self.biblioteca.update(cx, |tela, cx| tela.andar(passo, cx)),
            Tela::Revelacao => self
                .revelacao
                .update(cx, |tela, cx| tela.andar(passo, window, cx)),
            // Na Impressão as setas não andam: quem escolhe ali é a faixa de
            // baixo, e "a próxima" não quer dizer nada sobre uma folha. Nas
            // Sessões, pelo mesmo motivo: a lista se percorre com a busca.
            // Na sessão as setas andam na grade dela — é o que a legenda da
            // tira promete.
            Tela::Sessao => self.detalhe.update(cx, |tela, cx| tela.andar(passo, cx)),
            // No Backup as setas não andam: a lista é de arquivos, e quem
            // navega é o clique — como no site.
            Tela::Impressao
            | Tela::Sessoes
            | Tela::Caixa
            | Tela::Retencao
            | Tela::NovaSessao
            | Tela::Backup
            | Tela::Chatbot
            | Tela::Agenda
            | Tela::Recuperacao => {}
        }
    }

    /// Uma linha para cima ou para baixo, na grade que estiver no ar.
    ///
    /// 🔑 **Quem sabe quantas colunas cabem é aqui**, e não a tela: a conta
    /// depende da largura da janela, que é do `Window`. Cada grade tem a sua —
    /// a da sessão divide a linha com o painel da foto, a da Biblioteca com a
    /// árvore de pastas.
    ///
    /// ⚠️ **Na Revelação as setas ↑↓ não andam.** Lá não há linha: a foto é uma
    /// só, e ← → já percorrem a tira. Andar de sete em sete numa lista de uma
    /// dimensão seria um salto sem sentido na tela.
    fn andar_linha(&mut self, passo: i32, window: &mut Window, cx: &mut Context<Self>) {
        match self.tela {
            Tela::Biblioteca => {
                let colunas = self.biblioteca.read(cx).colunas_visiveis(window);
                self.biblioteca
                    .update(cx, |tela, cx| tela.andar_linha(passo, colunas, cx))
            }
            Tela::Sessao => {
                let colunas = self.detalhe.read(cx).colunas_visiveis(window);
                self.detalhe
                    .update(cx, |tela, cx| tela.andar_linha(passo, colunas, cx))
            }
            Tela::Revelacao
            | Tela::Impressao
            | Tela::Backup
            | Tela::Sessoes
            | Tela::Caixa
            | Tela::Retencao
            | Tela::NovaSessao
            | Tela::Chatbot
            | Tela::Agenda
            | Tela::Recuperacao => {}
        }
    }

    fn ao_voltar(
        &mut self,
        _acao: &VoltarParaBiblioteca,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Só volta se há de onde voltar. Sem esta guarda, `Esc` na Biblioteca
        // seria uma tecla que consome o evento e não faz nada — e o próximo
        // atalho que quisesse `Esc` ali nasceria quebrado.
        //
        // ⚠️ **O `Esc` sai da Impressão também, e no legado não sai** — lá a
        // condição é `current_view == CurrentView::Develop`, e do módulo de
        // impressão só se sai clicando em "Library". A alternativa a esta linha
        // é uma tecla que responde numa tela e emudece na outra, que é mais
        // caro de aprender do que qualquer uma das duas regras inteiras.
        // No Enquadrar, o `Esc` só sai da ferramenta — como no site.
        // O modal "Importar fotos" da sessão fecha no `Esc`, como todo diálogo.
        if self.tela == Tela::Sessao && self.detalhe.read(cx).importacao_aberta() {
            self.detalhe
                .update(cx, |tela, cx| tela.fechar_a_importacao(cx));
            return;
        }
        if self.tela == Tela::Revelacao && self.revelacao.read(cx).cortando() {
            self.revelacao
                .update(cx, |tela, cx| tela.cancelar_corte(cx));
            return;
        }
        // 🎞️ O conta-gotas do Básico armado: o `Esc` só o desarma.
        if self.tela == Tela::Revelacao
            && self
                .revelacao
                .update(cx, |tela, cx| tela.esc_do_conta_gotas(cx))
        {
            return;
        }
        // Na Revelação local, o `Esc` larga primeiro o laço em curso, depois a
        // seleção, depois a ferramenta — e só então sai da Revelação.
        if self.tela == Tela::Revelacao && self.revelacao.update(cx, |tela, cx| tela.esc_local(cx))
        {
            return;
        }
        // 🚨 **No Comparar, o `Esc` sai dele — e não da Revelação.** O cliente
        // está olhando as duas; fechar tudo com a tecla de desistir seria o
        // mesmo tombo do `Esc` no Enquadrar.
        if self.tela == Tela::Revelacao && self.revelacao.read(cx).comparando() {
            self.revelacao
                .update(cx, |tela, cx| tela.sair_do_comparar(window, cx));
            return;
        }
        // 🚨 **Só a Revelação e a impressão têm de onde voltar.** Até
        // 2026-09-17 era "toda tela que não é a Biblioteca": `Esc` na galeria
        // passava pela saída da Revelação e trocava o recorte e a seleção da
        // grade pelos da tira, e na lista de sessões, no caixa e na retenção
        // levava à Biblioteca — uma tela que o app nem mostra mais. Nessas a
        // tecla segue adiante, como no site.
        match self.tela {
            Tela::Revelacao | Tela::Impressao => self.voltar_para_biblioteca(window, cx),
            Tela::Biblioteca => {}
            Tela::Sessao
            | Tela::Sessoes
            | Tela::Caixa
            | Tela::Retencao
            | Tela::NovaSessao
            | Tela::Backup
            | Tela::Chatbot
            | Tela::Agenda
            | Tela::Recuperacao => cx.propagate(),
        }
    }

    /// Se há uma sessão aberta — sem ela, nada trabalha.
    ///
    /// 🚨 **Tudo acontece dentro de uma sessão** — regra do dono, 6/set/2026:
    /// importar, revelar, escolher com o cliente, exportar e gerar o link são
    /// gestos *sobre um ensaio*, e não sobre um catálogo solto. Fora dela só
    /// existe a lista, que é onde se escolhe em qual entrar.
    ///
    /// ⚠️ **E não há mais a saída pela qual isto era opcional.** O botão
    /// "trabalhar offline" caiu em 6/set/2026, no mesmo dia em que nasceu: o
    /// propósito do app é a integração com o pós-venda, e catálogo solto não
    /// pertence a ensaio nenhum. Sem rede volta como sincronização.
    ///
    /// 🔑 **A impressão entra na regra pelo mesmo motivo que o resto**, e o dono
    /// disse por quê: revelação e emolduramento vão virar **produtos com custo**
    /// dentro do ensaio. Uma folha impressa fora de uma sessão seria trabalho
    /// que ninguém tem como cobrar — e o lugar de descobrir isso não é depois de
    /// o cliente sair.
    ///
    /// 📌 **E é por isso que a trava é o pré-requisito de uma coisa que ainda não
    /// existe**: o dono avisou em 6/set/2026 que o sistema vai **contabilizar
    /// pedidos de revelação**. Contar quantas revelações um ensaio teve só é
    /// possível se toda revelação pertencer a um ensaio — e é exatamente isso
    /// que esta guarda passa a garantir, antes de haver o que contar.
    pub fn pode_trabalhar(&self) -> bool {
        self.sessao_aberta.is_some()
    }

    /// As Configurações, no `Dialog` do gpui-kit.
    fn modal_de_configuracoes(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let miolo = v_flex()
            .gap(px(16.))
            .child(crate::dialogo::cabecalho_com_x(
                "fechar-configuracoes",
                "Configurações",
                cx.listener(|este, _, window, cx| este.fechar_configuracoes(window, cx)),
                cx,
            ))
            .child(self.configuracoes.clone())
            .into_any_element();
        // A aba dos sons tem uma linha por aviso, com três campos e o "Ouvir";
        // a do cache é uma coluna só.
        let largura = if self.configuracoes.read(cx).aba() == 0 {
            920.
        } else {
            520.
        };
        crate::dialogo::desenhar_conteudo(
            Some(miolo),
            None,
            crate::dialogo::Jeito::alerta(largura),
            |este, window, cx| este.fechar_configuracoes(window, cx),
            window,
            cx,
        )
    }

    /// O modal por cima de tudo, com um véu que escurece o que ficou atrás.
    ///
    /// ⚠️ **O véu não é enfeite**: ele diz que o que está atrás não responde. Sem
    /// ele, clicar numa foto da Biblioteca durante a importação pareceria
    /// funcionar e não faria nada.
    /// O modal de exportação. Menor que o de importação de propósito: a
    /// escolha inteira é uma pasta, e uma janela grande em volta de dois botões
    /// sugere que falta preencher alguma coisa.
    /// O aviso de apagar — o segundo aviso deste app sobre algo que não volta.
    ///
    /// 🚨 **O que ele precisa dizer, e diz**: quantas fotos, que o **arquivo
    /// continua no disco**, e que **a revelação vai junto**. Sem a segunda
    /// frase, quem lê "apagar" imagina perda de arquivo e não clica; sem a
    /// terceira, clica achando que reimportar desfaz — e reimportar devolve o
    /// arquivo, não os 46 ajustes.
    fn aviso_de_apagar(
        &self,
        quantas: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let titulo = if quantas == 1 {
            "Tirar 1 foto do catálogo?".to_string()
        } else {
            format!("Tirar {quantas} fotos do catálogo?")
        };
        let miolo = crate::dialogo::miolo_da_pergunta(
            "apagar-pergunta",
            titulo,
            "O arquivo continua no disco — sai só do catálogo. ⚠️ A revelação vai junto: \
             reimportar devolve a foto, não os ajustes.",
            cx,
        );
        let rodape = crate::dialogo::rodape_da_pergunta(cx)
            .child(
                crate::estilo::botao_contorno("apagar-cancelar", cx)
                    .child("Cancelar")
                    .on_click(cx.listener(|este, _, _, cx| {
                        este.biblioteca
                            .update(cx, |tela, cx| tela.cancelar_apagar(cx));
                    })),
            )
            .child(
                crate::estilo::botao_perigo("apagar-confirmar", cx)
                    .child("Tirar do catálogo")
                    .on_click(cx.listener(|este, _, _, cx| {
                        este.biblioteca
                            .update(cx, |tela, cx| tela.apagar_confirmado(cx));
                    })),
            )
            .into_any_element();
        crate::dialogo::desenhar_conteudo(
            Some(miolo),
            Some(rodape),
            crate::dialogo::Jeito::alerta(448.),
            |este, _, cx| {
                este.biblioteca
                    .update(cx, |tela, cx| tela.cancelar_apagar(cx));
            },
            window,
            cx,
        )
    }

    /// A exportação, no `Dialog` do gpui-kit — da largura do
    /// `exportar-dialogo.tsx` do site (`sm:max-w-md`).
    fn modal_de_exportacao(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let titulo = self.exportacao.read(cx).titulo();
        let miolo = v_flex()
            .gap(px(16.))
            .child(crate::dialogo::cabecalho_com_x(
                "fechar-exportacao",
                titulo,
                cx.listener(|este, _, window, cx| este.fechar_exportacao(window, cx)),
                cx,
            ))
            .child(self.exportacao.clone())
            .into_any_element();
        // O rodapé do `AlertDialogFooter`: os botões são da exportação, que
        // sabe em que momento o lote está.
        let rodape = self.exportacao.update(cx, |tela, cx| tela.rodape(cx));
        crate::dialogo::desenhar_conteudo(
            Some(miolo),
            Some(rodape),
            crate::dialogo::Jeito::alerta(448.),
            |este, window, cx| este.fechar_exportacao(window, cx),
            window,
            cx,
        )
    }

    /// 📖 O visualizador de PDF, no `Dialog` do gpui-kit: largo, do tamanho
    /// que a janela dá ([`crate::pdf::tela::largura_do_dialogo`]), com o nome
    /// do arquivo no alto. `Esc`, o X e o clique fora fecham.
    ///
    /// ⚠️ O X é o do cabeçalho, e não o do kit (`x: false`): com os dois, a
    /// caixa mostrava dois X um em cima do outro.
    fn modal_do_pdf(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pdf = self.pdf.clone()?;
        let titulo = pdf.read(cx).titulo();
        let miolo = v_flex()
            .gap(px(12.))
            .child(crate::dialogo::cabecalho_com_x(
                "fechar-pdf",
                titulo,
                cx.listener(|este, _, window, cx| este.fechar_pdf(window, cx)),
                cx,
            ))
            .child(pdf)
            .into_any_element();
        crate::dialogo::desenhar_conteudo(
            Some(miolo),
            None,
            crate::dialogo::Jeito {
                x: false,
                ..crate::dialogo::Jeito::dialogo(crate::pdf::tela::largura_do_dialogo(window))
            },
            |este, window, cx| este.fechar_pdf(window, cx),
            window,
            cx,
        )
    }

    /// O diálogo da negociação — véu, caixa e botões são dele
    /// (`balcao/tela.rs`), como o `NegociacaoDialog` do site.
    fn modal_do_balcao(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        div().absolute().inset_0().child(self.balcao.clone())
    }

    /// A importação, no `Dialog` do gpui-kit: 760 × 560, como a janela de
    /// antes.
    fn modal_de_importacao(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let miolo = v_flex()
            .h(px(528.))
            .gap(px(16.))
            .child(crate::dialogo::cabecalho_com_x(
                "fechar-importacao",
                "Importar fotos",
                cx.listener(|este, _, window, cx| este.fechar_importacao(window, cx)),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.importacao.clone()),
            )
            .into_any_element();
        crate::dialogo::desenhar_conteudo(
            Some(miolo),
            None,
            crate::dialogo::Jeito::alerta(760.),
            |este, window, cx| este.fechar_importacao(window, cx),
            window,
            cx,
        )
    }
}

impl Render for Aplicativo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _t = crate::regua::trecho("raiz: render");
        if self.foco_ao_entrar {
            self.foco_ao_entrar = false;
            // A raiz, e não a tela da vez: ela está sempre desenhada, e é
            // onde o foco estava antes de a entrada pedir o campo de e-mail.
            window.focus(&self.foco, cx);
        }
        // ⏱️ O começo do quadro, para a ferramenta de desempenho (uma leitura
        // atômica com ela desligada). O fim é o sentinela, lá embaixo.
        crate::desempenho::quadro_comecou();
        if crate::desempenho::ativa() {
            let escala = window.scale_factor();
            let tamanho = window.viewport_size();
            crate::desempenho::janela_principal(
                self.tela.nome_para_desempenho(),
                (
                    (f32::from(tamanho.width) * escala).round() as u32,
                    (f32::from(tamanho.height) * escala).round() as u32,
                ),
                escala,
            );
        }
        // 🚨 A porta vem antes de tudo, inclusive das teclas: com o app inteiro
        // desenhado por baixo, as quinze teclas de triagem continuariam
        // chegando à Biblioteca por trás da tela de login.
        if self.sessao.is_none() {
            crate::janela::marcar_faixa_com_controles(false, window, cx);
            return crate::janela::raiz_do_conteudo(div())
                .size_full()
                .child(self.entrada.clone())
                .into_any_element();
        }

        // 🧾 O caixa flutuante só existe na galeria e na revelação, e só ali
        // ele escuta as teclas F.
        // 🪟 A faixa primeiro, e a marca antes de as telas se desenharem: com
        // ela na tela, os botões de janela moram nela, e as barras de baixo
        // não desenham os seus (`janela::controles_da_tela`).
        let faixa_das_guias = self.faixa_das_guias(window, cx);
        // 🔔 Os avisos da fila vão para a lista do kit (`avisar_em_toast`).
        self.entregar_os_avisos(window, cx);
        // 🧹 O fim da limpeza das fotos, em qualquer tela (#25).
        self.avisar_o_fim_da_limpeza(window, cx);
        // 🔁 A volta para onde se estava, e o retrato de agora no disco.
        self.cuidar_da_retomada(window, cx);
        // Os modais da raiz são o `Dialog` do gpui-kit (`crate::dialogo`).
        let modal_de_importacao = self
            .importando
            .then(|| self.modal_de_importacao(window, cx))
            .flatten();
        // 📖 Um diálogo por vez: com o PDF aberto, a exportação espera atrás.
        let modal_do_pdf = self.modal_do_pdf(window, cx);
        let modal_de_exportacao = (self.exportando && modal_do_pdf.is_none())
            .then(|| self.modal_de_exportacao(window, cx))
            .flatten();
        let aviso_de_apagar = self
            .biblioteca
            .read(cx)
            .confirmando_apagar()
            .and_then(|quantas| self.aviso_de_apagar(quantas, window, cx));
        let aviso_de_saida = self
            .saida
            .and_then(|saida| self.aviso_de_saida(saida, window, cx));
        let escolha_de_monitor = if self.escolha_de_monitor.esta_aberto() {
            self.escolha_de_monitor(window, cx)
        } else {
            None
        };
        let modal_de_configuracoes = self
            .configurando
            .then(|| self.modal_de_configuracoes(window, cx))
            .flatten();
        crate::janela::marcar_faixa_com_controles(faixa_das_guias.is_some(), window, cx);

        let com_caixa = matches!(self.tela, Tela::Sessao | Tela::Revelacao);
        self.entregar_o_convite_ao_cliente(com_caixa, cx);
        self.caixa_flutuante
            .update(cx, |caixa, _| caixa.definir_visivel(com_caixa));
        let cliente_aberto = self.cliente_aberto();
        let modo_do_cliente = self.modo_do_cliente;
        self.revelacao.update(cx, |tela, cx| {
            tela.definir_cliente_aberto(cliente_aberto, cx);
            tela.definir_modo_do_cliente(modo_do_cliente, cx);
        });

        // A moldura da janela não recebe o clique do conteúdo — senão, com a
        // janela maximizada, a borda de 12 px vira redimensionar
        // (`janela::raiz_do_conteudo`).
        crate::janela::raiz_do_conteudo(div())
            .key_context(CONTEXTO)
            .relative()
            .track_focus(&self.foco)
            // 🧑‍💼 Fase de captura: marca antes de qualquer filho, sem parar o
            // clique.
            .capture_any_mouse_down(cx.listener(|raiz, _, _, cx| raiz.marcar_atividade(cx)))
            .map(|raiz| self.ouvir_atalhos_da_revelacao(raiz, window, cx))
            .on_action(cx.listener(Self::ao_voltar))
            .on_action(cx.listener(Self::ao_desfazer))
            .on_action(cx.listener(Self::ao_refazer))
            .on_action(cx.listener(Self::ao_alternar_corte))
            .on_action(cx.listener(Self::ao_alternar_original))
            .on_action(cx.listener(Self::ao_copiar_revelacao))
            .on_action(cx.listener(Self::ao_colar_revelacao))
            .on_action(cx.listener(Self::ao_apagar_fotos))
            // A tabela de triagem. Quinze linhas de uma linha: a regra de cada
            // uma está em `biblioteca::marcacao`, e aqui só se diz qual ação
            // chama qual método — como a tabela de `controles.rs` faz com os 42
            // sliders da Revelação.
            // 🔑 As setas valem nas **duas** telas, e cada uma anda na sua
            // lista: na Biblioteca a seleção da grade, na Revelação a foto que
            // está sendo revelada. É o que o legado faz (`navigate_library` e o
            // ramo `Develop` do mesmo bloco), e é o que permite revelar 200
            // fotos sem voltar à grade entre uma e outra.
            .on_action(cx.listener(|este, _: &Adiante, window, cx| {
                este.andar(1, window, cx);
            }))
            .on_action(cx.listener(|este, _: &Atras, window, cx| {
                este.andar(-1, window, cx);
            }))
            .on_action(cx.listener(|este, _: &Abaixo, window, cx| {
                este.andar_linha(1, window, cx);
            }))
            .on_action(cx.listener(|este, _: &Acima, window, cx| {
                este.andar_linha(-1, window, cx);
            }))
            .on_action(cx.listener(|este, _: &SemNota, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.dar_nota(0, cx),
                    |grade, cx| grade.dar_nota(0, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &UmaEstrela, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.dar_nota(1, cx),
                    |grade, cx| grade.dar_nota(1, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &DuasEstrelas, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.dar_nota(2, cx),
                    |grade, cx| grade.dar_nota(2, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &TresEstrelas, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.dar_nota(3, cx),
                    |grade, cx| grade.dar_nota(3, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &QuatroEstrelas, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.dar_nota(4, cx),
                    |grade, cx| grade.dar_nota(4, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &CincoEstrelas, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.dar_nota(5, cx),
                    |grade, cx| grade.dar_nota(5, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &CorVermelha, _w, cx| {
                este.na_biblioteca(cx, |tela, cx| tela.dar_cor(VERMELHO, cx))
            }))
            .on_action(cx.listener(|este, _: &CorAmarela, _w, cx| {
                este.na_biblioteca(cx, |tela, cx| tela.dar_cor(AMARELO, cx))
            }))
            .on_action(cx.listener(|este, _: &CorVerde, _w, cx| {
                este.na_biblioteca(cx, |tela, cx| tela.dar_cor(VERDE, cx))
            }))
            .on_action(cx.listener(|este, _: &CorAzul, _w, cx| {
                este.na_biblioteca(cx, |tela, cx| tela.dar_cor(AZUL, cx))
            }))
            // 🚨 **`P` na sessão é "levada no balcão", como na web** — e o
            // rodapé da tira sempre prometeu isso ("P levada no balcão"). Ele
            // só marcava a bandeira do Lightroom, que **não existe** na galeria
            // do site: quem apertava P no balcão achava que tinha sinalizado a
            // foto do cliente e não tinha marcado nada lá.
            //
            // 🔑 Na **Biblioteca** ele continua sendo a bandeira do Lightroom:
            // ali a tela é a do catálogo local, e é a gramática que o fotógrafo
            // traz de lá. `B` segue valendo na sessão, como atalho de quem já
            // aprendeu.
            .on_action(cx.listener(|este, _: &Escolher, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.alternar_levada(cx),
                    |grade, cx| grade.sinalizar(1, cx),
                )
            }))
            // 🚨 **`X` na sessão é a rejeição do contrato** (C21), e não a
            // bandeira do Lightroom: ela marca a foto, tira-a da vista do
            // cliente e a segura fora da fila de subida — sem apagar nada.
            //
            // 🔑 Na **Biblioteca** ele continua sendo a bandeira, como o `P`:
            // ali a tela é a do catálogo local, e é a gramática que o fotógrafo
            // traz de lá. As duas escrevem o mesmo `flag = -1` na foto que
            // ainda não subiu — é a mesma marca, lida por dois nomes.
            .on_action(cx.listener(|este, _: &Rejeitar, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.alternar_rejeicao(cx),
                    |grade, cx| grade.sinalizar(REJEITADA_NO_CATALOGO, cx),
                )
            }))
            .on_action(cx.listener(|este, _: &Desmarcar, _w, cx| {
                este.na_biblioteca(cx, |tela, cx| tela.sinalizar(0, cx))
            }))
            .on_action(cx.listener(|este, _: &AlternarQrDoBot, _w, cx| {
                if este.tela == Tela::Sessao {
                    este.detalhe.update(cx, |tela, cx| tela.alternar_o_qr(cx));
                }
            }))
            .on_action(cx.listener(|este, _: &AlternarComprada, _w, cx| {
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.alternar_levada(cx),
                    |grade, cx| grade.marcar_comprada(cx),
                )
            }))
            // 🔑 Na Revelação, `Cmd+A` e `Cmd+D` são da **tira**: marcam o
            // lote da sincronização, como no site — e nenhum dos dois troca a
            // foto aberta.
            .on_action(cx.listener(|este, _: &SelecionarTudo, _w, cx| {
                if este.tela == Tela::Revelacao {
                    este.revelacao.update(cx, |tela, cx| tela.marcar_todas(cx));
                    return;
                }
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.selecionar_tudo(cx),
                    |grade, cx| grade.selecionar_tudo(cx),
                )
            }))
            .on_action(cx.listener(|este, _: &LimparSelecao, _w, cx| {
                if este.tela == Tela::Revelacao {
                    este.revelacao.update(cx, |tela, cx| tela.desmarcar(cx));
                    return;
                }
                este.na_grade(
                    cx,
                    |sessao, cx| sessao.limpar_selecao(cx),
                    |grade, cx| grade.limpar_selecao(cx),
                )
            }))
            .on_action(cx.listener(|este, _: &TelaCheiaDoCliente, _w, cx| {
                este.alternar_tela_cheia_do_cliente(cx)
            }))
            .on_action(cx.listener(|_, _: &AlternarTelaCheiaDoApp, window, _| {
                window.toggle_fullscreen();
            }))
            .on_action(cx.listener(|este, _: &AlternarMenuLateral, _w, cx| {
                este.alternar_menu_lateral(cx);
            }))
            .map(|raiz| self.ouvir_atalhos_das_guias(raiz, cx))
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            // 🎨 **A moldura do dashboard do site**: o menu lateral à esquerda,
            // e à direita o cabeçalho de 56 px sobre a tela. A galeria e a
            // revelação não têm o cabeçalho: a barra de cada uma já tem o dela.
            //
            // 🚨 **O menu fica também na Revelação** (dono, 24/set/2026: *"a
            // barra do menu lateral não pode fechar no modo revelação, pois dá
            // uma sensação de falta de acabamento"*). Até aqui ela cobria a
            // janela inteira, como o `fixed inset-0` do site, e a moldura do
            // app sumia e voltava a cada entrada e saída.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.menu_lateral(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .children(faixa_das_guias)
                            .when(self.tela.tem_cabecalho(), |coluna| {
                                coluna.child(self.cabecalho(window, cx))
                            })
                            .child(
                                // `min_h(0)` no contêiner da tela: sem ele, o conteúdo
                                // rolável de dentro empurra o pai e a rolagem nunca
                                // acontece.
                                div().flex().flex_1().min_h(px(0.)).child(match self.tela {
                                    Tela::Biblioteca => self.biblioteca.clone().into_any_element(),
                                    Tela::Revelacao => self.revelacao.clone().into_any_element(),
                                    Tela::Impressao => self.impressao.clone().into_any_element(),
                                    Tela::Sessoes => self.sessoes.clone().into_any_element(),
                                    // 🚨 **A sessão é uma tela só**, com tudo dentro:
                                    // cabeçalho, envio, barra, grade, painel e a tira. É
                                    // a rota `[id]` do site.
                                    Tela::Sessao => self.detalhe.clone().into_any_element(),
                                    Tela::Caixa => self.caixa.clone().into_any_element(),
                                    Tela::Retencao => self.retencao.clone().into_any_element(),
                                    Tela::Backup => self.backup.clone().into_any_element(),
                                    Tela::NovaSessao => self.nova_sessao.clone().into_any_element(),
                                    Tela::Chatbot => self.chatbot.clone().into_any_element(),
                                    Tela::Agenda => self.agenda.clone().into_any_element(),
                                    Tela::Recuperacao => self.tela_de_recuperacao(),
                                }),
                            ),
                    ),
            )
            // 📣 O rodapé: a versão, a faixa de atualização e o servidor, em
            // toda tela (`rodape.rs`).
            .child(self.rodape(cx))
            .when(com_caixa, |raiz| raiz.child(self.caixa_flutuante.clone()))
            .children(self.canto_dos_envios(window, cx))
            .children(modal_de_importacao)
            .children(modal_de_exportacao)
            .children(modal_do_pdf)
            .when(self.no_balcao.esta_aberto(), |raiz| {
                raiz.child(self.modal_do_balcao(cx))
            })
            .children(aviso_de_apagar)
            .children(aviso_de_saida)
            .children(escolha_de_monitor)
            .when(false, |raiz| raiz)
            .children(modal_de_configuracoes)
            .children(self.menu_da_conta(window))
            // As novidades da versão: por cima de tudo, só quando pedidas.
            .children(self.novidades_da_versao(window, cx))
            // 🧪 A Beta RavenRS (#51): o popup só depois das novidades.
            .child(crate::beta_ravenrs::desenhar(
                &self.beta_ravenrs,
                !self.atualizacao.novidades_abertas,
                cx,
            ))
            // 📏 A barra do pé: por cima da tela e dos modais, sem pegar clique
            // (não tem `on_mouse_*`, e três pixels não tapam nada).
            .children(self.barra_do_pe(cx))
            // ⏱️ O sentinela, que marca o fim de cada quadro enquanto a captura
            // grava. O painel é outra janela (`desempenho::painel`).
            .when(crate::desempenho::ativa(), |raiz| {
                raiz.child(crate::desempenho::sentinela::sentinela())
            })
            // 🪟 Diálogos, gavetas e avisos do kit: desde o gpui-kit 0.7 a
            // `Root` os hospeda sozinha (os plugins que o `gpui_kit::init`
            // registra), e as camadas à mão (`render_*_layer`) saíram.
            .into_any_element()
    }
}

/// Uma foto **do site** na linguagem da grade.
///
/// 🔑 **A grade é uma só**, como na web: as locais e as do acervo aparecem
/// juntas. Para isso a foto do site precisa falar `PhotoViewModel` — e o que ela
/// não tem (caminho no disco, ajustes locais) fica vazio de propósito.
///
/// ⚠️ **O id leva o prefixo `site:`** e não colide com o do catálogo: são
/// espaços de nome diferentes, e misturá-los faria a Revelação gravar ajustes
/// numa foto local que ninguém abriu.
/// Uma foto **do disco** na linguagem da grade da sessão.
///
/// 🔑 **Ela nasce "à venda" e sem nota**, e os dois são deliberados: `Estado` só
/// sabe falar do que existe no site (levada · à venda · comprada), e destes o
/// único honesto para quem ainda não subiu é o neutro. A nota vazia é o que a
/// põe no recorte "Sem nota" — o lugar de onde o operador a classifica.
///
/// 🔑 **A rejeição dela é a bandeira do Lightroom** (`flag = -1`), e não uma
/// coluna nova: é o mesmo `X` que o fotógrafo aperta na Biblioteca, e é ele que
/// segura a foto fora da fila de subida (C21) até a curadoria mudar de ideia.
/// Quando a foto sobe, quem responde pela rejeição passa a ser o site.
fn local_para_a_grade(foto: &PhotoViewModel, ordem: i64) -> biblioteca_core::acervo::Foto {
    biblioteca_core::acervo::Foto {
        rejeitada: foto.flag == Some(REJEITADA_NO_CATALOGO),
        id: foto.id.clone(),
        arquivo: foto.name.clone(),
        // 🛒 O `B` dado enquanto ela sobe aparece na hora, como a nota.
        estado: if foto.comprada {
            biblioteca_core::acervo::Estado::LevadaNoBalcao
        } else {
            biblioteca_core::acervo::Estado::Disponivel
        },
        apagada: false,
        produto_efetivo: String::new(),
        preco_negociado: None,
        observacao: None,
        preco_de_venda: None,
        pedido_id: None,
        downloads: 0,
        revelada: persistencia::ja_revelada(foto),
        // 🚨 **A nota que o operador deu aparece na hora**, e não só depois de a foto
        // subir: com `None` a tecla `1`–`5` gravava no catálogo e a grade não
        // mostrava estrela nenhuma — o gesto parecia não ter feito nada.
        nota: u8::try_from(foto.rating)
            .ok()
            .filter(|n| (1..=5).contains(n)),
        ordem,
    }
}

pub(crate) fn do_site_para_a_grade(
    foto: &domain::services::pos_venda::FotoDaGaleria,
    sessao_id: Option<String>,
) -> PhotoViewModel {
    use domain::services::pos_venda::EstadoDaFotoNoSite;
    let mut vm = PhotoViewModel {
        id: format!("{}{}", persistencia::PREFIXO_DO_SITE, foto.id),
        name: foto.arquivo.clone(),
        // Sem caminho: ela não está no disco desta máquina.
        path: String::new(),
        rating: foto.nota.unwrap_or(0) as i32,
        // A levada no balcão é a que o cliente já pagou na hora — é o que a
        // tecla `B` marca do lado de cá.
        comprada: matches!(
            foto.estado,
            EstadoDaFotoNoSite::LevadaNoBalcao | EstadoDaFotoNoSite::Comprada
        ),
        pos_venda_foto_id: Some(foto.id.clone()),
        sessao_id,
        revelacao_travada: foto.estado == EstadoDaFotoNoSite::Comprada || foto.apagada,
        ..Default::default()
    };
    // 🔑 **A revelação vem junto.** É o `completar(foto.ajustes)` do editor do
    // site: sem isto a foto já revelada abria aqui com os 53 sliders no
    // neutro, e "sincronizar" a partir dela mandava o neutro às outras.
    if let Some(json) = &foto.ajustes {
        let (ajustes, corte) = persistencia::de_json(json);
        persistencia::na_foto(&mut vm, ajustes, corte);
    }
    vm
}

/// A conta de teste. **Um só lugar constrói `Sessao` neste arquivo**: a struct
/// vive no domínio e ganha campo quando a autorização muda, e cinco cópias da
/// mesma literal é cinco lugares para consertar por campo novo.
/// Uma sessão fotográfica como a listagem do site a devolve — só o id importa
/// nos testes que apenas precisam que ela exista.
#[cfg(test)]
fn galeria_do_painel(id: &str) -> domain::services::pos_venda::GaleriaDoPainel {
    domain::services::pos_venda::GaleriaDoPainel {
        id: id.into(),
        titulo: "Ensaio".into(),
        email: Some("cliente@exemplo.com".into()),
        whatsapp: None,
        produto_id: "p1".into(),
        user_id: None,
        criada_em_iso: "2026-09-07".into(),
        expira_em: None,
        fotos: Default::default(),
        totais: None,
        ..Default::default()
    }
}

#[cfg(test)]
fn sessao_de_teste() -> domain::services::pos_venda::Sessao {
    domain::services::pos_venda::Sessao {
        access_token: "tok".into(),
        refresh_token: "renova".into(),
        // Longe: teste que renova sozinho no meio do caminho é teste que falha
        // por relógio, e não pelo que ele diz conferir.
        access_vence_em: 4_102_444_800,
        refresh_vence_em: 4_102_444_800,
    }
}

/// O app já do lado de dentro da porta, e com um ensaio aberto.
///
/// 🔑 **Existe para os testes que não são sobre a porta**, que são todos menos
/// um: sem ele, os 33 testes de tecla e de modal passariam a exercitar a tela
/// de login, porque é só ela que o `render` desenha enquanto ninguém entrou.
/// A porta em si é conferida por `a_porta_vem_antes_de_tudo`.
///
/// 🚨 **A sessão aberta faz parte do "dentro"**, e não é conveniência de teste:
/// desde que o botão "trabalhar offline" caiu (6/set/2026), nada trabalha fora
/// de um ensaio — `pode_trabalhar` é `sessao_aberta.is_some()`. Um app logado e
/// sem ensaio é a lista de sessões, e é o que `nada_acontece_fora_de_uma_sessao`
/// confere.
#[cfg(test)]
impl Aplicativo {
    #[allow(clippy::too_many_arguments)]
    pub fn ja_dentro(
        fotos: Vec<PhotoViewModel>,
        previews: Arc<PreviewManager>,
        presets: Vec<Preset>,
        portas: Portas,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut app = Self::novo(fotos, previews, presets, portas, window, cx);
        app.sessao = Some(sessao_de_teste());
        // Direto no campo, sem `entrar_na_sessao`: a grade destes testes é o
        // acervo que eles montaram, e não o que o site devolveria para "g1".
        app.sessao_aberta = Some("g1".into());
        app
    }

    /// A foto e a revelação que a segunda tela recebeu por último — é o que os
    /// cenários de ponta a ponta (`crate::e2e`) conferem na tela do cliente.
    pub(crate) fn parametros_no_cliente(&self) -> Option<(String, Ajustes)> {
        self.no_cliente
            .as_ref()
            .map(|(id, ajustes, _, _)| (id.clone(), *ajustes))
    }

    /// O serviço das prévias ainda tem pedido na fila? Para o teste esperar a
    /// thread dele, que anda com relógio de verdade.
    pub(crate) fn previas_andando(&self) -> bool {
        self.revelacao_padrao.progresso().andando()
    }

    /// O que o site recusou nesta abertura — o canto "N envios recusados".
    pub(crate) fn recusas_para_teste(&self) -> &[String] {
        &self.recusas
    }

    /// As fotos do site na fila do "Salvar na galeria".
    pub(crate) fn canto_dos_envios_para_teste(&self) -> (f32, f32) {
        self.canto.posicao
    }

    pub(crate) fn a_subir_para_teste(&self) -> Vec<String> {
        self.a_subir.iter().map(|(id, _, _)| id.clone()).collect()
    }

    /// A sessão aberta, pelo id da galeria.
    pub(crate) fn sessao_aberta_para_teste(&self) -> Option<&str> {
        self.sessao_aberta.as_deref()
    }

    /// A folha de impressão e o modal de exportação, para os cenários.
    pub(crate) fn impressao_para_teste(&self) -> Entity<Impressao> {
        self.impressao.clone()
    }

    pub(crate) fn exportacao_para_teste(&self) -> Entity<Exportacao> {
        self.exportacao.clone()
    }
}

/// A marca do aviso de gesto no `id` do kit: um de cada vez.
struct AvisoDoGesto;

/// Cronometra um trecho até o fim do escopo — ver `depuracao::vigia`.
struct CronometroAoSair(&'static str, std::time::Instant);

impl Drop for CronometroAoSair {
    fn drop(&mut self) {
        crate::depuracao::vigia::cronometrar(self.0, self.1);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use gpui_kit::TestAppContext;
    use image::{DynamicImage, Rgba, RgbaImage};
    use tempfile::TempDir;

    use crate::atualizacao::porta::mentira::AtualizadorDeMentira;
    use crate::biblioteca::acervo::mentira::AcervoDeMentira;
    use crate::biblioteca::colecoes::mentira::ColecoesDeMentira;
    use crate::biblioteca::marcacao::mentira::MarcadorDeMentira;
    use crate::biblioteca::marcacao::Marca;
    use crate::exportacao::porta::mentira::ExportadorDeMentira;
    use crate::exportacao::porta::Origem;
    use crate::exportacao::tela::Modo;
    use crate::importacao::explorador::mentira::{
        ExploradorDeMentira, GeradorDeMentira, ImportadorDeMentira, SeletorDeMentira,
    };
    use crate::impressao::porta::mentira::FolhaDeMentira;
    use crate::pos_venda::porta::mentira::PublicadorDeMentira;
    use crate::revelacao::lightroom::mentira::EscolhaDeMentira;
    use crate::revelacao::persistencia::mentira::GravadorDeMentira;
    use crate::revelacao::presets::mentira::GuardaDeMentira;
    use crate::revelacao::reposicao::mentira::RepositorDeMentira;

    /// As portas de mentira, que é o que quase todo teste daqui quer.
    pub(super) fn portas() -> Portas {
        Portas {
            gravador: Arc::new(GravadorDeMentira::default()),
            acervo: Arc::new(AcervoDeMentira::default()),
            exportador: Arc::new(ExportadorDeMentira::default()),
            publicador: Arc::new(PublicadorDeMentira::default()),
            colecoes: Arc::new(ColecoesDeMentira::default()),
            folha: Arc::new(FolhaDeMentira::default()),
            marcador: Arc::new(MarcadorDeMentira::default()),
            gerador: Arc::new(GeradorDeMentira::default()),
            acervo_de_arquivos: Arc::new(
                crate::backup::porta::mentira::AcervoDeArquivosDeMentira::default(),
            ),
            escolha_do_backup: Arc::new(
                crate::backup::escolha::mentira::EscolhaDeMentira::default(),
            ),
            escuta: Arc::new(crate::tempo_real::porta::mentira::EscutaDeMentira::default()),
            avisador: Arc::new(crate::tempo_real::aviso::mentira::AvisadorDeMentira::default()),
            sons: crate::sons::PortasDoSom::de_mentira().0,
            // O padrão de mentira não devolve imagem nenhuma: quem quiser
            // afirmar sobre a reposição troca esta porta por
            // `RepositorDeMentira::que_devolve`.
            repositor: Arc::new(RepositorDeMentira::default()),
            guarda_de_presets: Arc::new(GuardaDeMentira::default()),
            escolha_de_presets: Arc::new(EscolhaDeMentira::default()),
            explorador: Arc::new(ExploradorDeMentira::default()),
            importador: Arc::new(ImportadorDeMentira::default()),
            ejecao: crate::importacao::ejecao::Ejecoes::desligada(),
            seletor: Arc::new(SeletorDeMentira::default()),
            seletor_de_fotos: Arc::new(
                crate::sessoes::arquivos::mentira::SeletorDeMentira::default(),
            ),
            // Silêncio: o padrão do atualizador de mentira é não achar nada, e
            // é o que quase todo teste daqui quer — a faixa fora do caminho.
            atualizador: Arc::new(AtualizadorDeMentira::default()),
        }
    }

    /// As mesmas portas, com uma versão nova esperando para ser vista.
    fn portas_com_versao(versao: &str) -> (Portas, Arc<AtualizadorDeMentira>) {
        let atualizador = Arc::new(AtualizadorDeMentira::com_versao(versao));
        (
            Portas {
                atualizador: atualizador.clone(),
                ..portas()
            },
            atualizador,
        )
    }

    pub(super) fn previews_descartaveis() -> (Arc<PreviewManager>, TempDir) {
        let dir = TempDir::new().expect("criar diretório temporário");
        (
            Arc::new(PreviewManager::new_with_path(dir.path().to_path_buf())),
            dir,
        )
    }

    fn foto_vermelha() -> DynamicImage {
        let mut img = RgbaImage::new(8, 8);
        for pixel in img.pixels_mut() {
            *pixel = Rgba([255, 0, 0, 255]);
        }
        DynamicImage::ImageRgba8(img)
    }

    /// Uma foto do site como a API a devolve, com ou sem revelação.
    fn foto_do_site(
        id: &str,
        ajustes: Option<serde_json::Value>,
    ) -> domain::services::pos_venda::FotoDaGaleria {
        domain::services::pos_venda::FotoDaGaleria {
            id: id.into(),
            arquivo: format!("{id}.jpg"),
            estado: domain::services::pos_venda::EstadoDaFotoNoSite::Disponivel,
            ordem: 0,
            preco_negociado: None,
            observacao_da_negociacao: None,
            apagada: false,
            nota: Some(4),
            produto_efetivo: "p1".into(),
            preco_de_venda: None,
            pedido_id: None,
            downloads: 0,
            revelada: ajustes.is_some(),
            ajustes,
            ..Default::default()
        }
    }

    /// 🚨 **O cenário do dono, 7/set/2026: "a sincronização não funciona".**
    ///
    /// Três fotos do site na tira, a primeira já revelada em sépia. Ela abria
    /// com os sliders no neutro (a revelação ficava no `http.rs`) e mostrando a
    /// miniatura revelada da galeria como se fosse o bruto; "Sincronizar 3"
    /// mandava esse neutro às outras duas — e nada mudava. Este teste anda o
    /// caminho inteiro: abrir, trocar de foto pela seta, voltar, sincronizar.
    #[gpui_kit::test]
    fn sincronizar_a_partir_da_foto_do_site_leva_os_parametros_dela_e_nao_o_neutro(
        cx: &mut TestAppContext,
    ) {
        use crate::revelacao::sincronizacao::Escolha;
        use crate::sessoes::detalhe::FotoARevelar;

        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira::default());

        let janela = cx.add_window({
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        let a_revelar = |id: &str| FotoARevelar {
            id: id.into(),
            arquivo: format!("{id}.jpg"),
            no_disco: false,
        };

        janela
            .update(cx, |app, window, cx| {
                // A sessão respondeu: a primeira já foi revelada em sépia.
                app.atender_a_sessao(
                    &DetalhePedido::FotosDoSite(vec![
                        foto_do_site(
                            "remota-1",
                            Some(serde_json::json!({
                                "saturation": -1.0,
                                "split_shadow_hue": 35,
                                "split_shadow_sat": 45
                            })),
                        ),
                        foto_do_site("remota-2", None),
                        foto_do_site("remota-3", None),
                    ]),
                    window,
                    cx,
                );
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: vec![
                            a_revelar("remota-1"),
                            a_revelar("remota-2"),
                            a_revelar("remota-3"),
                        ],
                        inicial: 0,
                    },
                    window,
                    cx,
                );
                assert_eq!(app.tela(), Tela::Revelacao);

                let revelacao = app.revelacao.read(cx);
                assert_eq!(
                    revelacao.ajustes().saturation,
                    -1.0,
                    "a revelada abre com os sliders no lugar, como no site"
                );
                assert!(
                    !revelacao.tem_pixels(),
                    "e não usa a miniatura da galeria como origem"
                );
            })
            .expect("a janela deve estar aberta");

        janela
            .update(cx, |app, _window, cx| app.colher_as_baixas(cx))
            .expect("a janela deve estar aberta");
        // Decodificada e guardada em segundo plano, antes de ir ao palco.
        cx.run_until_parked();
        janela
            .update(cx, |app, _window, cx| {
                assert!(
                    app.revelacao.read(cx).tem_pixels(),
                    "a cópia de trabalho chegou do storage"
                );
            })
            .expect("a janela deve estar aberta");
        assert_eq!(publicador.baixadas(), vec!["remota-1".to_string()]);

        // 🔑 A seta também busca o bruto — antes só a abertura buscava, e a
        // segunda foto ficava com a miniatura de 640px como origem.
        janela
            .update(cx, |app, window, cx| {
                app.revelacao
                    .update(cx, |tela, cx| tela.andar(1, window, cx));
            })
            .expect("a janela deve estar aberta");
        janela
            .update(cx, |app, _window, cx| {
                app.colher_as_baixas(cx);
            })
            .expect("a janela deve estar aberta");
        assert_eq!(
            publicador.baixadas(),
            vec!["remota-1".to_string(), "remota-2".to_string()],
            "trocar de foto pede o bruto da nova"
        );

        // De volta à revelada: marca as três e sincroniza.
        janela
            .update(cx, |app, window, cx| {
                app.revelacao.update(cx, |tela, cx| {
                    tela.andar(-1, window, cx);
                    assert_eq!(
                        tela.ajustes().saturation,
                        -1.0,
                        "a revelação voltou com ela"
                    );
                    tela.marcar_todas(cx);
                    tela.definir_escolha_da_sincronizacao(Escolha::default());
                    assert_eq!(tela.alvos_da_sincronizacao().len(), 3);
                });
                app.sincronizar_revelacao(window, cx);
            })
            .expect("a janela deve estar aberta");

        // 🚨 **Sincronizar não sobe nada** — ele copia a revelação, e só. Era o
        // "muito lento" de 11/set/2026: três fotos, três downloads do original
        // e três JPEGs de 24 MP para um gesto que é uma casca de parâmetros.
        assert!(
            publicador.reveladas().is_empty(),
            "o sincronizar revelou e subiu: {:?}",
            publicador.reveladas()
        );

        // E é o "Salvar na galeria" que esvazia a gaveta: a aberta e as duas
        // que ficaram só com a revelação sobem no mesmo lote.
        janela
            .update(cx, |app, window, cx| {
                app.salvar_na_galeria(window, cx);
            })
            .expect("a janela deve estar aberta");

        let reveladas = publicador.reveladas();
        assert_eq!(reveladas.len(), 3, "as três foram ao site: {reveladas:?}");
        for (id, ajustes, _) in &reveladas {
            assert_eq!(
                ajustes.saturation, -1.0,
                "{id} recebe a revelação da aberta — era o neutro que ia"
            );
            assert_eq!(ajustes.split_shadow_hue, 35.0, "{id}");
        }
    }

    /// 🚨 **Revelar uma foto do site, sair e voltar: a revelação tem de estar
    /// lá.**
    ///
    /// Achado do dono em 8/set: *"parece que os parâmetros de edição não estão
    /// sendo gravados"*. E não estavam mesmo — em lugar nenhum. O id da foto do
    /// site é `site:<uuid>`, que não é linha do catálogo: `save_edits` responde
    /// `PhotoNotFound` e o `Gravador` engole (não devolve `Result`, de
    /// propósito). O que restava era a cópia em memória do acervo da Revelação,
    /// que morre com a tela.
    ///
    /// O teste anda o gesto inteiro: revela, sai pela barra, e manda revelar de
    /// novo — que remonta o acervo a partir de `fotos_do_site`.
    #[gpui_kit::test]
    fn revelar_a_foto_do_site_sair_e_voltar_traz_os_parametros(cx: &mut TestAppContext) {
        use crate::sessoes::detalhe::FotoARevelar;

        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira::default());

        let janela = cx.add_window({
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        let revelar = |app: &mut Aplicativo, window: &mut Window, cx: &mut Context<Aplicativo>| {
            app.atender_a_sessao(
                &DetalhePedido::Revelar {
                    fotos: vec![FotoARevelar {
                        id: "remota-1".into(),
                        arquivo: "DSC_001.jpg".into(),
                        no_disco: false,
                    }],
                    inicial: 0,
                },
                window,
                cx,
            );
        };

        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::FotosDoSite(vec![foto_do_site("remota-1", None)]),
                    window,
                    cx,
                );
                revelar(app, window, cx);
                // O operador mexe num slider e sai pela barra.
                app.revelacao
                    .update(cx, |tela, cx| tela.aplicar_para_teste(0, 1.25, cx));
                app.atender_a_revelacao(PedidoDaRevelacao::Sair, window, cx);
                assert_eq!(app.tela(), Tela::Sessao);

                revelar(app, window, cx);
                assert_eq!(
                    app.revelacao.read(cx).ajustes().exposure,
                    1.25,
                    "a revelacao da foto do site nao sobreviveu a sair da tela"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **O depósito local ganha da galeria — e sai quando a foto sobe.**
    ///
    /// É a última metade do *"os parâmetros de edição não estão sendo
    /// gravados"* (dono, 8/set/2026): a revelação de uma foto do site que ainda
    /// não subiu tem de atravessar o fechar do app. Ela mora em
    /// `revelacoes_do_site`, no mesmo SQLite do catálogo, e é lida na abertura;
    /// aqui o `GravadorDeMentira` faz o papel de "o app achou isto lá".
    ///
    /// O teste anda as duas pontas que sobram: a leitura vencendo a API, e a
    /// linha saindo do depósito quando a revelação sobe.
    #[gpui_kit::test]
    fn o_deposito_local_ganha_da_galeria_e_sai_quando_a_foto_sobe(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira::default());
        // No disco: o operador revelou ontem e não salvou.
        let gravador = Arc::new(GravadorDeMentira::com_o_deposito(vec![(
            "remota-1".to_string(),
            r#"{"exposure":1.25}"#.to_string(),
        )]));

        let janela = cx.add_window({
            let publicador = publicador.clone();
            let gravador = gravador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                // A API responde a revelação **de quando a foto subiu** — outra.
                app.atender_a_sessao(
                    &DetalhePedido::FotosDoSite(vec![foto_do_site(
                        "remota-1",
                        Some(serde_json::json!({ "exposure": 0.25 })),
                    )]),
                    window,
                    cx,
                );

                let na_grade = app
                    .fotos_do_site
                    .iter()
                    .find(|f| f.pos_venda_foto_id.as_deref() == Some("remota-1"))
                    .expect("a foto do site está na grade");
                assert_eq!(
                    persistencia::da_foto(na_grade).exposure,
                    1.25,
                    "o que nao subiu ganha do que a API tem"
                );
            })
            .expect("a janela deve estar aberta");

        // E quando ela sobe, sai do depósito: a verdade passa a ser o servidor.
        janela
            .update(cx, |app, _window, cx| {
                let _ = app.sincronias.0.send(PosVendaRecado::RevelacaoSalva {
                    foto_no_site: "remota-1".into(),
                });
                app.colher_sincronia(cx);
            })
            .expect("a janela deve estar aberta");
        assert!(
            gravador.deposito().is_empty(),
            "a que subiu tem de sair do deposito: {:?}",
            gravador.deposito()
        );
    }

    /// Uma sessão com duas fotos do site revelada aqui e não salvas: a
    /// `remota-1` (a galeria tem exposição 0,25; o depósito, 1,25) e a
    /// `remota-2` (a galeria nunca a revelou; o depósito tem 0,8). A Revelação
    /// abre na primeira.
    fn sessao_com_duas_nao_salvas(
        cx: &mut TestAppContext,
    ) -> (
        gpui_kit::WindowHandle<Aplicativo>,
        Arc<GravadorDeMentira>,
        TempDir,
    ) {
        use crate::sessoes::detalhe::FotoARevelar;
        let (previews, dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let gravador = Arc::new(GravadorDeMentira::com_o_deposito(vec![
            ("remota-1".to_string(), r#"{"exposure":1.25}"#.to_string()),
            ("remota-2".to_string(), r#"{"exposure":0.8}"#.to_string()),
        ]));
        let janela = cx.add_window({
            let gravador = gravador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador: Arc::new(PublicadorDeMentira::default()),
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });
        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::FotosDoSite(vec![
                        foto_do_site("remota-1", Some(serde_json::json!({ "exposure": 0.25 }))),
                        foto_do_site("remota-2", None),
                    ]),
                    window,
                    cx,
                );
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: ["remota-1", "remota-2"]
                            .into_iter()
                            .map(|id| FotoARevelar {
                                id: id.into(),
                                arquivo: format!("{id}.jpg"),
                                no_disco: false,
                            })
                            .collect(),
                        inicial: 0,
                    },
                    window,
                    cx,
                );
            })
            .expect("a janela deve estar aberta");
        (janela, gravador, dir)
    }

    fn no_deposito(gravador: &GravadorDeMentira) -> Vec<String> {
        let mut ids: Vec<String> = gravador.deposito().into_iter().map(|(id, _)| id).collect();
        ids.sort();
        ids
    }

    /// 🗑️ **"Descartar esta foto" devolve a aberta ao que a galeria tem** — e o
    /// `⌘Z` a traz de volta (dono, 27/set/2026: *"deixar como estava no
    /// servidor"*).
    ///
    /// O gesto em curso vai junto: mexer num slider e descartar dentro dos
    /// 500 ms não pode deixar a gravação atrasada sair depois, por cima.
    #[gpui_kit::test]
    fn descartar_esta_foto_volta_ao_que_a_galeria_tem_e_o_desfazer_traz_de_volta(
        cx: &mut TestAppContext,
    ) {
        let (janela, gravador, _dir) = sessao_com_duas_nao_salvas(cx);
        janela
            .update(cx, |app, window, cx| {
                let tela = app.revelacao.read(cx);
                assert_eq!(tela.ajustes().exposure, 1.25, "abre com o depósito");
                assert_eq!(tela.quantas_a_descartar(), 2);
                assert!(tela.ha_o_que_salvar());
                app.revelacao.update(cx, |tela, cx| {
                    tela.aplicar_para_teste(0, 1.5, cx);
                    tela.descartar_esta(window, cx);
                });
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        janela
            .update(cx, |app, window, cx| {
                let tela = app.revelacao.read(cx);
                assert_eq!(tela.ajustes().exposure, 0.25, "a revelação da galeria");
                assert!(!tela.aberta_a_salvar(), "nada mais a salvar nesta foto");
                assert_eq!(tela.quantas_a_descartar(), 1, "a outra continua pendente");
                assert_eq!(no_deposito(&gravador), vec!["remota-2".to_string()]);
                assert_eq!(
                    app.detalhe
                        .read(cx)
                        .nao_salvas()
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>(),
                    vec!["remota-2".to_string()],
                    "a grade da sessão deixa de marcar a descartada"
                );
                // ⌘Z: o gesto de antes do descarte volta, e com ele a pendência.
                app.revelacao
                    .update(cx, |tela, cx| tela.desfazer(window, cx));
                assert_eq!(app.revelacao.read(cx).ajustes().exposure, 1.5);
                assert!(app.revelacao.read(cx).aberta_a_salvar());
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        assert_eq!(
            no_deposito(&gravador),
            vec!["remota-1".to_string(), "remota-2".to_string()],
            "o desfazer grava a edição de novo"
        );
    }

    /// 🗑️ **"Descartar todas" leva também as que não estão abertas**: saem do
    /// depósito, e as cópias da tira e da grade passam a ter a revelação da
    /// galeria — a que nunca foi revelada lá volta ao neutro.
    #[gpui_kit::test]
    fn descartar_todas_devolve_as_outras_ao_que_a_galeria_tem(cx: &mut TestAppContext) {
        let (janela, gravador, _dir) = sessao_com_duas_nao_salvas(cx);
        janela
            .update(cx, |app, window, cx| {
                let ids = app.revelacao.read(cx).a_descartar_todas();
                assert_eq!(ids, vec!["remota-1".to_string(), "remota-2".to_string()]);
                app.descartar_as_edicoes(ids, window, cx);

                assert!(gravador.deposito().is_empty(), "{:?}", gravador.deposito());
                let tela = app.revelacao.read(cx);
                assert_eq!(tela.ajustes().exposure, 0.25);
                assert_eq!(tela.quantas_a_descartar(), 0);
                assert!(!tela.ha_o_que_salvar(), "o Salvar se apaga");
                let outra = tela
                    .acervo()
                    .iter()
                    .find(|f| f.pos_venda_foto_id.as_deref() == Some("remota-2"))
                    .expect("a outra está na tira");
                assert!(persistencia::da_foto(outra).sem_efeito());
                let na_grade = app
                    .fotos_do_site
                    .iter()
                    .find(|f| f.pos_venda_foto_id.as_deref() == Some("remota-2"))
                    .expect("a outra está na grade");
                assert!(persistencia::da_foto(na_grade).sem_efeito());
                assert!(app.detalhe.read(cx).nao_salvas().is_empty());
            })
            .expect("a janela deve estar aberta");
    }

    /// 📌 **A grade da sessão mostra as não salvas e descarta pelo painel** —
    /// o que a web tem e o app não tinha em lugar nenhum (dono, 27/set/2026).
    #[gpui_kit::test]
    fn a_grade_marca_as_nao_salvas_e_descarta_pelo_painel(cx: &mut TestAppContext) {
        let (janela, gravador, _dir) = sessao_com_duas_nao_salvas(cx);
        janela
            .update(cx, |app, window, cx| {
                assert_eq!(
                    app.detalhe.read(cx).nao_salvas().len(),
                    2,
                    "a grade já abre marcando as que o depósito tem"
                );
                app.atender_a_revelacao(PedidoDaRevelacao::Sair, window, cx);
                assert_eq!(
                    app.detalhe.read(cx).nao_salvas().len(),
                    2,
                    "as duas aparecem como não salvas"
                );
                app.detalhe.update(cx, |tela, cx| {
                    tela.pedir_descartar(vec![("remota-2".into(), "remota-2.jpg".into())], cx);
                    tela.confirmar_descartar(cx);
                });
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(no_deposito(&gravador), vec!["remota-1".to_string()]);
                assert_eq!(
                    app.detalhe
                        .read(cx)
                        .nao_salvas()
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>(),
                    vec!["remota-1".to_string()]
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A foto editada e deixada para trás continua na conta.** Mexer numa
    /// e passar à próxima pela seta: a primeira foi para o depósito na troca,
    /// e ninguém recontava — o "Descartar todas" dizia 1, e a tira não punha
    /// o ponto oco nela (visto rodando o app, 27/set/2026).
    #[gpui_kit::test]
    fn a_editada_que_ficou_para_tras_entra_no_descartar_todas(cx: &mut TestAppContext) {
        let (janela, _gravador, _dir) = sessao_com_duas_nao_salvas(cx);
        janela
            .update(cx, |app, window, cx| {
                let ids = app.revelacao.read(cx).a_descartar_todas();
                app.descartar_as_edicoes(ids, window, cx);
                assert_eq!(app.revelacao.read(cx).quantas_a_descartar(), 0);
                app.revelacao.update(cx, |tela, cx| {
                    tela.aplicar_para_teste(0, 1.5, cx);
                    tela.andar(1, window, cx);
                });
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).a_descartar_todas(),
                    vec!["remota-1".to_string()],
                    "a que ficou para trás está na conta"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A que já está subindo não se descarta**: o JPEG saiu com a edição,
    /// e a galeria vai tê-la de qualquer jeito.
    #[gpui_kit::test]
    fn a_que_esta_subindo_nao_se_descarta(cx: &mut TestAppContext) {
        let (janela, gravador, _dir) = sessao_com_duas_nao_salvas(cx);
        janela
            .update(cx, |app, window, cx| {
                app.parametros_no_ar
                    .insert("remota-2".into(), r#"{"exposure":0.8}"#.into());
                app.descartar_as_edicoes(vec!["remota-2".into()], window, cx);
            })
            .expect("a janela deve estar aberta");
        assert_eq!(
            no_deposito(&gravador),
            vec!["remota-1".to_string(), "remota-2".to_string()]
        );
    }

    /// 🚨 **A revelação que muda enquanto a foto sobe não se perde.**
    ///
    /// O "Salvar" mandou a revelação A; antes de o servidor responder, o operador
    /// zerou a foto (revelação B). A confirmação chegava e tirava a foto da fila e
    /// do depósito sem olhar — o B sumia, e o site ficava com o A sem nada
    /// pendente. O site só dá baixa se a revelação ainda for a que subiu
    /// (`registrar-salva.ts`).
    #[gpui_kit::test]
    fn os_parametros_que_muda_durante_o_envio_continua_pendente(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira::default());
        let gravador = Arc::new(GravadorDeMentira::com_o_deposito(vec![(
            "remota-1".to_string(),
            r#"{"exposure":1.25}"#.to_string(),
        )]));
        let janela = cx.add_window({
            let publicador = publicador.clone();
            let gravador = gravador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                // O envio saiu com a revelação A.
                let a = Ajustes {
                    exposure: 1.25,
                    ..Ajustes::default()
                };
                app.parametros_no_ar.insert(
                    "remota-1".into(),
                    crate::pos_venda::porta::ajustes_em_json(&a, &CropSettings::default())
                        .to_string(),
                );
                // No meio do envio, o "Zerar" (revelação B).
                app.enfileirar_para_subir(
                    "remota-1".into(),
                    Ajustes::default(),
                    CropSettings::default(),
                );
                // O servidor confirma a A.
                let _ = app.sincronias.0.send(PosVendaRecado::RevelacaoSalva {
                    foto_no_site: "remota-1".into(),
                });
                app.colher_sincronia(cx);

                assert_eq!(
                    app.a_subir_para_teste(),
                    vec!["remota-1".to_string()],
                    "o zerar feito durante o envio continua na fila do Salvar"
                );
                assert!(
                    app.parametros_no_ar.is_empty(),
                    "a resposta chegou: o registro do envio sai"
                );
            })
            .expect("a janela deve estar aberta");
        assert!(
            !gravador.deposito().is_empty(),
            "e o depósito não perde a revelação nova"
        );
    }

    /// 🔄 **O "Salvar" que pega a foto no ar a manda de novo quando ela
    /// responde**, com a revelação nova — como o Worker do site. Visto rodando o
    /// app: zerar e salvar com o lote de P&B subindo terminava com duas fotos
    /// em P&B no site.
    #[gpui_kit::test]
    fn a_foto_pega_no_ar_sobe_de_novo_com_os_parametros_novos(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira::default());
        let janela = cx.add_window({
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });
        janela
            .update(cx, |app, _window, cx| {
                let pb = Ajustes {
                    saturation: -1.0,
                    ..Ajustes::default()
                };
                // A de P&B está no ar; o segundo "Salvar" pediu o neutro.
                app.parametros_no_ar.insert(
                    "remota-1".into(),
                    crate::pos_venda::porta::ajustes_em_json(&pb, &CropSettings::default())
                        .to_string(),
                );
                app.enfileirar_para_subir(
                    "remota-1".into(),
                    Ajustes::default(),
                    CropSettings::default(),
                );
                app.reenviar_depois.insert(
                    "remota-1".into(),
                    (Ajustes::default(), CropSettings::default()),
                );
                let _ = app.sincronias.0.send(PosVendaRecado::RevelacaoSalva {
                    foto_no_site: "remota-1".into(),
                });
                app.colher_sincronia(cx);
                assert!(app.reenviar_depois.is_empty(), "o reenvio saiu");
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        let reveladas = publicador.reveladas.lock().expect("as reveladas").clone();
        assert!(
            reveladas
                .iter()
                .any(|(id, ajustes, _)| id == "remota-1" && *ajustes == Ajustes::default()),
            "a foto subiu de novo com a revelação nova: {:?}",
            reveladas
                .iter()
                .map(|(id, a, _)| (id, a.saturation))
                .collect::<Vec<_>>()
        );
    }

    /// 🚨 **A revelação do site chega à grade — e por ela à Revelação.**
    ///
    /// A API sempre mandou os ajustes por nome; o `http.rs` guardava só "tem ou
    /// não tem". A foto já revelada abria aqui com os 53 sliders no neutro, e
    /// era essa revelação vazia que "sincronizar" levava às outras.
    #[test]
    fn a_foto_do_site_traz_os_parametros_para_a_grade() {
        let com_parametros = do_site_para_a_grade(
            &foto_do_site(
                "remota-1",
                Some(serde_json::json!({
                    "saturation": -1.0,
                    "split_shadow_hue": 35,
                    "corte_x": 0.1, "corte_y": 0.0, "corte_largura": 0.8, "corte_altura": 1.0,
                    "corte_giro90": 0, "corte_angulo": 0, "corte_espelho_h": 0, "corte_espelho_v": 0
                })),
            ),
            Some("g1".into()),
        );
        assert_eq!(com_parametros.edit_saturation, Some(-1.0));
        assert_eq!(com_parametros.edit_split_shadow_hue, Some(35.0));
        assert_eq!(
            com_parametros.edit_contrast,
            Some(1.0),
            "ausente é o neutro"
        );
        assert_eq!(com_parametros.edit_crop_x, Some(0.1));
        assert!(persistencia::ja_revelada(&com_parametros));
        assert!(persistencia::so_existe_no_site(&com_parametros));

        let nunca_revelada = do_site_para_a_grade(&foto_do_site("remota-2", None), None);
        assert_eq!(nunca_revelada.edit_saturation, None);
        assert!(!persistencia::ja_revelada(&nunca_revelada));
    }

    fn foto(nome: &str) -> PhotoViewModel {
        PhotoViewModel {
            id: format!("id-{nome}"),
            name: nome.to_string(),
            path: format!("/fotos/{nome}"),
            ..Default::default()
        }
    }

    pub(super) fn acervo() -> Vec<PhotoViewModel> {
        vec![foto("DSC_001.NEF"), foto("retrato.jpg")]
    }

    /// O mesmo acervo, mas de um ensaio — a grade escopada só mostra o dele.
    fn acervo_da_sessao(id: &str) -> Vec<PhotoViewModel> {
        acervo()
            .into_iter()
            .map(|mut f| {
                f.sessao_id = Some(id.to_string());
                f
            })
            .collect()
    }

    /// 🚨 Sem seleção, revelar não faz nada — e não troca de tela.
    ///
    /// O botão fica desligado, mas o método é público e o `Esc` já mostra que
    /// atalho chega antes de botão. Uma Revelação aberta sem foto seria uma tela
    /// vazia sem caminho de volta óbvio.
    #[gpui_kit::test]
    fn revelar_sem_selecao_nao_troca_de_tela(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.revelar(window, cx);
                assert_eq!(app.tela(), Tela::Biblioteca);
            })
            .expect("a janela deve estar aberta");
    }

    /// A seleção da Biblioteca chega à Revelação.
    #[gpui_kit::test]
    fn revelar_leva_a_foto_selecionada(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);

                assert_eq!(app.tela(), Tela::Revelacao);
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("retrato.jpg")
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A foto que só está no disco não é foto do site — e a sessão tratava
    /// as duas igual.**
    ///
    /// O que o dono viu em 8/set/2026, com as 21 fotos importadas do ensaio: a
    /// Revelação abrindo em "não tem preview no cache" e a tira inteira preta,
    /// com o JPEG e o preview no disco, a um passo. A grade da sessão mostra
    /// duas famílias — a do site, baixada e gravada sob `site:<id>`, e a que só
    /// existe aqui, gravada pelo importador sob o id cru do catálogo — e o
    /// pedido de revelar mandava as duas como se fossem do site: id prefixado,
    /// caminho zerado, e uma cópia de trabalho pedida à nuvem para uma foto que
    /// nunca subiu.
    ///
    /// É o mesmo defeito que `Detalhe::chave_da_foto` já conhecia na célula,
    /// repetido uma tela adiante.
    #[gpui_kit::test]
    fn revelar_da_sessao_abre_a_foto_local_pelo_catalogo_e_nao_como_do_site(
        cx: &mut TestAppContext,
    ) {
        let (previews, _dir) = previews_descartaveis();
        // O preview está no cache sob o id **do catálogo**, que é onde o
        // importador o grava.
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        previews
            .save_thumbnail("id-retrato.jpg", &foto_vermelha())
            .expect("gravar miniatura");
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo_da_sessao("g1"),
                    previews,
                    Vec::new(),
                    portas(),
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: vec![FotoARevelar {
                            id: "id-retrato.jpg".into(),
                            arquivo: "retrato.jpg".into(),
                            no_disco: true,
                        }],
                        inicial: 0,
                    },
                    window,
                    cx,
                );

                let aberta = app
                    .revelacao
                    .read(cx)
                    .foto_aberta()
                    .cloned()
                    .expect("a Revelação abriu com uma foto");
                assert_eq!(
                    aberta.id, "id-retrato.jpg",
                    "o id do catálogo não pode virar `site:…` — é sob ele que a \
                     preview está no cache"
                );
                assert_eq!(
                    aberta.path, "/fotos/retrato.jpg",
                    "o caminho do arquivo se perdia, e com ele a única fonte local"
                );
                assert!(
                    aberta.pos_venda_foto_id.is_none(),
                    "ela nunca subiu: dar-lhe um id no site manda pedir à nuvem \
                     uma cópia de trabalho que não existe"
                );
                assert!(
                    app.revelacao.read(cx).tem_pixels(),
                    "com o id certo, o preview do cache responde na hora"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// ⚠️ **A do site continua vindo do site.** O mesmo caminho, a outra família:
    /// id prefixado, sem caminho local, e a cópia de trabalho pedida à nuvem.
    #[gpui_kit::test]
    fn revelar_da_sessao_mantem_a_foto_do_site_como_do_site(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| {
                Aplicativo::ja_dentro(Vec::new(), previews, Vec::new(), portas(), window, cx)
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: vec![FotoARevelar {
                            id: "remota-1".into(),
                            arquivo: "DSC_001.jpg".into(),
                            no_disco: false,
                        }],
                        inicial: 0,
                    },
                    window,
                    cx,
                );

                let aberta = app
                    .revelacao
                    .read(cx)
                    .foto_aberta()
                    .cloned()
                    .expect("a Revelação abriu com uma foto");
                assert_eq!(aberta.id, "site:remota-1");
                assert!(aberta.path.is_empty(), "ela não está neste disco");
                assert_eq!(aberta.pos_venda_foto_id.as_deref(), Some("remota-1"));
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A foto que acabou de subir daqui abria sem imagem.**
    ///
    /// Visto rodando o app com o cartão da D3100 (27/set/2026): importadas as
    /// 48, a primeira subiu, a grade passou a mostrá-la como do site, e a
    /// Revelação abriu nela em "não tem preview no cache" — indo baixar a cópia
    /// de trabalho de um JPEG que estava no disco, com o preview no cache sob o
    /// id do catálogo.
    #[gpui_kit::test]
    fn a_foto_que_subiu_daqui_abre_com_o_bruto_deste_computador(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-local", &foto_vermelha())
            .expect("o preview que a importação gravou");
        let catalogo = vec![PhotoViewModel {
            id: "id-local".into(),
            name: "DSC_001.JPG".into(),
            path: "/cartao/DSC_001.JPG".into(),
            pos_venda_foto_id: Some("remota-1".into()),
            sessao_id: Some("g1".into()),
            ..Default::default()
        }];
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(catalogo, previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: vec![FotoARevelar {
                            id: "remota-1".into(),
                            arquivo: "DSC_001.jpg".into(),
                            no_disco: false,
                        }],
                        inicial: 0,
                    },
                    window,
                    cx,
                );

                let revelacao = app.revelacao.read(cx);
                assert_eq!(
                    revelacao.foto_aberta().map(|f| f.id.as_str()),
                    Some("site:remota-1"),
                    "continua sendo a foto do site"
                );
                assert!(
                    revelacao.tem_pixels(),
                    "abriu com o bruto deste computador, sem esperar a rede"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A prévia revelada de uma foto do site chega à grade pelo id dela.**
    ///
    /// O aviso ia com o id do acervo (`site:<id>`), e a grade — que conhece a
    /// foto pelo id do site, sem prefixo — continuava na imagem da galeria:
    /// depois de sincronizar P&B, a sessão mostrava Sépia até o site terminar.
    #[gpui_kit::test]
    fn a_previa_revelada_da_foto_do_site_chega_a_grade(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| {
                Aplicativo::ja_dentro(Vec::new(), previews, Vec::new(), portas(), window, cx)
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                let _ = app.reveladas.0.send("site:remota-1".into());
                let _ = app.reveladas.0.send("id-local".into());
                app.colher_reveladas(cx);
                assert_eq!(
                    app.detalhe.read(cx).reveladas_avisadas(),
                    vec!["remota-1".to_string(), "id-local".to_string()],
                    "a grade é avisada pelo id que ela conhece"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A imagem da galeria nunca vira bruto.** O acervo guarda também a
    /// foto do site (`site:<id>`, sem arquivo), e o preview dela é a galeria —
    /// revelada e com marca. A semeadura só vale para cópia deste computador;
    /// sem ela, a foto do site continua indo buscar a cópia de trabalho.
    #[gpui_kit::test]
    fn a_galeria_do_site_nao_e_semeada_como_bruto(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("site:remota-1", &foto_vermelha())
            .expect("a imagem da galeria");
        let catalogo = vec![PhotoViewModel {
            id: "site:remota-1".into(),
            name: "DSC_001.jpg".into(),
            pos_venda_foto_id: Some("remota-1".into()),
            sessao_id: Some("g1".into()),
            ..Default::default()
        }];
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(catalogo, previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: vec![FotoARevelar {
                            id: "remota-1".into(),
                            arquivo: "DSC_001.jpg".into(),
                            no_disco: false,
                        }],
                        inicial: 0,
                    },
                    window,
                    cx,
                );
                assert!(
                    !previews.tem(
                        &persistencia::chave_do_trabalho("site:remota-1"),
                        domain::services::PreviewType::Large
                    ),
                    "a galeria não foi copiada para o lugar do bruto"
                );
                assert!(!app.revelacao.read(cx).tem_pixels());
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **O beco sem saída de "não tem preview no cache".**
    ///
    /// A foto está catalogada, o arquivo está no disco e o cache perdeu o
    /// preview — "Limpar previews" nas Configurações basta. A Revelação abria
    /// numa frase e ficava lá: nada era pedido a ninguém, e o único jeito de
    /// sair era reimportar a foto.
    #[gpui_kit::test]
    fn abrir_sem_cache_manda_refazer_o_preview_do_disco(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        let repositor = Arc::new(RepositorDeMentira::que_devolve(foto_vermelha()));
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let (previews, repositor) = (previews.clone(), repositor.clone());
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        repositor,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
                assert!(
                    !app.revelacao.read(cx).tem_pixels(),
                    "o cache está vazio: o palco abre sem imagem"
                );
            })
            .expect("a janela deve estar aberta");
        // 🔑 O `AbriuOutraFoto` é um evento, e evento não chega dentro do mesmo
        // `update` que o emitiu — é no efeito seguinte que a raiz o atende.
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                // O laço de espera anda por relógio; aqui a colheita é chamada
                // à mão, como nos outros testes de porta.
                app.colher_reposicao(cx);
                assert!(
                    app.revelacao.read(cx).tem_pixels(),
                    "o preview refeito do disco tem de chegar ao palco"
                );
            })
            .expect("a janela deve estar aberta");

        assert_eq!(
            repositor.pedidos().first().map(|a| a.foto_id.clone()),
            Some("id-retrato.jpg".into()),
            "a foto do palco é a primeira da fila: {:?}",
            repositor.pedidos()
        );
    }

    /// 🚨 **A tira entra no mesmo pedido, atrás do palco.**
    ///
    /// Quando o cache some, some inteiro: a foto aberta e as vinte da tira. Se
    /// só o palco fosse reposto, o fotógrafo ficaria com uma foto boa cercada de
    /// retângulos pretos — e sem nada acontecendo, porque a única pergunta feita
    /// era sobre o palco.
    #[gpui_kit::test]
    fn a_tira_inteira_entra_na_reposicao_atras_do_palco(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        let repositor = Arc::new(RepositorDeMentira::que_devolve(foto_vermelha()));
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let (previews, repositor) = (previews.clone(), repositor.clone());
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        repositor,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        let pedidas: Vec<String> = repositor.pedidos().into_iter().map(|a| a.foto_id).collect();
        assert_eq!(
            pedidas,
            vec!["id-retrato.jpg", "id-DSC_001.NEF"],
            "o palco na frente, a vizinha da tira em seguida"
        );
    }

    /// 🚨 **Andar pela seta não pode reenfileirar o que já foi pedido.**
    ///
    /// `AbriuOutraFoto` dispara a cada troca de foto, e o cache só muda quando a
    /// reposição termina — então a varredura seguinte veria as mesmas faltas.
    /// Com o repositor trabalhando em série, a fila cresceria mais depressa do
    /// que anda, e a foto do palco acabaria atrás de dezenas de duplicatas dela
    /// mesma.
    #[gpui_kit::test]
    fn andar_pela_tira_nao_pede_a_mesma_foto_duas_vezes(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        let repositor = Arc::new(RepositorDeMentira::que_devolve(foto_vermelha()));
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let (previews, repositor) = (previews.clone(), repositor.clone());
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        repositor,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        assert_eq!(repositor.pedidos().len(), 2, "as duas do acervo, uma vez");

        // A seta anda **sem** que ninguém tenha colhido as respostas: é o caso
        // real, porque a colheita só acontece de 100 em 100 ms.
        janela
            .update(cx, |app, window, cx| {
                app.revelacao
                    .update(cx, |tela, cx| tela.andar(1, window, cx));
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        assert_eq!(
            repositor.pedidos().len(),
            2,
            "a seta pediu de novo o que já estava na fila: {:?}",
            repositor.pedidos()
        );
    }

    /// ⚠️ **O que já está no cache não é refeito.**
    ///
    /// Repor é decodificar o arquivo inteiro. Fazer isso na abertura de toda
    /// foto transformaria a revelação em série — que é como se revela um
    /// casamento — em duzentas decodificações que o cache já tinha respondido.
    #[gpui_kit::test]
    fn o_que_esta_no_cache_nao_e_refeito(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        for id in ["id-retrato.jpg", "id-DSC_001.NEF"] {
            previews
                .save_preview(id, &foto_vermelha())
                .expect("gravar preview");
            previews
                .save_thumbnail(id, &foto_vermelha())
                .expect("gravar miniatura");
        }
        let repositor = Arc::new(RepositorDeMentira::que_devolve(foto_vermelha()));
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let (previews, repositor) = (previews.clone(), repositor.clone());
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        repositor,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        assert!(
            repositor.pedidos().is_empty(),
            "o cache respondeu por todas: {:?}",
            repositor.pedidos()
        );
    }

    /// 🚨 Sair da Revelação grava o ajuste que ainda estava esperando.
    ///
    /// A espera de 500 ms é uma janela de perda, e `Esc` cai bem no meio dela:
    /// arrastar um slider e voltar para a Biblioteca é uma sequência de dois
    /// segundos. Sem esta gravação, o último ajuste sumiria — e sem aviso, porque
    /// a Biblioteca não tem como mostrar o que não foi guardado.
    #[gpui_kit::test]
    fn sair_da_revelacao_grava_o_que_estava_esperando(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);

        let gravador = Arc::new(GravadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let gravador = gravador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);

                // Um arrasto, e a volta imediata — sem passar a espera.
                app.revelacao.update(cx, |tela, cx| {
                    tela.aplicar_para_teste(0, 0.9, cx);
                });
                app.voltar_para_biblioteca(window, cx);
            })
            .expect("a janela deve estar aberta");

        let gravado = gravador.gravado();
        assert_eq!(gravado.len(), 1, "o ajuste tinha de ser gravado na saída");
        assert_eq!(gravado[0].0, "id-retrato.jpg");
        assert_eq!(gravado[0].1.exposure, 0.9);
    }

    /// 🚨 A tecla `Esc` sai mesmo da Revelação.
    ///
    /// O commit que trouxe a Revelação deu isto como pronto, e o teste de lá
    /// chamava `voltar_para_biblioteca` direto — nunca a tecla.
    #[gpui_kit::test]
    fn esc_sai_mesmo_da_revelacao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
                assert_eq!(app.tela(), Tela::Revelacao);
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("escape");

        janela
            .update(cx, |app, _window, _cx| {
                // 🚨 **`Tela::Sessao`, e não `Biblioteca`** — o `ja_dentro`
                // abre uma sessão (`sessao_aberta = Some("g1")`), e sair da
                // Revelação é voltar **de onde se veio**, que é a grade do
                // ensaio. As duas asserções pediam `Biblioteca` e falhavam
                // desde que o `ja_dentro` passou a abrir a sessão: o defeito
                // estava no que o teste esperava, e não no caminho de volta.
                assert_eq!(app.tela(), Tela::Sessao, "o Esc tem de sair da Revelação");
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 Buscar uma foto antes de revelar **não** desliga o `Cmd+Z`.
    ///
    /// O campo de busca fica com o foco de quem digitou nele, e ele para de ser
    /// renderizado ao entrar na Revelação: o caminho de foco passa a apontar um
    /// elemento que não está na tela, e nenhuma tecla da raiz chega. Nada falha —
    /// as teclas só param de funcionar, e a relação com "eu tinha buscado antes"
    /// é invisível.
    #[gpui_kit::test]
    fn buscar_antes_de_revelar_nao_desliga_as_teclas(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca.update(cx, |tela, cx| {
                    tela.selecionar(Some(1), cx);
                    tela.focar_busca(window, cx);
                });
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("escape");

        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(
                    app.tela(),
                    Tela::Sessao,
                    "o foco ficou no campo de busca e as teclas da raiz sumiram"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 A tecla `Cmd+Z` chega mesmo à Revelação.
    ///
    /// Não é o `desfazer` da tela que este teste mede — esse já tem os dele. É a
    /// ligação: ação registrada, contexto certo, foco no lugar. Um `KeyBinding`
    /// que não casa **não falha**: a tecla simplesmente não faz nada, e a
    /// suspeita cai na funcionalidade, não na ligação.
    #[gpui_kit::test]
    fn cmd_z_chega_a_revelacao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
                app.revelacao.update(cx, |tela, cx| {
                    tela.aplicar_para_teste(0, 1.5, cx);
                });
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("cmd-z");

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).ajustes().exposure,
                    0.0,
                    "o Cmd+Z tem de chegar à Revelação"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 A tecla `R` abre e fecha o modo de corte.
    ///
    /// Terceira tecla ligada à raiz, e a primeira que **não** é um atalho de
    /// sistema: `R` sozinho é exatamente o tipo de ligação que um campo de texto
    /// engoliria. O teste aperta a tecla de verdade, como o do `Esc` e o do
    /// `Cmd+Z` — os dois que revelaram que a ligação não existia.
    #[gpui_kit::test]
    fn a_tecla_r_abre_e_fecha_o_corte(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("r");

        janela
            .update(cx, |app, _window, cx| {
                assert!(app.revelacao.read(cx).cortando(), "R tem de abrir o corte");
            })
            .expect("a janela deve estar aberta");

        visual.simulate_keystrokes("r");

        janela
            .update(cx, |app, _window, cx| {
                assert!(!app.revelacao.read(cx).cortando(), "e fechar de volta");
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 Digitar `r` na busca escreve `r` — e não abre o recorte.
    ///
    /// O GPUI procura ligação em **todos os prefixos** do caminho de foco, então
    /// a ligação da raiz continuava casando com o campo de texto focado — e
    /// tecla que vira ação **não vira letra**. Digitar "retrato" escrevia
    /// `etato`, sem erro e sem aviso: as letras sumiam e a suspeita caía no campo
    /// de busca, que estava certo.
    ///
    /// ⚠️ **A janela deste teste é montada com o `Root` do `gpui-component`**,
    /// como a do `main.rs`. É a única forma de digitar de verdade: o campo
    /// procura o `Root` com um `expect` ao inserir texto, e sem ele o teste morre
    /// antes de responder qualquer coisa.
    #[gpui_kit::test]
    fn digitar_r_na_busca_escreve_r(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let mut guardado: Option<Entity<Aplicativo>> = None;
        let janela = cx.add_window({
            let previews = previews.clone();
            let guardado = &mut guardado;
            move |window, cx| {
                let app = cx.new(|cx| {
                    Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
                });
                *guardado = Some(app.clone());
                gpui_kit::component::Root::new(app, window, cx)
            }
        });
        let app = guardado.expect("o aplicativo tem de ter sido construído");

        janela
            .update(cx, |_raiz, window, cx| {
                app.update(cx, |app, cx| {
                    app.biblioteca
                        .update(cx, |tela, cx| tela.focar_busca(window, cx));
                });
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_input("retrato");

        janela
            .update(cx, |_raiz, _window, cx| {
                assert_eq!(
                    app.read(cx).biblioteca.read(cx).texto_da_busca(cx),
                    "retrato",
                    "o atalho de recorte estava comendo os `r` da busca"
                );
                assert!(
                    !app.read(cx).revelacao.read(cx).cortando(),
                    "e digitando não se abre o corte"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 As teclas de triagem chegam à Biblioteca — e gravam.
    ///
    /// Quinze ligações novas, e ligação que não casa **não falha**: a tecla
    /// simplesmente não faz nada, e a suspeita cai na funcionalidade. Este teste
    /// aperta as teclas de verdade e confere os dois lados: o que a grade passou
    /// a mostrar, e o que foi mandado ao banco.
    #[gpui_kit::test]
    fn as_teclas_de_triagem_marcam_a_foto_selecionada(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let marcador = Arc::new(MarcadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let marcador = marcador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        marcador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        // Nota, cor, sinalizador — uma de cada família.
        visual.simulate_keystrokes("3 7 p");

        let marcado = marcador.marcado();
        assert_eq!(
            marcado,
            vec![
                ("id-DSC_001.NEF".to_string(), Marca::Nota(3)),
                (
                    "id-DSC_001.NEF".to_string(),
                    Marca::Cor(Some("Yellow".to_string()))
                ),
                ("id-DSC_001.NEF".to_string(), Marca::Sinalizador(1)),
            ]
        );

        janela
            .update(cx, |app, _window, cx| {
                let foto = app
                    .biblioteca
                    .read(cx)
                    .foto_selecionada()
                    .expect("a foto selecionada");
                // E a tela mostra o resultado **antes** do banco responder: numa
                // triagem se aperta tecla mais rápido do que um `UPDATE` volta.
                assert_eq!(foto.rating, 3);
                assert_eq!(foto.color_label.as_deref(), Some("Yellow"));
                assert_eq!(foto.flag, Some(1));
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 A mesma cor duas vezes tira a cor — pela tecla, não pela função.
    ///
    /// A regra de alternância tem teste próprio em `marcacao.rs`; o que se
    /// confere aqui é que a tela **lê o valor atual** antes de decidir. Lendo o
    /// valor errado (o da foto errada, ou o de antes da primeira tecla), a
    /// segunda tecla marcaria de novo em vez de desmarcar.
    #[gpui_kit::test]
    fn a_mesma_cor_duas_vezes_desmarca_pela_tecla(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let marcador = Arc::new(MarcadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let marcador = marcador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        marcador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("8 8");

        let marcado = marcador.marcado();
        assert_eq!(marcado.len(), 2);
        assert_eq!(marcado[0].1, Marca::Cor(Some("Green".to_string())));
        assert_eq!(marcado[1].1, Marca::Cor(None), "a segunda tira a cor");
    }

    /// 🚨 As setas andam pela grade — e a primeira seta escolhe sem seleção.
    ///
    /// ⚠️ **Não dão a volta**, como no legado: chegar ao fim e continuar
    /// apertando fica no fim. Numa triagem longa, voltar ao começo sem aviso
    /// faria retrabalhar as primeiras fotos sem perceber.
    #[gpui_kit::test]
    fn as_setas_andam_pela_grade_sem_dar_a_volta(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        let nome = |cx: &mut TestAppContext| {
            janela
                .update(cx, |app, _window, cx| {
                    app.biblioteca.read(cx).foto_selecionada().map(|f| f.name)
                })
                .expect("a janela deve estar aberta")
        };

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("right");
        assert_eq!(
            nome(cx).as_deref(),
            Some("DSC_001.NEF"),
            "sem seleção, a primeira seta escolhe a primeira foto"
        );

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("right right right");
        assert_eq!(
            nome(cx).as_deref(),
            Some("retrato.jpg"),
            "e para na última, sem dar a volta"
        );

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("left left");
        assert_eq!(nome(cx).as_deref(), Some("DSC_001.NEF"));
    }

    /// 🚨 As setas andam **dentro da Revelação**, na lista que veio da grade.
    ///
    /// É o que transforma revelar 200 fotos em 200 ajustes, e não em 400 trocas
    /// de tela. E a lista é a **filtrada**: "a próxima" quer dizer a próxima das
    /// que se estava vendo.
    #[gpui_kit::test]
    fn as_setas_andam_pela_revelacao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        for id in ["id-DSC_001.NEF", "id-retrato.jpg"] {
            previews
                .save_preview(id, &foto_vermelha())
                .expect("gravar preview");
        }
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("DSC_001.NEF")
                );
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("right");

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("retrato.jpg"),
                    "a seta tem de trocar a foto em revelação"
                );
            })
            .expect("a janela deve estar aberta");

        // E não dá a volta: a última continua sendo a última.
        visual.simulate_keystrokes("right");

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("retrato.jpg")
                );
                assert_eq!(app.revelacao.read(cx).posicao(), 1);
            })
            .expect("a janela deve estar aberta");

        visual.simulate_keystrokes("left");

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("DSC_001.NEF")
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **As setas voltam a andar depois do menu da tira.**
    ///
    /// Aberto, o menu do botão direito toma o foco; fechado, o `PopupMenu` só o
    /// devolve a quem estiver no `action_context`. Sem isso, o foco ficava num
    /// menu que já não estava na tela, a raiz saía do caminho das teclas e as
    /// setas paravam de trocar de foto (dono, 2026-09-25).
    ///
    /// ⏸️ **Parado até o gpui-kit 0.6.7.** As asserções passam; o que falha é o
    /// fim do teste: o `context_menu` do 0.6.6 guarda o `PopupMenu` num ciclo de
    /// `Rc` e o detector de vazamento acusa. Corrigido em
    /// longbridge/gpui-kit#3224 (24/09), depois da 0.6.6 publicada. Ao subir a
    /// versão, tirar o `#[ignore]`.
    #[gpui_kit::test]
    #[ignore = "vazamento do context_menu do gpui-kit 0.6.6 (longbridge/gpui-kit#3224)"]
    fn as_setas_andam_depois_do_menu_da_tira(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        for id in ["id-DSC_001.NEF", "id-retrato.jpg"] {
            previews
                .save_preview(id, &foto_vermelha())
                .expect("gravar preview");
        }
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.run_until_parked();
        let ponto = janela
            .update(cx, |app, _window, cx| {
                app.revelacao.read(cx).centro_da_miniatura(1)
            })
            .expect("a janela deve estar aberta")
            .expect("a tira tem de estar desenhada");

        visual.simulate_mouse_down(
            ponto,
            gpui_kit::MouseButton::Right,
            gpui_kit::Modifiers::none(),
        );
        visual.simulate_mouse_up(
            ponto,
            gpui_kit::MouseButton::Right,
            gpui_kit::Modifiers::none(),
        );
        visual.run_until_parked();
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();

        visual.simulate_keystrokes("right");
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("retrato.jpg"),
                    "depois de fechar o menu da tira, a seta tem de trocar a foto"
                );
            })
            .expect("a janela deve estar aberta");

        visual.simulate_keystrokes("left");
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("DSC_001.NEF")
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// A Revelação de uma sessão com três fotos do site, aberta na primeira —
    /// o palco do Comparar (`⇧C`).
    fn revelacao_de_tres_do_site(
        cx: &mut TestAppContext,
    ) -> (
        gpui_kit::WindowHandle<Aplicativo>,
        Arc<PublicadorDeMentira>,
        TempDir,
    ) {
        use crate::sessoes::detalhe::FotoARevelar;

        let (previews, dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);
        let ids = ["remota-1", "remota-2", "remota-3"];
        // A galeria "g1" com as três, para a grade da sessão tê-las: é ela que
        // classifica no site.
        let publicador = Arc::new(PublicadorDeMentira {
            galerias: std::sync::Mutex::new(vec![domain::services::pos_venda::GaleriaDoPainel {
                id: "g1".into(),
                titulo: "Ensaio".into(),
                produto_id: "p1".into(),
                criada_em_iso: "2026-09-26".into(),
                ..Default::default()
            }]),
            fotos_da_sessao: std::sync::Mutex::new(
                ids.iter().map(|id| foto_do_site(id, None)).collect(),
            ),
            ..Default::default()
        });
        let janela = cx.add_window({
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });
        // O que o `entrar_na_conta` e o `entrar_na_sessao` fazem: a sessão da
        // conta e a galeria chegam à grade, que é quem classifica no site.
        janela
            .update(cx, |app, _window, cx| {
                app.detalhe.update(cx, |tela, cx| {
                    tela.definir_sessao(sessao_de_teste());
                    tela.entrar("g1".into(), cx);
                });
            })
            .expect("a janela deve estar aberta");
        for _ in 0..10 {
            let _ = janela.update(cx, |app, _window, cx| {
                app.detalhe.update(cx, |tela, cx| tela.colher(cx))
            });
            cx.run_until_parked();
        }
        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::FotosDoSite(
                        ids.iter().map(|id| foto_do_site(id, None)).collect(),
                    ),
                    window,
                    cx,
                );
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: ids
                            .iter()
                            .map(|id| FotoARevelar {
                                id: (*id).into(),
                                arquivo: format!("{id}.jpg"),
                                no_disco: false,
                            })
                            .collect(),
                        inicial: 0,
                    },
                    window,
                    cx,
                );
                assert_eq!(app.tela(), Tela::Revelacao);
            })
            .expect("a janela deve estar aberta");
        (janela, publicador, dir)
    }

    /// 🔑 **O `⇧C` põe duas lado a lado, e as setas trocam a outra.**
    ///
    /// O Comparar do Lightroom (dono, 2026-09-26), no `⇧C` porque o `C` solto
    /// é a Cortesia do caixa. A aberta fica, as setas trocam a candidata
    /// pulando a escolhida, o `R` não abre o Enquadrar no meio da comparação, e
    /// o `Esc` sai abrindo a escolhida — sem fechar a Revelação.
    #[gpui_kit::test]
    fn o_comparar_poe_duas_lado_a_lado_e_as_setas_trocam_a_outra(cx: &mut TestAppContext) {
        use biblioteca_core::comparar::Lado;

        let (janela, _publicador, _dir) = revelacao_de_tres_do_site(cx);
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        let par = |cx: &mut gpui_kit::VisualTestContext| {
            janela
                .update(cx, |app, _window, cx| {
                    app.revelacao.read(cx).fotos_do_comparar()
                })
                .expect("a janela deve estar aberta")
        };

        visual.simulate_keystrokes("c");
        assert_eq!(par(&mut visual), None, "o C solto fica para a Cortesia");

        visual.simulate_keystrokes("shift-c");
        assert_eq!(
            par(&mut visual),
            Some((0, 1, Lado::Esquerda)),
            "a aberta e a seguinte, com a aberta escolhida"
        );

        visual.simulate_keystrokes("right");
        assert_eq!(
            par(&mut visual),
            Some((0, 2, Lado::Esquerda)),
            "→ troca a outra"
        );

        visual.simulate_keystrokes("r");
        janela
            .update(&mut visual, |app, _window, cx| {
                let revelacao = app.revelacao.read(cx);
                assert!(revelacao.comparando(), "o R não sai do Comparar");
                assert!(!revelacao.cortando(), "nem abre o Enquadrar");
                assert_eq!(revelacao.posicao(), 0, "e a aberta não mudou");
            })
            .expect("a janela deve estar aberta");

        janela
            .update(&mut visual, |app, _window, cx| {
                app.revelacao
                    .update(cx, |tela, cx| tela.ativar_no_comparar(Lado::Direita, cx))
            })
            .expect("a janela deve estar aberta");
        // Com a direita escolhida, as setas trocam a esquerda — e ← na ponta
        // não dá a volta.
        visual.simulate_keystrokes("left");
        assert_eq!(
            par(&mut visual),
            Some((0, 2, Lado::Direita)),
            "← na ponta fica"
        );
        visual.simulate_keystrokes("right");
        assert_eq!(
            par(&mut visual),
            Some((1, 2, Lado::Direita)),
            "→ troca a esquerda"
        );

        visual.simulate_keystrokes("escape");
        janela
            .update(&mut visual, |app, _window, cx| {
                assert_eq!(
                    app.tela(),
                    Tela::Revelacao,
                    "o Esc sai do Comparar, não da Revelação"
                );
                let revelacao = app.revelacao.read(cx);
                assert!(!revelacao.comparando());
                assert_eq!(revelacao.posicao(), 2, "abrindo a escolhida");
            })
            .expect("a janela deve estar aberta");
    }

    /// 🔑 **A nota da tira vai para a aberta; no Comparar, para a escolhida.**
    ///
    /// A tira classifica como a galeria (dono, 2026-09-27: *"os dois estão em
    /// sintonia"*); dentro do Comparar, o `2` chega ao site na foto de borda
    /// âmbar, pela regra da sessão.
    #[gpui_kit::test]
    fn a_nota_da_tira_vai_para_a_aberta_e_no_comparar_para_a_escolhida(cx: &mut TestAppContext) {
        use biblioteca_core::comparar::Lado;

        let (janela, publicador, _dir) = revelacao_de_tres_do_site(cx);
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);

        // As três vêm com ★★★★ do site; o `2` é a nota nova.
        visual.simulate_keystrokes("2");
        visual.run_until_parked();
        let negociadas = publicador.negociadas();
        assert_eq!(negociadas.len(), 1, "{negociadas:?}");
        assert_eq!(negociadas[0].0, "remota-1", "fora do Comparar, a aberta");
        assert_eq!(negociadas[0].1.nota, Some(Some(2)));

        visual.simulate_keystrokes("shift-c");
        janela
            .update(&mut visual, |app, _window, cx| {
                app.revelacao
                    .update(cx, |tela, cx| tela.ativar_no_comparar(Lado::Direita, cx))
            })
            .expect("a janela deve estar aberta");
        visual.simulate_keystrokes("2");
        visual.run_until_parked();

        let negociadas = publicador.negociadas();
        assert_eq!(negociadas.len(), 2, "{negociadas:?}");
        assert_eq!(negociadas[1].0, "remota-2", "a escolhida, e não a aberta");
        assert_eq!(negociadas[1].1.nota, Some(Some(2)));
    }

    /// 🔑 **No Comparar, a segunda tela mostra as duas** — e volta a uma ao sair.
    ///
    /// É o ponto do pedido (dono, 2026-09-26): o cliente decide qual levar
    /// olhando as duas juntas no monitor dele.
    #[gpui_kit::test]
    fn a_segunda_tela_compara_as_duas(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        for id in ["id-DSC_001.NEF", "id-retrato.jpg"] {
            previews
                .save_preview(id, &foto_vermelha())
                .expect("gravar preview");
        }
        cx.update(gpui_kit::init);
        cx.update(init);
        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                app.alternar_cliente(cx);
                assert!(app.cliente_aberto());
            })
            .expect("a janela deve estar aberta");

        let no_cliente = |cx: &mut gpui_kit::VisualTestContext| {
            janela
                .update(cx, |app, _window, cx| {
                    let cliente = app.cliente.as_ref()?.read(cx).ok()?;
                    Some((cliente.fotos_comparadas(), cliente.foto_mostrada()))
                })
                .expect("a janela deve estar aberta")
                .expect("a tela do cliente está aberta")
        };
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);

        visual.simulate_keystrokes("shift-c");
        visual.run_until_parked();
        let (par, _) = no_cliente(&mut visual);
        let (esquerda, direita, _) = par.expect("o cliente está comparando");
        assert_eq!(
            (esquerda.as_str(), direita.as_str()),
            ("DSC_001.NEF", "retrato.jpg")
        );

        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        let (par, uma) = no_cliente(&mut visual);
        assert_eq!(par, None, "saiu do Comparar: o cliente volta a uma");
        assert_eq!(uma.as_deref(), Some("DSC_001.NEF"));
    }

    /// 🚨 Andar na Revelação **grava o ajuste pendente da foto que sai**.
    ///
    /// A espera de 500 ms é uma janela de perda, e a seta cai bem no meio dela:
    /// arrastar um slider e apertar → é a sequência normal de quem revela em
    /// série. Sem esta gravação, a gravação atrasada sairia com os ajustes já
    /// substituídos — a revelação de uma foto gravada na outra.
    #[gpui_kit::test]
    fn andar_na_revelacao_grava_a_foto_que_sai(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        for id in ["id-DSC_001.NEF", "id-retrato.jpg"] {
            previews
                .save_preview(id, &foto_vermelha())
                .expect("gravar preview");
        }
        cx.update(gpui_kit::init);
        cx.update(init);

        let gravador = Arc::new(GravadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let gravador = gravador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                app.revelacao.update(cx, |tela, cx| {
                    tela.aplicar_para_teste(0, 1.2, cx);
                });
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("right");

        let gravado = gravador.gravado();
        assert_eq!(gravado.len(), 1, "a foto que saiu tinha de ser gravada");
        assert_eq!(gravado[0].0, "id-DSC_001.NEF");
        assert_eq!(gravado[0].1.exposure, 1.2);
    }

    /// 🔊 Todo toast vermelho da raiz toca o som de falha, e o detalhe dele é a
    /// frase traduzida — é o que a voz leria.
    #[gpui_kit::test]
    fn o_toast_vermelho_toca_o_som_de_falha(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (sons, alto_falante) = crate::sons::PortasDoSom::de_mentira();
        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas { sons, ..portas() },
                    window,
                    cx,
                )
            }
        });
        janela
            .update(cx, |app, _window, cx| {
                cx.global_mut::<crate::sons::Sons>().mudar(|p| {
                    p.escolha_mut(crate::sons::Evento::Falha).modo = crate::sons::Modo::SomEVoz;
                });
                app.avisar_em_toast("deu certo".into(), false, cx);
                app.avisar_falha("o caixa está fechado".into(), cx);
            })
            .expect("a janela deve estar aberta");

        let pedidos = alto_falante.pedidos();
        assert_eq!(pedidos.len(), 1, "o toast verde não toca");
        assert_eq!(
            pedidos[0].som,
            Some(crate::sons::Som::Embutido(crate::sons::Embutido::Alerta))
        );
        // 🎙️ Desde 15/11/2026 a falha fala a frase gravada ("Atenção! Algo deu
        // errado. Confira o aviso na tela."); o texto do erro fica no toast.
        assert_eq!(
            pedidos[0].gravada,
            Some(crate::sons::gravadas::Gravada::Falha)
        );
        assert_eq!(pedidos[0].fala, None);
    }

    /// 🚨 Abrir as Configurações **relê o cache**.
    ///
    /// Entre uma abertura e outra o cache cresce a cada foto revelada. Guardando
    /// o retrato da primeira vez, o "Limpar tudo" prometeria um espaço que não é
    /// o que vai sair — e o número na tela seria mais velho que a decisão que ele
    /// informa.
    #[gpui_kit::test]
    fn abrir_as_configuracoes_rele_o_cache(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.abrir_configuracoes(window, cx);
                assert!(app.configurando());
                assert_eq!(
                    app.configuracoes
                        .read(cx)
                        .estatisticas()
                        .expect("leu o cache")
                        .thumbnail_count,
                    0
                );
            })
            .expect("a janela deve estar aberta");

        // O cache cresce enquanto a janela está aberta — como quando o fotógrafo
        // revela uma foto e volta às Configurações.
        previews
            .save_thumbnail("id-nova", &foto_vermelha())
            .expect("gravar miniatura");

        janela
            .update(cx, |app, window, cx| {
                app.fechar_configuracoes(window, cx);
                app.abrir_configuracoes(window, cx);

                assert_eq!(
                    app.configuracoes
                        .read(cx)
                        .estatisticas()
                        .expect("releu")
                        .thumbnail_count,
                    1,
                    "o número tem de ser o de agora, não o da primeira abertura"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 A segunda tela abre, recebe a foto, e **acompanha a seleção**.
    ///
    /// A inscrição que faz isso é a peça que some sem avisar: descartada, a
    /// janela abre, mostra a primeira foto e congela ali. Do outro lado do
    /// monitor não há como saber que congelou — e quem tria continua achando que
    /// o cliente está vendo a foto da vez.
    #[gpui_kit::test]
    fn a_segunda_tela_acompanha_a_selecao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-DSC_001.NEF", &foto_vermelha())
            .expect("gravar preview");
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.alternar_cliente(cx);
                assert!(app.cliente_aberto(), "com seleção, o botão abre a janela");
            })
            .expect("a janela deve estar aberta");

        let nome_no_cliente = |cx: &mut TestAppContext| {
            janela
                .update(cx, |app, _window, cx| {
                    app.cliente
                        .as_ref()
                        .and_then(|c| c.read(cx).ok().and_then(|c| c.foto_mostrada()))
                })
                .expect("a janela deve estar aberta")
        };

        assert_eq!(nome_no_cliente(cx).as_deref(), Some("DSC_001.NEF"));

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        assert_eq!(
            nome_no_cliente(cx).as_deref(),
            Some("retrato.jpg"),
            "trocar de foto na grade tem de trocar o que o cliente vê"
        );

        janela
            .update(cx, |app, _window, cx| {
                app.alternar_cliente(cx);
                assert!(!app.cliente_aberto(), "e o mesmo botão fecha");
            })
            .expect("a janela deve estar aberta");
    }

    /// 🖥️ A pergunta "em qual monitor?" (dono, 03/out/2026): `Esc` desiste sem
    /// abrir e **sem sair da Revelação**, um número que não é monitor não faz
    /// nada, e `Enter` abre no destacado.
    ///
    /// A plataforma de teste tem um monitor só, e com um só o botão nem
    /// pergunta: a pergunta é aberta à mão, como o botão a abriria com dois.
    #[gpui_kit::test]
    fn a_escolha_do_monitor_responde_ao_teclado(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-DSC_001.NEF", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        let perguntar = |cx: &mut TestAppContext| {
            janela
                .update(cx, |app, _window, cx| {
                    app.biblioteca
                        .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                    app.escolha_de_monitor.abrir_sem_janela(());
                    cx.notify();
                })
                .expect("a janela deve estar aberta");
        };
        let estado = |cx: &mut TestAppContext| {
            janela
                .update(cx, |app, _window, _cx| {
                    (
                        app.escolha_de_monitor.esta_aberto(),
                        app.cliente_aberto(),
                        app.tela(),
                    )
                })
                .expect("a janela deve estar aberta")
        };

        // 🔑 Na Revelação, onde o `Esc` da raiz volta para a sessão: se ele
        // vazasse da pergunta, a tela mudaria.
        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");
        perguntar(cx);
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.run_until_parked();
        let tela = estado(cx).2;
        assert_eq!(
            tela,
            Tela::Revelacao,
            "é na Revelação que um Esc vazado se veria"
        );
        visual.simulate_keystrokes("escape");
        assert_eq!(
            estado(cx),
            (false, false, tela),
            "o Esc fecha a pergunta, não abre nada e não sai da Revelação"
        );

        perguntar(cx);
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.run_until_parked();
        visual.simulate_keystrokes("2");
        assert_eq!(
            estado(cx),
            (true, false, tela),
            "não há um segundo monitor: a pergunta continua"
        );
        visual.simulate_keystrokes("enter");
        assert_eq!(
            estado(cx),
            (false, true, tela),
            "o Enter abre no monitor destacado"
        );
    }

    /// 🚨 **A janela do cliente fechada por fora tem de apagar o botão** (dono,
    /// 18/set/2026: *"quando fecho a janela do cliente o botão não detecta essa
    /// ação"*).
    ///
    /// O `X` da barra e o `Esc` de dentro tiram a janela sem passar por
    /// `alternar_cliente`: o handle ficava na raiz, o botão continuava dizendo
    /// "Fechar a tela do cliente", e o clique seguinte — que o operador dava
    /// para fechar — abria de novo.
    #[gpui_kit::test]
    fn fechar_a_janela_do_cliente_por_fora_apaga_o_botao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-DSC_001.NEF", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        let do_cliente = janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.alternar_cliente(cx);
                assert!(app.cliente_aberto());
                app.cliente.expect("a janela do cliente")
            })
            .expect("a janela deve estar aberta");

        // O `X` da barra: a janela some sem avisar ninguém.
        do_cliente
            .update(cx, |_cliente, window, _cx| window.remove_window())
            .expect("a janela do cliente estava aberta");
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                assert!(
                    !app.cliente_aberto(),
                    "a raiz tinha de saber que a janela sumiu"
                );
                assert!(
                    !app.detalhe.read(cx).cliente_aberta(),
                    "e a barra da sessão também — é ela que desenha o botão"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// ⚠️ Sem seleção a segunda tela não abre.
    ///
    /// Uma janela preta virada para o cliente não diz "não escolhi nada"; diz
    /// que o programa quebrou.
    #[gpui_kit::test]
    fn sem_selecao_a_segunda_tela_nao_abre(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, _window, cx| {
                app.alternar_cliente(cx);
                assert!(!app.cliente_aberto());
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 `Cmd+A` e `Cmd+D` chegam à Biblioteca.
    ///
    /// E `Cmd+A` pega **o que está na grade**: com filtro ligado, o `select_all`
    /// do legado marca também as que não estão na tela, e a próxima tecla de nota
    /// cai em todas elas.
    #[gpui_kit::test]
    fn cmd_a_e_cmd_d_selecionam_e_limpam(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("cmd-a");

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.biblioteca.read(cx).quantas_selecionadas(),
                    2,
                    "as duas fotos do acervo de teste"
                );
            })
            .expect("a janela deve estar aberta");

        visual.simulate_keystrokes("cmd-d");

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(app.biblioteca.read(cx).quantas_selecionadas(), 0);
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 Uma tecla de nota com várias selecionadas grava **todas**.
    ///
    /// É o que a seleção múltipla existe para fazer: triar em lote. Sem isso ela
    /// seria só um desenho diferente na grade.
    #[gpui_kit::test]
    fn a_triagem_em_lote_grava_todas_as_selecionadas(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let marcador = Arc::new(MarcadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let marcador = marcador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        marcador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("cmd-a 4");

        let marcado = marcador.marcado();
        assert_eq!(marcado.len(), 2, "uma gravação por foto selecionada");
        assert!(marcado.iter().all(|(_, marca)| *marca == Marca::Nota(4)));
    }

    /// 🚨 Digitar `5` na busca escreve `5` — não dá nota 5.
    ///
    /// O gêmeo do defeito do `r`, e a razão de as quinze ligações nascerem com
    /// `!Input`: buscar `DSC_0512` daria nota 5, depois 1, depois 2, em fotos
    /// diferentes, enquanto o número não aparecia no campo.
    #[gpui_kit::test]
    fn digitar_numero_na_busca_nao_da_nota(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let marcador = Arc::new(MarcadorDeMentira::default());
        let mut guardado: Option<Entity<Aplicativo>> = None;
        let janela = cx.add_window({
            let previews = previews.clone();
            let marcador = marcador.clone();
            let guardado = &mut guardado;
            move |window, cx| {
                let app = cx.new(|cx| {
                    Aplicativo::ja_dentro(
                        acervo(),
                        previews,
                        Vec::new(),
                        Portas {
                            marcador,
                            ..portas()
                        },
                        window,
                        cx,
                    )
                });
                *guardado = Some(app.clone());
                gpui_kit::component::Root::new(app, window, cx)
            }
        });
        let app = guardado.expect("o aplicativo tem de ter sido construído");

        janela
            .update(cx, |_raiz, window, cx| {
                app.update(cx, |app, cx| {
                    app.biblioteca.update(cx, |tela, cx| {
                        tela.selecionar(Some(0), cx);
                        tela.focar_busca(window, cx);
                    });
                });
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_input("DSC_0512");

        janela
            .update(cx, |_raiz, _window, cx| {
                assert_eq!(
                    app.read(cx).biblioteca.read(cx).texto_da_busca(cx),
                    "DSC_0512"
                );
            })
            .expect("a janela deve estar aberta");
        assert!(
            marcador.marcado().is_empty(),
            "digitar na busca não pode marcar foto nenhuma"
        );
    }

    /// 🚨 A tecla `\` alterna o antes/depois.
    #[gpui_kit::test]
    fn a_tecla_barra_invertida_mostra_o_original(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.simulate_keystrokes("\\");

        janela
            .update(cx, |app, _window, cx| {
                assert!(app.revelacao.read(cx).mostrando_original());
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 Fechar o modal de importação **não** joga a listagem fora.
    ///
    /// Quem fecha por engano depois de marcar 300 fotos de um cartão não pode
    /// perder a marcação. A listagem só se perde ao escolher outra origem — que é
    /// quando ela deixou de valer.
    #[gpui_kit::test]
    fn fechar_a_importacao_guarda_o_que_ja_foi_marcado(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let explorador = Arc::new(ExploradorDeMentira::responde(
            "/cartao",
            &["/cartao/a.NEF", "/cartao/b.NEF"],
        ));
        let janela = cx.add_window({
            let previews = previews.clone();
            let explorador = explorador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        explorador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.importar(window, cx);
                assert!(app.importando());

                app.importacao
                    .update(cx, |tela, cx| tela.abrir_origem("/cartao".into(), cx));
            })
            .expect("a janela deve estar aberta");

        for _ in 0..10 {
            let _ = janela.update(cx, |app, _window, cx| {
                app.importacao.update(cx, |tela, cx| tela.colher(cx))
            });
            cx.run_until_parked();
        }

        janela
            .update(cx, |app, window, cx| {
                app.importacao.update(cx, |tela, _cx| {
                    tela.estado.alternar(0);
                    assert_eq!(tela.estado.marcados(), 1);
                });

                app.fechar_importacao(window, cx);
                assert!(!app.importando());

                app.importar(window, cx);
                app.importacao.update(cx, |tela, _cx| {
                    assert_eq!(tela.estado.candidatos.len(), 2, "a listagem ficou");
                    assert_eq!(tela.estado.marcados(), 1, "e a marcação também");
                });
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **Terminar de importar recarrega a grade.**
    ///
    /// Sem esta ligação a importação grava no banco e a Biblioteca continua com
    /// a lista lida no `main.rs`, antes de a janela existir: o modal conta "65
    /// importadas · 1 falharam" e a grade atrás fica exatamente como estava.
    /// **Nada falha** — e a leitura de quem usa é que a importação não funciona,
    /// com as fotos já no banco e no disco. Elas só apareciam ao reabrir o app.
    ///
    /// 🔑 O teste mede a ponta: o acervo de mentira responde com uma foto a mais
    /// e a grade tem de passar a mostrá-la. Não afirma nada sobre o caminho.
    #[gpui_kit::test]
    fn terminar_de_importar_recarrega_a_grade(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let explorador = Arc::new(ExploradorDeMentira::responde(
            "/cartao",
            &["/cartao/a.NEF", "/cartao/b.NEF"],
        ));
        // O que o banco passa a ter depois da importação: as duas de antes mais
        // as duas do cartão.
        let acervo_novo = Arc::new(AcervoDeMentira::default());
        *acervo_novo.fotos.lock().expect("as fotos") = vec![
            foto("DSC_001.NEF"),
            foto("retrato.jpg"),
            foto("a.NEF"),
            foto("b.NEF"),
        ];

        let janela = cx.add_window({
            let previews = previews.clone();
            let explorador = explorador.clone();
            let acervo_novo = acervo_novo.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        explorador,
                        acervo: acervo_novo,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                assert_eq!(
                    app.biblioteca.read(cx).quantas_fotos(),
                    2,
                    "a grade começa com o acervo lido na abertura"
                );
                app.importar(window, cx);
                app.importacao
                    .update(cx, |tela, cx| tela.abrir_origem("/cartao".into(), cx));
            })
            .expect("a janela deve estar aberta");

        for _ in 0..10 {
            let _ = janela.update(cx, |app, _window, cx| {
                app.importacao.update(cx, |tela, cx| tela.colher(cx))
            });
            cx.run_until_parked();
        }

        janela
            .update(cx, |app, _window, cx| {
                app.importacao.update(cx, |tela, cx| {
                    tela.estado.marcar_todos(true);
                    tela.importar(cx);
                });
            })
            .expect("a janela deve estar aberta");

        // A colheita vê o `Terminou` e emite o evento; o `cx.emit` enfileira um
        // efeito, que só chega ao inscrito quando o laço de efeitos roda.
        for _ in 0..10 {
            let _ = janela.update(cx, |app, _window, cx| {
                app.importacao.update(cx, |tela, cx| tela.colher(cx))
            });
            cx.run_until_parked();
        }

        // A releitura é assíncrona, e a espera dela é um `timer` de 100ms.
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.biblioteca.read(cx).quantas_fotos(),
                    4,
                    "as duas do cartão entraram no banco e a grade não releu — \
                     é o defeito de 17/ago: o modal conta as fotos e a grade fica vazia"
                );
                assert_eq!(
                    *acervo_novo.pedidos.lock().expect("os pedidos"),
                    1,
                    "uma releitura por lote, e não uma por colheita"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **Exportar entrega arquivo — o app nunca teve esse caminho.**
    ///
    /// `ExportPhotoUseCase`, `ExportController` e `ImageExporterImpl` existiam e
    /// estavam testados desde antes da migração, e **nunca eram construídos no
    /// `main.rs`**: as ocorrências de "export" em `crates/ui-gpui/src` eram todas
    /// comentário. O app de egui também não tinha, e é o que explica a migração
    /// não ter acusado — paridade com quem não exporta é não exportar.
    ///
    /// 🔑 O teste mede o pedido que chega à porta: quantas fotos, com que
    /// destino. É onde o defeito moraria, porque as camadas de dentro já
    /// passavam todas.
    /// 🚨 A porta vem antes de tudo — inclusive das teclas.
    ///
    /// O dono reverteu em 6/set/2026 o princípio "o app tem de ser útil
    /// sozinho", primeiro com uma saída — "trabalhar offline" — que caiu no
    /// mesmo dia: o propósito do app é a integração com o pós-venda. O que este
    /// teste prende é o **antes**: com o app inteiro desenhado por baixo da tela
    /// de login, as quinze teclas de triagem continuariam chegando à Biblioteca
    /// por trás dela — nota dada numa grade que ninguém está vendo.
    /// 🔑 **A procura começa na abertura, sem ninguém pedir.** É o único momento
    /// em que o operador não está no meio de coisa nenhuma. Se este teste falhar,
    /// o sintoma no app é silencioso: versão nova publicada, ninguém sabendo.
    #[gpui_kit::test]
    fn o_app_procura_versao_nova_ao_abrir(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) = portas_com_versao("0.2.0");

        let _janela = cx.add_window(|window, cx| {
            Aplicativo::novo(acervo(), previews, Vec::new(), portas, window, cx)
        });

        assert_eq!(
            *atualizador.procuras.lock().expect("as procuras"),
            1,
            "abrir o app é procurar versão nova, uma vez"
        );
    }

    /// A resposta chega pelo canal e a faixa passa a ter o que dizer.
    #[gpui_kit::test]
    fn a_versao_encontrada_chega_a_faixa(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, _atualizador) = portas_com_versao("0.2.0");

        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });

        // O laço de `esperar_aviso` acorda a cada 200ms; deixar o executor rodar
        // é o que faz o `try_recv` chegar ao canal.
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Versão 0.2.0 disponível"),
                    "a faixa avisa o que a porta encontrou"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🔄 **"Verificar atualizações" sempre responde.** A procura da abertura
    /// fica calada quando não há nada novo; a pedida pelo menu da conta diz
    /// "está em dia" — senão o clique parece não ter feito nada.
    #[gpui_kit::test]
    fn verificar_atualizacoes_diz_que_esta_em_dia(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let atualizador = Arc::new(AtualizadorDeMentira::default());
        let portas = Portas {
            atualizador: atualizador.clone(),
            ..portas()
        };

        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(app.atualizacao.texto(), None, "a abertura fica calada");
                app.verificar_atualizacoes(cx);
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Procurando versão nova…")
                );
            })
            .expect("a janela deve estar aberta");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(
                    app.atualizacao.texto(),
                    Some(format!(
                        "Você está na versão mais recente ({}).",
                        env!("CARGO_PKG_VERSION")
                    ))
                );
            })
            .expect("a janela deve estar aberta");
        assert_eq!(*atualizador.procuras.lock().expect("as procuras"), 2);
    }

    /// 🚨 **"Depois" some com o aviso desta versão, não com o da próxima.** Sem
    /// isto, quem clicar "Depois" uma vez deixa de ver a correção urgente que
    /// vier em seguida — e não há nada na tela que revele isso.
    #[gpui_kit::test]
    fn depois_dispensa_so_a_versao_avisada(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, _atualizador) = portas_com_versao("0.2.0");

        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::Dispensar, cx);
                assert_eq!(app.atualizacao.texto(), None, "a 0.2.0 sai da vista");

                // A 0.3.0 chega depois, pelo mesmo canal.
                app.atualizacao.aviso = Some(Aviso::Disponivel {
                    versao: crate::atualizacao::porta::VersaoNova {
                        versao: "0.3.0".into(),
                        notas: None,
                        jeito: crate::atualizacao::porta::JeitoDeAtualizar::Pacote,
                        novidades: None,
                    },
                    automatico: false,
                });
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Versão 0.3.0 disponível"),
                    "dispensar uma versão não cala a seguinte"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// O atualizador de mentira com uma versão do `main` que compila.
    fn portas_com_versao_do_main(
        automatico: bool,
        andamento: Vec<Aviso>,
    ) -> (Portas, Arc<AtualizadorDeMentira>) {
        use crate::atualizacao::novidades::Novidades;
        let atualizador = Arc::new(AtualizadorDeMentira::default());
        *atualizador.resposta.lock().unwrap() = Some(Aviso::Disponivel {
            versao: crate::atualizacao::compilar::aviso_de_compilar(
                "0.1.13",
                Some(Novidades {
                    versao: "0.1.13".into(),
                    data: None,
                    titulo: "Chatbot e Agendamentos".into(),
                    importante: true,
                    obrigatoria: false,
                    novidades: vec!["o chatbot".into()],
                    por_que_atualizar: "para não perder cliente".into(),
                }),
            ),
            automatico,
        });
        *atualizador.andamento_da_compilacao.lock().unwrap() = andamento;
        (
            Portas {
                atualizador: atualizador.clone(),
                ..portas()
            },
            atualizador,
        )
    }

    fn deixar_o_relogio_andar(cx: &mut TestAppContext) {
        for _ in 0..10 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(250));
            cx.run_until_parked();
        }
    }

    /// 🧑‍💼 Uma volta da vigia do balcão — nos testes a telemetria não liga, e
    /// o laço de um segundo que a chama (`ouvir_os_anuncios`) não existe.
    fn vigiar(cx: &mut TestAppContext, janela: &gpui_kit::WindowHandle<Aplicativo>) {
        janela
            .update(cx, |app, _window, cx| app.vigiar_o_balcao(cx))
            .unwrap();
        deixar_o_relogio_andar(cx);
    }

    /// O balcão fica [`BALCAO_PARADO`] sem tecla nem clique, e a vigia olha.
    fn parar_o_balcao(cx: &mut TestAppContext, janela: &gpui_kit::WindowHandle<Aplicativo>) {
        cx.executor().advance_clock(BALCAO_PARADO);
        vigiar(cx, janela);
    }

    /// 📚 **O diálogo navega pelo histórico**: abre na versão anunciada, lista
    /// as do meio (que vêm do histórico do `main`) e a aberta, e o clique numa
    /// versão da lista troca o que ele mostra.
    #[gpui_kit::test]
    fn o_dialogo_das_novidades_navega_pelo_historico(cx: &mut TestAppContext) {
        use crate::atualizacao::novidades::Novidades;
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let versao = |v: &str, item: &str| Novidades {
            versao: v.into(),
            data: Some("2030-01-02".into()),
            titulo: format!("A {v}"),
            importante: false,
            obrigatoria: false,
            novidades: vec![item.into()],
            por_que_atualizar: "porque sim".into(),
        };
        let atualizador = Arc::new(AtualizadorDeMentira::default());
        *atualizador.resposta.lock().unwrap() = Some(Aviso::Disponivel {
            versao: crate::atualizacao::compilar::aviso_de_compilar(
                "9.0.1",
                Some(versao("9.0.1", "a anunciada")),
            ),
            automatico: false,
        });
        *atualizador.historico_do_main.lock().unwrap() =
            vec![versao("9.0.1", "a anunciada"), versao("9.0.0", "a do meio")];
        let portas = Portas {
            atualizador: atualizador.clone(),
            ..portas()
        };
        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        deixar_o_relogio_andar(cx);
        janela
            .update(cx, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::VerNovidades, cx)
            })
            .unwrap();
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.run_until_parked();
        assert_eq!(*atualizador.historicos.lock().unwrap(), 1);
        janela
            .update(&mut visual, |app, _window, _cx| {
                let linha = app.atualizacao.linha_do_tempo();
                let versoes: Vec<&str> = linha.iter().map(|n| n.versao.as_str()).collect();
                assert_eq!(
                    versoes[..3],
                    ["9.0.1", "9.0.0", env!("CARGO_PKG_VERSION")],
                    "a anunciada, a do meio e a aberta"
                );
                assert!(versoes.len() > 3, "e o histórico do binário: {versoes:?}");
                assert_eq!(
                    app.atualizacao.indice_em_vista(&linha),
                    0,
                    "abre na anunciada"
                );
            })
            .unwrap();

        visual
            .debug_bounds("novidades-versoes")
            .expect("a lista das versões está na tela");
        let do_meio = visual
            .debug_bounds("novidades-versao-1")
            .expect("a versão do meio está na lista");
        // O primeiro evento de ponteiro da janela se perde no harness.
        visual.simulate_mouse_move(do_meio.center(), None, gpui_kit::Modifiers::default());
        visual.simulate_click(do_meio.center(), gpui_kit::Modifiers::default());
        janela
            .update(&mut visual, |app, _window, _cx| {
                assert_eq!(app.atualizacao.em_vista.as_deref(), Some("9.0.0"));
            })
            .unwrap();

        // Fechar e abrir de novo volta à anunciada, sem buscar outra vez.
        janela
            .update(&mut visual, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::FecharNovidades, cx);
                app.atender(PedidoDeAtualizacao::VerNovidades, cx);
                assert_eq!(app.atualizacao.em_vista, None);
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(*atualizador.historicos.lock().unwrap(), 1);

        // Pelo rodapé, a lista é a do binário e abre na versão aberta.
        janela
            .update(&mut visual, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::FecharNovidades, cx);
                app.atender(PedidoDeAtualizacao::VerEstaVersao, cx);
                let linha = app.atualizacao.linha_do_tempo();
                let em_vista = app.atualizacao.indice_em_vista(&linha);
                assert_eq!(linha[em_vista].versao, env!("CARGO_PKG_VERSION"));
                assert!(linha.iter().all(|n| n.versao != "9.0.0"));
            })
            .unwrap();
    }

    /// 🔑 **Tudo automático**: a versão do `main` começa a compilar sem clique
    /// — com o balcão parado —, a faixa conta a etapa, e no fim diz que ela
    /// entra na próxima abertura.
    #[gpui_kit::test]
    fn a_versao_do_main_compila_sozinha_e_avisa_o_fim(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) = portas_com_versao_do_main(
            true,
            vec![
                Aviso::Progresso("compilando".into()),
                Aviso::Instalada("0.1.13".into()),
            ],
        );
        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        deixar_o_relogio_andar(cx);
        parar_o_balcao(cx, &janela);
        assert_eq!(
            *atualizador.compilacoes.lock().unwrap(),
            vec!["0.1.13".to_string()],
            "começou sozinha, uma vez"
        );
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Versão 0.1.13 instalada. Ela entra na próxima vez que o app abrir — ou reabra agora.")
                );
                app.atender(PedidoDeAtualizacao::VerNovidades, cx);
                assert!(app.atualizacao.novidades_abertas);
                app.atender(PedidoDeAtualizacao::CopiarComando, cx);
                app.atender(PedidoDeAtualizacao::FecharNovidades, cx);
                assert!(!app.atualizacao.novidades_abertas);
            })
            .unwrap();
        assert_eq!(
            cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
            Some(crate::atualizacao::novidades::COMANDO_DO_INSTALADOR)
        );
    }

    /// 🔑 **A falha não derruba nada**: a faixa diz que a versão aberta
    /// continua, e "Tentar de novo" roda o instalador outra vez.
    #[gpui_kit::test]
    fn a_compilacao_que_falha_diz_que_nada_se_perdeu_e_tenta_de_novo(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) =
            portas_com_versao_do_main(true, vec![Aviso::Falhou("o instalador parou".into())]);
        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        deixar_o_relogio_andar(cx);
        parar_o_balcao(cx, &janela);
        janela
            .update(cx, |app, _window, cx| {
                let texto = app.atualizacao.texto().unwrap();
                assert!(texto.contains("continua funcionando"), "{texto}");
                assert!(!app.atualizacao.instalando);
                *atualizador.andamento_da_compilacao.lock().unwrap() =
                    vec![Aviso::Instalada("0.1.13".into())];
                app.atender(PedidoDeAtualizacao::TentarDeNovo, cx);
                assert!(app.atualizacao.instalando, "a faixa troca na hora");
            })
            .unwrap();
        deixar_o_relogio_andar(cx);
        assert_eq!(atualizador.compilacoes.lock().unwrap().len(), 2);
        janela
            .update(cx, |app, _window, _cx| {
                assert!(app
                    .atualizacao
                    .texto()
                    .unwrap()
                    .starts_with("Versão 0.1.13 instalada."));
            })
            .unwrap();
    }

    /// 🧑‍💼 **O balcão em primeiro lugar** (dono, 19/out/2026). Em 18/10 os
    /// dois balcões do Canela compilaram o dia inteiro por cima da importação
    /// e da seleção com o cliente — a funcionária anotou as fotos num caderno.
    /// A compilação automática espera o balcão ficar parado (nada em curso e
    /// dez minutos sem tecla nem clique) e para quando ele volta ao trabalho;
    /// com ele parado de novo, recomeça.
    #[gpui_kit::test]
    fn a_compilacao_automatica_espera_o_balcao_parar_e_para_quando_ele_volta(
        cx: &mut TestAppContext,
    ) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) = portas_com_versao_do_main(
            true,
            vec![Aviso::Progresso(
                "compilando (15 a 40 minutos na primeira vez)".into(),
            )],
        );
        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        deixar_o_relogio_andar(cx);
        let compilacoes = || atualizador.compilacoes.lock().unwrap().len();

        // Acabou de abrir: o anúncio chega e a compilação espera.
        vigiar(cx, &janela);
        assert_eq!(compilacoes(), 0, "o anúncio não compila na hora");
        janela
            .update(cx, |app, _window, _cx| {
                assert!(app.atualizacao.esperando_o_balcao);
                let texto = app.atualizacao.texto().unwrap();
                assert!(
                    texto.ends_with("instala sozinha com o balcão parado"),
                    "{texto}"
                );
                let botoes = faixa::botoes(&app.atualizacao);
                assert_eq!(botoes[0].1, "Atualizar agora", "o clique continua valendo");
            })
            .unwrap();

        // Nove minutos parado ainda não é parado.
        cx.executor()
            .advance_clock(BALCAO_PARADO - std::time::Duration::from_secs(60));
        vigiar(cx, &janela);
        assert_eq!(compilacoes(), 0);

        // Fotos copiando seguram a compilação, mesmo sem ninguém mexer.
        janela
            .update(cx, |app, _window, _cx| app.sincronias_pendentes = 3)
            .unwrap();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(120));
        vigiar(cx, &janela);
        assert_eq!(compilacoes(), 0, "subindo foto não é balcão parado");

        // Acabou o envio: agora sim.
        janela
            .update(cx, |app, _window, _cx| app.sincronias_pendentes = 0)
            .unwrap();
        vigiar(cx, &janela);
        assert_eq!(compilacoes(), 1, "balcão parado: compila");
        janela
            .update(cx, |app, _window, _cx| {
                assert!(app.atualizacao.instalando);
                assert!(!app.atualizacao.esperando_o_balcao);
            })
            .unwrap();

        // O operador volta: um clique para a compilação.
        janela
            .update(cx, |app, _window, cx| app.marcar_atividade(cx))
            .unwrap();
        vigiar(cx, &janela);
        assert_eq!(*atualizador.interrupcoes.lock().unwrap(), 1);
        janela
            .update(cx, |app, _window, _cx| {
                assert!(!app.atualizacao.instalando, "parou");
                assert!(app.atualizacao.esperando_o_balcao, "e volta a esperar");
                assert!(
                    !matches!(app.atualizacao.aviso, Some(Aviso::Falhou(_))),
                    "interromper não é falhar"
                );
            })
            .unwrap();

        // Trabalhando, não recomeça; parado de novo, recomeça.
        vigiar(cx, &janela);
        assert_eq!(compilacoes(), 1);
        parar_o_balcao(cx, &janela);
        assert_eq!(compilacoes(), 2, "recomeça com o balcão parado");
    }

    /// 🧑‍💼 A compilação pedida no botão é escolha do operador: o trabalho
    /// voltar não a interrompe.
    #[gpui_kit::test]
    fn a_compilacao_pedida_no_botao_nao_se_interrompe(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) =
            portas_com_versao_do_main(true, vec![Aviso::Progresso("compilando".into())]);
        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        deixar_o_relogio_andar(cx);
        janela
            .update(cx, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::Instalar, cx);
                app.marcar_atividade(cx);
            })
            .unwrap();
        vigiar(cx, &janela);
        assert_eq!(atualizador.compilacoes.lock().unwrap().len(), 1);
        assert_eq!(*atualizador.interrupcoes.lock().unwrap(), 0);
        janela
            .update(cx, |app, _window, _cx| assert!(app.atualizacao.instalando))
            .unwrap();
    }

    /// Sem o "automático" (falhou há pouco, ou há outro instalador rodando),
    /// a versão aparece e espera o clique — sem compilar sozinha.
    #[gpui_kit::test]
    fn sem_o_automatico_a_compilacao_espera_o_clique(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) =
            portas_com_versao_do_main(false, vec![Aviso::Instalada("0.1.13".into())]);
        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        deixar_o_relogio_andar(cx);
        assert!(atualizador.compilacoes.lock().unwrap().is_empty());
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Atualização importante: versão 0.1.13 — Chatbot e Agendamentos")
                );
                app.atender(PedidoDeAtualizacao::Instalar, cx);
            })
            .unwrap();
        deixar_o_relogio_andar(cx);
        assert_eq!(
            atualizador.compilacoes.lock().unwrap().len(),
            1,
            "o clique compila"
        );
    }

    /// Clicar "Atualizar" pede a instalação **e** muda a frase na hora — sem
    /// isso um download de 60 MB deixa a tela parada e o gesto seguinte é
    /// clicar de novo.
    #[gpui_kit::test]
    fn atualizar_instala_e_avisa_que_esta_baixando(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) = portas_com_versao("0.2.0");
        // A mentira responde na hora; para ver o estado "baixando" o desfecho
        // fica em silêncio.
        *atualizador.desfecho.lock().expect("o desfecho") = None;

        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::Instalar, cx);
                assert_eq!(
                    *atualizador.instalacoes.lock().expect("as instalações"),
                    1,
                    "o clique chega até a porta"
                );
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Baixando a versão 0.2.0…")
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// A falha da instalação aparece — houve um clique esperando resposta.
    #[gpui_kit::test]
    fn a_falha_da_instalacao_chega_a_faixa(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let (portas, atualizador) = portas_com_versao("0.2.0");
        *atualizador.desfecho.lock().expect("o desfecho") =
            Some(Aviso::Falhou("assinatura inválida".into()));

        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas, window, cx)
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                app.atender(PedidoDeAtualizacao::Instalar, cx);
            })
            .expect("a janela deve estar aberta");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(
                    app.atualizacao.texto().as_deref(),
                    Some("Não consegui atualizar: assinatura inválida"),
                    "a assinatura que não bate é o que impede um pacote trocado \
                     de ser instalado — e o operador precisa ver isso"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// ⚠️ **Um app sem versão nova não mostra faixa nenhuma.** Silêncio é a
    /// resposta normal, e é o que quase toda abertura devolve.
    #[gpui_kit::test]
    fn sem_versao_nova_nao_ha_faixa(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window(|window, cx| {
            Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(app.atualizacao.texto(), None);
            })
            .expect("a janela deve estar aberta");
    }

    #[gpui_kit::test]
    fn a_porta_vem_antes_de_tudo(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        // `novo`, e não `ja_dentro`: este é o teste da porta.
        let janela = cx.add_window(|window, cx| {
            Aplicativo::novo(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, _window, cx| {
                assert!(!app.entrou(), "o app abre na porta");
                assert_eq!(app.sessao(), None);

                app.na_biblioteca(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.na_biblioteca(cx, |tela, cx| tela.dar_nota(3, cx));
                assert_eq!(
                    app.biblioteca.read(cx).fotos_visiveis()[0].rating,
                    3,
                    "o método continua funcionando — quem não chega até ele é a tecla"
                );

                // Entrar na conta é o único jeito de abrir o app.
                app.entrar_na_conta(sessao_de_teste(), cx);
                assert!(app.entrou());
                assert!(app.sessao().is_some(), "passar da porta é ter conta");
                // 🚨 E entrar **não** é poder trabalhar: falta escolher o ensaio.
                assert!(!app.pode_trabalhar(), "logado e sem ensaio: só a lista");
            })
            .expect("a janela deve estar aberta");
    }

    /// 💛 As favoritas moram no perfil da API (dono, 2026-10-02): entrar na
    /// conta as busca e a coluna da Revelação passa a mostrá-las; o coração
    /// manda a lista inteira de volta, na ordem do topo.
    #[gpui_kit::test]
    fn as_favoritas_vem_do_perfil_e_o_coracao_grava_nele(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let publicador = Arc::new(PublicadorDeMentira::default());
        publicador.responder_json(
            "favoritas-lidas",
            Ok(serde_json::json!({ "chaves": ["sistema:recordarfotos-pb", "sistema:sepia"] })),
        );
        publicador.responder_json(
            "favoritas-gravadas",
            Ok(serde_json::json!({
                "chaves": ["sistema:recordarfotos-pb", "sistema:sepia", "sistema:pb-classico"]
            })),
        );
        let janela = cx.add_window({
            let publicador = publicador.clone();
            |window, cx| {
                Aplicativo::novo(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                app.colher_favoritas(cx);
                assert_eq!(
                    app.revelacao.read(cx).favoritas(),
                    ["sistema:recordarfotos-pb", "sistema:sepia"],
                    "a lista do perfil, na ordem dele"
                );
                app.revelacao.update(cx, |tela, cx| {
                    tela.alternar_favorita("sistema:pb-classico", cx)
                });
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        let gravacoes: Vec<_> = publicador
            .pedidos_json()
            .into_iter()
            .filter(|p| p.rotulo == "favoritas-gravadas")
            .collect();
        assert_eq!(gravacoes.len(), 1, "um coração, um PUT");
        assert_eq!(gravacoes[0].metodo, "PUT");
        assert_eq!(gravacoes[0].caminho, "/revelacao/favoritas");
        assert_eq!(
            gravacoes[0].corpo,
            Some(serde_json::json!({
                "chaves": ["sistema:recordarfotos-pb", "sistema:sepia", "sistema:pb-classico"]
            })),
            "a lista inteira, com a nova no fim"
        );
    }

    /// 🔑 Entrar na porta desce a sessão para o pós-venda — ninguém entra duas
    /// vezes na mesma conta na mesma abertura.
    #[gpui_kit::test]
    fn entrar_na_porta_desce_a_sessao_para_o_pos_venda(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let publicador = Arc::new(PublicadorDeMentira {
            produtos: vec![domain::services::pos_venda::Produto {
                id: "p1".into(),
                nome: "Foto avulsa".into(),
                preco: "29.90".into(),
                inativo: false,
            }],
            ..Default::default()
        });
        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            |window, cx| {
                Aplicativo::novo(
                    acervo_da_sessao("g7"),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                // Entrar leva à lista de sessões; a triagem acontece na grade.
                app.voltar_para_biblioteca(_window, cx);
                assert!(app.entrou());
                assert_eq!(app.sessao().map(|s| s.access_token.as_str()), Some("tok"));

                // E a sessão da sessão fotográfica já nasce com ela: nenhuma
                // das telas volta a pedir a conta.
                assert!(app.detalhe.read(cx).tem_sessao());
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A resposta que demora não pode chegar depois de a colheita desistir.**
    ///
    /// Pedir o link liga a colheita — o laço que drena o canal a cada 100 ms —,
    /// e a condição de continuar acordado era
    /// `carregando || enviando || baixando || avisando`: uma lista de estados
    /// ao lado, que esquecia justamente o link. No primeiro giro, 100 ms depois,
    /// a resposta do Fly ainda não voltou; o laço morria, e o `Recado::Link`
    /// chegava a um canal que ninguém mais drenava. O botão do passo 7 não
    /// copiava nada e não dizia nada.
    ///
    /// Nenhum teste via porque o `PublicadorDeMentira` responde no mesmo
    /// instante — o recado já estava no canal antes do primeiro `colher` — e
    /// porque os testes chamavam `colher` à mão. Este **não chama**, de
    /// propósito: é a colheita sozinha que estava quebrada.
    #[gpui_kit::test]
    fn a_resposta_que_demora_ainda_chega_a_tela(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let publicador = Arc::new(PublicadorDeMentira {
            // A galeria precisa existir: `entrar` a abre, e a sessão que não
            // existe responde `Falhou` — que encerra a espera do link junto.
            galerias: std::sync::Mutex::new(vec![galeria_do_painel("g7")]),
            // A rede do estúdio até o Fly leva centenas de milissegundos.
            demorada: true,
            ..Default::default()
        });
        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            |window, cx| {
                Aplicativo::novo(
                    acervo_da_sessao("g7"),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                app.detalhe.update(cx, |tela, cx| {
                    tela.entrar("g7".into(), cx);
                    tela.pedir_o_link(cx);
                });
            })
            .expect("a janela deve estar aberta");

        // O tempo passa e a resposta não chegou: a colheita tem de continuar de pé.
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
        janela
            .update(cx, |app, _window, cx| {
                assert!(
                    app.detalhe.read(cx).link().is_none(),
                    "a rede ainda não respondeu"
                );
            })
            .expect("a janela deve estar aberta");

        publicador.responder();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(
                    app.detalhe.read(cx).link().map(|l| l.url.as_str()),
                    Some("https://recordarfotos.com.br/entrar?t=g7"),
                    "o link que demorou tem de chegar à tela sozinho"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 📸 **O ensaio inteiro sobe, e a nota não move arquivo nenhum** — C20 e
    /// C22 do contrato da foto.
    ///
    /// # 🔄 Este teste afirmava o contrário, e foi reescrito
    ///
    /// Ele se chamava `classificar_sobe_e_zerar_tira_do_site` e prendia a
    /// **travessia do zero**: sair do zero subia a foto, voltar a ele a tirava
    /// do storage. Era a regra de 2026-09-05, revogada pelo dono em 2026-09-20 —
    /// e a parte destrutiva dela (zerar apaga da nuvem) é a janela em que duas
    /// fotos se perderam caladas na web.
    ///
    /// O que sobrou para prender: **entrar na sessão sobe as fotos dela**, sem
    /// nota nenhuma; classificar depois **não sobe de novo**; e zerar a nota
    /// **não tira nada** do site.
    #[gpui_kit::test]
    fn o_ensaio_sobe_sozinho_e_a_nota_nao_move_arquivo(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let publicador = Arc::new(PublicadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            |window, cx| {
                Aplicativo::novo(
                    acervo_da_sessao("g7"),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                // Entrar leva à lista de sessões; a triagem acontece na grade.
                app.voltar_para_biblioteca(_window, cx);
                // A sessão escolhida é para onde as fotos vão.
                app.sessoes
                    .update(cx, |tela, cx| tela.abrir("g7".into(), cx));
            })
            .expect("a janela deve estar aberta");
        // 🔑 O evento da escolha só chega ao assinante quando o `update` fecha:
        // é aqui que a raiz entra na sessão.
        cx.run_until_parked();

        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(app.tela(), Tela::Sessao, "escolher a sessão entra nela");
                // A triagem deste teste é a do catálogo local — a grade dele é a
                // Biblioteca.
                app.tela = Tela::Biblioteca;

                app.na_biblioteca(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.na_biblioteca(cx, |tela, cx| tela.dar_nota(4, cx));
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        // 🚨 **As duas subiram ao entrar na sessão**, antes de qualquer nota:
        // é o "em segundo plano, durante a classificação" do dono (C20).
        let subidas = publicador.subidas();
        assert_eq!(subidas.len(), 2, "o ensaio inteiro sobe: {subidas:?}");
        assert_eq!(subidas[0].0, "g7", "para a sessão aberta");

        janela
            .update(cx, |app, _window, cx| {
                // De 4 para 5, e de 5 para 0: curadoria, e nada mais.
                app.na_biblioteca(cx, |tela, cx| tela.dar_nota(5, cx));
                app.na_biblioteca(cx, |tela, cx| tela.dar_nota(0, cx));
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        assert_eq!(
            publicador.subidas().len(),
            2,
            "classificar não sobe de novo — a foto já está lá"
        );
        assert!(
            publicador.tiradas().is_empty(),
            "🚨 zerar a nota não tira nada do site (C22)"
        );
    }

    /// Relê o catálogo e espera a resposta chegar — a releitura é uma tarefa
    /// com relógio, e `run_until_parked` sozinho não a faz andar.
    fn releitura(cx: &mut TestAppContext, janela: &gpui_kit::WindowHandle<Aplicativo>) {
        janela
            .update(cx, |app, _window, cx| app.reler_o_acervo(cx))
            .expect("a janela deve estar aberta");
        for _ in 0..10 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(150));
            cx.run_until_parked();
        }
    }

    /// ❌ **A rejeitada não sobe; e a nota dada enquanto a foto subia alcança
    /// o site.**
    ///
    /// Duas cláusulas num cenário só, porque é uma sequência de balcão:
    ///
    /// - **C21** — a foto com a bandeira de rejeitada fica fora da fila. Não
    ///   basta marcá-la: o ensaio sobe sozinho, e o que não for segurado aqui
    ///   chega ao cliente.
    /// - **C22 + a corrida** — entre a foto entrar na esteira e a linha dela
    ///   existir no site passam segundos, e o operador classifica dentro deles.
    ///   A nota vai para o catálogo, a subida já levou o que tinha (nada), e sem
    ///   a conciliação ela se perderia calada.
    /// ⏱️ **Quanto uma releitura custa na thread que desenha**, com um
    /// catálogo grande e uma sessão aberta. Não é afirmação — é régua:
    ///
    /// ```bash
    /// cargo test --profile carga -p ui-gpui --lib medir_a_releitura -- --ignored --nocapture
    /// ```
    #[gpui_kit::test]
    #[ignore = "medição: rodar em --release, à mão"]
    fn medir_a_releitura_com_o_catalogo_grande(cx: &mut TestAppContext) {
        const CATALOGO: usize = 20_000;
        const DA_SESSAO: usize = 500;
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let fotos: Vec<PhotoViewModel> = (0..CATALOGO)
            .map(|i| {
                let mut f = foto(&format!("DSC_{i:05}.NEF"));
                f.id = format!("id-{i:05}");
                if i < DA_SESSAO {
                    f.sessao_id = Some("g7".into());
                }
                f
            })
            .collect();
        let catalogo = Arc::new(AcervoDeMentira::default());
        *catalogo.fotos.lock().expect("as fotos") = fotos.clone();
        let janela = cx.add_window({
            let catalogo = catalogo.clone();
            |window, cx| {
                Aplicativo::novo(
                    fotos,
                    previews,
                    Vec::new(),
                    Portas {
                        acervo: catalogo,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });
        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                app.entrar_na_sessao("g7".into(), cx);
            })
            .expect("a janela deve estar aberta");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(5));
        cx.run_until_parked();

        let mut tempos = Vec::new();
        for _ in 0..10 {
            janela
                .update(cx, |app, _window, cx| app.reler_o_acervo(cx))
                .expect("a janela deve estar aberta");
            let inicio = std::time::Instant::now();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(150));
            cx.run_until_parked();
            tempos.push(inicio.elapsed());
        }
        tempos.sort();
        println!(
            "⏱️ releitura, {CATALOGO} no catálogo e {DA_SESSAO} na sessão: mediana {:?}, pior {:?}",
            tempos[tempos.len() / 2],
            tempos[tempos.len() - 1]
        );
    }

    /// 🚨 **Uma leitura do catálogo no ar por vez** (dono, 25/set/2026).
    ///
    /// A cópia em segundo plano pede uma releitura a cada troca do catálogo,
    /// e cada uma era uma varredura inteira que, ao voltar, refazia as duas
    /// grades na thread que desenha — em fila, uma atrás da outra, com a
    /// tecla do operador esperando atrás delas. Agora a rajada vira a leitura
    /// que já está no ar mais **uma**, quando ela voltar.
    #[gpui_kit::test]
    fn a_rajada_de_releituras_vira_uma_no_ar_e_uma_depois(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let catalogo = Arc::new(AcervoDeMentira::default());
        *catalogo.fotos.lock().expect("as fotos") = acervo();

        let janela = cx.add_window({
            let catalogo = catalogo.clone();
            |window, cx| {
                Aplicativo::novo(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        acervo: catalogo,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(5));
        cx.run_until_parked();
        let antes = *catalogo.pedidos.lock().expect("os pedidos");

        janela
            .update(cx, |app, _window, cx| {
                for _ in 0..5 {
                    app.reler_o_acervo(cx);
                }
            })
            .expect("a janela deve estar aberta");
        assert_eq!(
            *catalogo.pedidos.lock().expect("os pedidos") - antes,
            1,
            "cinco pedidos seguidos viraram cinco varreduras do catálogo"
        );

        cx.executor()
            .advance_clock(std::time::Duration::from_secs(5));
        cx.run_until_parked();
        assert_eq!(
            *catalogo.pedidos.lock().expect("os pedidos") - antes,
            2,
            "os pedidos do meio saem juntos, numa leitura só, quando a do ar volta"
        );
        janela
            .update(cx, |app, _window, _cx| {
                assert!(!app.relendo, "e a próxima leitura fica livre");
            })
            .expect("a janela deve estar aberta");
    }

    #[gpui_kit::test]
    fn a_rejeitada_fica_e_a_nota_da_corrida_alcanca_o_site(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let publicador = Arc::new(PublicadorDeMentira::default());
        let acervo = Arc::new(AcervoDeMentira::default());
        // Duas do ensaio: a segunda já vem rejeitada pela triagem.
        {
            let mut fotos = acervo.fotos.lock().expect("as fotos");
            *fotos = acervo_da_sessao("g7");
            fotos[1].flag = Some(crate::biblioteca::marcacao::REJEITADA_NO_CATALOGO);
        }
        let iniciais = acervo.fotos.lock().expect("as fotos").clone();

        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            let acervo = acervo.clone();
            |window, cx| {
                Aplicativo::novo(
                    iniciais,
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        acervo,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                app.entrar_na_sessao("g7".into(), cx);
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();

        let subidas = publicador.subidas();
        assert_eq!(subidas.len(), 1, "a rejeitada fica: {subidas:?}");
        assert_eq!(
            subidas[0].1, "id-DSC_001.NEF",
            "subiu só a que não foi rejeitada"
        );
        assert!(
            publicador.tiradas().is_empty(),
            "🚨 rejeitar não apaga nada de lugar nenhum"
        );

        // ⏱️ A corrida: o operador dá ★★★★ enquanto a foto sobe, e a linha do
        // site nasce depois — com a nota que a subida não levou.
        {
            let mut fotos = acervo.fotos.lock().expect("as fotos");
            fotos[0].rating = 4;
            fotos[0].pos_venda_foto_id = Some("remota-1".into());
        }
        releitura(cx, &janela);

        let negociadas = publicador.negociadas();
        assert_eq!(
            negociadas.len(),
            1,
            "a nota alcançou o site: {negociadas:?}"
        );
        assert_eq!(negociadas[0].0, "remota-1");
        assert_eq!(negociadas[0].1.nota, Some(Some(4)));
        assert_eq!(
            negociadas[0].1.rejeitada, None,
            "e só a nota: a rejeição não mudou"
        );

        // 🔁 E a conciliação é **uma vez**: releituras seguintes não repetem o
        // pedido, nem sobrescrevem o que o site souber depois.
        releitura(cx, &janela);
        assert_eq!(publicador.negociadas().len(), 1, "conciliou uma vez só");
        assert_eq!(publicador.subidas().len(), 1, "e nada subiu duas vezes");
    }

    /// 🗂️ Trocar de guia estaciona a fila do "Salvar" da sessão de trás, e
    /// voltar a ela a devolve — sem vazar para a sessão do outro cliente.
    #[gpui_kit::test]
    fn trocar_de_guia_estaciona_a_fila_do_salvar_e_fechar_leva_a_vizinha(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::novo(Vec::new(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                app.entrar_na_sessao("g1".into(), cx);
                app.enfileirar_para_subir("f1".into(), Ajustes::default(), CropSettings::default());

                // Abrir outra sessão abre outra guia, e a fila de g1 não vem junto.
                app.entrar_na_sessao("g2".into(), cx);
                assert_eq!(app.guias_para_teste(), ["g1", "g2"]);
                assert!(
                    app.a_subir_para_teste().is_empty(),
                    "a fila de g1 vazou para g2"
                );

                // Voltar a g1 devolve a fila; entrar de novo não duplica a guia.
                app.entrar_na_sessao("g1".into(), cx);
                assert_eq!(app.guias_para_teste(), ["g1", "g2"]);
                assert_eq!(app.a_subir_para_teste(), ["f1"]);

                // A lista de sessões não fecha as guias: g1 volta com a fila.
                app.ir_para(Tela::Sessoes, window, cx);
                assert_eq!(app.guias_para_teste(), ["g1", "g2"]);
                app.ir_para_a_guia("g1".into(), window, cx);
                assert_eq!(app.a_subir_para_teste(), ["f1"]);

                // Fechar a da frente leva à vizinha da direita; a fila some junto.
                app.fechar_guia("g1".into(), window, cx);
                assert_eq!(app.sessao_aberta_para_teste(), Some("g2"));
                assert_eq!(app.guias_para_teste(), ["g2"]);
                assert!(app.a_subir_para_teste().is_empty());

                // Fechar a última volta à lista de sessões.
                app.fechar_guia("g2".into(), window, cx);
                assert_eq!(app.sessao_aberta_para_teste(), None);
                assert_eq!(app.tela, Tela::Sessoes);
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **Sem sessão aberta nada sobe — e a foto não se perde por isso.**
    ///
    /// # 🔄 O aviso saiu junto com a regra que o exigia
    ///
    /// Este teste se chamava `classificar_sem_sessao_aberta_avisa_em_vez_de_sumir`
    /// e cobrava a frase *"N foto(s) classificada(s) e nenhuma sessão aberta"*:
    /// a nota era a porta da nuvem, e classificar fora de uma sessão era um
    /// gesto que não tinha onde acontecer. Com C20 a subida é do **ensaio**, e
    /// não da nota: classificar fora de uma sessão é só marcar a foto, e entrar
    /// na sessão sobe o que estava esperando.
    #[gpui_kit::test]
    fn sem_sessao_aberta_a_nota_so_marca_e_entrar_na_sessao_sobe(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let publicador = Arc::new(PublicadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            |window, cx| {
                Aplicativo::novo(
                    acervo_da_sessao("g7"),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_conta(sessao_de_teste(), cx);
                // Entrar leva à lista de sessões; a triagem acontece na grade.
                app.voltar_para_biblioteca(_window, cx);
                app.na_biblioteca(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.na_biblioteca(cx, |tela, cx| tela.dar_nota(3, cx));
            })
            .expect("a janela deve estar aberta");
        // 🔑 O evento só chega ao assinante quando os efeitos são drenados — é
        // por isso que a leitura do aviso vem depois, e não no mesmo `update`.
        cx.run_until_parked();

        assert!(
            publicador.subidas().is_empty(),
            "sem sessão aberta não há para onde subir"
        );

        // 🔑 **E o trabalho não se perdeu**: entrar na sessão manda as duas,
        // com a nota que a triagem deixou gravada.
        janela
            .update(cx, |app, _window, cx| {
                app.entrar_na_sessao("g7".into(), cx);
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        assert_eq!(
            publicador.subidas().len(),
            2,
            "entrar na sessão sobe o ensaio que estava esperando"
        );
        assert_eq!(
            publicador.notas_pedidas(),
            vec![Some(3), None],
            "a classificada sobe com a nota; a outra, sem nota nenhuma"
        );
    }

    #[gpui_kit::test]
    fn exportar_manda_a_selecao_para_a_pasta_escolhida(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let exportador = Arc::new(ExportadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let exportador = exportador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        exportador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.exportar(cx);
                assert!(app.exportando());
                app.exportacao.update(cx, |tela, _cx| {
                    assert_eq!(
                        tela.quantas(),
                        2,
                        "sem seleção múltipla, exporta o que a grade está mostrando"
                    );
                    // 🔄 Sem pasta escolhida o destino é a Downloads, **à vista**
                    // no "Salvar em" — como o "Baixar" do site (03/10/2026).
                    assert_eq!(
                        tela.pasta(),
                        Some(&crate::exportacao::preferencias::pasta_dos_downloads())
                    );
                });
            })
            .expect("a janela deve estar aberta");

        let pasta = tempfile::tempdir().expect("pasta de saída");
        janela
            .update(cx, |app, _window, cx| {
                app.exportacao.update(cx, |tela, cx| {
                    tela.escolher_pasta_para_teste(pasta.path().to_path_buf(), cx);
                    tela.exportar(cx);
                    tela.colher(cx);
                });
            })
            .expect("a janela deve estar aberta");

        let pedidos = exportador.pedidos();
        assert_eq!(pedidos.len(), 1, "um lote, e não um pedido por foto");
        let saidas = &pedidos[0];
        assert_eq!(saidas.len(), 2);
        assert_eq!(
            saidas[0].destino,
            pasta.path().join("DSC_001.jpg"),
            "o nome vem da origem, com a extensão do formato de saída"
        );
        assert_eq!(saidas[1].destino, pasta.path().join("retrato.jpg"));

        janela
            .update(cx, |app, _window, cx| {
                app.exportacao.update(cx, |tela, cx| {
                    tela.colher(cx);
                    let p = tela.progresso().expect("o lote começou");
                    assert!(p.terminou);
                    assert_eq!((p.feitas, p.falhas), (2, 0));
                    assert_eq!(tela.resumo(), "2 fotos exportadas");
                });
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **O Exportar da sessão abre a mesma exportação que o da barra abria.**
    ///
    /// O botão desceu da barra do app para o lado do "Importar"
    /// (8/set/2026), e com isso deixou de chamar `exportar` direto: agora ele
    /// emite um pedido, e é a raiz que atende. Uma ligação a mais para se
    /// perder, e um botão que não faz nada é indistinguível de um clique
    /// perdido — por isso o pedido tem teste, e não só o método.
    #[gpui_kit::test]
    fn o_exportar_da_sessao_abre_a_exportacao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                assert!(!app.exportando(), "a exportação começa fechada");
                // 🚨 A Biblioteca não tem nada marcado; a sessão marcou uma. Até
                // 09/out/2026 iam as duas — "Exportar 31 fotos" com 5 marcadas.
                let uma = app.biblioteca.read(cx).fotos_visiveis()[1].id.clone();
                app.atender_a_sessao(&DetalhePedido::Exportar(vec![uma]), window, cx);
                assert!(
                    app.exportando(),
                    "o pedido da sessão não abriu a exportação"
                );
                app.exportacao.update(cx, |tela, _cx| {
                    assert_eq!(
                        tela.quantas(),
                        1,
                        "a exportação levou outra coisa que não as marcadas da sessão"
                    );
                });
            })
            .expect("a janela deve estar aberta");
    }

    /// 💬 "Enviar por WhatsApp…" (o menu do botão direito das fotos) abre a
    /// **mesma** exportação, já no destino WhatsApp; o "Exportar" continua
    /// abrindo na pasta, mesmo logo depois.
    #[gpui_kit::test]
    fn o_enviar_por_whatsapp_abre_a_exportacao_no_destino(cx: &mut TestAppContext) {
        use crate::exportacao::tela::Destino;
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                let uma = app.biblioteca.read(cx).fotos_visiveis()[1].id.clone();
                app.atender_a_sessao(
                    &DetalhePedido::EnviarPorWhatsApp(vec![uma.clone()]),
                    window,
                    cx,
                );
                assert!(app.exportando(), "o pedido não abriu a exportação");
                app.exportacao.update(cx, |tela, _cx| {
                    assert_eq!(tela.quantas(), 1);
                    assert_eq!(tela.destino(), Destino::WhatsApp);
                });

                app.atender_a_sessao(&DetalhePedido::Exportar(vec![uma]), window, cx);
                app.exportacao.update(cx, |tela, _cx| {
                    assert_eq!(
                        tela.destino(),
                        Destino::Pasta,
                        "o Exportar abre sempre na pasta"
                    );
                });
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **Colar revelação não pode apagar o enquadramento das fotos coladas.**
    ///
    /// `SavePhotoEditsUseCase` recebe os oito campos de corte e a entidade faz
    /// atribuição direta, **sem mesclar**: gravar sem reenviá-los apaga o corte.
    /// Colar em 40 fotos apagaria o enquadramento de 40 — sem erro, sem aviso e
    /// sem desfazer, no gesto que existe justamente para poupar trabalho.
    ///
    /// 🔑 **E cada foto conserva o SEU corte, não o da origem** — o que o
    /// Lightroom faz, porque cor se repete numa sessão e composição não.
    ///
    /// ⚠️ **Esse segundo caso não é garantido por este teste, e sim pelo tipo**:
    /// a área de transferência é `Option<Ajustes>`, e `Ajustes` não tem os oito
    /// campos de corte. Não há como colar o enquadramento da origem porque não
    /// há onde guardá-lo. Tentei quebrar de propósito para conferir e a quebra
    /// não passou de um no-op — o que é a resposta certa: uma garantia que o
    /// tipo dá não precisa de teste, precisa de estar escrita.
    ///
    /// O que este teste cobre é o caso que **é** alcançável: o corte do destino
    /// ser esquecido na gravação.
    #[gpui_kit::test]
    fn colar_revelacao_preserva_o_corte_de_cada_foto(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let gravador = Arc::new(GravadorDeMentira::default());

        let mut origem = foto("DSC_001.NEF");
        origem.edit_exposure = Some(1.5);
        origem.edit_crop_x = Some(0.1);
        origem.edit_crop_width = Some(0.5);
        let mut destino = foto("retrato.jpg");
        destino.edit_crop_x = Some(0.4);
        destino.edit_crop_width = Some(0.2);

        let janela = cx.add_window({
            let previews = previews.clone();
            let gravador = gravador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    vec![origem, destino],
                    previews,
                    Vec::new(),
                    Portas {
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.copiar_revelacao(cx);
                assert!(app.tem_revelacao_copiada());

                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.colar_revelacao(cx);
            })
            .expect("a janela deve estar aberta");

        let gravado = gravador.gravado();
        assert_eq!(gravado.len(), 1, "uma gravação, na foto de destino");
        let (id, ajustes, corte) = &gravado[0];

        assert_eq!(id, "id-retrato.jpg");
        assert_eq!(
            ajustes.exposure, 1.5,
            "a exposição da origem tinha de ser colada"
        );
        assert_eq!(
            (corte.x, corte.largura),
            (Some(0.4), Some(0.2)),
            "a foto de destino perdeu o próprio enquadramento — ou recebeu o da origem"
        );
    }

    /// 🔑 **Colar vale para a seleção inteira** — é o que torna 800 fotos
    /// viáveis. Uma gravação por foto, e não uma só na principal.
    #[gpui_kit::test]
    fn colar_revelacao_vale_para_a_selecao_inteira(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let gravador = Arc::new(GravadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let gravador = gravador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.copiar_revelacao(cx);

                // ⚠️ `selecionar` já põe a foto na seleção múltipla, então aqui
                // basta acrescentar a segunda — alternar a primeira a tiraria.
                app.biblioteca
                    .update(cx, |tela, cx| tela.alternar_uma(1, cx));
                app.colar_revelacao(cx);
            })
            .expect("a janela deve estar aberta");

        assert_eq!(
            gravador.gravado().len(),
            2,
            "colar tinha de gravar nas duas selecionadas"
        );
    }

    /// 🔑 **Sincronizar grava a revelação nas marcadas, respeita as flags e
    /// preserva o corte de cada uma** — o "Sincronizar" do site. E a tira já
    /// sabe: a seta seguinte abre a sincronizada com os sliders novos.
    #[gpui_kit::test]
    fn sincronizar_grava_nas_marcadas_e_preserva_o_corte(cx: &mut TestAppContext) {
        use crate::revelacao::sincronizacao::Escolha;
        use domain::entities::preset::PresetAdjustments;

        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let gravador = Arc::new(GravadorDeMentira::default());
        let mut destino = foto("retrato.jpg");
        destino.edit_crop_x = Some(0.4);
        destino.edit_sharpen_amount = Some(30.0);

        let janela = cx.add_window({
            let previews = previews.clone();
            let gravador = gravador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    vec![foto("DSC_001.NEF"), destino],
                    previews,
                    Vec::new(),
                    Portas {
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                assert_eq!(app.tela(), Tela::Revelacao);

                let preset = Preset::system(
                    "Clareia e afia",
                    PresetAdjustments::vazia()
                        .com("exposure", 1.5)
                        .com("sharpen_amount", 80.0),
                );
                app.revelacao.update(cx, |tela, cx| {
                    tela.aplicar_preset(&preset, window, cx);
                    tela.marcar_todas(cx);
                    assert_eq!(tela.alvos_da_sincronizacao().len(), 2);
                    tela.definir_escolha_da_sincronizacao(Escolha {
                        detalhe: false,
                        ..Escolha::default()
                    });
                });
                app.sincronizar_revelacao(window, cx);

                let revelacao = app.revelacao.read(cx);
                let outra = revelacao
                    .acervo()
                    .iter()
                    .find(|f| f.id == "id-retrato.jpg")
                    .expect("a outra continua na tira");
                assert_eq!(outra.edit_exposure, Some(1.5), "a tira já sabe");
            })
            .expect("a janela deve estar aberta");

        let gravado = gravador.gravado();
        let (_, ajustes, corte) = gravado
            .iter()
            .rfind(|(id, _, _)| id == "id-retrato.jpg")
            .expect("a marcada foi gravada");
        assert_eq!(ajustes.exposure, 1.5, "Básico viaja");
        assert_eq!(
            ajustes.sharpen_amount, 30.0,
            "Detalhe desmarcado fica o dela"
        );
        assert_eq!(corte.x, Some(0.4), "o corte é o dela, não o da aberta");
    }

    /// 🚨 `Cmd/Ctrl+A` e `Cmd/Ctrl+D` chegam ao **modal da pasta** da nova
    /// sessão. A raiz as liga como ação no contexto `Aplicativo`, e o modal as
    /// conferia no `on_key_down` — que a ação despachada antes nunca deixava
    /// rodar (dono, 2026-09-21).
    #[gpui_kit::test]
    fn no_modal_da_pasta_cmd_a_e_ctrl_a_marcam_as_fotos(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        janela
            .update(cx, |app, window, cx| {
                app.ir_para(Tela::NovaSessao, window, cx);
                app.nova_sessao.update(cx, |nova, cx| {
                    nova.abrir_selecao_para_teste(&["/cartao/a.jpg", "/cartao/b.jpg"], window, cx)
                });
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        visual.run_until_parked();
        for (tecla, esperado) in [("cmd-a", 2), ("cmd-d", 0), ("ctrl-a", 2), ("ctrl-d", 0)] {
            visual.simulate_keystrokes(tecla);
            janela
                .update(cx, |app, _window, cx| {
                    assert_eq!(
                        app.nova_sessao.read(cx).marcadas_da_pasta(cx),
                        esperado,
                        "{tecla} no modal da pasta"
                    );
                })
                .expect("a janela deve estar aberta");
        }
    }

    /// 🚨 `Cmd+A`, `Ctrl+A` e `Cmd+D` chegam à **tira da Revelação** — e não à
    /// grade da Biblioteca por trás dela. Sem isto o lote nunca se forma, o
    /// botão "Sincronizar N" não aparece, e a caixa de flags nunca abre.
    #[gpui_kit::test]
    fn na_revelacao_cmd_a_e_ctrl_a_marcam_a_tira(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                assert_eq!(app.tela(), Tela::Revelacao);
                assert_eq!(app.revelacao.read(cx).marcadas().len(), 1);
            })
            .expect("a janela deve estar aberta");

        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        for (tecla, esperado) in [("cmd-a", 2), ("cmd-d", 1), ("ctrl-a", 2), ("ctrl-d", 1)] {
            visual.simulate_keystrokes(tecla);
            janela
                .update(cx, |app, _window, cx| {
                    assert_eq!(
                        app.revelacao.read(cx).marcadas().len(),
                        esperado,
                        "{tecla} na Revelação"
                    );
                    assert_eq!(
                        app.biblioteca.read(cx).quantas_selecionadas(),
                        1,
                        "{tecla} não mexe na grade por trás"
                    );
                })
                .expect("a janela deve estar aberta");
        }
    }

    /// 🔠 **`Cmd +`/`Cmd −`/`Cmd 0` mudam a letra fora da Revelação** — o
    /// gesto do Zed (dono, 29/09/2026) — e **na Revelação continuam da foto**,
    /// como no Lightroom. A letra entra no `font_size` do tema, que a `Root`
    /// do kit leva ao `rem_size` da janela.
    #[gpui_kit::test]
    fn cmd_mais_e_menos_mudam_a_letra_fora_da_revelacao(cx: &mut TestAppContext) {
        use gpui_kit::component::Theme;
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);
        let base = crate::tema::medidas().letra;

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });
        let mut visual = gpui_kit::VisualTestContext::from_window(janela.into(), cx);
        for (tecla, esperado) in [
            ("cmd-=", base + 1.),
            ("cmd-=", base + 2.),
            ("cmd--", base + 1.),
            ("ctrl-=", base + 2.),
            ("cmd-0", base),
        ] {
            visual.simulate_keystrokes(tecla);
            janela
                .update(cx, |app, _window, cx| {
                    assert_ne!(app.tela(), Tela::Revelacao);
                    assert_eq!(
                        Theme::global(cx).font_size,
                        gpui_kit::px(esperado),
                        "{tecla} fora da Revelação"
                    );
                })
                .expect("a janela deve estar aberta");
        }

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                assert_eq!(app.tela(), Tela::Revelacao);
            })
            .expect("a janela deve estar aberta");
        // O zoom em si não anda aqui (a foto do teste não tem imagem); quem
        // confere a foto aproximando é o roteiro no app real.
        visual.simulate_keystrokes("cmd-=");
        visual.simulate_keystrokes("cmd-=");
        janela
            .update(cx, |_app, _window, cx| {
                assert_eq!(
                    Theme::global(cx).font_size,
                    gpui_kit::px(base),
                    "na Revelação a tecla é da foto, e a letra fica"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **O laço espera uma resposta por foto, e não só a primeira.**
    ///
    /// Num lote, cada foto baixa, revela e sobe — as respostas chegam
    /// espalhadas por segundos. O laço antigo desligava assim que a primeira
    /// chegava, e as outras ficavam no canal sem ninguém para lê-las: a grade
    /// mostrava uma revelada, e o erro das demais não aparecia. Era o "não está
    /// sincronizando" de 7/set/2026.
    /// 🚨 **O ensaio inteiro subia duas vezes.**
    ///
    /// Visto rodando o app com o cartão da D3100 (27/set/2026): cada foto que
    /// terminava de subir com a revelação padrão (Sépia + corte 3:2) voltava para
    /// a fila como revelação, porque o `corte_altura` do catálogo (`f32`) e o
    /// que subiu (`f64`) diferiam em 1 ulp — e a comparação era por texto. O
    /// "Subindo" do canto ficou em 48↔47 o envio inteiro.
    #[gpui_kit::test]
    fn os_parametros_que_subiu_igual_nao_sobe_de_novo(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let mut subida = foto("DSC_2670.JPG");
        subida.pos_venda_foto_id = Some("remota-1".into());
        subida.sessao_id = Some("g1".into());
        subida.edit_saturation = Some(-1.0);
        subida.edit_crop_x = Some(0.0);
        subida.edit_crop_y = Some(0.000_585_8);
        subida.edit_crop_width = Some(1.0);
        subida.edit_crop_height = Some(0.998_828_35);
        // O que a subida mandou: a mesma revelação, com o corte em `f64`.
        let mut que_subiu = crate::pos_venda::porta::ajustes_em_json(
            &persistencia::da_foto(&subida),
            &persistencia::para_crop_settings(&persistencia::corte_da_foto(&subida)),
        );
        que_subiu["corte_altura"] = serde_json::json!(0.99882835149765_f64);
        let fotos = vec![subida.clone()];

        let janela = cx.add_window({
            let previews = previews.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(fotos, previews, Vec::new(), portas(), window, cx)
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.parametros_que_subiram
                    .insert(subida.id.clone(), Some(que_subiu.to_string()));
                app.conciliar_os_parametros_que_subiu(std::slice::from_ref(&subida), cx);
                assert_eq!(
                    app.sincronias_pendentes(),
                    0,
                    "a revelação é a mesma: nada sobe de novo"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **A foto que subiu durante o "Sincronizar" mostrava o efeito antigo.**
    ///
    /// Sincronizada ainda local, a prévia do P&B nasceu sob o id do catálogo;
    /// ao terminar de subir ela passou a ser desenhada como foto do site, que
    /// procura a prévia sob `site:<id>` e caía na galeria em Sépia (visto
    /// rodando o app com o cartão da D3100, 27/set/2026).
    #[gpui_kit::test]
    fn a_previa_local_acompanha_a_foto_que_subiu_com_os_parametros_velhos(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let mut subida = foto("DSC_2677.JPG");
        subida.pos_venda_foto_id = Some("remota-1".into());
        subida.sessao_id = Some("g1".into());
        subida.edit_saturation = Some(-1.0);
        subida.edit_contrast = Some(1.15);
        previews
            .save_thumbnail(
                &persistencia::chave_da_revelada(&subida.id),
                &foto_vermelha(),
            )
            .expect("a prévia do P&B, feita quando ela ainda era local");
        // Subiu com a Sépia de antes do "Sincronizar".
        let mut sepia = subida.clone();
        sepia.edit_contrast = Some(1.08);
        let que_subiu = crate::pos_venda::porta::ajustes_em_json(
            &persistencia::da_foto(&sepia),
            &persistencia::para_crop_settings(&persistencia::corte_da_foto(&sepia)),
        );
        let fotos = vec![subida.clone()];

        let janela = cx.add_window({
            let previews = previews.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(fotos, previews, Vec::new(), portas(), window, cx)
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.parametros_que_subiram
                    .insert(subida.id.clone(), Some(que_subiu.to_string()));
                app.conciliar_os_parametros_que_subiu(std::slice::from_ref(&subida), cx);
                assert_eq!(app.sincronias_pendentes(), 1, "a revelação nova sobe");
                assert!(
                    previews.tem(
                        &persistencia::chave_da_revelada("site:remota-1"),
                        domain::services::PreviewType::Thumbnail
                    ),
                    "a grade da foto do site mostra o P&B até a revelação chegar"
                );
                assert!(app
                    .detalhe
                    .read(cx)
                    .reveladas_avisadas()
                    .contains(&"remota-1".to_string()));
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **Rejeitar uma foto do lote do "Salvar" não é envio recusado.**
    ///
    /// Visto rodando o app com o cartão da D3100 (27/set/2026): "Sincronizar
    /// 48", "Salvar na galeria", e o `X` numa foto enquanto o lote esperava a
    /// vez. A rejeição a tirou do site, a revelação dela bateu três vezes num
    /// 404 e o canto acusou "1 envio recusado". As duas situações: a foto ainda
    /// na fila (sai dela) e a foto já no ar (o 404 dela é o desfecho esperado).
    /// Nos dois casos a conta das respostas fecha — senão o G9 seguraria a
    /// janela para sempre.
    #[gpui_kit::test]
    fn rejeitar_uma_foto_do_lote_nao_vira_recusa_nem_prende_a_conta(cx: &mut TestAppContext) {
        use crate::revelacao::sincronizacao::Escolha;

        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira {
            demorada: true,
            ..Default::default()
        });
        let fotos: Vec<PhotoViewModel> = (1..=4)
            .map(|i| {
                let mut f = foto(&format!("DSC_00{i}.JPG"));
                f.pos_venda_foto_id = Some(format!("remota-{i}"));
                previews
                    .save_preview(&f.id, &foto_vermelha())
                    .expect("gravar preview");
                f
            })
            .collect();

        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    fotos,
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                app.revelacao.update(cx, |tela, cx| {
                    tela.marcar_todas(cx);
                    tela.definir_escolha_da_sincronizacao(Escolha::default());
                });
                app.sincronizar_revelacao(window, cx);
                app.salvar_na_galeria(window, cx);
                assert_eq!(app.sincronias_pendentes(), 4);
                assert_eq!(app.esteira.progresso().no_ar, crate::envios::EM_VOO);

                // A · a 4ª ainda espera a vez, e a rejeição a tira do site.
                app.tiradas_do_site.insert("remota-4".into());
                app.largar_o_que_ia_para("remota-4", cx);
                assert_eq!(
                    app.sincronias_pendentes(),
                    3,
                    "a resposta dela não vem mais"
                );

                // B · a 3ª já estava no ar: o site responde que ela sumiu.
                app.tiradas_do_site.insert("remota-3".into());
                app.largar_o_que_ia_para("remota-3", cx);
                let _ = app.sincronias.0.send(PosVendaRecado::EnvioFalhou {
                    alvo: "remota-3".into(),
                    frase: "o site não encontrou: foto nao encontrada".into(),
                });
                app.colher_sincronia(cx);
                assert_eq!(app.sincronias_pendentes(), 2);
                assert!(
                    app.recusas_para_teste().is_empty(),
                    "rejeitar não é envio recusado: {:?}",
                    app.recusas_para_teste()
                );
            })
            .expect("a janela deve estar aberta");

        publicador.responder_uma_revelacao();
        publicador.responder_uma_revelacao();
        janela
            .update(cx, |app, _window, cx| {
                app.colher_sincronia(cx);
                assert_eq!(app.sincronias_pendentes(), 0, "a conta fechou");
                assert!(app.lote_no_ar.is_none(), "o lote do salvar terminou");
                assert!(app.recusas_para_teste().is_empty());
            })
            .expect("a janela deve estar aberta");
    }

    #[gpui_kit::test]
    fn a_espera_conta_uma_resposta_por_foto_do_lote(cx: &mut TestAppContext) {
        use crate::revelacao::sincronizacao::Escolha;

        let (previews, _dir) = previews_descartaveis();
        // Com prévia no cache, a Revelação não pede pixels à nuvem (o passo 11)
        // — e o contador fica só com o que o lote mandou.
        previews
            .save_preview("id-DSC_001.NEF", &foto_vermelha())
            .expect("gravar preview");
        previews
            .save_preview("id-retrato.jpg", &foto_vermelha())
            .expect("gravar preview");
        cx.update(gpui_kit::init);

        // A rede que **segura** as respostas: é assim que elas chegam uma a uma.
        let publicador = Arc::new(PublicadorDeMentira {
            demorada: true,
            ..Default::default()
        });

        let mut primeira = foto("DSC_001.NEF");
        primeira.pos_venda_foto_id = Some("remota-1".into());
        let mut segunda = foto("retrato.jpg");
        segunda.pos_venda_foto_id = Some("remota-2".into());

        let janela = cx.add_window({
            let previews = previews.clone();
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    vec![primeira, segunda],
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                app.revelar(window, cx);
                app.revelacao.update(cx, |tela, cx| {
                    tela.marcar_todas(cx);
                    tela.definir_escolha_da_sincronizacao(Escolha::default());
                });
                app.sincronizar_revelacao(window, cx);
                // Sincronizar copia a revelação; quem manda ao site é o salvar.
                assert_eq!(app.sincronias_pendentes(), 0, "o sincronizar não sobe nada");
                app.salvar_na_galeria(window, cx);

                assert_eq!(
                    app.sincronias_pendentes(),
                    2,
                    "duas fotos no site, duas respostas a esperar"
                );
            })
            .expect("a janela deve estar aberta");

        // A primeira responde: **o laço não pode desligar aqui**.
        publicador.responder_uma();
        janela
            .update(cx, |app, _window, cx| {
                app.colher_sincronia(cx);
                assert_eq!(app.sincronias_pendentes(), 1, "ainda falta uma");
            })
            .expect("a janela deve estar aberta");

        publicador.responder_uma();
        janela
            .update(cx, |app, _window, cx| {
                app.colher_sincronia(cx);
                assert_eq!(app.sincronias_pendentes(), 0, "agora o lote acabou");
            })
            .expect("a janela deve estar aberta");

        assert_eq!(
            publicador.reveladas().len(),
            2,
            "as duas foram mandadas ao site"
        );
    }

    /// A tira do site aberta na Revelação, com a rede segurando as respostas:
    /// a cópia de trabalho da primeira foto fica no ar.
    fn revelando_do_site_com_rede_lenta(
        cx: &mut TestAppContext,
        publicador: Arc<PublicadorDeMentira>,
    ) -> (gpui_kit::WindowHandle<Aplicativo>, TempDir) {
        use crate::sessoes::detalhe::FotoARevelar;

        let (previews, dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let janela = cx.add_window(move |window, cx| {
            Aplicativo::ja_dentro(
                Vec::new(),
                previews,
                Vec::new(),
                Portas {
                    publicador,
                    ..portas()
                },
                window,
                cx,
            )
        });
        janela
            .update(cx, |app, window, cx| {
                app.atender_a_sessao(
                    &DetalhePedido::FotosDoSite(vec![
                        foto_do_site("remota-1", None),
                        foto_do_site("remota-2", None),
                    ]),
                    window,
                    cx,
                );
                app.atender_a_sessao(
                    &DetalhePedido::Revelar {
                        fotos: ["remota-1", "remota-2"]
                            .map(|id| FotoARevelar {
                                id: id.into(),
                                arquivo: format!("{id}.jpg"),
                                no_disco: false,
                            })
                            .to_vec(),
                        inicial: 0,
                    },
                    window,
                    cx,
                );
                assert_eq!(app.tela(), Tela::Revelacao);
            })
            .expect("a janela deve estar aberta");
        (janela, dir)
    }

    /// 🚨 **Baixar não é enviar** (achado pelo estresse, 17/set/2026).
    ///
    /// A cópia de trabalho do passo 11 entrava na conta dos envios: a bandeja
    /// dizia "Subindo: 1 foto", o canto "1 envio na fila", e fechar a janela a
    /// escondia (G9) só por causa de um download. Aqui o download fica no ar,
    /// um envio de verdade entra junto, e as respostas voltam fora de ordem.
    #[gpui_kit::test]
    fn download_no_ar_nao_conta_como_envio_nem_segura_o_g9(cx: &mut TestAppContext) {
        let publicador = Arc::new(PublicadorDeMentira {
            demorada: true,
            copia_demorada: true,
            ..Default::default()
        });
        let (janela, _dir) = revelando_do_site_com_rede_lenta(cx, publicador.clone());

        janela
            .update(cx, |app, window, cx| {
                assert_eq!(publicador.baixadas(), vec!["remota-1".to_string()]);
                // Dois downloads: a cópia de trabalho e o bruto, que a
                // Revelação pede para medir o lado da foto.
                assert_eq!(app.baixas_pendentes(), 2, "os downloads estão no ar");
                assert_eq!(app.sincronias_pendentes(), 0, "e não é envio");
                let retrato = app.retrato_do_segundo_plano(cx);
                assert_eq!(retrato.subindo, 0, "a bandeja não diz \"Subindo\"");
                assert!(!retrato.ha_envio_pendente(), "fechar agora fecha");
                assert!(
                    app.canto_dos_envios(window, cx).is_none(),
                    "o canto fica vazio"
                );

                // Um envio de verdade entra junto: tirar uma foto do site —
                // o "Apagar" do painel, que é o gesto que sobrou depois de a
                // classificação deixar de tirar foto da nuvem (C22).
                let sessao = app.sessao().cloned().expect("logado");
                app.publicador
                    .tirar_do_site(sessao, "remota-2".into(), app.sincronias.0.clone());
                app.esperar_o_site(PedidoDeFoto::TirarDoSite, 1, cx);
                assert_eq!(app.sincronias_pendentes(), 1, "o envio conta");
                assert_eq!(app.baixas_pendentes(), 2, "os downloads seguem à parte");
                let retrato = app.retrato_do_segundo_plano(cx);
                assert_eq!(retrato.subindo, 1);
                assert!(retrato.ha_envio_pendente());
                assert!(app.canto_dos_envios(window, cx).is_some());
            })
            .expect("a janela deve estar aberta");

        // 🔀 **Fora de ordem**: o envio, pedido depois, responde primeiro — a
        // mentira responde o "tirar do site" na hora, e a cópia segue presa.
        janela
            .update(cx, |app, _window, cx| {
                // Colher os downloads não come a resposta do envio…
                app.colher_as_baixas(cx);
                assert_eq!(app.sincronias_pendentes(), 1);
                assert_eq!(app.baixas_pendentes(), 2);
                app.colher_sincronia(cx);
                assert_eq!(app.sincronias_pendentes(), 0, "o envio respondeu");
                assert_eq!(app.baixas_pendentes(), 2, "os downloads ainda não");
                assert!(!app.retrato_do_segundo_plano(cx).ha_envio_pendente());
            })
            .expect("a janela deve estar aberta");

        // Agora o download: colher a sincronia não o consome.
        publicador.responder();
        janela
            .update(cx, |app, _window, cx| {
                app.colher_sincronia(cx);
                assert_eq!(app.baixas_pendentes(), 2, "não é da conta dos envios");
                assert!(!app.revelacao.read(cx).tem_pixels());
                app.colher_as_baixas(cx);
                assert_eq!(app.baixas_pendentes(), 0);
                assert_eq!(app.sincronias_pendentes(), 0, "e não dá a volta");
            })
            .expect("a janela deve estar aberta");
        // A cópia é decodificada e guardada em segundo plano, e só então vai
        // ao palco — decodificar na thread da interface travava a tela.
        cx.run_until_parked();
        janela
            .update(cx, |app, _window, cx| {
                assert!(
                    app.revelacao.read(cx).tem_pixels(),
                    "a cópia chegou ao palco"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// Um download que falha **não é recusa do site**: não vai para o canto das
    /// recusas (que é dos envios) e não conta como resposta do
    /// "Salvar na galeria" — antes, uma cópia que falhasse no meio do lote
    /// andava o "Salvando k/N" como se fosse uma revelação recusada.
    #[gpui_kit::test]
    fn download_que_falha_nao_vira_recusa_nem_resposta_do_salvar(cx: &mut TestAppContext) {
        let publicador = Arc::new(PublicadorDeMentira {
            copia_demorada: true,
            copia_falha: Some("sem rede para a cópia".into()),
            ..Default::default()
        });
        let (janela, _dir) = revelando_do_site_com_rede_lenta(cx, publicador.clone());

        janela
            .update(cx, |app, _window, _cx| {
                // Um lote de uma foto esperando o site.
                app.lote_no_ar = Some((1, 0, false));
                app.sincronias_pendentes = 1;
            })
            .expect("a janela deve estar aberta");
        publicador.responder();
        janela
            .update(cx, |app, _window, cx| {
                app.colher_sincronia(cx);
                app.colher_as_baixas(cx);
                assert_eq!(app.baixas_pendentes(), 0, "a falha fecha o download");
                assert_eq!(app.sincronias_pendentes(), 1, "o salvar segue esperando");
                assert_eq!(
                    app.lote_no_ar,
                    Some((1, 0, false)),
                    "a falha do download não anda o \"Salvando 0/1\""
                );
                assert!(app.recusas.is_empty(), "e não é recusa do site");
                assert_eq!(app.tela(), Tela::Revelacao);
            })
            .expect("a janela deve estar aberta");
    }

    /// ⚠️ **Colar sem ter copiado não grava nada.**
    ///
    /// Sem esta guarda, `Cmd+Shift+V` numa sessão recém-aberta gravaria o neutro
    /// em cima da revelação de todas as selecionadas — e o gesto que apaga o
    /// trabalho seria vizinho de teclado do que o repete.
    #[gpui_kit::test]
    fn colar_sem_copiar_nao_grava_nada(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let gravador = Arc::new(GravadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let gravador = gravador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        gravador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        janela
            .update(cx, |app, _window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));
                assert!(!app.tem_revelacao_copiada());
                app.colar_revelacao(cx);
            })
            .expect("a janela deve estar aberta");

        assert!(gravador.gravado().is_empty());
    }

    /// As fotos de uma sessão do site: a primeira levada, a segunda à venda.
    fn acervo_do_site() -> Vec<PhotoViewModel> {
        ["a", "b"]
            .iter()
            .enumerate()
            .map(|(i, id)| PhotoViewModel {
                id: format!("{}{id}", persistencia::PREFIXO_DO_SITE),
                name: format!("IMG_{id}.CR3"),
                pos_venda_foto_id: Some(id.to_string()),
                comprada: i == 0,
                ..Default::default()
            })
            .collect()
    }

    /// 💧 **A marca d'água segue a LEVADA, foto a foto** (dono, 09/10/2026).
    ///
    /// Não há logotipo a escolher e não há modo em que a não levada saia limpa:
    /// ela vai como a prévia marcada do site, em JPEG, mesmo com outro formato
    /// escolhido para as levadas.
    #[gpui_kit::test]
    fn a_marca_dagua_segue_a_levada(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let exportador = Arc::new(ExportadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let exportador = exportador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo_do_site(),
                    previews,
                    Vec::new(),
                    Portas {
                        exportador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        let pasta = tempfile::tempdir().expect("pasta de saída");
        janela
            .update(cx, |app, _window, cx| {
                app.exportar(cx);
                app.exportacao.update(cx, |tela, cx| {
                    assert_eq!(tela.modo(), Modo::Arquivos, "o padrão são os arquivos");
                    tela.escolher_pasta_para_teste(pasta.path().to_path_buf(), cx);
                    tela.escolher_formato(domain::value_objects::FormatoDeSaida::Png, cx);
                    tela.exportar(cx);
                });
            })
            .expect("a janela deve estar aberta");

        let lote = &exportador.pedidos()[0];
        let levadas: Vec<bool> = lote
            .iter()
            .map(|s| matches!(s.origem, Origem::Site { levada: true, .. }))
            .collect();
        assert_eq!(levadas, [true, false], "a LEVADA da grade decide a marca");
        assert_eq!(lote[0].destino, pasta.path().join("IMG_a.png"));
        assert_eq!(
            lote[1].destino,
            pasta.path().join("IMG_b.jpg"),
            "a marcada é a prévia do site, em JPEG"
        );
        let opcoes = exportador.opcoes.lock().unwrap().clone().unwrap();
        assert!(opcoes.watermark().is_none(), "não há mais logotipo");
        assert_eq!(opcoes.longest_edge(), None, "a levada vai inteira");
    }

    /// 📖 O fotolivro leva as fotos na ordem, com o link de cada uma para a
    /// galeria do cliente; "só as levadas" deixa a à venda de fora.
    #[gpui_kit::test]
    fn o_fotolivro_leva_as_fotos_e_pode_ser_so_das_levadas(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let exportador = Arc::new(ExportadorDeMentira::default());
        let janela = cx.add_window({
            let previews = previews.clone();
            let exportador = exportador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo_do_site(),
                    previews,
                    Vec::new(),
                    Portas {
                        exportador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        let pasta = tempfile::tempdir().expect("pasta de saída");
        janela
            .update(cx, |app, _window, cx| {
                app.exportar(cx);
                app.exportacao.update(cx, |tela, cx| {
                    tela.definir_livro(crate::exportacao::tela::InfoDoLivro {
                        titulo: "Ensaio da Maria".into(),
                        galeria_id: Some("g1".into()),
                        data_iso: "2026-10-09".into(),
                    });
                    tela.escolher_pasta_para_teste(pasta.path().to_path_buf(), cx);
                    tela.escolher_modo(Modo::Fotolivro, cx);
                    tela.escolher_so_levadas(false, cx);
                    tela.exportar(cx);
                    tela.colher(cx);
                    assert_eq!(
                        tela.arquivo_do_livro(),
                        Some(&pasta.path().join("Ensaio da Maria.pdf"))
                    );
                    tela.escolher_so_levadas(true, cx);
                    tela.exportar(cx);
                    // Deixa o padrão como estava para quem roda depois.
                    tela.escolher_so_levadas(false, cx);
                    tela.escolher_modo(Modo::Arquivos, cx);
                });
            })
            .expect("a janela deve estar aberta");

        let livros = exportador.livros.lock().unwrap();
        let (fotos, capa, destino) = &livros[0];
        assert_eq!(destino, &pasta.path().join("Ensaio da Maria.pdf"));
        assert_eq!(fotos.len(), 2);
        assert!(fotos[0]
            .link
            .as_deref()
            .is_some_and(|l| l.ends_with("/meus-ensaios/g1?foto=a")));
        assert_eq!(capa.lugar_e_data, "9 de outubro de 2026");
        assert!(capa
            .galeria
            .as_deref()
            .is_some_and(|g| g.ends_with("/meus-ensaios/g1")));
        assert!(capa
            .agendar
            .as_deref()
            .is_some_and(|a| a.ends_with("/agendar")));
        // 🔗 A galeria vai junto: é com ela que a porta pede o link assinado.
        assert_eq!(
            exportador.galerias.lock().unwrap()[0].as_deref(),
            Some("g1")
        );
        let (so_dele, _, _) = &livros[1];
        assert_eq!(so_dele.len(), 1, "só as levadas");
        assert!(so_dele[0].levada());
    }

    /// ⚠️ **A falha de uma foto não some, e não interrompe o lote.**
    ///
    /// Parar na 7ª de 400 desperdiça as 393 que sairiam; engolir a falha faz o
    /// rodapé dizer 400 com 399 na pasta. As duas são piores que contar.
    #[gpui_kit::test]
    fn uma_falha_no_meio_aparece_e_o_lote_continua(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let exportador = Arc::new(ExportadorDeMentira::default());
        *exportador.falham.lock().expect("as falhas") = 1;

        let janela = cx.add_window({
            let previews = previews.clone();
            let exportador = exportador.clone();
            |window, cx| {
                Aplicativo::ja_dentro(
                    acervo(),
                    previews,
                    Vec::new(),
                    Portas {
                        exportador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        let pasta = tempfile::tempdir().expect("pasta de saída");
        janela
            .update(cx, |app, _window, cx| {
                app.exportar(cx);
                app.exportacao.update(cx, |tela, cx| {
                    tela.escolher_pasta_para_teste(pasta.path().to_path_buf(), cx);
                    tela.exportar(cx);
                    tela.colher(cx);

                    let p = tela.progresso().expect("o lote começou");
                    assert_eq!(
                        (p.feitas, p.falhas),
                        (1, 1),
                        "a segunda saiu mesmo com a primeira falhando"
                    );
                    assert_eq!(tela.resumo(), "1 foto exportada · 1 falhou");
                });
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 Trocar de foto na grade **não** troca a foto em revelação.
    ///
    /// A seleção é copiada, não compartilhada. Compartilhada, voltar à
    /// Biblioteca e clicar em outra miniatura trocaria calado o que está sendo
    /// editado — e o próximo ajuste cairia na foto errada.
    #[gpui_kit::test]
    fn mudar_a_selecao_depois_nao_troca_o_que_esta_em_revelacao(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);

        let janela = cx.add_window({
            let previews = previews.clone();
            |window, cx| Aplicativo::ja_dentro(acervo(), previews, Vec::new(), portas(), window, cx)
        });

        janela
            .update(cx, |app, window, cx| {
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(1), cx));
                app.revelar(window, cx);

                app.voltar_para_biblioteca(window, cx);
                app.biblioteca
                    .update(cx, |tela, cx| tela.selecionar(Some(0), cx));

                assert_eq!(
                    app.revelacao.read(cx).foto().map(|f| f.name.as_str()),
                    Some("retrato.jpg"),
                    "a Revelação guarda a foto que recebeu, não a que a grade mostra agora"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// 🚨 **Dono, 18/set/2026: *"da forma que ficou eu não tenho a galeria
    /// liberada para ir mostrando as fotos para o cliente e isso deixa a UX
    /// muito ruim"*.**
    ///
    /// Enquanto o lote sobe, cada foto que o site confirma manda a raiz reler a
    /// galeria. A releitura chamava `entrar` — o gesto de **abrir outra
    /// sessão**, que esvazia grade, miniaturas e seleção de propósito para que a
    /// anterior não fique por baixo da nova. O efeito colateral era a galeria
    /// piscando em branco a cada resposta, com a seleção indo embora junto: o
    /// operador não conseguia mostrar as fotos ao cliente durante o envio.
    ///
    /// 🔑 A releitura da **mesma** galeria é `reler`: pede de novo e troca só o
    /// que o site respondeu, traduzindo a seleção por id.
    #[gpui_kit::test]
    fn a_galeria_fica_de_pe_enquanto_o_lote_sobe(cx: &mut TestAppContext) {
        let (previews, _dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        let publicador = Arc::new(PublicadorDeMentira {
            galerias: std::sync::Mutex::new(vec![galeria_do_painel("g1")]),
            fotos_da_sessao: std::sync::Mutex::new(vec![
                foto_do_site("remota-1", None),
                foto_do_site("remota-2", None),
            ]),
            ..Default::default()
        });

        let janela = cx.add_window({
            let publicador = publicador.clone();
            move |window, cx| {
                Aplicativo::ja_dentro(
                    Vec::new(),
                    previews,
                    Vec::new(),
                    Portas {
                        publicador,
                        ..portas()
                    },
                    window,
                    cx,
                )
            }
        });

        // A sessão aberta de verdade, como o clique na lista a abre.
        janela
            .update(cx, |app, _window, cx| {
                let sessao = app.sessao.clone().expect("a conta do site");
                app.detalhe
                    .update(cx, |tela, _cx| tela.definir_sessao(sessao));
                app.entrar_na_sessao("g1".into(), cx);
            })
            .expect("a janela deve estar aberta");
        deixar_a_sessao_colher(cx);

        // O operador está com o cliente: uma foto marcada, a grade cheia.
        janela
            .update(cx, |app, _window, cx| {
                app.detalhe
                    .update(cx, |tela, cx| tela.marcar_ids(&["remota-2".into()], cx));
                assert_eq!(
                    app.detalhe.read(cx).ids_visiveis().len(),
                    2,
                    "a grade abriu com as duas fotos do site"
                );
            })
            .expect("a janela deve estar aberta");

        // E o lote sobe: uma revelação confirmada pelo site.
        janela
            .update(cx, |app, _window, cx| {
                let _ = app.sincronias.0.send(PosVendaRecado::RevelacaoSalva {
                    foto_no_site: "remota-1".into(),
                });
                app.colher_sincronia(cx);
            })
            .expect("a janela deve estar aberta");
        deixar_a_sessao_colher(cx);

        assert!(
            publicador.abertas().len() >= 2,
            "a releitura tem de ter acontecido, senão o teste não afirma nada: {:?}",
            publicador.abertas()
        );
        janela
            .update(cx, |app, _window, cx| {
                let tela = app.detalhe.read(cx);
                assert_eq!(
                    tela.ids_visiveis().len(),
                    2,
                    "a grade continua de pé durante o envio: {:?}",
                    tela.ids_visiveis()
                );
                assert_eq!(
                    tela.marcadas(),
                    vec!["remota-2".to_string()],
                    "e a seleção do operador sobrevive à releitura"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// Deixa a colheita da tela da sessão rodar — ela acorda a cada 100ms, e a
    /// releitura da raiz espera o respiro de 450ms.
    fn deixar_a_sessao_colher(cx: &mut TestAppContext) {
        for _ in 0..12 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(120));
            cx.run_until_parked();
        }
    }

    // ── 🔁 A retomada (`app/retomada.rs`) ─────────────────────────────────

    const CONTA_DA_RETOMADA: &str = "balcao@recordarfotos.com.br";

    /// Uma abertura do app com a conta dentro e a galeria "g1" de três fotos
    /// no site, ainda na lista de sessões — o que o login deixa.
    fn abertura_para_retomar(
        cx: &mut TestAppContext,
        arquivo: &std::path::Path,
        gravador: Arc<GravadorDeMentira>,
    ) -> (gpui_kit::WindowHandle<Aplicativo>, TempDir) {
        let (previews, dir) = previews_descartaveis();
        cx.update(gpui_kit::init);
        cx.update(init);
        let publicador = Arc::new(PublicadorDeMentira {
            galerias: std::sync::Mutex::new(
                ["g1", "g2"]
                    .iter()
                    .map(|id| domain::services::pos_venda::GaleriaDoPainel {
                        id: (*id).into(),
                        titulo: format!("Ensaio {id}"),
                        produto_id: "p1".into(),
                        criada_em_iso: "2026-10-03".into(),
                        ..Default::default()
                    })
                    .collect(),
            ),
            fotos_da_sessao: std::sync::Mutex::new(
                ["remota-1", "remota-2", "remota-3"]
                    .iter()
                    .map(|id| foto_do_site(id, None))
                    .collect(),
            ),
            ..Default::default()
        });
        let arquivo = arquivo.to_path_buf();
        let janela = cx.add_window(move |window, cx| {
            let mut app = Aplicativo::ja_dentro(
                Vec::new(),
                previews,
                Vec::new(),
                Portas {
                    publicador,
                    gravador,
                    ..portas()
                },
                window,
                cx,
            );
            app.sessao_aberta = None;
            app.tela = Tela::Sessoes;
            app.retomada = retomada::Retomada::nova(Some(arquivo), Some(window.window_handle()));
            app.conta = Some(Conta {
                nome: None,
                email: CONTA_DA_RETOMADA.into(),
                papel: None,
                avatar: None,
                acesso: None,
            });
            app.detalhe
                .update(cx, |tela, _cx| tela.definir_sessao(sessao_de_teste()));
            app
        });
        (janela, dir)
    }

    /// O `/auth/me` respondeu, e a janela desenhou: a retomada sai.
    fn retomar(cx: &mut TestAppContext, janela: &gpui_kit::WindowHandle<Aplicativo>) {
        janela
            .update(cx, |app, window, cx| {
                app.decidir_a_retomada(cx);
                app.cuidar_da_retomada(window, cx);
            })
            .expect("a janela deve estar aberta");
        cx.run_until_parked();
        colher_a_galeria(cx, janela);
    }

    fn colher_a_galeria(cx: &mut TestAppContext, janela: &gpui_kit::WindowHandle<Aplicativo>) {
        for _ in 0..10 {
            let _ = janela.update(cx, |app, _window, cx| {
                app.detalhe.update(cx, |tela, cx| tela.colher(cx))
            });
            cx.run_until_parked();
        }
    }

    fn arquivo_da_retomada() -> (TempDir, std::path::PathBuf) {
        let dir = TempDir::new().expect("criar diretório temporário");
        let arquivo = dir.path().join("onde-estavamos.json");
        (dir, arquivo)
    }

    fn escrever_onde_estavamos(arquivo: &std::path::Path, json: serde_json::Value) {
        std::fs::write(arquivo, json.to_string()).expect("gravar o arquivo da retomada");
    }

    /// 🔁 O operador revela a 2ª foto do ensaio e fecha o app: a próxima
    /// abertura volta na Revelação, na mesma foto, com a guia à frente.
    #[gpui_kit::test]
    fn fechar_na_revelacao_e_abrir_volta_na_mesma_foto(cx: &mut TestAppContext) {
        let (_pasta, arquivo) = arquivo_da_retomada();
        let gravador = Arc::new(GravadorDeMentira::default());
        let (antes, _dir) = abertura_para_retomar(cx, &arquivo, gravador.clone());
        retomar(cx, &antes);
        antes
            .update(cx, |app, _window, cx| app.entrar_na_sessao("g1".into(), cx))
            .expect("a janela deve estar aberta");
        colher_a_galeria(cx, &antes);
        antes
            .update(cx, |app, window, cx| {
                let pedido = app
                    .detalhe
                    .read(cx)
                    .pedido_de_revelar_para_teste("remota-2")
                    .expect("a foto está na grade");
                app.atender_a_sessao(&pedido, window, cx);
                assert_eq!(app.tela, Tela::Revelacao);
                app.cuidar_da_retomada(window, cx);
                app.preparar_para_sair(retomada::Motivo::Fechou, cx);
            })
            .expect("a janela deve estar aberta");

        let gravado: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&arquivo).expect("o arquivo existe"))
                .expect("JSON");
        assert_eq!(gravado["tela"], "revelacao");
        assert_eq!(gravado["sessao"], "g1");
        assert_eq!(gravado["revelando"]["g1"], "remota-2");
        assert_eq!(gravado["motivo"], "fechou");
        assert_eq!(
            gravador.esperas().len(),
            1,
            "sair espera as gravações no ar"
        );

        let (depois, _dir2) =
            abertura_para_retomar(cx, &arquivo, Arc::new(GravadorDeMentira::default()));
        retomar(cx, &depois);
        depois
            .update(cx, |app, _window, cx| {
                assert_eq!(app.tela, Tela::Revelacao);
                assert_eq!(app.sessao_aberta.as_deref(), Some("g1"));
                let aberta = app.revelacao.read(cx).foto_aberta().cloned();
                assert_eq!(
                    aberta.map(|f| f.id).as_deref(),
                    Some("site:remota-2"),
                    "a Revelação volta na foto em que estava"
                );
                assert_eq!(
                    app.revelacao.read(cx).acervo().len(),
                    3,
                    "com a tira inteira"
                );
            })
            .expect("a janela deve estar aberta");
    }

    /// A foto lembrada saiu da sessão (apagada, rejeitada): fica a grade.
    #[gpui_kit::test]
    fn a_foto_que_sumiu_deixa_a_grade_da_sessao(cx: &mut TestAppContext) {
        let (_pasta, arquivo) = arquivo_da_retomada();
        escrever_onde_estavamos(
            &arquivo,
            serde_json::json!({
                "conta": CONTA_DA_RETOMADA, "versao": "0.1.77", "gravado_em": 0,
                "motivo": "atualizou", "tela": "revelacao", "sessao": "g1",
                "revelando": { "g1": "remota-9" }
            }),
        );
        let (janela, _dir) =
            abertura_para_retomar(cx, &arquivo, Arc::new(GravadorDeMentira::default()));
        retomar(cx, &janela);
        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(app.tela, Tela::Sessao);
                assert_eq!(app.sessao_aberta.as_deref(), Some("g1"));
            })
            .expect("a janela deve estar aberta");
    }

    /// Quem já saiu da lista quando a conta chegou não é puxado de volta.
    #[gpui_kit::test]
    fn a_retomada_nao_puxa_quem_ja_comecou(cx: &mut TestAppContext) {
        let (_pasta, arquivo) = arquivo_da_retomada();
        escrever_onde_estavamos(
            &arquivo,
            serde_json::json!({
                "conta": CONTA_DA_RETOMADA, "versao": "0.1.77", "gravado_em": 0,
                "tela": "sessao", "sessao": "g1"
            }),
        );
        let (janela, _dir) =
            abertura_para_retomar(cx, &arquivo, Arc::new(GravadorDeMentira::default()));
        janela
            .update(cx, |app, window, cx| app.ir_para(Tela::Caixa, window, cx))
            .expect("a janela deve estar aberta");
        retomar(cx, &janela);
        janela
            .update(cx, |app, _window, _cx| {
                assert_eq!(app.tela, Tela::Caixa);
                assert_eq!(app.sessao_aberta, None);
            })
            .expect("a janela deve estar aberta");
    }

    /// A guia de trás que estava na Revelação volta nela quando o operador
    /// clica na guia — e a da frente volta na grade.
    #[gpui_kit::test]
    fn a_guia_de_tras_volta_na_revelacao_ao_ir_a_ela(cx: &mut TestAppContext) {
        let (_pasta, arquivo) = arquivo_da_retomada();
        escrever_onde_estavamos(
            &arquivo,
            serde_json::json!({
                "conta": CONTA_DA_RETOMADA, "versao": "0.1.77", "gravado_em": 0,
                "tela": "caixa", "revelando": { "g2": "remota-3" }, "menu_aberto": true
            }),
        );
        let (janela, _dir) =
            abertura_para_retomar(cx, &arquivo, Arc::new(GravadorDeMentira::default()));
        retomar(cx, &janela);
        janela
            .update(cx, |app, window, cx| {
                assert_eq!(app.tela, Tela::Caixa);
                assert!(app.menu_aberto, "o menu lateral volta como estava");
                app.ir_para_a_guia("g2".into(), window, cx);
            })
            .expect("a janela deve estar aberta");
        colher_a_galeria(cx, &janela);
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(app.tela, Tela::Revelacao);
                let aberta = app.revelacao.read(cx).foto_aberta().map(|f| f.id.clone());
                assert_eq!(aberta.as_deref(), Some("site:remota-3"));
            })
            .expect("a janela deve estar aberta");
    }

    /// O "Sair" da conta apaga onde ela estava.
    #[gpui_kit::test]
    fn sair_da_conta_esquece_onde_estavamos(cx: &mut TestAppContext) {
        let (_pasta, arquivo) = arquivo_da_retomada();
        escrever_onde_estavamos(
            &arquivo,
            serde_json::json!({
                "conta": CONTA_DA_RETOMADA, "versao": "0.1.77", "gravado_em": 0,
                "tela": "agenda"
            }),
        );
        let (janela, _dir) =
            abertura_para_retomar(cx, &arquivo, Arc::new(GravadorDeMentira::default()));
        retomar(cx, &janela);
        janela
            .update(cx, |app, _window, cx| {
                assert_eq!(app.tela, Tela::Agenda);
                app.sair_da_conta(cx);
                app.preparar_para_sair(retomada::Motivo::Fechou, cx);
            })
            .expect("a janela deve estar aberta");
        assert!(!arquivo.exists(), "a próxima entrada começa na lista");
    }

    /// O servidor encerrou a sessão (mexeram no perfil, no papel ou na senha da
    /// conta): o app sai como no "Sair", e a entrada diz por quê.
    #[gpui_kit::test]
    fn sessao_encerrada_pelo_servidor_sai_da_conta_e_diz_por_que(cx: &mut TestAppContext) {
        let (_pasta, arquivo) = arquivo_da_retomada();
        escrever_onde_estavamos(
            &arquivo,
            serde_json::json!({
                "conta": CONTA_DA_RETOMADA, "versao": "0.1.77", "gravado_em": 0,
                "tela": "agenda"
            }),
        );
        let (janela, _dir) =
            abertura_para_retomar(cx, &arquivo, Arc::new(GravadorDeMentira::default()));
        retomar(cx, &janela);
        janela
            .update(cx, |app, _window, cx| {
                assert!(app.sessao.is_some(), "a conta está dentro");
                app.sessao_encerrada_pelo_servidor("perfil_de_acesso", cx);
                assert!(app.sessao.is_none(), "o app saiu da conta");
                assert!(app.conta.is_none());
                assert_eq!(app.tela, Tela::Sessoes);
                let frase = app.entrada.read(cx).erro().map(|e| e.to_string());
                assert!(
                    frase.is_some_and(|f| f.contains("perfil de acesso")),
                    "a entrada explica por que pede login de novo"
                );
                // Um segundo aviso, já fora da conta, não faz nada.
                app.sessao_encerrada_pelo_servidor("papel", cx);
                let frase = app.entrada.read(cx).erro().map(|e| e.to_string());
                assert!(frase.is_some_and(|f| f.contains("perfil de acesso")));
            })
            .expect("a janela deve estar aberta");
    }
}
