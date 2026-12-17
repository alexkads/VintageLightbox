//! 📸 **O QR do bot da sessão** (#94, fase 1B, parte 3): o cartão "Bot da sessão" da sessão
//! aberta e o QR no canto da tela do cliente — o que o app de sempre faz em
//! `crates/ui-gpui/src/sessoes/qr_do_bot.rs`, com as peças do RCB.
//!
//! | Peça | Componente / história |
//! |---|---|
//! | O cartão (`Sessao`) | `Card` sem sombra: `Icon`, título, `Dot` "QR na tela do cliente", `Barcode::qr` de 160, quem chegou |
//! | O canto da tela do cliente (`TelaDoCliente`) | `Card` sem sombra de 300: `Barcode::qr` de 220, a frase e o código |
//! | "cliente iniciou a conversa" | `Toaster` (os avisos da sessão) |
//!
//! # Quem manda é o site
//!
//! `GET /pos-venda/galerias/{id}/bot` devolve o convite (código e link da página `/s/{codigo}`)
//! e quem chegou por qual canal. O app só desenha e acusa. As regras daqui são as do app de
//! sempre, copiadas sem mudar o código de lá (regra 0 da #51): os mesmos nomes e as mesmas
//! frases, para a mesma sessão aberta nas duas interfaces dizer a mesma coisa.
//!
//! # Quem liga e desliga o QR é o balconista
//!
//! A tecla `I`, e o indicador do cartão diz como está; abrir a tela do cliente religa. O cadastro concluído
//! não o tira (dono, 30/set/2026).
//!
//! ⚠️ O tempo real (`/eventos`) mora no `ui-gpui`: aqui o cartão relê a cada
//! [`RELEITURA`] enquanto a sessão está aberta.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use ravenrs::prelude::*;
use serde::Deserialize;

/// De quanto em quanto tempo o cartão relê o site, sem o tempo real.
pub const RELEITURA: Duration = Duration::from_secs(10);

/// O caminho da situação no site.
pub fn caminho_da_situacao(galeria_id: &str) -> String {
    format!("/pos-venda/galerias/{galeria_id}/bot")
}

/// O que `GET /pos-venda/galerias/{id}/bot` devolve (o que a Beta usa).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SituacaoDoBot {
    pub convite: ConviteDoBot,
    #[serde(default)]
    pub clientes: Vec<ClienteNoBot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ConviteDoBot {
    pub codigo: String,
    pub url: String,
}

/// Quem chegou pelo QR, por qual canal, e o que respondeu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ClienteNoBot {
    pub canal: String,
    #[serde(default)]
    pub nome: Option<String>,
    pub passo: String,
    #[serde(default)]
    pub nome_completo: Option<String>,
    /// RFC 3339 — só serve de chave.
    pub iniciado_em: String,
    /// RFC 3339 — muda a cada resposta.
    #[serde(default)]
    pub atualizado_em: String,
}

/// O canal pelo nome que o operador conhece.
pub fn nome_do_canal(canal: &str) -> &'static str {
    match canal {
        "whatsapp" => "WhatsApp",
        "instagram" => "Instagram",
        "telegram" => "Telegram",
        "messenger" => "Messenger",
        "web" => "chat do site",
        "formulario" => "formulário do site",
        _ => "bot",
    }
}

/// Em que pergunta o cliente está.
pub fn rotulo_do_passo(passo: &str) -> &'static str {
    match passo {
        "nome" => "respondendo o nome",
        "nome_da_sessao" => "respondendo o nome da sessão",
        "telefone" => "respondendo o telefone",
        "email" => "respondendo o e-mail",
        "como_conheceu" | "como_conheceu_detalhe" => "respondendo como conheceu",
        "escolher_galeria" => "escolhendo a sessão",
        "concluido" => "cadastro concluído",
        "interrompido" => "parou no meio (escreveu \"sair\")",
        _ => "conversando",
    }
}

/// O nome que deu, o do perfil, ou "Cliente".
pub fn quem_e(cliente: &ClienteNoBot) -> String {
    cliente
        .nome_completo
        .clone()
        .or_else(|| cliente.nome.clone())
        .unwrap_or_else(|| "Cliente".to_string())
}

