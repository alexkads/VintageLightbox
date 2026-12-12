//! 🖼️ A tela da Projeção (prancha P1, com o diálogo P3 e o andamento P4), só com componentes do
//! RavenRS, dentro da casca da Beta.
//!
//! | Peça da prancha | Componente do RCB |
//! |---|---|
//! | Cabeçalho (título, subtítulo, Beta, Gerar vídeo…) | `PageHeader` compact + `Badge` + `Button` |
//! | Navegador · Modelos | `RadioGroup` com os 4 modelos + `Text` da descrição |
//! | Palco | `VideoPreview` com os quadros do motor (640 px) |
//! | Tira de filme | `Filmstrip` `reorderable` com `Image` de cada foto revelada |
//! | Ajustes | `Slider` em linha (segundos por slide) |
//! | Fotos revelando / gerando | `ProgressBar` |
//! | P3 · Gerar vídeo | `Dialog` + `Checkbox` das versões + "Salvar em" |
//! | Vídeo pronto | `Toaster` + lista dos prontos com "Abrir a pasta" |

use std::collections::BTreeSet;
use std::sync::Arc;

use ravenrs::prelude::*;

use super::motor::{Formato, Modelo, SEGUNDOS_POR_SLIDE};
use super::projetor::{self, Fotos, Geracao, Montagem, Previa, Projetor};

/// O estado da tela de uma Projeção aberta.
#[derive(Clone)]
pub struct TelaDaProjecao {
    pub projetor: Arc<Projetor>,
    modelo: State<usize>,
    segundos: State<f32>,
    /// A ordem do carrossel: índices nas fotos prontas.
    ordem: State<Vec<usize>>,
    selecionadas: State<BTreeSet<usize>>,
    tocando: State<bool>,
    posicao: State<u64>,
    dialogo: State<bool>,
    versoes: [State<bool>; 3],
}

impl std::fmt::Debug for TelaDaProjecao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelaDaProjecao").finish_non_exhaustive()
    }
}

impl TelaDaProjecao {
    pub fn new(projetor: Arc<Projetor>) -> Self {
        Self {
            projetor,
            modelo: State::new(0),
            segundos: State::new(SEGUNDOS_POR_SLIDE as f32),
            ordem: State::new(Vec::new()),
            selecionadas: State::new(BTreeSet::new()),
            tocando: State::new(false),
            posicao: State::new(0),
            dialogo: State::new(false),
            versoes: [State::new(true), State::new(true), State::new(false)],
        }
    }

    fn modelo(&self) -> Modelo {
        Modelo::TODOS[self.modelo.get().min(Modelo::TODOS.len() - 1)]
    }

    /// A montagem que a tela mostra agora, com as fotos prontas.
    fn montagem(&self, prontas: &[super::fotos::FotoDaProjecao]) -> Montagem {
        let mut ordem = self.ordem.get();
        if ordem.len() != prontas.len() {
            ordem = (0..prontas.len()).collect();
            self.ordem.set(ordem.clone());
        }
        Montagem {
            modelo: self.modelo(),
            segundos: f64::from(self.segundos.get()).max(1.0),
            ordem: ordem
                .iter()
                .filter_map(|&i| prontas.get(i).map(|f| f.id.clone()))
                .collect(),
        }
    }

    /// Os avisos do projetor viram toasts.
    pub fn avisos(&self, toasts: &Toasts) {
        for aviso in self.projetor.avisos() {
            let tom = if aviso.erro {
                Tone::Danger
            } else {
                Tone::Success
            };
            toasts.show(aviso.titulo, aviso.texto, tom);
        }
    }

