//! 💽 **O Espaço** (#82): o diálogo "Configurações" na aba Armazenamento, como o botão
//! "Espaço" do app de sempre o abre (`crates/ui-gpui/src/configuracoes.rs`). Prancheta
//! `Espaco` do canvas da Beta.
//!
//! | Peça | Componente / história |
//! |---|---|
//! | Janela | `Dialog` "Configurações", 640 de largura |
//! | Abas | `Tabs` Underline: só "Armazenamento" mora na Beta; as outras dizem onde estão |
//! | Números | `Card` com `Stat` (Fotos com `Button` "Abrir a pasta", Espaço das fotos, Tamanho no disco, Miniaturas, Prévias grandes) |
//! | Limpeza por idade | `Card` com `SegmentedControl` (15/30/60/90 dias) e `Button` "Limpar" |
//! | Aviso | `Alert` Info, com a frase do app de sempre |
//!
//! # As mesmas peças do app de sempre
//!
//! Medir e limpar vão pelo `infrastructure`, sem passar pelo `ui-gpui` (regra 0 da #51):
//! o cache de prévias (`PreviewManager`) e as fotos locais (`FotosLocais`, #22 e #28),
//! no mesmo catálogo. A regra da limpeza é a de lá: sai a cópia local de toda foto parada
//! há mais que o período; no site nada muda, e gesto na fila de sincronização segura a
//! foto. As duas interfaces nunca abrem juntas, então o catálogo é de uma só por vez.

use std::sync::{Arc, Mutex};

use infrastructure::fotos_locais::{Andamento, Retrato};
use ravenrs::prelude::*;

use crate::formatar_bytes;

/// Os períodos da limpeza por idade, em dias: os do app de sempre (`configuracoes::PERIODOS`).
pub const PERIODOS: [u32; 4] = [15, 30, 60, 90];
/// O aviso que torna o "Limpar" clicável, o mesmo do app de sempre.
pub const AVISO: &str = "O Limpar apaga desta máquina as fotos e o cache parados há mais que o \
                         período, inclusive as fotos que vieram do site. No site nada muda, e \
                         miniaturas e prévias se refazem quando a foto for aberta.";

/// O cache de prévias, medido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cache {
    pub miniaturas: u64,
    pub previas: u64,
    pub bytes: u64,
}

/// O que um período liberaria: as fotos locais (e o espelho) e o cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sobra {
    pub fotos: Retrato,
    pub itens_do_cache: u64,
    pub bytes_do_cache: u64,
}

impl Sobra {
    fn nada(&self) -> bool {
        self.itens() == 0 && self.fotos.todas_as_fotos() == 0
    }

    fn itens(&self) -> u64 {
        self.itens_do_cache + self.fotos.do_espelho
    }

    fn bytes(&self) -> u64 {
        self.bytes_do_cache + self.fotos.bytes()
    }
}

/// Tudo o que a aba mostra.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Medidas {
    /// Todas as fotos guardadas nesta máquina, sem período (#28).
    pub guardadas: Retrato,
    pub cache: Cache,
    /// O que cada período de [`PERIODOS`] liberaria.
    pub por_periodo: Vec<(u32, Sobra)>,
    /// A pasta do catálogo, para o "Abrir a pasta".
    pub pasta: Option<std::path::PathBuf>,
}

/// O caminho até o disco, para a tela não saber de tokio nem de SQLite. Bloqueia: quem
/// chama é uma thread, nunca a janela.
pub trait PortaDoEspaco: Send + Sync {
    fn medir(&self) -> Medidas;
    /// Apaga o que está sem uso há mais de `dias`, contando o andamento.
    fn limpar(
        &self,
        dias: u32,
        andou: &(dyn Fn(Andamento) + Send + Sync),
    ) -> Result<String, String>;
}

/// A porta de verdade: o cache de prévias e as fotos locais do catálogo do app.
pub struct PortaDoDisco {
    pub tokio: tokio::runtime::Handle,
    pub catalogo: std::path::PathBuf,
}

