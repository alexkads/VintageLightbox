//! 🤝 **A negociação no balcão** (#92, fase 1B, parte 2): o que o cliente acertou ao levar a
//! foto na hora — o diálogo de `crates/ui-gpui/src/balcao/tela.rs`, com as peças do RCB.
//!
//! | Peça | Componente / história |
//! |---|---|
//! | O diálogo (`Balcao`) | `Dialog` de 540, título e descrição |
//! | Os quatro tipos | `CardView` Single, 220 × 72, rótulo e dica de `negociacao::Tipo` |
//! | O que o tipo pede (`BalcaoParceiro`) | `FormLayout`: `Select` do site, `TextField` do cupom, `NumberField::money` com a faixa ao lado, `TextField` do motivo |
//! | Botões | `Button` Secondary "Cancelar", Primary "Salvar", Ghost "Remover negociação" |
//! | "Remover a negociação?" | `ConfirmDialog` |
//!
//! # As regras não moram aqui
//!
//! Quem decide o que falta, o que se grava e como se lê de volta é
//! `biblioteca_core::negociacao`, a mesma do app de sempre e do `negociacao-dialog.tsx` do
//! site. 🔒 Nada aqui muda o preço de venda: grava-se `preco_negociado` e
//! `observacao_da_negociacao`, o registro do que já aconteceu.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use biblioteca_core::dinheiro;
use biblioteca_core::negociacao::{self, Gravavel, Negociacao, PARCEIROS, Tipo};
use domain::services::pos_venda::MudancaDaFoto;
use ravenrs::prelude::*;

/// O toast quando só há foto à venda na escolha.
pub const SO_A_LEVADA_SE_NEGOCIA: &str =
    "Só a foto levada se negocia: sinalize com P antes de negociar.";

/// Com o que o diálogo abre: o que o `Abertura` do app de sempre leva, e as fotos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abertura {
    /// "Negociação desta foto", ou "Negociação de 3 fotos".
    pub titulo: String,
    /// O que já está gravado, lido de volta; o vazio quando não há nada.
    pub inicial: Negociacao,
    /// O preço da faixa, ao lado do valor. `None` em lote de faixas misturadas.
    pub preco_da_faixa: Option<i64>,
    /// Já há negociação gravada: mostra "Remover negociação".
    pub existente: bool,
    /// Os ids do site que recebem a negociação.
    pub alvos: Vec<String>,
}

/// Uma foto como a negociação a enxerga.
#[derive(Clone, Debug)]
pub struct FotoNegociavel {
    pub id: String,
    pub preco_negociado: Option<i64>,
    pub observacao: Option<String>,
    pub preco_da_faixa: Option<i64>,
}

impl FotoNegociavel {
    fn tem_negociacao(&self) -> bool {
        self.preco_negociado.is_some()
            || self
                .observacao
                .as_deref()
                .is_some_and(|o| !o.trim().is_empty())
    }
}

/// A abertura do `pedir_negociacao` do app de sempre: uma foto abre com o que está
/// gravado; o lote abre vazio, com a faixa só se ela é a mesma para todas.
pub fn abertura(fotos: &[FotoNegociavel], uma: bool) -> Option<Abertura> {
    let alvos: Vec<String> = fotos.iter().map(|f| f.id.clone()).collect();
    match fotos {
        [] => None,
        [foto] if uma => {
            let existente = foto.tem_negociacao();
            Some(Abertura {
                titulo: "Negociação desta foto".into(),
                inicial: if existente {
                    negociacao::interpretar(foto.preco_negociado, foto.observacao.as_deref())
                } else {
                    Negociacao::default()
                },
                preco_da_faixa: foto.preco_da_faixa,
                existente,
                alvos,
            })
        }
        _ => {
            let faixas: BTreeSet<Option<i64>> = fotos.iter().map(|f| f.preco_da_faixa).collect();
            Some(Abertura {
                titulo: format!(
                    "Negociação de {} foto{}",
                    fotos.len(),
                    if fotos.len() > 1 { "s" } else { "" }
                ),
                inicial: Negociacao::default(),
                preco_da_faixa: if faixas.len() == 1 {
                    faixas.into_iter().next().flatten()
                } else {
                    None
                },
                existente: fotos.iter().any(FotoNegociavel::tem_negociacao),
                alvos,
            })
        }
    }
}