    /// O cabeçalho da Projeção, no lugar do das Sessões.
    pub fn cabecalho<F: Fn() + 'static, T: Fn() + 'static>(
        &self,
        ao_voltar: F,
        ao_trocar: T,
        barra: SidebarState,
    ) -> impl View + use<F, T> {
        let quantas = match self.projetor.ler(|e| e.fotos.clone()) {
            Some(Fotos::Prontas(f)) => format!("Projeção · {} fotos", f.len()),
            Some(Fotos::Revelando(feitas, total)) => {
                format!("Projeção · revelando {feitas} de {total}")
            }
            _ => "Projeção".to_owned(),
        };
        let pode_gerar = matches!(
            self.projetor.ler(|e| e.fotos.clone()),
            Some(Fotos::Prontas(_))
        );
        let dialogo = self.dialogo.clone();
        HStack::new((
            SidebarTrigger::new(barra),
            Divider::vertical(),
            PageHeader::new(self.projetor.titulo.clone())
                .description(quantas)
                .badge(Badge::new("Beta").tone(Tone::Neutral))
                .action(
                    Button::new("Sessões")
                        .style(ButtonStyle::Secondary)
                        .icon(IconName::ArrowLeft)
                        .on_click(ao_voltar),
                )
                .action(
                    Button::new("Trocar fotos")
                        .style(ButtonStyle::Secondary)
                        .icon(IconName::Image)
                        .on_click(ao_trocar),
                )
                .action(
                    Button::new("Gerar vídeo…")
                        .icon(IconName::Video)
                        .disabled(!pode_gerar)
                        .on_click(move || dialogo.set(true)),
                )
                .compact(),
        ))
        .spacing(12.0)
        .align(Align::Center)
        .height(56.0)
        .padding((0.0, 16.0))
    }

    /// O texto do centro da barra de rodapé: o que o projetor está fazendo.
    pub fn no_rodape(&self) -> String {
        let estado = self.projetor.ler(|e| (e.geracao.clone(), e.previa.clone()));
        match estado {
            Some((
                Geracao::Gerando {
                    atual,
                    total,
                    formato,
                    fracao,
                    ..
                },
                _,
            )) => format!(
                "Gerando {} · versão {atual} de {total} · {:.0}%",
                formato.nome(),
                fracao * 100.0
            ),
            Some((_, Previa::Pronta { duracao_ms, slides })) => format!(
                "Prévia pronta · {slides} slides · {} de vídeo",
                projetor::duracao(duracao_ms as f64 / 1000.0)
            ),
            Some((_, Previa::Montando)) => "Montando a prévia…".to_owned(),
            _ => "Interface RavenRS · Beta".to_owned(),
        }
    }