/// O que merece interromper o operador entre duas leituras. A primeira leitura não é
/// novidade: é o estado que já existia.
pub fn novidades_do_bot(antes: Option<&[ClienteNoBot]>, depois: &[ClienteNoBot]) -> Vec<String> {
    let Some(antes) = antes else {
        return Vec::new();
    };
    let chave = |c: &ClienteNoBot| (c.canal.clone(), c.iniciado_em.clone());
    depois
        .iter()
        .filter_map(|c| match antes.iter().find(|v| chave(v) == chave(c)) {
            None => Some(format!(
                "{} iniciou a conversa pelo {}",
                quem_e(c),
                nome_do_canal(&c.canal)
            )),
            Some(velho) if velho.passo != "concluido" && c.passo == "concluido" => Some(format!(
                "{} concluiu o cadastro pelo {}",
                quem_e(c),
                nome_do_canal(&c.canal)
            )),
            Some(_) => None,
        })
        .collect()
}

/// O bot gravou algo novo na sessão entre duas leituras? É o que decide reler a sessão:
/// o e-mail que o cliente respondeu tem de chegar ao cabeçalho e ao "Avisar cliente".
pub fn mudou_algum_dado(antes: Option<&[ClienteNoBot]>, depois: &[ClienteNoBot]) -> bool {
    let Some(antes) = antes else {
        return false;
    };
    depois.iter().any(|c| {
        !antes.iter().any(|v| {
            v.canal == c.canal
                && v.iniciado_em == c.iniciado_em
                && v.atualizado_em == c.atualizado_em
        })
    })
}

/// O convite que a tela do cliente desenha no canto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConviteNaTela {
    pub codigo: String,
    pub url: String,
}

/// O que o cartão guarda.
#[derive(Clone, Debug)]
pub struct EstadoDoBot {
    pub situacao: Option<SituacaoDoBot>,
    /// Os clientes da leitura anterior — `None` antes da primeira.
    pub anteriores: Option<Vec<ClienteNoBot>>,
    /// O QR na tela do cliente.
    pub ligado: bool,
    /// A última leitura falhou: a frase, para o cartão.
    pub erro: Option<String>,
    /// A tela do cliente estava aberta no desenho anterior (abrir religa).
    pub cliente_aberta: bool,
}

impl Default for EstadoDoBot {
    /// Nasce **ligado**: é a sessão que começa, e o QR está lá para isso.
    fn default() -> Self {
        Self {
            situacao: None,
            anteriores: None,
            ligado: true,
            erro: None,
            cliente_aberta: false,
        }
    }
}

/// O que uma leitura trouxe, para quem a pediu agir: avisar e reler a sessão.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Leitura {
    pub novidades: Vec<String>,
    pub reler_a_sessao: bool,
}

/// O bot de uma sessão aberta. `Clone` divide o mesmo estado.
#[derive(Clone, Debug, Default)]
pub struct BotDaSessao {
    pub estado: Arc<Mutex<EstadoDoBot>>,
}

impl BotDaSessao {
    pub fn ler(&self) -> EstadoDoBot {
        self.estado.lock().map(|e| e.clone()).unwrap_or_default()
    }

    #[cfg(test)]
    pub fn ligado(&self) -> bool {
        self.ler().ligado
    }

    /// Recebe o que o site respondeu e diz o que fazer com isso.
    pub fn receber(&self, resposta: Result<serde_json::Value, String>) -> Leitura {
        let Ok(mut e) = self.estado.lock() else {
            return Leitura::default();
        };
        let situacao = resposta.and_then(|v| {
            serde_json::from_value::<SituacaoDoBot>(v)
                .map_err(|_| "O site mandou o bot num formato que esta versão não lê.".to_string())
        });
        match situacao {
            Ok(situacao) => {
                let leitura = Leitura {
                    novidades: novidades_do_bot(e.anteriores.as_deref(), &situacao.clientes),
                    reler_a_sessao: mudou_algum_dado(e.anteriores.as_deref(), &situacao.clientes),
                };
                e.anteriores = Some(situacao.clientes.clone());
                e.situacao = Some(situacao);
                e.erro = None;
                leitura
            }
            Err(frase) => {
                e.erro = Some(frase);
                Leitura::default()
            }
        }
    }

    /// A tecla `I` e o indicador do cartão. Devolve como ficou.
    pub fn alternar(&self) -> bool {
        let Ok(mut e) = self.estado.lock() else {
            return true;
        };
        e.ligado = !e.ligado;
        e.ligado
    }

