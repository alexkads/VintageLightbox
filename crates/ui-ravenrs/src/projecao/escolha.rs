//! 🧺 A escolha das fotos de uma Projeção: de **uma ou várias sessões**, num vídeo só.
//!
//! Dono, 12/12/2026: *"A projeção não deveria ficar presa a uma sessão, pois eu poderia pegar
//! várias fotos de outras sessões para fazer um compilado e colocar em nosso Instagram"*.
//!
//! | Peça | Componente do RCB |
//! |---|---|
//! | Sessões com fotos neste computador | `DataGrid` bare, seleção de uma linha |
//! | Fotos da sessão | `Grid` de `Image` + `Checkbox` com o nome do arquivo, em `ScrollView` |
//! | Escolhidas, na ordem do vídeo | `Filmstrip` `reorderable` |
//! | Nome do vídeo | `TextField` |
//!
//! As fotos vêm do catálogo deste computador (as que o VintageLightbox de sempre importou), e as
//! miniaturas, da pasta de miniaturas dele: nada é revelado antes do "Montar projeção".

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use ravenrs::prelude::*;
use ravenrs::widgets::grid::{CellAlign, DataGrid, GridColumn, GridData, Value};

use super::fotos::{self, FotoDoCatalogo};
use super::projetor;

/// Quantas fotos de uma sessão a grade mostra de uma vez.
pub const FOTOS_NA_GRADE: usize = 240;
/// Quantas colunas a grade de fotos tem.
const COLUNAS_DA_GRADE: u16 = 5;

/// O catálogo, como a thread o entrega.
#[derive(Clone, Debug)]
enum Catalogo {
    Lendo,
    Pronto(Arc<Vec<FotoDoCatalogo>>),
    Falhou(String),
}

/// Uma sessão do catálogo, com as fotos dela (índices na lista), da mais nova para a mais velha.
#[derive(Clone, Debug, PartialEq)]
pub struct Grupo {
    pub sessao: Option<String>,
    pub titulo: String,
    pub fotos: Vec<usize>,
}

/// O estado da escolha.
#[derive(Clone)]
pub struct TelaDaEscolha {
    catalogo: Arc<Mutex<Catalogo>>,
    miniaturas: Arc<Mutex<HashMap<String, ImageData>>>,
    pedidas: Arc<Mutex<HashSet<String>>>,
    carregar: Sender<(String, PathBuf)>,
    /// O título de cada sessão, pelo id (da lista do site).
    titulos: Arc<HashMap<String, String>>,
    /// A sessão aberta na grade (linha da tabela).
    grupo: State<BTreeSet<usize>>,
    /// As fotos escolhidas, na ordem do vídeo (ids do catálogo).
    pub escolhidas: State<Vec<String>>,
    /// As escolhidas marcadas na tira (para tirar do vídeo).
    marcadas: State<BTreeSet<usize>>,
    /// O nome do vídeo (e da pasta dele).
    pub titulo: State<String>,
}

impl std::fmt::Debug for TelaDaEscolha {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelaDaEscolha").finish_non_exhaustive()
    }
}

/// O nome que o compilado ganha quando ninguém dá outro.
pub fn titulo_padrao() -> String {
    format!("Compilado de {}", chrono::Local::now().format("%d-%m-%Y"))
}

/// Junta as fotos por sessão, na ordem em que a primeira de cada uma aparece (a mais nova
/// primeiro); as sem sessão vão para o fim.
pub fn agrupar(fotos: &[FotoDoCatalogo], titulos: &HashMap<String, String>) -> Vec<Grupo> {
    let mut grupos: Vec<Grupo> = Vec::new();
    let mut onde: HashMap<Option<String>, usize> = HashMap::new();
    for (i, foto) in fotos.iter().enumerate() {
        let posicao = *onde.entry(foto.sessao.clone()).or_insert_with(|| {
            let titulo = match &foto.sessao {
                Some(id) => titulos.get(id).cloned().unwrap_or_else(|| {
                    let curto: String = id.chars().take(8).collect();
                    format!("Sessão {curto}")
                }),
                None => "Fotos sem sessão".to_owned(),
            };
            grupos.push(Grupo {
                sessao: foto.sessao.clone(),
                titulo,
                fotos: Vec::new(),
            });
            grupos.len() - 1
        });
        grupos[posicao].fotos.push(i);
    }
    if let Some(sem) = grupos.iter().position(|g| g.sessao.is_none()) {
        let grupo = grupos.remove(sem);
        grupos.push(grupo);
    }
    grupos
}