impl PortaDoDisco {
    /// As fotos locais do catálogo, sem rodar migration nem criar o banco: a Beta lê o
    /// catálogo que o app de sempre já montou.
    fn fotos(&self) -> Option<infrastructure::fotos_locais::FotosLocais> {
        let banco = infrastructure::paths::AppPaths::main_db_path();
        if !banco.exists() {
            return None;
        }
        let url = format!("sqlite:{}?mode=rw", banco.to_string_lossy());
        let pool = self
            .tokio
            .block_on(infrastructure::create_pool(&url))
            .map_err(|erro| tracing::warn!(%erro, "a Beta não abriu o catálogo"))
            .ok()?;
        Some(infrastructure::fotos_locais::FotosLocais::new(
            pool,
            self.catalogo.clone(),
        ))
    }
}

impl PortaDoEspaco for PortaDoDisco {
    fn medir(&self) -> Medidas {
        let previas = infrastructure::cache::preview_manager::PreviewManager::new();
        let estatisticas = previas.get_stats();
        let fotos = self.fotos();
        // Uma medida que falha conta como nenhuma: a tela mostra zero, e não um número
        // que não mediu (a regra do app de sempre).
        let guardadas = fotos
            .as_ref()
            .and_then(|f| self.tokio.block_on(f.guardadas()).ok())
            .unwrap_or_default();
        let por_periodo = PERIODOS
            .iter()
            .map(|&dias| {
                let (itens_do_cache, bytes_do_cache) = previas.sem_uso_ha(dias);
                let fotos = fotos
                    .as_ref()
                    .and_then(|f| self.tokio.block_on(f.sem_uso_ha(dias)).ok())
                    .unwrap_or_default();
                (
                    dias,
                    Sobra {
                        fotos,
                        itens_do_cache,
                        bytes_do_cache,
                    },
                )
            })
            .collect();
        Medidas {
            guardadas,
            cache: Cache {
                miniaturas: estatisticas.thumbnail_count,
                previas: estatisticas.large_preview_count,
                bytes: estatisticas.total_size_bytes,
            },
            por_periodo,
            pasta: Some(self.catalogo.clone()),
        }
    }

    fn limpar(
        &self,
        dias: u32,
        andou: &(dyn Fn(Andamento) + Send + Sync),
    ) -> Result<String, String> {
        let previas = infrastructure::cache::preview_manager::PreviewManager::new();
        let cache = previas.limpar_sem_uso_ha(dias);
        let fotos = match self.fotos() {
            Some(f) => self
                .tokio
                .block_on(f.limpar_sem_uso_ha_contando(dias, andou)),
            None => Ok(Retrato::default()),
        };
        resumo_da_limpeza(cache, fotos)
    }
}

/// O que a limpeza fez, numa frase: as fotos primeiro, porque é por elas que o disco esvazia.
fn resumo_da_limpeza(
    cache: Result<u64, String>,
    fotos: Result<Retrato, String>,
) -> Result<String, String> {
    match (cache, fotos) {
        (Err(erro), _) | (_, Err(erro)) => Err(erro),
        (Ok(itens), Ok(fotos)) => {
            let mut partes = Vec::new();
            if fotos.todas_as_fotos() > 0 {
                partes.push(contagem(fotos.todas_as_fotos(), ("foto", "fotos")));
            }
            let itens = itens + fotos.do_espelho;
            if itens > 0 {
                partes.push(contagem(itens, ("item do cache", "itens do cache")));
            }
            Ok(if partes.is_empty() {
                "Nada saiu: não havia o que limpar.".to_owned()
            } else {
                format!(
                    "Saíram {} · {} liberados.",
                    partes.join(" e "),
                    formatar_bytes(fotos.bytes())
                )
            })
        }
    }
}

/// `12345` → `12.345`.
pub fn milhar(numero: u64) -> String {
    let digitos = numero.to_string();
    let mut texto = String::with_capacity(digitos.len() + digitos.len() / 3);
    for (i, digito) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i).is_multiple_of(3) {
            texto.push('.');
        }
        texto.push(digito);
    }
    texto
}

