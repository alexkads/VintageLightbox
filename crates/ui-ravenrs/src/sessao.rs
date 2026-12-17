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
use biblioteca_core::dados_do_cliente::{self, Campo, DadosDoCliente, Modo};
use biblioteca_core::dinheiro;
use domain::services::pos_venda::{
    EntregaNoCanal, EstadoDaFotoNoSite, EstadoNoBalcao, FotoDaGaleria, GaleriaAberta,
    MudancaDaFoto, MudancaDaGaleria, Produto,
};
use ravenrs::prelude::*;

use crate::balcao::{DialogoDoBalcao, FotoNegociavel, SO_A_LEVADA_SE_NEGOCIA};
use crate::bot::BotDaSessao;
use crate::cliente::{FotoNaTela, Quadro, ReveladorDoMotor, TelaDoCliente};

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
    /// Muda título, e-mail ou WhatsApp da sessão (`PosVendaApi::atualizar_galeria`).
    fn atualizar(&self, galeria_id: &str, mudanca: &MudancaDaGaleria) -> Result<(), String>;
    /// Manda o "suas fotos estão prontas" (`PosVendaApi::avisar_fotos_prontas`).
    fn avisar(&self, galeria_id: &str) -> Result<Vec<EntregaNoCanal>, String>;
    /// A cópia de trabalho da foto, **sem a marca d'água**: o que a tela do cliente mostra
    /// (`PosVendaApi::copia_de_trabalho`).
    fn copia(&self, foto_id: &str) -> Result<Vec<u8>, String>;
    /// As faixas de preço do site (`PosVendaApi::produtos`): o "preço da faixa" do balcão.
    fn produtos(&self) -> Result<Vec<Produto>, String>;
    /// 📸 O bot da sessão (`GET /pos-venda/galerias/{id}/bot`), em JSON cru.
    fn bot(&self, galeria_id: &str) -> Result<serde_json::Value, String>;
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

    fn atualizar(&self, galeria_id: &str, mudanca: &MudancaDaGaleria) -> Result<(), String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.atualizar_galeria(s, galeria_id, mudanca).await)
    }

    fn avisar(&self, galeria_id: &str) -> Result<Vec<EntregaNoCanal>, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.avisar_fotos_prontas(s, galeria_id).await)
    }

    fn copia(&self, foto_id: &str) -> Result<Vec<u8>, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.copia_de_trabalho(s, foto_id).await)
    }

    fn produtos(&self) -> Result<Vec<Produto>, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        self.com_sessao(async |s| self.api.produtos(s).await)
    }

    fn bot(&self, galeria_id: &str) -> Result<serde_json::Value, String> {
        use domain::services::pos_venda::PosVendaApi as _;
        let caminho = crate::bot::caminho_da_situacao(galeria_id);
        self.com_sessao(async |s| self.api.pedir_json(s, "GET", &caminho, None).await)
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
    fn atualizar(&self, _: &str, _: &MudancaDaGaleria) -> Result<(), String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn avisar(&self, _: &str) -> Result<Vec<EntregaNoCanal>, String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn copia(&self, _: &str) -> Result<Vec<u8>, String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn produtos(&self) -> Result<Vec<Produto>, String> {
        Err(SEM_INTERNET.to_owned())
    }
    fn bot(&self, _: &str) -> Result<serde_json::Value, String> {
        Err(SEM_INTERNET.to_owned())
    }
}

/// Por que o diálogo dos dados do cliente está aberto: os três motivos do app de sempre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    /// O lápis do título ou "Dados do cliente".
    Editar,
    /// "Copiar link" numa sessão sem e-mail: gravado, segue para o link.
    ParaOLink,
    /// "Avisar cliente" numa sessão sem e-mail: gravado, segue para o aviso.
    ParaAvisar,
}

/// O que a thread devolve ao diálogo: aberto ou fechado, a recusa e se está gravando.
#[derive(Clone, Debug, Default)]
struct EstadoDoFormulario {
    motivo: Option<Motivo>,
    recusa: Option<(Campo, String)>,
    gravando: bool,
}

/// O que o "Avisar cliente" diz depois de avisar: o `resumo_do_aviso` do app de sempre
/// (`ui-gpui/src/sessoes/qr_do_bot.rs`), lido do comportamento sem mudar o código de lá.
pub fn resumo_do_aviso(email: &str, canais: &[EntregaNoCanal]) -> (String, Vec<String>) {
    let mut por: Vec<&str> = vec!["e-mail"];
    por.extend(
        canais
            .iter()
            .filter(|c| c.enviado)
            .map(|c| nome_do_canal(&c.canal)),
    );
    let lista = match por.split_last() {
        Some((ultimo, antes)) if !antes.is_empty() => format!("{} e {ultimo}", antes.join(", ")),
        _ => por[0].to_owned(),
    };
    let sucesso = if email.is_empty() {
        format!("Aviso enviado por {lista}.")
    } else {
        format!("Aviso enviado por {lista} ({email}).")
    };
    let falhas = canais
        .iter()
        .filter(|c| !c.enviado)
        .map(|c| {
            format!(
                "{} ficou de fora: {}",
                nome_do_canal(&c.canal),
                c.motivo.as_deref().unwrap_or("sem motivo informado")
            )
        })
        .collect();
    (sucesso, falhas)
}