/// Liga ou desliga uma foto na escolha: ligada entra no fim, desligada sai sem mexer no resto.
pub fn alternar(escolhidas: &mut Vec<String>, id: &str, ligada: bool) {
    let ja = escolhidas.iter().position(|e| e == id);
    match (ligada, ja) {
        (true, None) => escolhidas.push(id.to_owned()),
        (false, Some(i)) => {
            escolhidas.remove(i);
        }
        _ => {}
    }
}

impl TelaDaEscolha {
    /// Abre a escolha: lê o catálogo e faz as miniaturas em segundo plano.
    pub fn abrir(
        catalogo: &Path,
        titulos: HashMap<String, String>,
        escolhidas: Vec<String>,
        titulo: String,
        acordar: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let estado = Arc::new(Mutex::new(Catalogo::Lendo));
        {
            let (estado, catalogo, acordar) =
                (estado.clone(), catalogo.to_path_buf(), acordar.clone());
            std::thread::Builder::new()
                .name("projecao-escolha".into())
                .spawn(move || {
                    let lido = ler_o_catalogo(&catalogo);
                    if let Ok(mut e) = estado.lock() {
                        *e = match lido {
                            Ok(lista) => Catalogo::Pronto(Arc::new(lista)),
                            Err(motivo) => Catalogo::Falhou(motivo),
                        };
                    }
                    acordar();
                })
                .ok();
        }
        let miniaturas: Arc<Mutex<HashMap<String, ImageData>>> = Arc::default();
        let (carregar, pedidos) = channel::<(String, PathBuf)>();
        {
            let miniaturas = miniaturas.clone();
            std::thread::Builder::new()
                .name("projecao-miniaturas".into())
                .spawn(move || {
                    for (id, caminho) in pedidos {
                        if let Some(dados) = projetor::miniatura(&caminho)
                            && let Ok(mut m) = miniaturas.lock()
                        {
                            m.insert(id, dados);
                        }
                        acordar();
                    }
                })
                .ok();
        }
        Self {
            catalogo: estado,
            miniaturas,
            pedidas: Arc::default(),
            carregar,
            titulos: Arc::new(titulos),
            grupo: State::new(BTreeSet::new()),
            escolhidas: State::new(escolhidas),
            marcadas: State::new(BTreeSet::new()),
            titulo: State::new(titulo),
        }
    }

    /// O nome do vídeo, ou o padrão quando o campo está vazio.
    pub fn titulo_do_video(&self) -> String {
        let titulo = self.titulo.get();
        let titulo = titulo.trim();
        if titulo.is_empty() {
            titulo_padrao()
        } else {
            titulo.to_owned()
        }
    }

    fn miniatura(&self, foto: &FotoDoCatalogo) -> Option<ImageData> {
        if let Some(dados) = self
            .miniaturas
            .lock()
            .ok()
            .and_then(|m| m.get(&foto.id).cloned())
        {
            return Some(dados);
        }
        let novo = self
            .pedidas
            .lock()
            .map(|mut p| p.insert(foto.id.clone()))
            .unwrap_or(false);
        if novo {
            let _ = self
                .carregar
                .send((foto.id.clone(), foto.miniatura.clone()));
        }
        None
    }

    /// O cabeçalho da escolha, no lugar do das Sessões.
    pub fn cabecalho<V: Fn() + 'static, M: Fn() + 'static>(
        &self,
        ao_voltar: V,
        ao_montar: M,
        barra: SidebarState,
    ) -> impl View + use<V, M> {
        let quantas = self.escolhidas.get().len();
        let rotulo = match quantas {
            0 => "Montar projeção".to_owned(),
            1 => "Montar projeção · 1 foto".to_owned(),
            n => format!("Montar projeção · {n} fotos"),
        };
        HStack::new((
            SidebarTrigger::new(barra),
            Divider::vertical(),
            PageHeader::new("Projeção")
                .description("Escolha fotos de uma ou de várias sessões para o mesmo vídeo.")
                .badge(Badge::new("Beta").tone(Tone::Neutral))
                .action(
                    Button::new("Sessões")
                        .style(ButtonStyle::Secondary)
                        .icon(IconName::ArrowLeft)
                        .on_click(ao_voltar),
                )
                .action(
                    Button::new(rotulo)
                        .icon(IconName::Video)
                        .disabled(quantas == 0)
                        .on_click(ao_montar),
                )
                .compact(),
        ))
        .spacing(12.0)
        .align(Align::Center)
        .height(56.0)
        .padding((0.0, 16.0))
    }