/// O que vai ao site. `None` remove: os dois campos voltam a vazio, e a foto volta ao
/// preço da faixa — o que é diferente de "não mexer".
pub fn mudanca(valor: Option<&Gravavel>) -> MudancaDaFoto {
    let (preco, observacao) = match valor {
        Some(g) => (
            g.preco_negociado.map(centavos_em_decimal),
            g.observacao.clone(),
        ),
        None => (None, None),
    };
    MudancaDaFoto {
        preco_negociado: Some(preco),
        observacao_da_negociacao: Some(observacao),
        ..MudancaDaFoto::default()
    }
}

/// O decimal em texto que a API fala (`"15.00"`), como o app de sempre.
pub fn centavos_em_decimal(centavos: i64) -> String {
    format!("{}.{:02}", centavos / 100, (centavos % 100).abs())
}

/// O que a thread que grava mexe: aberto, gravando e a frase de recusa.
#[derive(Clone, Debug, Default)]
pub struct Envio {
    pub aberto: bool,
    pub gravando: bool,
    pub erro: Option<String>,
}

/// O estado do diálogo de uma sessão.
#[derive(Clone)]
pub struct DialogoDoBalcao {
    pub envio: Arc<Mutex<Envio>>,
    titulo: State<String>,
    alvos: State<Vec<String>>,
    preco_da_faixa: State<Option<i64>>,
    existente: State<bool>,
    tipo: State<BTreeSet<usize>>,
    parceiro: State<usize>,
    preco: State<Option<i64>>,
    cupom: State<String>,
    motivo: State<String>,
    pergunta: ConfirmDialog,
}

impl Default for DialogoDoBalcao {
    fn default() -> Self {
        Self {
            envio: Arc::default(),
            titulo: State::new(String::new()),
            alvos: State::new(Vec::new()),
            preco_da_faixa: State::new(None),
            existente: State::new(false),
            tipo: State::new(BTreeSet::from([0])),
            parceiro: State::new(0),
            preco: State::new(None),
            cupom: State::new(String::new()),
            motivo: State::new(String::new()),
            pergunta: ConfirmDialog::new(),
        }
    }
}

impl std::fmt::Debug for DialogoDoBalcao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DialogoDoBalcao")
            .field("aberto", &self.aberto())
            .finish_non_exhaustive()
    }
}

impl DialogoDoBalcao {
    pub fn aberto(&self) -> bool {
        self.envio.lock().is_ok_and(|e| e.aberto)
    }