    /// O miolo da tela.
    pub fn corpo(&self) -> AnyView {
        let fotos = self
            .projetor
            .ler(|e| e.fotos.clone())
            .unwrap_or(Fotos::Revelando(0, 0));
        let prontas = match fotos {
            Fotos::Prontas(prontas) => prontas,
            Fotos::Revelando(feitas, total) => {
                let fracao = if total == 0 {
                    0.0
                } else {
                    feitas as f32 / total as f32
                };
                return Box::new(
                    VStack::new((
                        EmptyState::new("Revelando as fotos escolhidas…")
                            .description("Cada foto sai com a revelação dela; o bruto não muda."),
                        ProgressBar::new(fracao)
                            .detail(format!("{feitas} de {total}"))
                            .width(360.0),
                    ))
                    .spacing(16.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .grow(1.0),
                );
            }
            Fotos::Falhou(motivo) => {
                return Box::new(
                    VStack::new((EmptyState::new("A Projeção não abriu").description(motivo),))
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .grow(1.0),
                );
            }
        };
        let montagem = self.montagem(&prontas);
        self.projetor.montar(montagem.clone());
        let navegador = self.navegador();
        let palco = self.palco(&prontas, montagem.ordem.len());
        let ajustes = self.ajustes();
        Box::new(
            VStack::new((
                HStack::new((navegador, palco, ajustes))
                    .spacing(16.0)
                    .align(Align::Stretch)
                    .grow(1.0),
                self.tira(&prontas),
                self.dialogo_de_gerar(montagem),
            ))
            .spacing(16.0)
            .padding(16.0)
            .align(Align::Stretch)
            .grow(1.0),
        )
    }

    fn navegador(&self) -> impl View + use<> {
        let modelo = self.modelo();
        Card::new(
            VStack::new((
                Text::new("Modelos").style(TextStyle::Headline),
                RadioGroup::new(
                    self.modelo.binding(),
                    Modelo::TODOS.iter().map(|m| m.nome()),
                ),
                Text::new(modelo.descricao())
                    .style(TextStyle::Callout)
                    .foreground(Semantic::InkMuted),
            ))
            .spacing(12.0)
            .align(Align::Stretch),
        )
        .width(240.0)
    }

    fn palco(&self, prontas: &[super::fotos::FotoDaProjecao], slides: usize) -> impl View + use<> {
        let previa = self.projetor.ler(|e| e.previa.clone()).unwrap_or_default();
        let estagio: AnyView = match previa {
            Previa::Pronta { duracao_ms, slides } => {
                let projetor = self.projetor.clone();
                Box::new(
                    VideoPreview::new(duracao_ms, move |ms| projetor.quadro(ms))
                        .frame_rate(2.0)
                        .playing(self.tocando.binding())
                        .position_ms(self.posicao.binding())
                        .looping(true)
                        .label(format!(
                            "Prévia · {slides} slides · {}",
                            self.modelo().nome()
                        ))
                        .height(420.0),
                )
            }
            Previa::Falhou(motivo) => {
                Box::new(EmptyState::new("A prévia não montou").description(motivo))
            }
            _ => Box::new(
                VStack::new((
                    Spinner::new(),
                    Text::new(format!(
                        "Montando {} slides no projetor…",
                        slides.max(prontas.len())
                    ))
                    .foreground(Semantic::InkMuted),
                ))
                .spacing(12.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .height(420.0),
            ),
        };
        VStack::new((estagio,)).align(Align::Stretch).grow(1.0)
    }

    fn ajustes(&self) -> impl View + use<> {
        let geracao = self.projetor.ler(|e| e.geracao.clone()).unwrap_or_default();
        let prontos = self.projetor.ler(|e| e.prontos.clone()).unwrap_or_default();
        let andamento: AnyView = match geracao {
            Geracao::Gerando {
                atual,
                total,
                formato,
                fracao,
                passo,
            } => {
                let projetor = self.projetor.clone();
                Box::new(
                    VStack::new((
                        Text::new(format!("Gerando {} · {atual} de {total}", formato.nome()))
                            .style(TextStyle::Headline),
                        ProgressBar::new(fracao as f32).percent().detail(passo),
                        Button::new("Cancelar")
                            .style(ButtonStyle::Secondary)
                            .on_click(move || projetor.cancelar()),
                    ))
                    .spacing(8.0)
                    .align(Align::Stretch),
                )
            }
            Geracao::Parada => Box::new(Spacer::new()),
        };
        let lista: Vec<AnyView> = prontos
            .iter()
            .rev()
            .map(|p| {
                let nome = p
                    .arquivo
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Box::new(
                    VStack::new((
                        Text::new(nome).style(TextStyle::Callout).truncate(),
                        Text::new(format!(
                            "{}×{} · {} · {} slides",
                            p.fatos.width,
                            p.fatos.height,
                            projetor::duracao(p.fatos.seconds),
                            p.slides
                        ))
                        .style(TextStyle::Callout)
                        .foreground(Semantic::InkMuted),
                    ))
                    .spacing(2.0),
                ) as AnyView
            })
            .collect();
        let pasta = self.projetor.pasta.clone();
        let tem_prontos = !lista.is_empty();
        Card::new(
            VStack::new((
                Text::new("Ajustes").style(TextStyle::Headline),
                Slider::new(self.segundos.binding())
                    .inline_label(
                        format!("Segundos por slide · {:.1} s", self.segundos.get())
                            .replace('.', ","),
                    )
                    .range(2.0, 12.0)
                    .step(0.5),
                Divider::horizontal(),
                andamento,
                Text::new("Vídeos prontos").style(TextStyle::Headline),
                VStack::new(lista).spacing(8.0),
                Button::new("Abrir a pasta")
                    .style(ButtonStyle::Secondary)
                    .icon(IconName::FolderOpen)
                    .disabled(!tem_prontos)
                    .on_click(move || projetor::abrir_pasta(&pasta)),
            ))
            .spacing(12.0)
            .align(Align::Stretch),
        )
        .width(300.0)
    }

    fn tira(&self, prontas: &[super::fotos::FotoDaProjecao]) -> impl View + use<> {
        let ordem = self.ordem.get();
        let miniaturas: Vec<Option<ImageData>> = ordem
            .iter()
            .map(|&i| prontas.get(i).and_then(|f| self.projetor.miniatura(&f.id)))
            .collect();
        let nomes: Vec<String> = ordem
            .iter()
            .map(|&i| prontas.get(i).map(|f| f.nome.clone()).unwrap_or_default())
            .collect();
        let quantas = ordem.len();
        let estado_da_ordem = self.ordem.clone();
        let nomes_lidos = nomes.clone();
        VStack::new((
            Text::new(format!(
                "{} no carrossel · arraste para mudar a ordem (ou Alt + setas)",
                quantas
            ))
            .style(TextStyle::Callout)
            .foreground(Semantic::InkMuted),
            Filmstrip::new(quantas, move |cell: FilmstripCell| {
                let numero = Text::new(format!("{}", cell.index + 1)).style(TextStyle::Callout);
                let imagem: AnyView = match miniaturas.get(cell.index).cloned().flatten() {
                    Some(dados) => Box::new(Image::new(dados).size(120.0, 80.0).corner_radius(4.0)),
                    None => Box::new(Spacer::new()),
                };
                VStack::new((imagem, numero))
                    .spacing(4.0)
                    .align(Align::Center)
            })
            .cell_width(128.0)
            .height(116.0)
            .selection(self.selecionadas.binding())
            .reorderable(true)
            .on_reorder(move |de, para| {
                let mut ordem = estado_da_ordem.get();
                if de < ordem.len() {
                    let item = ordem.remove(de);
                    ordem.insert(para.min(ordem.len()), item);
                    estado_da_ordem.set(ordem);
                }
            })
            .cell_name(move |i| {
                format!(
                    "Slide {} · {}",
                    i + 1,
                    nomes_lidos.get(i).cloned().unwrap_or_default()
                )
            })
            .label("Slides do carrossel"),
        ))
        .spacing(8.0)
        .align(Align::Stretch)
    }

    fn dialogo_de_gerar(&self, montagem: Montagem) -> impl View + use<> {
        let projetor = self.projetor.clone();
        let versoes = self.versoes.clone();
        let fechar = self.dialogo.clone();
        let gerar = Button::new("Gerar").on_click(move || {
            let formatos: Vec<Formato> = Formato::TODOS
                .iter()
                .zip(&versoes)
                .filter(|(_, marcada)| marcada.get())
                .map(|(f, _)| *f)
                .collect();
            match projetor.gerar(montagem.clone(), formatos) {
                Ok(()) => fechar.set(false),
                Err(motivo) => tracing::warn!("🎞️ {motivo}"),
            }
        });
        let caixas: Vec<AnyView> = Formato::TODOS
            .iter()
            .zip(&self.versoes)
            .map(|(f, marcada)| Box::new(Checkbox::new(f.nome(), marcada.binding())) as AnyView)
            .collect();
        Dialog::new(self.dialogo.binding(), "Gerar vídeo")
            .description(format!(
                "Modelo {}. Cada versão é gerada uma por vez; você pode continuar trabalhando.",
                self.modelo().nome()
            ))
            .content(
                VStack::new((
                    Text::new("Versões").style(TextStyle::Headline),
                    VStack::new(caixas).spacing(8.0),
                    Text::new("Salvar em").style(TextStyle::Headline),
                    Text::new(self.projetor.pasta.display().to_string())
                        .style(TextStyle::Callout)
                        .foreground(Semantic::InkMuted),
                ))
                .spacing(10.0)
                .align(Align::Stretch),
            )
            .close_label("Continuar trabalhando")
            .action(gerar)
            .width(520.0)
    }
}