fn contagem(quantos: u64, (singular, plural): (&str, &str)) -> String {
    format!(
        "{} {}",
        milhar(quantos),
        if quantos == 1 { singular } else { plural }
    )
}

/// O estado do diálogo.
#[derive(Clone)]
pub struct Espaco {
    porta: Arc<dyn PortaDoEspaco>,
    pub aberto: State<bool>,
    aba: State<usize>,
    periodo: State<usize>,
    medidas: Arc<Mutex<Option<Medidas>>>,
    limpando: Arc<Mutex<Option<Andamento>>>,
    avisos: Arc<Mutex<Vec<(String, String, Tone)>>>,
    acordar: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Espaco {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Espaco").finish_non_exhaustive()
    }
}

/// A aba de Armazenamento na barra das abas (Avisos sonoros, Armazenamento, Conta, Temas).
const ARMAZENAMENTO: usize = 1;

impl Espaco {
    pub fn new(porta: Arc<dyn PortaDoEspaco>, acordar: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            porta,
            aberto: State::new(false),
            aba: State::new(ARMAZENAMENTO),
            // 30 dias, como o app de sempre abre.
            periodo: State::new(1),
            medidas: Arc::default(),
            limpando: Arc::default(),
            avisos: Arc::default(),
            acordar,
        }
    }

    /// Abre o diálogo na aba Armazenamento e mede numa thread.
    pub fn abrir(&self) {
        self.aba.set(ARMAZENAMENTO);
        self.aberto.set(true);
        self.medir();
    }

    fn medir(&self) {
        let (porta, medidas, acordar) = (
            self.porta.clone(),
            self.medidas.clone(),
            self.acordar.clone(),
        );
        std::thread::spawn(move || Self::medir_agora(porta.as_ref(), &medidas, acordar.as_ref()));
    }

    /// Mede e entrega: roda na thread, sem nada da janela.
    fn medir_agora(
        porta: &dyn PortaDoEspaco,
        medidas: &Mutex<Option<Medidas>>,
        acordar: &(dyn Fn() + Send + Sync),
    ) {
        let medidas_novas = porta.medir();
        if let Ok(mut m) = medidas.lock() {
            *m = Some(medidas_novas);
        }
        acordar();
    }

    /// 🧪 Já medido (captura e testes).
    #[cfg(test)]
    pub fn com_medidas(&self, medidas: Medidas) {
        if let Ok(mut m) = self.medidas.lock() {
            *m = Some(medidas);
        }
        self.aberto.set(true);
    }

    fn dias(&self) -> u32 {
        PERIODOS[self.periodo.get().min(PERIODOS.len() - 1)]
    }

    fn sobra(&self, medidas: &Medidas) -> Sobra {
        let dias = self.dias();
        medidas
            .por_periodo
            .iter()
            .find(|(d, _)| *d == dias)
            .map(|(_, s)| *s)
            .unwrap_or_default()
    }

    /// Limpa o período escolhido numa thread, contando o andamento, e mede de novo no fim.
    pub fn limpar(&self) {
        if self.limpando.lock().map(|l| l.is_some()).unwrap_or(true) {
            return;
        }
        if let Ok(mut l) = self.limpando.lock() {
            *l = Some(Andamento::default());
        }
        let dias = self.dias();
        let (porta, limpando, avisos, acordar, medidas) = (
            self.porta.clone(),
            self.limpando.clone(),
            self.avisos.clone(),
            self.acordar.clone(),
            self.medidas.clone(),
        );
        std::thread::spawn(move || {
            let andando = (limpando.clone(), acordar.clone());
            let fim = porta.limpar(dias, &move |a| {
                if let Ok(mut l) = andando.0.lock() {
                    *l = Some(a);
                }
                (andando.1)();
            });
            if let Ok(mut l) = limpando.lock() {
                *l = None;
            }
            if let Ok(mut a) = avisos.lock() {
                a.push(match fim {
                    Ok(frase) => ("Limpeza feita".to_owned(), frase, Tone::Success),
                    Err(erro) => ("A limpeza parou".to_owned(), erro, Tone::Danger),
                });
            }
            Self::medir_agora(porta.as_ref(), &medidas, acordar.as_ref());
        });
    }

    /// Os avisos que a limpeza deixou, para o toast (esvazia a fila).
    pub fn avisos(&self, toasts: &Toasts) {
        let pendentes = self
            .avisos
            .lock()
            .map(|mut a| std::mem::take(&mut *a))
            .unwrap_or_default();
        for (titulo, texto, tom) in pendentes {
            toasts.show(titulo, texto, tom);
        }
    }

    /// O diálogo; não desenha nada enquanto fechado.
    pub fn dialogo(&self) -> Dialog {
        let medidas = self.medidas.lock().ok().and_then(|m| m.clone());
        let fora = |onde: &str| -> AnyView {
            Box::new(
                VStack::new((
                    EmptyState::new(format!("{onde} fica no VintageLightbox de sempre"))
                        .description("Chega à Beta numa fase seguinte."),
                ))
                .align(Align::Center)
                .justify(Justify::Center)
                .height(360.0),
            )
        };
        let abas = Tabs::new(self.aba.binding())
            .variant(TabsVariant::Underline)
            .tab("Avisos sonoros", fora("Avisos sonoros"))
            .tab("Armazenamento", self.armazenamento(medidas.as_ref()))
            .tab("Conta", fora("A conta"))
            .tab("Temas", fora("Os temas"));
        Dialog::new(self.aberto.binding(), "Configurações")
            .width(640.0)
            .content(abas)
            .close_label("Fechar")
    }

    fn armazenamento(&self, medidas: Option<&Medidas>) -> AnyView {
        let traco = || "—".to_owned();
        let guardadas = medidas.map(|m| m.guardadas);
        let fotos = guardadas.map_or_else(traco, |g| milhar(g.todas_as_fotos()));
        let de_onde = guardadas.map_or_else(
            || "Importadas aqui e vindas do site".to_owned(),
            |g| {
                format!(
                    "{} importadas aqui · {} vindas do site",
                    milhar(g.fotos),
                    milhar(g.fotos_do_espelho)
                )
            },
        );
        let peso = guardadas.map_or_else(traco, |g| formatar_bytes(g.bytes()));
        let cache = medidas.map(|m| m.cache);
        let pasta = medidas.and_then(|m| m.pasta.clone());
        let abrir_pasta = Button::new("Abrir a pasta")
            .style(ButtonStyle::Secondary)
            .size(ButtonSize::Small)
            .icon(IconName::FolderOpen)
            .disabled(pasta.is_none())
            .on_click(move || {
                if let Some(pasta) = &pasta {
                    abrir_no_sistema(pasta);
                }
            });
        let titulo = |nome: &str, explicacao: &str| {
            VStack::new((
                Text::new(nome.to_owned()).style(TextStyle::Headline),
                Text::new(explicacao.to_owned())
                    .style(TextStyle::Caption)
                    .foreground(Semantic::InkMuted),
            ))
            .spacing(2.0)
            .align(Align::Stretch)
        };
        let numeros_das_fotos = Grid::new(
            2,
            (
                Card::new(
                    VStack::new((Stat::new("Fotos", fotos).caption(de_onde), abrir_pasta))
                        .spacing(8.0)
                        .align(Align::Start),
                ),
                Card::new(
                    Stat::new("Espaço das fotos", peso).caption("Ocupado no disco desta máquina"),
                ),
            ),
        )
        .spacing(12.0);
        let numeros_do_cache = Grid::new(
            3,
            (
                Card::new(
                    Stat::new(
                        "Tamanho no disco",
                        cache.map_or_else(traco, |c| formatar_bytes(c.bytes)),
                    )
                    .caption("Miniaturas e prévias"),
                ),
                Card::new(
                    Stat::new(
                        "Miniaturas",
                        cache.map_or_else(traco, |c| milhar(c.miniaturas)),
                    )
                    .caption("Da grade e da tira"),
                ),
                Card::new(
                    Stat::new(
                        "Prévias grandes",
                        cache.map_or_else(traco, |c| milhar(c.previas)),
                    )
                    .caption("Da Revelação e da lupa"),
                ),
            ),
        )
        .spacing(12.0);
        let sobra = medidas.map(|m| self.sobra(m)).unwrap_or_default();
        let andamento = self.limpando.lock().ok().and_then(|l| *l);
        let resumo = if let Some(a) = andamento {
            format!(
                "Limpando… {} de {} fotos · siga trabalhando",
                milhar(a.feitas),
                milhar(a.total)
            )
        } else if medidas.is_none() {
            "Medindo…".to_owned()
        } else if sobra.nada() {
            "Nada sem uso há tanto tempo".to_owned()
        } else {
            let mut partes = Vec::new();
            if sobra.fotos.todas_as_fotos() > 0 {
                partes.push(contagem(sobra.fotos.todas_as_fotos(), ("foto", "fotos")));
            }
            if sobra.itens() > 0 {
                partes.push(contagem(sobra.itens(), ("item", "itens")));
            }
            format!("{} · {}", partes.join(" e "), formatar_bytes(sobra.bytes()))
        };
        let tela = self.clone();
        let limpeza = Card::new(
            VStack::new((
                HStack::new((
                    Icon::new(IconName::Clock)
                        .size(14.0)
                        .color(Semantic::InkMuted),
                    Text::new("Limpar o que está sem uso há mais de")
                        .style(TextStyle::Caption)
                        .foreground(Semantic::InkMuted)
                        .grow(1.0),
                    Text::new(resumo).style(TextStyle::Caption),
                ))
                .spacing(6.0)
                .align(Align::Center),
                HStack::new((
                    SegmentedControl::new(
                        self.periodo.binding(),
                        PERIODOS.iter().map(|d| format!("> {d} dias")),
                    ),
                    Spacer::new(),
                    Button::new("Limpar")
                        .style(ButtonStyle::Secondary)
                        .size(ButtonSize::Small)
                        .icon(IconName::Trash2)
                        .loading(andamento.is_some())
                        .disabled(medidas.is_none() || sobra.nada() || andamento.is_some())
                        .on_click(move || tela.limpar()),
                ))
                .spacing(12.0)
                .align(Align::Center),
            ))
            .spacing(10.0)
            .align(Align::Stretch),
        );
        Box::new(
            VStack::new((
                titulo(
                    "Fotos nesta máquina",
                    "As importadas aqui e as que vieram do site para trabalhar sem internet.",
                ),
                numeros_das_fotos,
                titulo(
                    "Cache de prévias",
                    "Imagens prontas que fazem a grade e a Revelação abrirem rápido. O que faltar é refeito sozinho.",
                ),
                numeros_do_cache,
                limpeza,
                Alert::message(AVISO).compact(),
            ))
            .spacing(14.0)
            .padding((16.0, 0.0))
            .align(Align::Stretch),
        )
    }
}