    /// O texto do centro do rodapé.
    pub fn no_rodape(&self) -> String {
        match self.escolhidas.get().len() {
            0 => "Nenhuma foto escolhida".to_owned(),
            1 => "1 foto escolhida".to_owned(),
            n => format!("{n} fotos escolhidas"),
        }
    }

    /// O miolo da escolha.
    pub fn corpo(&self) -> AnyView {
        let estado = self
            .catalogo
            .lock()
            .map(|c| c.clone())
            .unwrap_or(Catalogo::Lendo);
        let lista = match estado {
            Catalogo::Lendo => {
                return centro(
                    EmptyState::new("Lendo as fotos deste computador…")
                        .description("As do catálogo do VintageLightbox de sempre."),
                );
            }
            Catalogo::Falhou(motivo) => {
                return centro(EmptyState::new("O catálogo não abriu").description(motivo));
            }
            Catalogo::Pronto(lista) => lista,
        };
        if lista.is_empty() {
            return centro(
                EmptyState::new("Nenhuma foto neste computador")
                    .description("A Projeção usa as fotos importadas neste balcão, no VintageLightbox de sempre."),
            );
        }
        let grupos = agrupar(&lista, &self.titulos);
        let aberto = self
            .grupo
            .get()
            .into_iter()
            .next()
            .unwrap_or(0)
            .min(grupos.len() - 1);
        Box::new(
            VStack::new((
                HStack::new((
                    self.tabela_de_sessoes(&grupos, &lista),
                    self.grade(&grupos[aberto], &lista),
                ))
                .spacing(16.0)
                .align(Align::Stretch)
                .grow(1.0),
                self.tira(&lista),
            ))
            .spacing(16.0)
            .padding(16.0)
            .align(Align::Stretch)
            .grow(1.0),
        )
    }

    fn tabela_de_sessoes(&self, grupos: &[Grupo], lista: &[FotoDoCatalogo]) -> impl View + use<> {
        let escolhidas: HashSet<String> = self.escolhidas.get().into_iter().collect();
        let linhas = grupos
            .iter()
            .map(|g| {
                let nessa = g
                    .fotos
                    .iter()
                    .filter(|&&i| escolhidas.contains(&lista[i].id))
                    .count();
                let data = g
                    .fotos
                    .first()
                    .map(|&i| {
                        lista[i]
                            .importada
                            .with_timezone(&chrono::Local)
                            .format("%d/%m/%Y")
                            .to_string()
                    })
                    .unwrap_or_default();
                vec![
                    Value::Text(g.titulo.clone()),
                    Value::Number(g.fotos.len() as f64),
                    Value::Text(if nessa == 0 {
                        "—".to_owned()
                    } else {
                        nessa.to_string()
                    }),
                    Value::Text(data),
                ]
            })
            .collect();
        let colunas = [
            GridColumn::text("Sessão").width(200.0),
            GridColumn::text("Fotos").width(64.0).align(CellAlign::End),
            GridColumn::text("No vídeo")
                .width(80.0)
                .align(CellAlign::End),
            GridColumn::text("Importada")
                .width(100.0)
                .align(CellAlign::End),
        ];
        Card::new(
            VStack::new((
                Text::new("Sessões neste computador").style(TextStyle::Headline),
                DataGrid::new(GridData::new(linhas), colunas)
                    .toolbar(false)
                    .search_panel(false)
                    .filter_row(false)
                    .footer(false)
                    .selection(self.grupo.binding()),
            ))
            .spacing(8.0)
            .align(Align::Stretch)
            .grow(1.0),
        )
        .width(480.0)
    }