    /// A tela do cliente abriu agora? Religa o QR — o balconista o desliga de novo se quiser.
    pub fn ver_a_tela_do_cliente(&self, aberta: bool) {
        if let Ok(mut e) = self.estado.lock() {
            if aberta && !e.cliente_aberta {
                e.ligado = true;
            }
            e.cliente_aberta = aberta;
        }
    }

    /// O convite do canto da tela do cliente — `None` desligado ou antes da primeira leitura.
    pub fn para_a_tela_do_cliente(&self) -> Option<ConviteNaTela> {
        let e = self.ler();
        if !e.ligado {
            return None;
        }
        e.situacao.map(|s| ConviteNaTela {
            codigo: s.convite.codigo,
            url: s.convite.url,
        })
    }

    /// Lê agora e de [`RELEITURA`] em [`RELEITURA`] numa thread, enquanto `vida` existir.
    /// `ler` busca no site; `depois` recebe o que cada leitura trouxe.
    pub fn acompanhar(
        &self,
        vida: Weak<()>,
        ler: impl Fn() -> Result<serde_json::Value, String> + Send + 'static,
        depois: impl Fn(Leitura) + Send + 'static,
    ) {
        let bot = self.clone();
        std::thread::spawn(move || {
            while vida.upgrade().is_some() {
                let leitura = bot.receber(ler());
                depois(leitura);
                std::thread::sleep(RELEITURA);
            }
        });
    }

    /// O cartão "Bot da sessão" (prancheta `Sessao`, painel da direita).
    pub fn cartao(&self) -> impl View + use<> {
        let e = self.ler();
        let titulo = HStack::new((
            Icon::new(IconName::Bot).color(Semantic::InkMuted),
            Text::new("Bot da sessão").style(TextStyle::Headline),
        ))
        .spacing(8.0)
        .align(Align::Center);
        let mut pecas: Vec<AnyView> = vec![Box::new(titulo)];
        let indicador = HStack::new((
            Dot::new()
                .tone(if e.ligado {
                    Tone::Success
                } else {
                    Tone::Neutral
                })
                .label(if e.ligado { "Ligado" } else { "Desligado" }),
            Text::new("QR na tela do cliente:").style(TextStyle::Caption),
            Text::new(if e.ligado { "ligado" } else { "desligado" })
                .style(TextStyle::Caption)
                .font_weight(Weight::SEMIBOLD),
        ))
        .spacing(6.0)
        .align(Align::Center);
        pecas.push(Box::new(
            indicador.tooltip("A tecla I liga e desliga o QR na tela do cliente"),
        ));
        match (&e.situacao, &e.erro) {
            (Some(s), _) => {
                pecas.push(Box::new(
                    Text::new(format!("código {}", s.convite.codigo))
                        .style(TextStyle::Caption)
                        .foreground(Semantic::InkMuted),
                ));
                pecas.push(Box::new(
                    HStack::new((Barcode::qr(s.convite.url.clone())
                        .size(160.0, 160.0)
                        .alt(format!("QR do bot da sessão, código {}", s.convite.codigo)),))
                    .justify(Justify::Center),
                ));
                if s.clientes.is_empty() {
                    pecas.push(Box::new(
                        Text::new("Ninguém leu o QR ainda.")
                            .style(TextStyle::Caption)
                            .foreground(Semantic::InkMuted),
                    ));
                }
                for c in &s.clientes {
                    pecas.push(Box::new(
                        VStack::new((
                            Text::new(format!("{} · {}", quem_e(c), nome_do_canal(&c.canal)))
                                .style(TextStyle::Body)
                                .truncate(),
                            Text::new(rotulo_do_passo(&c.passo))
                                .style(TextStyle::Caption)
                                .foreground(Semantic::InkMuted),
                        ))
                        .spacing(0.0)
                        .align(Align::Start),
                    ));
                }
            }
            (None, Some(frase)) => pecas.push(Box::new(
                Text::new(frase.clone())
                    .style(TextStyle::Caption)
                    .foreground(Semantic::Warning),
            )),
            (None, None) => pecas.push(Box::new(
                HStack::new((Spinner::new(),)).justify(Justify::Center),
            )),
        }
        Card::new(VStack::new(pecas).spacing(10.0).align(Align::Stretch))
            .padding(16.0)
            .no_shadow()
    }
}