/// Abre a pasta no gerenciador de arquivos do sistema.
fn abrir_no_sistema(pasta: &std::path::Path) {
    let programa = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    if let Err(erro) = std::process::Command::new(programa).arg(pasta).spawn() {
        tracing::warn!(%erro, "não abriu a pasta do catálogo");
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;

    /// Medidas inventadas: as da prancheta `Espaco`.
    pub fn medidas() -> Medidas {
        Medidas {
            guardadas: Retrato {
                fotos: 18,
                bytes_das_fotos: 2_000_000,
                fotos_do_espelho: 6,
                bytes_das_fotos_do_espelho: 621_000,
                ..Retrato::default()
            },
            cache: Cache {
                miniaturas: 24,
                previas: 36,
                bytes: 4_404_019,
            },
            por_periodo: PERIODOS
                .iter()
                .map(|&d| {
                    (
                        d,
                        Sobra {
                            fotos: Retrato {
                                fotos: if d <= 30 { 4 } else { 0 },
                                bytes_das_fotos: if d <= 30 { 400_000 } else { 0 },
                                ..Retrato::default()
                            },
                            itens_do_cache: if d <= 30 { 10 } else { 0 },
                            bytes_do_cache: if d <= 30 { 90_000 } else { 0 },
                        },
                    )
                })
                .collect(),
            pasta: Some("/tmp".into()),
        }
    }

    struct Mentira {
        limpou: Mutex<Vec<u32>>,
    }

    impl PortaDoEspaco for Mentira {
        fn medir(&self) -> Medidas {
            medidas()
        }
        fn limpar(
            &self,
            dias: u32,
            andou: &(dyn Fn(Andamento) + Send + Sync),
        ) -> Result<String, String> {
            andou(Andamento {
                feitas: 1,
                total: 4,
                bytes: 0,
            });
            self.limpou.lock().unwrap().push(dias);
            Ok("Saíram 4 fotos.".into())
        }
    }

    #[test]
    fn milhar_e_o_do_app() {
        assert_eq!(milhar(0), "0");
        assert_eq!(milhar(999), "999");
        assert_eq!(milhar(1_234), "1.234");
        assert_eq!(milhar(12_345_678), "12.345.678");
    }

    #[test]
    fn o_periodo_escolhido_e_o_que_limpa_e_mede_de_novo() {
        let porta = Arc::new(Mentira {
            limpou: Mutex::default(),
        });
        let espaco = Espaco::new(porta.clone(), Arc::new(|| {}));
        assert_eq!(espaco.dias(), 30, "abre em 30 dias, como o app");
        espaco.periodo.set(0);
        espaco.limpar();
        let ate = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while espaco.avisos.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < ate);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(*porta.limpou.lock().unwrap(), vec![15]);
        let aviso = espaco.avisos.lock().unwrap()[0].clone();
        assert_eq!(aviso.2, Tone::Success);
    }

    #[test]
    fn a_frase_da_limpeza_poe_as_fotos_primeiro() {
        let fotos = Retrato {
            fotos: 2,
            bytes_das_fotos: 2048,
            do_espelho: 1,
            ..Retrato::default()
        };
        assert_eq!(
            resumo_da_limpeza(Ok(3), Ok(fotos)).unwrap(),
            "Saíram 2 fotos e 4 itens do cache · 2,0 KB liberados."
        );
        assert!(resumo_da_limpeza(Err("disco".into()), Ok(fotos)).is_err());
        assert!(
            resumo_da_limpeza(Ok(0), Ok(Retrato::default()))
                .unwrap()
                .starts_with("Nada saiu")
        );
    }

    #[test]
    fn sem_medida_o_limpar_fica_desligado_e_a_sobra_e_nada() {
        let espaco = Espaco::new(
            Arc::new(Mentira {
                limpou: Mutex::default(),
            }),
            Arc::new(|| {}),
        );
        assert!(espaco.medidas.lock().unwrap().is_none());
        assert!(espaco.sobra(&Medidas::default()).nada());
        assert!(!espaco.sobra(&medidas()).nada());
    }

    /// 💽 Mede o catálogo de verdade desta máquina — só mede, nunca limpa. Ignorado por
    /// padrão; para rodar: `cargo test … medir_o_disco_desta_maquina -- --ignored --nocapture`.
    #[test]
    #[ignore = "lê o catálogo desta máquina"]
    fn medir_o_disco_desta_maquina() {
        let tokio = tokio::runtime::Runtime::new().unwrap();
        let porta = PortaDoDisco {
            tokio: tokio.handle().clone(),
            catalogo: crate::dados::catalogo(),
        };
        let medidas = porta.medir();
        println!("{medidas:#?}");
        assert_eq!(medidas.por_periodo.len(), PERIODOS.len());
    }
}