    fn grade(&self, grupo: &Grupo, lista: &[FotoDoCatalogo]) -> impl View + use<> {
        let mostradas = &grupo.fotos[..grupo.fotos.len().min(FOTOS_NA_GRADE)];
        let celulas: Vec<AnyView> = mostradas
            .iter()
            .map(|&i| {
                let foto = &lista[i];
                let imagem: AnyView = match self.miniatura(foto) {
                    Some(dados) => {
                        Box::new(Image::new(dados).size(150.0, 100.0).corner_radius(4.0))
                    }
                    None => Box::new(
                        VStack::new((Spinner::new(),))
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .height(100.0),
                    ),
                };
                let id = foto.id.clone();
                let (ler, gravar) = (self.escolhidas.clone(), self.escolhidas.clone());
                let marcada = Binding::new(
                    {
                        let id = id.clone();
                        move || ler.get().contains(&id)
                    },
                    move |ligada| {
                        let mut escolhidas = gravar.get();
                        alternar(&mut escolhidas, &id, ligada);
                        gravar.set(escolhidas);
                    },
                );
                Box::new(
                    VStack::new((imagem, Checkbox::new(foto.nome.clone(), marcada)))
                        .spacing(6.0)
                        .align(Align::Stretch),
                ) as AnyView
            })
            .collect();
        let ids: Vec<String> = grupo.fotos.iter().map(|&i| lista[i].id.clone()).collect();
        let (todas, nenhuma) = (self.escolhidas.clone(), self.escolhidas.clone());
        let ids_para_tirar = ids.clone();
        let aviso = if grupo.fotos.len() > FOTOS_NA_GRADE {
            format!(
                "Mostrando as {FOTOS_NA_GRADE} mais novas de {} fotos.",
                grupo.fotos.len()
            )
        } else {
            format!("{} fotos nesta sessão.", grupo.fotos.len())
        };
        Card::new(
            VStack::new((
                HStack::new((
                    VStack::new((
                        Text::new(grupo.titulo.clone()).style(TextStyle::Headline),
                        Text::new(aviso)
                            .style(TextStyle::Callout)
                            .foreground(Semantic::InkMuted),
                    ))
                    .spacing(2.0)
                    .grow(1.0),
                    Button::new("Marcar todas")
                        .style(ButtonStyle::Secondary)
                        .on_click(move || {
                            let mut escolhidas = todas.get();
                            for id in &ids {
                                alternar(&mut escolhidas, id, true);
                            }
                            todas.set(escolhidas);
                        }),
                    Button::new("Desmarcar todas")
                        .style(ButtonStyle::Ghost)
                        .on_click(move || {
                            let mut escolhidas = nenhuma.get();
                            escolhidas.retain(|e| !ids_para_tirar.contains(e));
                            nenhuma.set(escolhidas);
                        }),
                ))
                .spacing(8.0)
                .align(Align::Center),
                ScrollView::new((Grid::new(COLUNAS_DA_GRADE, celulas).spacing(12.0),)),
            ))
            .spacing(12.0)
            .align(Align::Stretch)
            .grow(1.0),
        )
    }