/// O QR no canto da tela do cliente (prancheta `TelaDoCliente`).
pub fn canto_da_tela_do_cliente(convite: &ConviteNaTela) -> impl View + use<> {
    Card::new(
        VStack::new((
            Barcode::qr(convite.url.clone())
                .size(220.0, 220.0)
                .alt(format!("QR do bot, código {}", convite.codigo)),
            Text::new("Aponte a câmera do celular para receber suas fotos")
                .style(TextStyle::Body)
                .align(TextAlign::Center),
            Text::new(convite.codigo.clone())
                .style(TextStyle::Caption)
                .foreground(Semantic::InkMuted),
        ))
        .spacing(10.0)
        .align(Align::Center)
        .width(260.0),
    )
    .padding(20.0)
    .no_shadow()
}

#[cfg(test)]
pub mod testes {
    use super::*;

    pub fn situacao(clientes: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "convite": { "codigo": "RF-DBWS69", "url": "https://recordarfotos.com.br/s/RF-DBWS69", "expira_em": "2026-12-18T03:00:00Z" },
            "qr": [[true]],
            "clientes": clientes,
            "pode_chamar": false
        })
    }

    fn cliente(passo: &str, atualizado: &str) -> serde_json::Value {
        serde_json::json!({
            "canal": "whatsapp", "nome": "Maria", "passo": passo, "nome_completo": null,
            "iniciado_em": "2026-12-17T12:00:00Z", "atualizado_em": atualizado
        })
    }

    #[test]
    fn a_primeira_leitura_nao_e_novidade_e_quem_chega_vira_aviso() {
        let bot = BotDaSessao::default();
        let primeira = bot.receber(Ok(situacao(serde_json::json!([]))));
        assert_eq!(primeira, Leitura::default());
        let chegou = bot.receber(Ok(situacao(serde_json::json!([cliente("nome", "t1")]))));
        assert_eq!(
            chegou.novidades,
            vec!["Maria iniciou a conversa pelo WhatsApp"]
        );
        assert!(chegou.reler_a_sessao);
        let igual = bot.receber(Ok(situacao(serde_json::json!([cliente("nome", "t1")]))));
        assert_eq!(
            igual,
            Leitura::default(),
            "nada mudou, nada a avisar nem a reler"
        );
        let fim = bot.receber(Ok(situacao(serde_json::json!([cliente(
            "concluido",
            "t2"
        )]))));
        assert_eq!(
            fim.novidades,
            vec!["Maria concluiu o cadastro pelo WhatsApp"]
        );
        assert!(fim.reler_a_sessao);
    }

    #[test]
    fn o_qr_nasce_ligado_a_tecla_alterna_e_abrir_a_tela_do_cliente_religa() {
        let bot = BotDaSessao::default();
        assert_eq!(
            bot.para_a_tela_do_cliente(),
            None,
            "sem leitura, nada a desenhar"
        );
        bot.receber(Ok(situacao(serde_json::json!([]))));
        assert_eq!(
            bot.para_a_tela_do_cliente().map(|c| c.codigo),
            Some("RF-DBWS69".into())
        );
        assert!(!bot.alternar());
        assert_eq!(bot.para_a_tela_do_cliente(), None);
        bot.ver_a_tela_do_cliente(true);
        assert!(bot.ligado(), "abrir a tela do cliente religa");
        assert!(!bot.alternar());
        bot.ver_a_tela_do_cliente(true);
        assert!(!bot.ligado(), "só a abertura religa, não cada desenho");
    }

    #[test]
    fn a_leitura_que_falha_guarda_a_frase_e_mantem_o_que_tinha() {
        let bot = BotDaSessao::default();
        bot.receber(Ok(situacao(serde_json::json!([]))));
        bot.receber(Err("Sem internet.".into()));
        let e = bot.ler();
        assert_eq!(e.erro.as_deref(), Some("Sem internet."));
        assert!(e.situacao.is_some(), "o QR que já estava continua");
        bot.receber(Ok(serde_json::json!({ "outro": 1 })));
        assert!(bot.ler().erro.unwrap().contains("formato"));
    }

    #[test]
    fn os_nomes_sao_os_do_app_de_sempre() {
        assert_eq!(nome_do_canal("web"), "chat do site");
        assert_eq!(nome_do_canal("formulario"), "formulário do site");
        assert_eq!(rotulo_do_passo("email"), "respondendo o e-mail");
        assert_eq!(rotulo_do_passo("qualquer"), "conversando");
    }
}