    fn estado(&self) -> Envio {
        self.envio.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// Abre com o que está gravado (uma foto) ou vazio (o lote).
    pub fn abrir(&self, a: Abertura) {
        let Abertura {
            titulo,
            inicial,
            preco_da_faixa,
            existente,
            alvos,
        } = a;
        self.titulo.set(titulo);
        self.alvos.set(alvos);
        self.preco_da_faixa.set(preco_da_faixa);
        self.existente.set(existente);
        let indice = Tipo::TODOS
            .iter()
            .position(|t| *t == inicial.tipo)
            .unwrap_or(0);
        self.tipo.set(BTreeSet::from([indice]));
        self.parceiro.set(
            PARCEIROS
                .iter()
                .position(|p| *p == inicial.parceiro)
                .unwrap_or(0),
        );
        self.preco.set(match inicial.tipo {
            Tipo::Cortesia => None,
            _ => inicial.preco,
        });
        self.cupom.set(inicial.cupom);
        self.motivo.set(inicial.motivo);
        if let Ok(mut e) = self.envio.lock() {
            *e = Envio {
                aberto: true,
                gravando: false,
                erro: None,
            };
        }
    }

    pub fn fechar(&self) {
        if let Ok(mut e) = self.envio.lock()
            && !e.gravando
        {
            *e = Envio::default();
        }
    }

    /// O tipo escolhido no `CardView`.
    pub fn tipo(&self) -> Tipo {
        self.tipo
            .get()
            .into_iter()
            .next()
            .and_then(|i| Tipo::TODOS.get(i).copied())
            .unwrap_or(Tipo::Cortesia)
    }

    /// O que a tela tem agora, como o core o lê.
    pub fn negociacao(&self) -> Negociacao {
        let tipo = self.tipo();
        Negociacao {
            tipo,
            preco: if tipo == Tipo::Cortesia {
                Some(0)
            } else {
                self.preco.get()
            },
            parceiro: PARCEIROS
                .get(self.parceiro.get())
                .copied()
                .unwrap_or(PARCEIROS[0])
                .to_owned(),
            cupom: self.cupom.get(),
            motivo: self.motivo.get(),
        }
    }

    /// "Salvar": o core decide se falta alguma coisa, e a recusa aparece aqui sem ida ao
    /// site. Devolve o que gravar, ou `None` com a frase já no diálogo.
    pub fn pronto(&self) -> Option<Gravavel> {
        match negociacao::montar(&self.negociacao()) {
            Ok(gravavel) => Some(gravavel),
            Err(falta) => {
                self.recusar(falta);
                None
            }
        }
    }

    pub fn recusar(&self, frase: String) {
        if let Ok(mut e) = self.envio.lock() {
            e.erro = Some(frase);
            e.gravando = false;
        }
    }

    /// Marca o envio: os botões desligam até o site responder.
    pub fn comecar(&self) {
        if let Ok(mut e) = self.envio.lock() {
            e.erro = None;
            e.gravando = true;
        }
    }

    /// 🧪 Escolhe o tipo, o site, o valor, o cupom e o motivo, como se clicados e digitados.
    #[cfg(test)]
    pub fn preencher(
        &self,
        tipo: Tipo,
        parceiro: usize,
        preco: Option<i64>,
        cupom: &str,
        motivo: &str,
    ) {
        let indice = Tipo::TODOS.iter().position(|t| *t == tipo).unwrap_or(0);
        self.tipo.set(BTreeSet::from([indice]));
        self.parceiro.set(parceiro);
        self.preco.set(preco);
        self.cupom.set(cupom.to_owned());
        self.motivo.set(motivo.to_owned());
    }

    /// O diálogo (pranchetas `Balcao` e `BalcaoParceiro`). `gravar` recebe as fotos e o
    /// que gravar; `None` remove. Não desenha nada fechado.
    pub fn vista(&self, gravar: Rc<dyn Fn(Vec<String>, Option<Gravavel>)>) -> impl View + use<> {
        VStack::new((self.dialogo(gravar.clone()), self.pergunta.clone()))
    }

    fn dialogo(&self, gravar: Rc<dyn Fn(Vec<String>, Option<Gravavel>)>) -> Dialog {
        let envio = self.estado();
        let tipo = self.tipo();
        let tipos = CardView::new(Tipo::TODOS.len(), |i| -> AnyView {
            let t = Tipo::TODOS[i];
            Box::new(
                VStack::new((
                    Text::new(t.rotulo()).style(TextStyle::Headline),
                    Text::new(t.dica())
                        .style(TextStyle::Caption)
                        .foreground(Semantic::InkMuted),
                ))
                .spacing(0.0)
                // Rótulo e dica de duas linhas cabem nos 72 da prancheta.
                .padding((6.0, 12.0))
                .align(Align::Stretch),
            )
        })
        .card_width(220.0)
        .card_height(72.0)
        .height(160.0)
        .selection_mode(SelectionMode::Single)
        .selection(self.tipo.binding())
        .card_name(|i| Tipo::TODOS[i].rotulo().to_owned())
        .label("Tipo de negociação");

        let mut grupo = FormGroup::new().columns(if tipo == Tipo::Parceiro { 2 } else { 1 });
        if tipo == Tipo::Parceiro {
            grupo = grupo
                .field(FormField::new(
                    "Site",
                    Select::new(self.parceiro.binding(), PARCEIROS).label("Site parceiro"),
                ))
                .field(FormField::new(
                    "Cupom",
                    TextField::new(self.cupom.binding())
                        .placeholder("o código que o cliente trouxe")
                        .autofocus(),
                ));
        }
        let mut formulario = FormLayout::new().columns(1).group(grupo);
        if tipo != Tipo::Cortesia {
            let rotulo = match tipo {
                Tipo::Desconto => "Quanto foi cobrado",
                Tipo::Parceiro => "Quanto pagou lá (se souber)",
                _ => "Valor cobrado (se houver)",
            };
            let mut valor: Vec<AnyView> = vec![Box::new(
                NumberField::money(self.preco.binding(), "R$ ")
                    .placeholder("0,00")
                    .width(160.0),
            )];
            if let Some(faixa) = self.preco_da_faixa.get() {
                valor.push(Box::new(
                    Text::new(format!("preço da faixa: {}", dinheiro::formatar(faixa)))
                        .style(TextStyle::Caption)
                        .foreground(Semantic::InkMuted),
                ));
            }
            formulario = formulario.group(FormGroup::new().columns(1).field(FormField::new(
                rotulo,
                HStack::new(valor).spacing(8.0).align(Align::Center),
            )));
        }
        let (rotulo_do_motivo, dica) = match tipo {
            Tipo::Outro => ("O que foi combinado", "ex.: troca por indicação de cliente"),
            Tipo::Cortesia => ("Motivo (opcional)", "aniversário, indicação, brinde…"),
            _ => ("Motivo (opcional)", "opcional"),
        };
        let mut motivo = TextField::new(self.motivo.binding()).placeholder(dica);
        if tipo != Tipo::Parceiro && tipo != Tipo::Desconto {
            motivo = motivo.autofocus();
        }
        formulario = formulario.group(
            FormGroup::new()
                .columns(1)
                .field(FormField::new(rotulo_do_motivo, motivo).error_text(envio.erro.clone())),
        );

        let mut botoes: Vec<AnyView> = Vec::new();
        if self.existente.get() {
            let (pergunta, alvos, gravar, dialogo) = (
                self.pergunta.clone(),
                self.alvos.clone(),
                gravar.clone(),
                self.clone(),
            );
            botoes.push(Box::new(
                Button::new("Remover negociação")
                    .style(ButtonStyle::Ghost)
                    .disabled(envio.gravando)
                    .on_click(move || {
                        let (alvos, gravar, dialogo) = (alvos.clone(), gravar.clone(), dialogo.clone());
                        pergunta.ask(
                            "Remover a negociação?",
                            "O registro do que foi combinado no balcão — tipo, valor e motivo — é apagado.",
                            "Remover",
                            move || {
                                dialogo.comecar();
                                gravar(alvos.get(), None);
                            },
                        );
                    }),
            ));
        }
        botoes.push(Box::new(Spacer::new()));
        let cancelar = self.clone();
        botoes.push(Box::new(
            Button::new("Cancelar")
                .style(ButtonStyle::Secondary)
                .disabled(envio.gravando)
                .on_click(move || cancelar.fechar()),
        ));
        let salvar = self.clone();
        botoes.push(Box::new(
            Button::new(if envio.gravando {
                "Salvando…"
            } else {
                "Salvar"
            })
            .shortcut("Enter")
            .loading(envio.gravando)
            .disabled(envio.gravando)
            .on_click(move || {
                if let Some(gravavel) = salvar.pronto() {
                    salvar.comecar();
                    gravar(salvar.alvos.get(), Some(gravavel));
                }
            }),
        ));

        let (lendo, fechando) = (self.envio.clone(), self.clone());
        let aberto = Binding::new(
            move || lendo.lock().is_ok_and(|e| e.aberto),
            move |abrir: bool| {
                if !abrir {
                    fechando.fechar();
                }
            },
        );
        Dialog::new(aberto, self.titulo.get())
            .description("O que foi combinado no balcão. Não muda o preço da compra online.")
            .width(540.0)
            .close_label("Fechar")
            .content(
                VStack::new((
                    tipos,
                    formulario,
                    HStack::new(botoes).spacing(8.0).align(Align::Center),
                ))
                .spacing(16.0)
                .align(Align::Stretch),
            )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn foto(
        id: &str,
        preco: Option<i64>,
        observacao: Option<&str>,
        faixa: Option<i64>,
    ) -> FotoNegociavel {
        FotoNegociavel {
            id: id.into(),
            preco_negociado: preco,
            observacao: observacao.map(str::to_owned),
            preco_da_faixa: faixa,
        }
    }

    #[test]
    fn uma_foto_abre_com_o_que_esta_gravado() {
        let a = abertura(
            &[foto(
                "f1",
                None,
                Some("TchêOfertas — cupom 123"),
                Some(4000),
            )],
            true,
        )
        .unwrap();
        assert_eq!(a.titulo, "Negociação desta foto");
        assert!(a.existente);
        assert_eq!(a.inicial.tipo, Tipo::Parceiro);
        assert_eq!(a.inicial.cupom, "123");
        assert_eq!(a.preco_da_faixa, Some(4000));
        let nova = abertura(&[foto("f1", None, None, Some(4000))], true).unwrap();
        assert!(!nova.existente);
        assert_eq!(nova.inicial, Negociacao::default());
    }

    #[test]
    fn o_lote_abre_vazio_e_a_faixa_so_se_for_a_mesma() {
        let mesma = abertura(
            &[
                foto("f1", None, None, Some(4000)),
                foto("f2", Some(0), Some("Cortesia"), Some(4000)),
            ],
            false,
        )
        .unwrap();
        assert_eq!(mesma.titulo, "Negociação de 2 fotos");
        assert_eq!(mesma.inicial, Negociacao::default());
        assert_eq!(mesma.preco_da_faixa, Some(4000));
        assert!(mesma.existente, "uma delas já tem: aparece o Remover");
        let misturada = abertura(
            &[
                foto("f1", None, None, Some(4000)),
                foto("f2", None, None, Some(2900)),
            ],
            false,
        )
        .unwrap();
        assert_eq!(misturada.preco_da_faixa, None);
        assert!(abertura(&[], true).is_none());
    }

    #[test]
    fn a_cortesia_grava_zero_e_o_texto_do_formato() {
        let d = DialogoDoBalcao::default();
        d.abrir(abertura(&[foto("f1", None, None, None)], true).unwrap());
        d.preencher(Tipo::Cortesia, 0, Some(1234), "", "");
        let g = d.pronto().unwrap();
        let m = mudanca(Some(&g));
        assert_eq!(
            m.preco_negociado,
            Some(Some("0.00".into())),
            "cortesia ignora o valor digitado"
        );
        assert_eq!(m.observacao_da_negociacao, Some(Some("Cortesia".into())));
        assert_eq!(m.estado, None, "nada além da negociação muda");
    }

    #[test]
    fn o_desconto_sem_valor_e_recusado_sem_ir_ao_site() {
        let d = DialogoDoBalcao::default();
        d.abrir(abertura(&[foto("f1", None, None, None)], true).unwrap());
        d.preencher(Tipo::Desconto, 0, None, "", "");
        assert!(d.pronto().is_none());
        assert_eq!(
            d.estado().erro.as_deref(),
            Some("Informe quanto foi cobrado.")
        );
        d.preencher(Tipo::Desconto, 0, Some(1550), "", "indicação");
        let m = mudanca(Some(&d.pronto().unwrap()));
        assert_eq!(m.preco_negociado, Some(Some("15.50".into())));
        assert_eq!(
            m.observacao_da_negociacao,
            Some(Some("Desconto — indicação".into()))
        );
    }

    #[test]
    fn o_parceiro_grava_o_site_e_o_cupom() {
        let d = DialogoDoBalcao::default();
        d.abrir(abertura(&[foto("f1", None, None, None)], true).unwrap());
        d.preencher(Tipo::Parceiro, 0, None, "123", "");
        let m = mudanca(Some(&d.pronto().unwrap()));
        assert_eq!(m.preco_negociado, Some(None), "sem o valor: vale a faixa");
        assert_eq!(
            m.observacao_da_negociacao,
            Some(Some("TchêOfertas — cupom 123".into()))
        );
    }

    #[test]
    fn remover_apaga_os_dois_campos() {
        let m = mudanca(None);
        assert_eq!(m.preco_negociado, Some(None));
        assert_eq!(m.observacao_da_negociacao, Some(None));
    }

    #[test]
    fn gravando_o_dialogo_nao_fecha() {
        let d = DialogoDoBalcao::default();
        d.abrir(abertura(&[foto("f1", None, None, None)], true).unwrap());
        d.comecar();
        d.fechar();
        assert!(d.aberto(), "o Cancelar e o X esperam o site responder");
        d.recusar("sem internet".into());
        d.fechar();
        assert!(!d.aberto());
    }
}