    fn tira(&self, lista: &[FotoDoCatalogo]) -> impl View + use<> {
        let por_id: HashMap<&str, &FotoDoCatalogo> =
            lista.iter().map(|f| (f.id.as_str(), f)).collect();
        let escolhidas = self.escolhidas.get();
        let miniaturas: Vec<Option<ImageData>> = escolhidas
            .iter()
            .map(|id| por_id.get(id.as_str()).and_then(|f| self.miniatura(f)))
            .collect();
        let nomes: Vec<String> = escolhidas
            .iter()
            .map(|id| {
                por_id
                    .get(id.as_str())
                    .map(|f| f.nome.clone())
                    .unwrap_or_default()
            })
            .collect();
        let quantas = escolhidas.len();
        let (reordenar, tirar, marcadas) = (
            self.escolhidas.clone(),
            self.escolhidas.clone(),
            self.marcadas.clone(),
        );
        let tem_marcadas = !self.marcadas.get().is_empty();
        let texto = if quantas == 0 {
            "Marque as fotos acima: elas entram aqui, na ordem do vídeo.".to_owned()
        } else {
            format!("{quantas} no vídeo · arraste para mudar a ordem (ou Alt + setas)")
        };
        VStack::new((
            HStack::new((
                Text::new("Nome do vídeo").style(TextStyle::Headline),
                TextField::new(self.titulo.binding())
                    .placeholder(titulo_padrao())
                    .width(320.0),
                Text::new(texto)
                    .style(TextStyle::Callout)
                    .foreground(Semantic::InkMuted)
                    .grow(1.0),
                Button::new("Tirar do vídeo")
                    .style(ButtonStyle::Secondary)
                    .disabled(!tem_marcadas)
                    .on_click(move || {
                        let fora = marcadas.get();
                        let mut escolhidas = tirar.get();
                        let mut i = 0;
                        escolhidas.retain(|_| {
                            let fica = !fora.contains(&i);
                            i += 1;
                            fica
                        });
                        tirar.set(escolhidas);
                        marcadas.set(BTreeSet::new());
                    }),
            ))
            .spacing(12.0)
            .align(Align::Center),
            Filmstrip::new(quantas, move |cell: FilmstripCell| {
                let imagem: AnyView = match miniaturas.get(cell.index).cloned().flatten() {
                    Some(dados) => Box::new(Image::new(dados).size(120.0, 80.0).corner_radius(4.0)),
                    None => Box::new(Spacer::new()),
                };
                VStack::new((
                    imagem,
                    Text::new(format!("{}", cell.index + 1)).style(TextStyle::Callout),
                ))
                .spacing(4.0)
                .align(Align::Center)
            })
            .cell_width(128.0)
            .height(116.0)
            .mode(SelectionMode::Multiple)
            .selection(self.marcadas.binding())
            .reorderable(true)
            .on_reorder(move |de, para| {
                let mut ordem = reordenar.get();
                if de < ordem.len() {
                    let item = ordem.remove(de);
                    ordem.insert(para.min(ordem.len()), item);
                    reordenar.set(ordem);
                }
            })
            .cell_name(move |i| {
                format!(
                    "No vídeo {} · {}",
                    i + 1,
                    nomes.get(i).cloned().unwrap_or_default()
                )
            })
            .label("Fotos do vídeo"),
        ))
        .spacing(8.0)
        .align(Align::Stretch)
    }
}

fn centro(estado: EmptyState) -> AnyView {
    Box::new(
        VStack::new((estado,))
            .align(Align::Center)
            .justify(Justify::Center)
            .grow(1.0),
    )
}

fn ler_o_catalogo(catalogo: &Path) -> Result<Vec<FotoDoCatalogo>, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let repositorio = fotos::abrir_catalogo(catalogo).await?;
        let todas = repositorio
            .find_all()
            .await
            .map_err(|e| format!("o catálogo não leu: {e}"))?;
        Ok(fotos::listar(todas))
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn foto(id: &str, sessao: Option<&str>, minuto: u32) -> FotoDoCatalogo {
        use chrono::TimeZone;
        FotoDoCatalogo {
            id: id.into(),
            nome: format!("{id}.jpg"),
            sessao: sessao.map(str::to_owned),
            importada: chrono::Utc
                .with_ymd_and_hms(2026, 12, 12, 10, minuto, 0)
                .unwrap(),
            miniatura: PathBuf::from(format!("/m/{id}.jpg")),
        }
    }

    #[test]
    fn as_fotos_se_juntam_por_sessao_e_as_sem_sessao_vao_para_o_fim() {
        let fotos = vec![
            foto("a1", Some("A"), 50),
            foto("x", None, 45),
            foto("b1", Some("B"), 40),
            foto("a2", Some("A"), 30),
        ];
        let titulos = HashMap::from([("A".to_owned(), "Família Souza".to_owned())]);
        let grupos = agrupar(&fotos, &titulos);
        let resumo: Vec<(&str, usize)> = grupos
            .iter()
            .map(|g| (g.titulo.as_str(), g.fotos.len()))
            .collect();
        assert_eq!(
            resumo,
            [
                ("Família Souza", 2),
                ("Sessão B", 1),
                ("Fotos sem sessão", 1)
            ]
        );
    }

    #[test]
    fn marcar_poe_no_fim_e_desmarcar_tira_sem_mexer_no_resto() {
        let mut escolhidas = vec!["a".to_owned(), "b".to_owned()];
        alternar(&mut escolhidas, "c", true);
        alternar(&mut escolhidas, "a", true);
        assert_eq!(escolhidas, ["a", "b", "c"]);
        alternar(&mut escolhidas, "b", false);
        assert_eq!(escolhidas, ["a", "c"]);
    }
}