fn nome_do_canal(canal: &str) -> &str {
    match canal {
        "whatsapp" => "WhatsApp",
        "instagram" => "Instagram",
        "telegram" => "Telegram",
        "messenger" => "Messenger",
        "web" => "o chat do site",
        outro => outro,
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
    /// O diálogo dos dados do cliente: o que a thread do site mexe.
    formulario: Arc<Mutex<EstadoDoFormulario>>,
    /// Os campos do diálogo.
    campo_titulo: State<String>,
    campo_email: State<String>,
    campo_whatsapp: State<String>,
    /// O "Avisar cliente" esperando o site.
    avisando: Arc<std::sync::atomic::AtomicBool>,
    /// 🖥️ A tela do cliente desta sessão (#90).
    pub cliente: TelaDoCliente,
    /// 🤝 A negociação no balcão (#92).
    pub balcao: DialogoDoBalcao,
    /// As faixas de preço do site, lidas com a sessão.
    produtos: Arc<Mutex<Vec<Produto>>>,
    /// 📸 O bot da sessão (#94).
    pub bot: BotDaSessao,
    /// Enquanto houver uma cópia desta tela, a releitura do bot segue.
    vida: Arc<()>,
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
        let tela = Self::montar(porta, galeria_id, titulo, acordar, crate::dados::catalogo());
        tela.reler();
        tela.acompanhar_o_bot();
        tela
    }

    /// 📸 Lê o bot agora e de tempos em tempos, enquanto a tela existir. Quem chegou vira
    /// aviso; o bot gravou algo, a sessão é relida (o e-mail respondido chega ao cabeçalho).
    fn acompanhar_o_bot(&self) {
        let (porta, id) = (self.porta.clone(), self.galeria_id.clone());
        let (lendo, carga, avisos, acordar) = (
            self.porta.clone(),
            self.carga.clone(),
            self.avisos.clone(),
            self.acordar.clone(),
        );
        let galeria = self.galeria_id.clone();
        self.bot.acompanhar(
            Arc::downgrade(&self.vida),
            move || porta.bot(&id),
            move |leitura| {
                for novidade in leitura.novidades {
                    Self::avisar(&avisos, "Bot da sessão", novidade, Tone::Success);
                }
                if leitura.reler_a_sessao
                    && let Ok(galeria) = lendo.abrir(&galeria)
                    && let Ok(mut c) = carga.lock()
                {
                    *c = Carga::Pronta(Box::new(galeria));
                }
                acordar();
            },
        );
    }

    /// 📸 A tecla `I`: liga ou desliga o QR na tela do cliente, e diz o que fez — o QR mora na
    /// outra tela.
    pub fn alternar_o_qr(&self) {
        let ligado = self.bot.alternar();
        Self::avisar(
            &self.avisos,
            if ligado {
                "QR ligado na tela do cliente"
            } else {
                "QR desligado na tela do cliente"
            },
            String::new(),
            Tone::Success,
        );
        (self.acordar)();
    }

    /// A tela com os leitores das miniaturas ligados, sem ler a sessão ainda.
    fn montar(
        porta: Arc<dyn PortaDaSessao>,
        galeria_id: String,
        titulo: String,
        acordar: Arc<dyn Fn() + Send + Sync>,
        catalogo: std::path::PathBuf,
    ) -> Self {
        let (pedir, fila) = channel::<String>();
        let cliente = {
            let porta = porta.clone();
            TelaDoCliente::novo(
                catalogo,
                Arc::new(move |id: &str| porta.copia(id)),
                Arc::new(ReveladorDoMotor::default()),
                acordar.clone(),
            )
        };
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
            formulario: Arc::default(),
            campo_titulo: State::new(String::new()),
            campo_email: State::new(String::new()),
            campo_whatsapp: State::new(String::new()),
            avisando: Arc::default(),
            cliente,
            balcao: DialogoDoBalcao::default(),
            produtos: Arc::default(),
            bot: BotDaSessao::default(),
            vida: Arc::new(()),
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
            tempfile::tempdir().map(|d| d.keep()).unwrap_or_default(),
        );
        if let Ok(mut c) = tela.carga.lock() {
            *c = Carga::Pronta(Box::new(galeria));
        }
        // 📸 O bot como o site o manda numa sessão que começa: ninguém leu o QR ainda.
        tela.bot
            .receber(Ok(crate::bot::testes::situacao(serde_json::json!([]))));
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
        let (porta, carga, id, acordar, produtos) = (
            self.porta.clone(),
            self.carga.clone(),
            self.galeria_id.clone(),
            self.acordar.clone(),
            self.produtos.clone(),
        );
        std::thread::spawn(move || {
            // As faixas mudam pouco: uma falha aqui só tira o "preço da faixa" do balcão.
            if let Ok(lidos) = porta.produtos()
                && let Ok(mut p) = produtos.lock()
            {
                *p = lidos;
            }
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

    /// A sessão aberta tem e-mail, o que o link e o aviso exigem? O WhatsApp não conta: o
    /// link entra na conta do e-mail, e o aviso vai por e-mail (o app de sempre).
    pub fn tem_email(&self) -> bool {
        self.galeria()
            .is_some_and(|g| dados_do_cliente::tem_email(g.galeria.email.as_deref()))
    }

    /// Copia o link da galeria do cliente para a área de transferência. Sem e-mail, pede o
    /// e-mail antes (o fim da sessão, como no app de sempre).
    pub fn copiar_link(&self) {
        if self.galeria().is_some() && !self.tem_email() {
            self.abrir_formulario(Motivo::ParaOLink);
            return;
        }
        self.pedir_o_link();
    }

    fn pedir_o_link(&self) {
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
    /// 📧 "Avisar cliente": o site escreve e manda; a Beta só pede. Sem e-mail, pede o e-mail.
    pub fn avisar_cliente(&self) {
        if self.galeria().is_none() || self.avisando.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        if !self.tem_email() {
            self.abrir_formulario(Motivo::ParaAvisar);
            return;
        }
        let email = self
            .galeria()
            .and_then(|g| g.galeria.email)
            .unwrap_or_default();
        self.avisando
            .store(true, std::sync::atomic::Ordering::Release);
        (self.acordar)();
        let (porta, avisos, acordar, avisando, id) = (
            self.porta.clone(),
            self.avisos.clone(),
            self.acordar.clone(),
            self.avisando.clone(),
            self.galeria_id.clone(),
        );
        std::thread::spawn(move || {
            match porta.avisar(&id) {
                Ok(canais) => {
                    let (sucesso, falhas) = resumo_do_aviso(email.trim(), &canais);
                    Self::avisar(&avisos, "Cliente avisado", sucesso, Tone::Success);
                    for falha in falhas {
                        Self::avisar(&avisos, "Um canal ficou de fora", falha, Tone::Warning);
                    }
                }
                Err(erro) => {
                    tracing::warn!(%erro, "o site não mandou o aviso da Beta");
                    Self::avisar(&avisos, "O aviso não saiu", explicar(&erro), Tone::Danger);
                }
            }
            avisando.store(false, std::sync::atomic::Ordering::Release);
            acordar();
        });
    }

    /// ✏️ Abre o diálogo dos dados do cliente, com o que a sessão tem hoje.
    pub fn abrir_formulario(&self, motivo: Motivo) {
        let galeria = self.galeria().map(|g| g.galeria);
        self.campo_titulo.set(
            galeria
                .as_ref()
                .map_or_else(|| self.titulo.clone(), |g| g.titulo.clone()),
        );
        self.campo_email.set(
            galeria
                .as_ref()
                .and_then(|g| g.email.clone())
                .unwrap_or_default(),
        );
        self.campo_whatsapp.set(
            galeria
                .as_ref()
                .and_then(|g| g.whatsapp.clone())
                .unwrap_or_default(),
        );
        if let Ok(mut f) = self.formulario.lock() {
            *f = EstadoDoFormulario {
                motivo: Some(motivo),
                ..EstadoDoFormulario::default()
            };
        }
        (self.acordar)();
    }

    fn fechar_formulario(&self) {
        if let Ok(mut f) = self.formulario.lock() {
            *f = EstadoDoFormulario::default();
        }
        (self.acordar)();
    }

    fn estado_do_formulario(&self) -> EstadoDoFormulario {
        self.formulario
            .lock()
            .map(|f| f.clone())
            .unwrap_or_default()
    }

    /// Grava o diálogo: confere pelas regras do `biblioteca-core` (as do site), manda só o
    /// que mudou, relê a sessão e segue para o link ou o aviso, se foi por eles que abriu.
    pub fn gravar_formulario(&self) {
        let estado = self.estado_do_formulario();
        let Some(motivo) = estado.motivo else { return };
        if estado.gravando {
            return;
        }
        let modo = if motivo == Motivo::Editar {
            Modo::Editar
        } else {
            Modo::PedirEmail
        };
        let novo = match dados_do_cliente::conferir(
            modo,
            &self.campo_titulo.get(),
            &self.campo_email.get(),
            &self.campo_whatsapp.get(),
        ) {
            Ok(novo) => novo,
            Err(recusa) => {
                if let Ok(mut f) = self.formulario.lock() {
                    f.recusa = Some((recusa.campo, recusa.frase.to_owned()));
                }
                (self.acordar)();
                return;
            }
        };
        let atual = self
            .galeria()
            .map(|g| DadosDoCliente {
                titulo: g.galeria.titulo,
                email: g.galeria.email,
                whatsapp: g.galeria.whatsapp,
            })
            .unwrap_or_default();
        let mudancas = dados_do_cliente::mudancas(&atual, &novo);
        if mudancas.vazia() {
            self.fechar_formulario();
            match motivo {
                Motivo::Editar => {}
                Motivo::ParaOLink => self.pedir_o_link(),
                Motivo::ParaAvisar => self.avisar_cliente(),
            }
            return;
        }
        if let Ok(mut f) = self.formulario.lock() {
            f.gravando = true;
            f.recusa = None;
        }
        (self.acordar)();
        let mudanca = MudancaDaGaleria {
            titulo: mudancas.titulo,
            email: mudancas.email,
            whatsapp: mudancas.whatsapp,
            ..MudancaDaGaleria::default()
        };
        let tela = Seguir {
            porta: self.porta.clone(),
            carga: self.carga.clone(),
            formulario: self.formulario.clone(),
            avisos: self.avisos.clone(),
            acordar: self.acordar.clone(),
            id: self.galeria_id.clone(),
        };
        let depois = self.depois_de_gravar(motivo);
        std::thread::spawn(move || {
            let gravou = tela.gravar(&mudanca);
            if gravou {
                depois();
            }
        });
    }

    /// O que segue ao gravar: nada, o link ou o aviso. Roda na thread, depois de a sessão
    /// relida já ter o e-mail.
    fn depois_de_gravar(&self, motivo: Motivo) -> Box<dyn FnOnce() + Send> {
        match motivo {
            Motivo::Editar => Box::new(|| {}),
            Motivo::ParaOLink => {
                let (porta, avisos, acordar, copiar, id) = (
                    self.porta.clone(),
                    self.avisos.clone(),
                    self.acordar.clone(),
                    self.link_a_copiar.clone(),
                    self.galeria_id.clone(),
                );
                Box::new(move || {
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
                })
            }
            Motivo::ParaAvisar => {
                let (porta, avisos, acordar, avisando, id, email) = (
                    self.porta.clone(),
                    self.avisos.clone(),
                    self.acordar.clone(),
                    self.avisando.clone(),
                    self.galeria_id.clone(),
                    self.campo_email.get().trim().to_owned(),
                );
                Box::new(move || {
                    avisando.store(true, std::sync::atomic::Ordering::Release);
                    acordar();
                    match porta.avisar(&id) {
                        Ok(canais) => {
                            let (sucesso, falhas) = resumo_do_aviso(&email, &canais);
                            Self::avisar(&avisos, "Cliente avisado", sucesso, Tone::Success);
                            for falha in falhas {
                                Self::avisar(
                                    &avisos,
                                    "Um canal ficou de fora",
                                    falha,
                                    Tone::Warning,
                                );
                            }
                        }
                        Err(erro) => {
                            Self::avisar(&avisos, "O aviso não saiu", explicar(&erro), Tone::Danger)
                        }
                    }
                    avisando.store(false, std::sync::atomic::Ordering::Release);
                    acordar();
                })
            }
        }
    }

    /// O diálogo dos dados do cliente (prancheta `SessaoCliente`); não desenha nada fechado.
    pub fn dialogo_do_cliente(&self) -> Dialog {
        let estado = self.estado_do_formulario();
        let motivo = estado.motivo.unwrap_or(Motivo::Editar);
        let (titulo, dica, gravar) = match motivo {
            Motivo::Editar => (
                "Dados do cliente",
                "E-mail e WhatsApp podem ficar vazios agora: o link e o aviso pedem o e-mail no fim da sessão.",
                "Gravar",
            ),
            Motivo::ParaOLink => (
                "Falta o e-mail do cliente",
                "O link que entra sem senha nasce do e-mail do cliente. O WhatsApp é opcional.",
                "Gravar e gerar o link",
            ),
            Motivo::ParaAvisar => (
                "Falta o e-mail do cliente",
                "O aviso de fotos prontas vai por e-mail. O WhatsApp é opcional.",
                "Gravar e avisar",
            ),
        };
        let erro = |campo: Campo| {
            estado
                .recusa
                .as_ref()
                .filter(|(c, _)| *c == campo)
                .map(|(_, frase)| frase.clone())
        };
        let mut email = FormField::new(
            "E-mail do cliente",
            TextField::new(self.campo_email.binding()).placeholder("maria@exemplo.com"),
        )
        .error_text(erro(Campo::Email));
        if motivo != Motivo::Editar {
            email = email.required();
        }
        let mut grupo = FormGroup::new().columns(1);
        if motivo == Motivo::Editar {
            grupo = grupo.field(
                FormField::new("Título", TextField::new(self.campo_titulo.binding()))
                    .required()
                    .error_text(erro(Campo::Titulo)),
            );
        }
        grupo = grupo.field(email).field(
            FormField::new(
                "WhatsApp",
                MaskedField::new(self.campo_whatsapp.binding(), "(99) 99999-9999")
                    .placeholder("(47) 99999-8888"),
            )
            .error_text(erro(Campo::Whatsapp)),
        );
        let (cancelar, confirmar) = (self.clone(), self.clone());
        let rodape = HStack::new((
            Spacer::new(),
            Button::new("Cancelar")
                .style(ButtonStyle::Secondary)
                .disabled(estado.gravando)
                .on_click(move || cancelar.fechar_formulario()),
            Button::new(gravar)
                .loading(estado.gravando)
                .disabled(estado.gravando)
                .on_click(move || confirmar.gravar_formulario()),
        ))
        .spacing(8.0)
        .align(Align::Center);
        let (aberto_ler, aberto_fechar) = (self.formulario.clone(), self.clone());
        let aberto = Binding::new(
            move || aberto_ler.lock().is_ok_and(|f| f.motivo.is_some()),
            move |abrir: bool| {
                if !abrir {
                    aberto_fechar.fechar_formulario();
                }
            },
        );
        Dialog::new(aberto, titulo)
            .description(dica)
            .width(460.0)
            .close_label("Fechar")
            .content(
                VStack::new((FormLayout::new().columns(1).group(grupo), rodape))
                    .spacing(16.0)
                    .align(Align::Stretch),
            )
    }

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
    /// O título abre os dados do cliente (lápis); "Avisar cliente" pede o aviso ao site. O
    /// Atendimento chega numa fase seguinte e aparece como no app, desligado.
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
        let (pelo_titulo, pelos_dados, aviso) = (self.clone(), self.clone(), self.clone());
        let titulo = galeria
            .as_ref()
            .map_or_else(|| self.titulo.clone(), |g| g.galeria.titulo.clone());
        let avisando = self.avisando.load(std::sync::atomic::Ordering::Acquire);
        HStack::new((
            SidebarTrigger::new(barra),
            IconButton::new(IconName::ChevronLeft)
                .label("Voltar às sessões")
                .style(ButtonStyle::Ghost)
                .on_click(ao_voltar),
            // O título é o lápis dos dados do cliente, como no app de sempre.
            Button::new(titulo)
                .style(ButtonStyle::Ghost)
                .size(ButtonSize::Small)
                .icon(IconName::Pencil)
                .disabled(galeria.is_none())
                .on_click(move || pelo_titulo.abrir_formulario(Motivo::Editar)),
            HStack::new(selos).spacing(6.0).align(Align::Center),
            Spacer::new(),
            Button::new("Atendimento")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .disabled(true),
            Button::new("Dados do cliente")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .disabled(galeria.is_none())
                .on_click(move || pelos_dados.abrir_formulario(Motivo::Editar)),
            Button::new("Copiar link")
                .style(ButtonStyle::Secondary)
                .size(ButtonSize::Small)
                .icon(IconName::Link)
                .disabled(galeria.is_none())
                .on_click(move || tela.copiar_link()),
            Button::new(if avisando {
                "Avisando…"
            } else {
                "Avisar cliente"
            })
            .style(ButtonStyle::Secondary)
            .size(ButtonSize::Small)
            .icon(IconName::Send)
            .loading(avisando)
            .disabled(galeria.is_none() || avisando)
            .on_click(move || aviso.avisar_cliente()),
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
        let modo = {
            let (lendo, mudando) = (self.cliente.grade.clone(), self.cliente.clone());
            Binding::new(
                move || usize::from(lendo.get()),
                move |i: usize| mudando.mudar_o_modo(i == 1),
            )
        };
        let baixo = HStack::new((
            BotaoDoCliente(self.cliente.clone()),
            Select::new(modo, ["Uma foto", "Grade"])
                .size(ButtonSize::Small)
                .width(120.0)
                .label("O que a tela do cliente mostra"),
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
            (&["I"][..], "QR do cliente ·"),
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
                HStack::new((
                    VStack::new((grade,)).align(Align::Stretch).grow(1.0),
                    Divider::vertical(),
                    // O painel da direita (prancheta `Sessao`): o cartão do bot.
                    VStack::new((self.bot.cartao(),))
                        .padding(12.0)
                        .align(Align::Stretch)
                        .width(296.0),
                ))
                .spacing(0.0)
                .align(Align::Stretch)
                .grow(1.0),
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
        let negociar = foto.negociavel().then(|| {
            let (tela, id) = (self.clone(), foto.id.clone());
            MenuItem::new("Negociação…")
                .icon(IconName::Tag)
                .on_select(move || tela.negociar(&id))
        });
        let sinal = gesto(
            MenuItem::new("Levada no balcão").icon(IconName::CircleCheck),
            mudanca_de_levada(foto),
        )
        .shortcut("P")
        .checked(levada);
        let menu = ContextMenu::new(conteudo)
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
            );
        let menu = match negociar {
            Some(item) => menu.item(item),
            None => menu,
        };
        menu.separator().item(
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
        // Com a pergunta do monitor na tela, `1`–`4` escolhem o monitor, e não dão nota.
        if self.0.cliente.escolhendo.get() || self.0.balcao.aberto() {
            return cx.empty();
        }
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
        for letra in ["i", "I"] {
            let tela = self.0.clone();
            cx.shortcut(
                Key::Character(letra.into()),
                false,
                Rc::new(move || tela.alternar_o_qr()),
            );
        }
        cx.empty()
    }
}

/// O que a thread que grava os dados do cliente leva: a porta e os estados que ela mexe.
struct Seguir {
    porta: Arc<dyn PortaDaSessao>,
    carga: Arc<Mutex<Carga>>,
    formulario: Arc<Mutex<EstadoDoFormulario>>,
    avisos: Arc<Mutex<Vec<Aviso>>>,
    acordar: Arc<dyn Fn() + Send + Sync>,
    id: String,
}

impl Seguir {
    /// Grava no site; deu certo, relê a sessão e fecha o diálogo. Recusado, a frase vai
    /// para o campo do e-mail (o `422` do site é sobre ele) ou para o toast, e o diálogo fica
    /// com o que foi digitado.
    fn gravar(&self, mudanca: &MudancaDaGaleria) -> bool {
        let resultado = self.porta.atualizar(&self.id, mudanca);
        let gravou = resultado.is_ok();
        match resultado {
            Ok(()) => {
                if let Ok(galeria) = self.porta.abrir(&self.id)
                    && let Ok(mut c) = self.carga.lock()
                {
                    *c = Carga::Pronta(Box::new(galeria));
                }
                if let Ok(mut f) = self.formulario.lock() {
                    *f = EstadoDoFormulario::default();
                }
                TelaDaSessao::avisar(
                    &self.avisos,
                    "Dados do cliente gravados",
                    "O site já tem o que foi digitado.".to_owned(),
                    Tone::Success,
                );
            }
            Err(erro) => {
                let frase = explicar(&erro);
                let no_email = frase != SEM_INTERNET && erro.to_lowercase().contains("mail");
                if let Ok(mut f) = self.formulario.lock() {
                    f.gravando = false;
                    if no_email {
                        f.recusa = Some((Campo::Email, frase.clone()));
                    }
                }
                if !no_email {
                    TelaDaSessao::avisar(
                        &self.avisos,
                        "Os dados não foram gravados",
                        frase,
                        Tone::Danger,
                    );
                }
            }
        }
        (self.acordar)();
        gravou
    }
}

impl TelaDaSessao {
    /// 🤝 "Negociação…" sobre esta foto: as escolhidas, se ela está entre elas, ou só ela.
    /// Entra só a levada no balcão (`acervo::Foto::negociavel`); a à venda fica de fora, e o
    /// toast diz por quê — como o `pedir_negociacao` do app de sempre.
    pub fn negociar(&self, foto_id: &str) {
        let escolhidas = self.escolhidas();
        let alvo: Vec<acervo::Foto> = if escolhidas.iter().any(|f| f.id == foto_id) {
            escolhidas
        } else {
            self.visiveis()
                .into_iter()
                .filter(|f| f.id == foto_id)
                .collect()
        };
        let a_venda = alvo
            .iter()
            .filter(|f| f.editavel() && !f.negociavel())
            .count();
        let galeria = self.galeria();
        let produtos = self.produtos.lock().map(|p| p.clone()).unwrap_or_default();
        let faixa = |id: &str| -> Option<i64> {
            let produto = galeria
                .as_ref()?
                .fotos
                .iter()
                .find(|f| f.id == id)?
                .produto_efetivo
                .clone();
            produtos
                .iter()
                .find(|p| p.id == produto)
                .and_then(|p| dinheiro::ler_campo(&p.preco.replace('.', ",")))
        };
        let fotos: Vec<FotoNegociavel> = alvo
            .iter()
            .filter(|f| f.negociavel())
            .map(|f| FotoNegociavel {
                id: f.id.clone(),
                preco_negociado: f.preco_negociado,
                observacao: f.observacao.clone(),
                preco_da_faixa: faixa(&f.id),
            })
            .collect();
        let Some(abertura) = crate::balcao::abertura(&fotos, fotos.len() == 1) else {
            if a_venda > 0 {
                Self::avisar(
                    &self.avisos,
                    "Nada a negociar",
                    SO_A_LEVADA_SE_NEGOCIA.to_owned(),
                    Tone::Warning,
                );
                (self.acordar)();
            }
            return;
        };
        if a_venda > 0 {
            Self::avisar(
                &self.avisos,
                "Fotos de fora",
                format!(
                    "{a_venda} foto(s) à venda ficaram de fora da negociação: só a levada se negocia — sinalize com P antes."
                ),
                Tone::Warning,
            );
        }
        self.balcao.abrir(abertura);
    }

    /// Grava a negociação foto a foto, numa thread, e relê a sessão. Tudo certo, o diálogo
    /// fecha; parte recusada, ele fica com a frase.
    fn gravar_negociacao(
        &self,
        alvos: Vec<String>,
        valor: Option<biblioteca_core::negociacao::Gravavel>,
    ) {
        let mudanca = crate::balcao::mudanca(valor.as_ref());
        let removendo = valor.is_none();
        let (porta, carga, id, acordar, avisos, envio) = (
            self.porta.clone(),
            self.carga.clone(),
            self.galeria_id.clone(),
            self.acordar.clone(),
            self.avisos.clone(),
            self.balcao.envio.clone(),
        );
        std::thread::spawn(move || {
            let mut recusa = None;
            let mut gravadas = 0;
            for foto in &alvos {
                match porta.mudar(foto, &mudanca) {
                    Ok(()) => gravadas += 1,
                    Err(erro) => recusa = Some(explicar(&erro)),
                }
            }
            if gravadas > 0
                && let Ok(galeria) = porta.abrir(&id)
                && let Ok(mut c) = carga.lock()
            {
                *c = Carga::Pronta(Box::new(galeria));
            }
            if let Ok(mut e) = envio.lock() {
                e.gravando = false;
                match &recusa {
                    None => *e = crate::balcao::Envio::default(),
                    Some(frase) if gravadas > 0 => {
                        e.erro = Some(format!("{} não mudaram: {frase}", alvos.len() - gravadas));
                    }
                    Some(frase) => e.erro = Some(frase.clone()),
                }
            }
            if recusa.is_none() {
                TelaDaSessao::avisar(
                    &avisos,
                    if removendo {
                        "Negociação removida"
                    } else {
                        "Negociação gravada"
                    },
                    format!("{} foto(s) no site.", alvos.len()),
                    Tone::Success,
                );
            }
            acordar();
        });
    }

    /// O diálogo da negociação (pranchetas `Balcao` e `BalcaoParceiro`).
    pub fn dialogo_do_balcao(&self) -> impl View + use<> {
        let tela = self.clone();
        self.balcao.vista(Rc::new(move |alvos, valor| {
            tela.gravar_negociacao(alvos, valor)
        }))
    }
}

/// O botão "Tela do cliente": lê os monitores na hora do desenho (`BuildCx::windows`), que
/// é onde o RavenRS os conhece, e abre, pergunta ou fecha.
struct BotaoDoCliente(TelaDoCliente);

impl View for BotaoDoCliente {
    fn build(&self, cx: &mut BuildCx<'_>) -> NodeId {
        let janelas = cx.windows();
        let monitores = crate::cliente::em_ordem(janelas.screen_info());
        let do_app = janelas.screen_of(janelas.current()).map(|m| m.id);
        let tela = self.0.clone();
        let mut botao = Button::new("Tela do cliente")
            .style(ButtonStyle::Secondary)
            .size(ButtonSize::Small)
            .icon(IconName::Monitor)
            .selected(tela.aberta.get());
        if janelas.supported() {
            botao = botao.on_click(move || tela.alternar(&monitores, do_app.as_ref()));
        } else {
            botao = botao.disabled(true);
        }
        cx.child(&botao)
    }
}

impl TelaDaSessao {
    /// 🖥️ O que a tela do cliente desenha agora: as fotos do recorte que o cliente vê (sem
    /// a rejeitada e a apagada), o número de cada uma na sessão inteira, a em foco do
    /// operador e o "n / total" do rodapé dele.
    pub fn quadro_do_cliente(&self) -> Quadro {
        let Some(galeria) = self.galeria() else {
            return Quadro {
                convite: self.bot.para_a_tela_do_cliente(),
                ..Quadro::default()
            };
        };
        let ajustes: HashMap<&str, &serde_json::Value> = galeria
            .fotos
            .iter()
            .filter_map(|f| f.ajustes.as_ref().map(|a| (f.id.as_str(), a)))
            .collect();
        let todas = self.fotos();
        let na_sessao: HashMap<&str, usize> = todas
            .iter()
            .enumerate()
            .map(|(i, f)| (f.id.as_str(), i))
            .collect();
        let visiveis = self.visiveis();
        let recorte: Vec<(usize, bool)> = visiveis
            .iter()
            .map(|f| (na_sessao[f.id.as_str()], f.rejeitada || f.apagada))
            .collect();
        let itens = biblioteca_core::grade_do_cliente::itens_do_recorte(&recorte);
        let em_foco = self.selecao.get().iter().next().copied().unwrap_or(0);
        let foco = biblioteca_core::grade_do_cliente::indice_do_foco(&itens, em_foco);
        let fotos = itens
            .iter()
            .map(|item| {
                let foto = &visiveis[item.posicao];
                FotoNaTela {
                    id: foto.id.clone(),
                    arquivo: foto.arquivo.clone(),
                    numero: item.numero,
                    nota: foto.nota.unwrap_or(0),
                    escolhida: foto.estado == Estado::LevadaNoBalcao,
                    ajustes: ajustes.get(foto.id.as_str()).map(|a| (*a).clone()),
                    miniatura: self.miniatura(&foto.id),
                }
            })
            .collect();
        let posicao = foco
            .and_then(|i| itens.get(i))
            .map(|item| (item.posicao + 1, visiveis.len()));
        // 📸 Abrir a tela do cliente religa o QR; depois, ele segue o balconista.
        self.bot.ver_a_tela_do_cliente(self.cliente.aberta.get());
        Quadro {
            fotos,
            foco,
            posicao,
            convite: self.bot.para_a_tela_do_cliente(),
        }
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
        return SEM_INTERNET.to_owned();
    }
    // "Erro de infraestrutura: o site respondeu 503 Service Unavailable: o e-mail não foi
    // enviado: …" → só a frase do site, que é o que o balconista entende.
    let frase = erro
        .split_once("o site respondeu ")
        .and_then(|(_, resto)| resto.split_once(": "))
        .map_or(erro, |(_, frase)| frase)
        .trim();
    let mut letras = frase.chars();
    match letras.next() {
        Some(primeira) => primeira.to_uppercase().chain(letras).collect(),
        None => erro.to_owned(),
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
        /// O que o site responde no `/bot`.
        bot: Mutex<Option<serde_json::Value>>,
        recusar: bool,
        /// A galeria que o site tem: a releitura devolve o que foi gravado.
        no_site: Mutex<Option<GaleriaAberta>>,
        gravados: Mutex<Vec<MudancaDaGaleria>>,
        avisos: Mutex<u32>,
        canais: Vec<EntregaNoCanal>,
    }

    impl PortaDaSessao for Gravadora {
        fn abrir(&self, _: &str) -> Result<GaleriaAberta, String> {
            let mut no_site = self.no_site.lock().unwrap();
            Ok(no_site
                .get_or_insert_with(|| galeria("Família Souza", None, 6))
                .clone())
        }
        fn atualizar(&self, _: &str, mudanca: &MudancaDaGaleria) -> Result<(), String> {
            if self.recusar {
                return Err("error sending request: connection refused".into());
            }
            self.gravados.lock().unwrap().push(mudanca.clone());
            let mut no_site = self.no_site.lock().unwrap();
            if let Some(g) = no_site.as_mut() {
                if let Some(titulo) = &mudanca.titulo {
                    g.galeria.titulo = titulo.clone();
                }
                if let Some(email) = &mudanca.email {
                    g.galeria.email = email.clone();
                }
                if let Some(whatsapp) = &mudanca.whatsapp {
                    g.galeria.whatsapp = whatsapp.clone();
                }
            }
            Ok(())
        }
        fn avisar(&self, _: &str) -> Result<Vec<EntregaNoCanal>, String> {
            *self.avisos.lock().unwrap() += 1;
            Ok(self.canais.clone())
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
        fn copia(&self, _: &str) -> Result<Vec<u8>, String> {
            Err("sem cópia no teste".into())
        }
        fn produtos(&self) -> Result<Vec<Produto>, String> {
            Ok(vec![Produto {
                id: "p1".into(),
                nome: "3 à 5 Pessoas".into(),
                preco: "40.00".into(),
                inativo: false,
            }])
        }
        fn bot(&self, _: &str) -> Result<serde_json::Value, String> {
            self.bot
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| "sem bot no teste".to_string())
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

    /// A galeria de seis fotos com a primeira levada no balcão, na faixa `p1` (R$ 40,00).
    fn com_uma_levada() -> Arc<Gravadora> {
        let mut g = galeria("Família Souza", None, 6);
        g.fotos[0].estado = EstadoDaFotoNoSite::LevadaNoBalcao;
        for f in &mut g.fotos {
            f.produto_efetivo = "p1".into();
        }
        Arc::new(Gravadora {
            no_site: Mutex::new(Some(g)),
            ..Gravadora::default()
        })
    }

    #[test]
    fn a_negociacao_da_levada_grava_pela_rota_da_foto_e_fecha() {
        let porta = com_uma_levada();
        let tela = aberta(porta.clone());
        esperar(|| !tela.produtos.lock().unwrap().is_empty());
        tela.negociar("f0");
        assert!(tela.balcao.aberto());
        tela.balcao.preencher(
            biblioteca_core::negociacao::Tipo::Cortesia,
            0,
            None,
            "",
            "aniversário",
        );
        let gravavel = tela.balcao.pronto().expect("cortesia não pede nada");
        tela.balcao.comecar();
        tela.gravar_negociacao(vec!["f0".into()], Some(gravavel));
        esperar(|| !tela.balcao.aberto());
        let pedidos = porta.pedidos.lock().unwrap().clone();
        assert_eq!(pedidos.len(), 1);
        assert_eq!(pedidos[0].0, "f0");
        assert_eq!(pedidos[0].1.preco_negociado, Some(Some("0.00".into())));
        assert_eq!(
            pedidos[0].1.observacao_da_negociacao,
            Some(Some("Cortesia — aniversário".into()))
        );
        assert!(
            tela.avisos_pendentes()
                .iter()
                .any(|a| a.titulo == "Negociação gravada")
        );
    }

    #[test]
    fn a_foto_a_venda_nao_abre_a_negociacao_e_o_toast_diz_por_que() {
        let tela = aberta(com_uma_levada());
        tela.negociar("f1");
        assert!(!tela.balcao.aberto());
        assert!(
            tela.avisos_pendentes()
                .iter()
                .any(|a| a.texto == SO_A_LEVADA_SE_NEGOCIA)
        );
    }

    #[test]
    fn a_negociacao_recusada_pelo_site_fica_aberta_com_a_frase() {
        let mut g = galeria("Família Souza", None, 3);
        g.fotos[0].estado = EstadoDaFotoNoSite::LevadaNoBalcao;
        let porta = Arc::new(Gravadora {
            no_site: Mutex::new(Some(g)),
            recusar: true,
            ..Gravadora::default()
        });
        let tela = aberta(porta);
        tela.negociar("f0");
        tela.balcao.comecar();
        tela.gravar_negociacao(
            vec!["f0".into()],
            biblioteca_core::negociacao::montar(&biblioteca_core::negociacao::Negociacao::default()).ok(),
        );
        esperar(|| !tela.balcao.envio.lock().unwrap().gravando);
        assert!(tela.balcao.aberto(), "recusado, o diálogo fica");
        assert_eq!(
            tela.balcao.envio.lock().unwrap().erro.as_deref(),
            Some(SEM_INTERNET)
        );
    }

    #[test]
    fn o_bot_acusa_quem_chegou_e_rele_a_sessao_com_o_que_ele_gravou() {
        use crate::bot::testes::situacao;
        let porta = Arc::new(Gravadora {
            bot: Mutex::new(Some(situacao(serde_json::json!([])))),
            ..Gravadora::default()
        });
        let tela = aberta(porta.clone());
        tela.acompanhar_o_bot();
        esperar(|| tela.bot.ler().situacao.is_some());
        assert!(
            tela.avisos_pendentes().is_empty(),
            "a primeira leitura não é novidade"
        );
        // O cliente leu o QR e respondeu o e-mail: o site já tem o e-mail na sessão.
        porta
            .no_site
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .galeria
            .email = Some("maria@x.com".into());
        *porta.bot.lock().unwrap() = Some(situacao(serde_json::json!([{
            "canal": "whatsapp", "nome": "Maria", "passo": "email",
            "iniciado_em": "2026-12-17T12:00:00Z", "atualizado_em": "2026-12-17T12:01:00Z"
        }])));
        let segunda = tela.bot.receber(porta.bot("g1"));
        assert_eq!(
            segunda.novidades,
            vec!["Maria iniciou a conversa pelo WhatsApp"]
        );
        assert!(segunda.reler_a_sessao);
    }

    #[test]
    fn a_tecla_i_desliga_o_qr_da_tela_do_cliente_e_avisa() {
        let tela = TelaDaSessao::pronta(galeria("Família Souza", None, 3));
        assert!(
            tela.quadro_do_cliente().convite.is_some(),
            "a sessão nasce com o QR"
        );
        tela.alternar_o_qr();
        assert!(tela.quadro_do_cliente().convite.is_none());
        assert!(
            tela.avisos_pendentes()
                .iter()
                .any(|a| a.titulo == "QR desligado na tela do cliente")
        );
        tela.cliente.aberta.set(true);
        assert!(
            tela.quadro_do_cliente().convite.is_some(),
            "abrir a tela do cliente religa o QR"
        );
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

    #[test]
    fn editar_o_titulo_manda_so_o_titulo_e_a_sessao_relida_mostra() {
        let porta = Arc::new(Gravadora::default());
        let tela = aberta(porta.clone());
        tela.abrir_formulario(Motivo::Editar);
        assert_eq!(tela.campo_titulo.get(), "Família Souza");
        tela.campo_titulo.set("Família Souza Lima".into());
        tela.gravar_formulario();
        esperar(|| tela.estado_do_formulario().motivo.is_none());
        let gravados = porta.gravados.lock().unwrap().clone();
        assert_eq!(gravados.len(), 1);
        assert_eq!(gravados[0].titulo.as_deref(), Some("Família Souza Lima"));
        assert_eq!(gravados[0].email, None, "o e-mail não mudou e não vai");
        assert_eq!(tela.galeria().unwrap().galeria.titulo, "Família Souza Lima");
    }

    #[test]
    fn email_pela_metade_e_recusado_no_campo_sem_ir_ao_site() {
        let porta = Arc::new(Gravadora::default());
        let tela = aberta(porta.clone());
        tela.abrir_formulario(Motivo::Editar);
        tela.campo_email.set("ana@x".into());
        tela.gravar_formulario();
        let estado = tela.estado_do_formulario();
        assert_eq!(estado.motivo, Some(Motivo::Editar), "fica aberto");
        assert_eq!(estado.recusa.map(|r| r.0), Some(Campo::Email));
        assert!(porta.gravados.lock().unwrap().is_empty());
    }

    #[test]
    fn avisar_sem_email_pede_o_email_grava_e_avisa() {
        let porta = Arc::new(Gravadora {
            canais: vec![EntregaNoCanal {
                canal: "whatsapp".into(),
                enviado: false,
                motivo: Some("fora da janela de 24 horas".into()),
            }],
            ..Gravadora::default()
        });
        let tela = aberta(porta.clone());
        tela.avisar_cliente();
        assert_eq!(tela.estado_do_formulario().motivo, Some(Motivo::ParaAvisar));
        assert_eq!(*porta.avisos.lock().unwrap(), 0, "sem e-mail não avisa");
        tela.campo_email.set(" ana@x.com ".into());
        tela.gravar_formulario();
        esperar(|| *porta.avisos.lock().unwrap() == 1);
        esperar(|| tela.avisos_pendentes().len() >= 3);
        let avisos = tela.avisos_pendentes();
        assert!(
            avisos
                .iter()
                .any(|a| a.texto == "Aviso enviado por e-mail (ana@x.com).")
        );
        assert!(
            avisos
                .iter()
                .any(|a| a.tom == Tone::Warning && a.texto.starts_with("WhatsApp ficou de fora"))
        );
        assert!(tela.tem_email());
    }

    #[test]
    fn sem_internet_o_formulario_fica_com_o_que_foi_digitado() {
        let porta = Arc::new(Gravadora {
            recusar: true,
            ..Gravadora::default()
        });
        let tela = aberta(porta);
        tela.abrir_formulario(Motivo::Editar);
        tela.campo_whatsapp.set("(47) 99999-8888".into());
        tela.gravar_formulario();
        esperar(|| !tela.estado_do_formulario().gravando);
        assert_eq!(tela.estado_do_formulario().motivo, Some(Motivo::Editar));
        assert_eq!(tela.campo_whatsapp.get(), "(47) 99999-8888");
        esperar(|| !tela.avisos_pendentes().is_empty());
        assert_eq!(tela.avisos_pendentes()[0].texto, SEM_INTERNET);
    }

    #[test]
    fn o_erro_do_site_vira_so_a_frase_dele() {
        assert_eq!(
            explicar(
                "Erro de infraestrutura: o site respondeu 503 Service Unavailable: o e-mail nao foi enviado: domínio reservado"
            ),
            "O e-mail nao foi enviado: domínio reservado"
        );
        assert_eq!(
            explicar("error sending request: connection refused"),
            SEM_INTERNET
        );
        assert_eq!(
            explicar("informe o e-mail do cliente"),
            "Informe o e-mail do cliente"
        );
    }

    #[test]
    fn o_resumo_do_aviso_e_o_do_app_de_sempre() {
        let canal = |nome: &str, enviado: bool| EntregaNoCanal {
            canal: nome.into(),
            enviado,
            motivo: None,
        };
        let (sucesso, falhas) = resumo_do_aviso(
            "ana@x.com",
            &[canal("whatsapp", true), canal("instagram", true)],
        );
        assert_eq!(
            sucesso,
            "Aviso enviado por e-mail, WhatsApp e Instagram (ana@x.com)."
        );
        assert!(falhas.is_empty());
        let (_, falhas) = resumo_do_aviso("", &[canal("telegram", false)]);
        assert_eq!(falhas, ["Telegram ficou de fora: sem motivo informado"]);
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
        // Os dados do cliente e o aviso (#84): grava, relê, avisa e devolve como estava.
        let antes = reaberta.galeria.clone();
        porta
            .atualizar(
                &galeria,
                &MudancaDaGaleria {
                    titulo: Some(format!("{} (teste)", antes.titulo)),
                    email: Some(Some("cliente.teste@exemplo.com".into())),
                    whatsapp: Some(Some("(47) 99999-8888".into())),
                    ..MudancaDaGaleria::default()
                },
            )
            .expect("gravar os dados do cliente");
        let gravada = porta.abrir(&galeria).expect("reler").galeria;
        assert_eq!(gravada.titulo, format!("{} (teste)", antes.titulo));
        assert_eq!(gravada.email.as_deref(), Some("cliente.teste@exemplo.com"));
        let aviso = porta.avisar(&galeria);
        println!("aviso: {aviso:?}");
        porta
            .atualizar(
                &galeria,
                &MudancaDaGaleria {
                    titulo: Some(antes.titulo.clone()),
                    email: Some(antes.email.clone()),
                    whatsapp: Some(antes.whatsapp.clone()),
                    ..MudancaDaGaleria::default()
                },
            )
            .expect("devolver os dados");
        // O site recebe o pedido; um destinatário de teste (exemplo.com) é barrado pela trava
        // dele, que nunca manda e-mail a domínio reservado, e a frase é a que o toast mostra.
        if let Err(erro) = aviso {
            assert!(
                explicar(&erro).starts_with("O e-mail nao foi enviado"),
                "{erro}"
            );
        }
        // Sem e-mail o site recusa o link e diz por quê: é a frase que o toast mostra.
        match porta.link(&galeria) {
            Ok(url) => assert!(url.starts_with("http")),
            Err(erro) => assert!(erro.contains("e-mail"), "{erro}"),
        }
    }
}
