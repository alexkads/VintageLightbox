//! ⚙️ O projetor em segundo plano: revela as fotos, monta a prévia no motor e gera os vídeos,
//! sem nunca segurar a janela. A tela lê o [`Estado`] e manda pedidos; cada mudança acorda a
//! janela.
//!
//! - **Prévia:** uma sessão do motor só dela, em `<pasta>/.previa/`, com o projeto montado em 16:9.
//!   A tela pede quadros pelo momento (agrupados de meio em meio segundo); o motor os desenha a
//!   640 px, o mais novo primeiro, e eles ficam guardados até o projeto mudar.
//! - **Vídeos:** outra sessão, na pasta da Projeção, uma versão por vez. Cada uma é gravada como
//!   `… (gerando).mp4` e só ganha o nome final quando termina: a Beta que fecha no meio (Voltar
//!   ao VintageLightbox, #51) nunca deixa um vídeo pela metade com cara de pronto.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use ravenrs::prelude::ImageData;
use ravenrs_effects_video_cli::engine::Session;
use ravenrs_effects_video_cli::projector;

use super::fotos::{self, FotoDaProjecao, Origem};
use super::motor::{self, Falha, Formato, Modelo, Pronto};

/// Os quadros da prévia vêm de meio em meio segundo.
pub const PASSO_DA_PREVIA_MS: u64 = 500;
/// O lado maior dos quadros da prévia (a "Prévia rápida · 640 px" da prancha).
pub const LADO_DA_PREVIA: u32 = 640;

/// Em que pé estão as fotos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fotos {
    /// Revelando: quantas já foram, de quantas.
    Revelando(usize, usize),
    /// Prontas, na ordem do carrossel.
    Prontas(Vec<FotoDaProjecao>),
    /// Não deu, com o motivo.
    Falhou(String),
}

/// O que se pede para montar: o mesmo pedido não remonta.
#[derive(Clone, Debug, PartialEq)]
pub struct Montagem {
    pub modelo: Modelo,
    pub segundos: f64,
    /// Os ids das fotos, na ordem do carrossel.
    pub ordem: Vec<String>,
}

/// A prévia que o motor tem montada.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Previa {
    /// Nada ainda.
    #[default]
    Nada,
    /// Montando.
    Montando,
    /// Pronta: a duração, em milissegundos, e quantos slides.
    Pronta { duracao_ms: u64, slides: usize },
    /// O motor recusou.
    Falhou(String),
}

/// A geração dos vídeos.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Geracao {
    #[default]
    Parada,
    /// Gerando a versão `atual` (de 1 a `total`), com a fração e o que o motor diz.
    Gerando {
        atual: usize,
        total: usize,
        formato: Formato,
        fracao: f64,
        passo: String,
    },
}

/// Um aviso para a tela mostrar uma vez (título, texto, se é erro).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub titulo: String,
    pub texto: String,
    pub erro: bool,
}

/// O que a tela lê.
#[derive(Debug)]
pub struct Estado {
    pub fotos: Fotos,
    pub previa: Previa,
    pub geracao: Geracao,
    /// Os vídeos prontos nesta abertura, o mais novo por último.
    pub prontos: Vec<Pronto>,
    pub avisos: Vec<Aviso>,
    /// A montagem pedida por último (a tela compara antes de pedir outra).
    pub pedida: Option<Montagem>,
}

enum Pedido {
    Montar(Montagem),
    Quadro(u64),
    Gerar {
        montagem: Montagem,
        formatos: Vec<Formato>,
    },
}

/// O projetor de uma Projeção: fotos de uma sessão ou de várias.
pub struct Projetor {
    pub pasta: PathBuf,
    pub titulo: String,
    /// De onde vieram as fotos (o "Trocar fotos" parte delas).
    pub origem: Origem,
    estado: Arc<Mutex<Estado>>,
    quadros: Arc<Mutex<HashMap<u64, ImageData>>>,
    /// As miniaturas da tira, feitas uma vez por foto.
    miniaturas: Mutex<HashMap<String, ImageData>>,
    pedidos_de_quadro: Arc<Mutex<HashSet<u64>>>,
    /// Muda a cada montagem: quadro de uma montagem velha não entra.
    revisao: Arc<AtomicU64>,
    previa: Sender<Pedido>,
    geracao: Sender<Pedido>,
    cancelar: Arc<AtomicBool>,
}

impl std::fmt::Debug for Projetor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Projetor")
            .field("pasta", &self.pasta)
            .finish_non_exhaustive()
    }
}

type Acordar = Arc<dyn Fn() + Send + Sync>;

impl Projetor {
    /// Abre uma Projeção: a pasta dos vídeos, as fotos reveladas (em segundo plano) e as duas
    /// sessões do motor.
    pub fn abrir(catalogo: &Path, titulo: &str, origem: Origem, acordar: Acordar) -> Arc<Self> {
        let pasta = fotos::pasta_da_projecao(catalogo, titulo);
        let _ = std::fs::create_dir_all(&pasta);
        limpar_pela_metade(&pasta);
        let estado = Arc::new(Mutex::new(Estado {
            fotos: Fotos::Revelando(0, 0),
            previa: Previa::Nada,
            geracao: Geracao::Parada,
            prontos: Vec::new(),
            avisos: Vec::new(),
            pedida: None,
        }));
        let (previa, recebe_previa) = channel();
        let (geracao, recebe_geracao) = channel();
        let projetor = Arc::new(Self {
            pasta: pasta.clone(),
            titulo: titulo.to_owned(),
            origem,
            estado,
            quadros: Arc::default(),
            miniaturas: Mutex::default(),
            pedidos_de_quadro: Arc::default(),
            revisao: Arc::default(),
            previa,
            geracao,
            cancelar: Arc::default(),
        });
        // As fotos, reveladas pelo catálogo.
        {
            let p = projetor.clone();
            let (catalogo, acordar) = (catalogo.to_path_buf(), acordar.clone());
            std::thread::Builder::new()
                .name("projecao-fotos".into())
                .spawn(move || p.revelar(&catalogo, &acordar))
                .ok();
        }
        {
            let p = projetor.clone();
            let acordar = acordar.clone();
            std::thread::Builder::new()
                .name("projecao-previa".into())
                .spawn(move || p.laco_da_previa(&recebe_previa, &acordar))
                .ok();
        }
        {
            let p = projetor.clone();
            std::thread::Builder::new()
                .name("projecao-videos".into())
                .spawn(move || p.laco_da_geracao(&recebe_geracao, &acordar))
                .ok();
        }
        projetor
    }

    /// 🧪 Um projetor parado, sem motor nem catálogo, com as fotos já prontas e a prévia num
    /// quadro: para a captura da tela.
    #[cfg(test)]
    pub fn de_teste(
        pasta: &Path,
        titulo: &str,
        prontas: Vec<FotoDaProjecao>,
        quadro: ImageData,
        duracao_ms: u64,
    ) -> Arc<Self> {
        let (previa, _) = channel();
        let (geracao, _) = channel();
        let pedida = Montagem {
            modelo: Modelo::CarrosselQuente,
            segundos: motor::SEGUNDOS_POR_SLIDE,
            ordem: prontas.iter().map(|f| f.id.clone()).collect(),
        };
        let miniaturas = prontas
            .iter()
            .filter_map(|f| Some((f.id.clone(), miniatura(&f.revelada)?)))
            .collect();
        let slides = prontas.len();
        let estado = Estado {
            fotos: Fotos::Prontas(prontas),
            previa: Previa::Pronta { duracao_ms, slides },
            geracao: Geracao::Parada,
            prontos: Vec::new(),
            avisos: Vec::new(),
            pedida: Some(pedida),
        };
        Arc::new(Self {
            pasta: pasta.to_path_buf(),
            titulo: titulo.to_owned(),
            origem: Origem::Fotos(Vec::new()),
            estado: Arc::new(Mutex::new(estado)),
            quadros: Arc::new(Mutex::new(HashMap::from([(0, quadro)]))),
            miniaturas: Mutex::new(miniaturas),
            pedidos_de_quadro: Arc::default(),
            revisao: Arc::default(),
            previa,
            geracao,
            cancelar: Arc::default(),
        })
    }

    /// Lê o estado (com o lock só pelo tempo de `ler`).
    pub fn ler<T>(&self, ler: impl FnOnce(&Estado) -> T) -> Option<T> {
        self.estado.lock().ok().map(|e| ler(&e))
    }

    /// Os avisos novos, que saem da fila.
    pub fn avisos(&self) -> Vec<Aviso> {
        self.estado
            .lock()
            .map(|mut e| std::mem::take(&mut e.avisos))
            .unwrap_or_default()
    }

    /// A miniatura de uma foto do carrossel.
    pub fn miniatura(&self, id: &str) -> Option<ImageData> {
        self.miniaturas.lock().ok().and_then(|m| m.get(id).cloned())
    }

    /// Pede a prévia desta montagem, se não é a que já foi pedida.
    pub fn montar(&self, montagem: Montagem) {
        let Ok(mut estado) = self.estado.lock() else {
            return;
        };
        if estado.pedida.as_ref() == Some(&montagem) || montagem.ordem.is_empty() {
            return;
        }
        estado.pedida = Some(montagem.clone());
        estado.previa = Previa::Montando;
        drop(estado);
        self.revisao.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut q) = self.quadros.lock() {
            q.clear();
        }
        if let Ok(mut p) = self.pedidos_de_quadro.lock() {
            p.clear();
        }
        let _ = self.previa.send(Pedido::Montar(montagem));
    }

    /// O quadro do momento `ms`, se já está pronto; se não, pede ao motor.
    pub fn quadro(&self, ms: u64) -> Option<ImageData> {
        let chave = ms / PASSO_DA_PREVIA_MS * PASSO_DA_PREVIA_MS;
        if let Some(quadro) = self
            .quadros
            .lock()
            .ok()
            .and_then(|q| q.get(&chave).cloned())
        {
            return Some(quadro);
        }
        let novo = self
            .pedidos_de_quadro
            .lock()
            .map(|mut p| p.insert(chave))
            .unwrap_or(false);
        if novo {
            let _ = self.previa.send(Pedido::Quadro(chave));
        }
        None
    }

    /// Gera as versões, uma por vez. Recusa se já está gerando.
    pub fn gerar(&self, montagem: Montagem, formatos: Vec<Formato>) -> Result<(), String> {
        if formatos.is_empty() {
            return Err("Escolha ao menos uma versão".into());
        }
        let Ok(mut estado) = self.estado.lock() else {
            return Err("estado indisponível".into());
        };
        if estado.geracao != Geracao::Parada {
            return Err("Já há um vídeo sendo gerado".into());
        }
        // O espaço: ~1 MB por segundo de vídeo, por versão (8 Mbit/s), com folga de 2×.
        let segundos = montagem.ordem.len() as f64 * (montagem.segundos + projector::DARK);
        let precisa = (segundos * 1_000_000.0 * 2.0) as u64 * formatos.len() as u64;
        if let Some(livre) = espaco_livre(&self.pasta)
            && livre < precisa
        {
            return Err(format!(
                "Falta espaço em disco: o vídeo pede uns {} e há {} livres",
                crate::formatar_bytes(precisa),
                crate::formatar_bytes(livre)
            ));
        }
        estado.geracao = Geracao::Gerando {
            atual: 1,
            total: formatos.len(),
            formato: formatos[0],
            fracao: 0.0,
            passo: "Montando a projeção…".into(),
        };
        drop(estado);
        self.cancelar.store(false, Ordering::Release);
        self.geracao
            .send(Pedido::Gerar { montagem, formatos })
            .map_err(|_| "o motor de vídeo parou".to_owned())
    }

    /// Cancela a versão em curso (e as que faltam): o arquivo pela metade sai.
    pub fn cancelar(&self) {
        self.cancelar.store(true, Ordering::Release);
    }

    fn mudar(&self, acordar: &Acordar, mudar: impl FnOnce(&mut Estado)) {
        if let Ok(mut estado) = self.estado.lock() {
            mudar(&mut estado);
        }
        acordar();
    }

    fn revelar(&self, catalogo: &Path, acordar: &Acordar) {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => return self.mudar(acordar, |s| s.fotos = Fotos::Falhou(e.to_string())),
        };
        let resultado = rt.block_on(async {
            let repositorio = fotos::abrir_catalogo(catalogo).await?;
            let destino = fotos::pasta_das_reveladas(catalogo);
            fotos::revelar(repositorio, &self.origem, &destino, |feitas, total| {
                self.mudar(acordar, |s| s.fotos = Fotos::Revelando(feitas, total));
            })
            .await
        });
        if let Ok(prontas) = &resultado {
            let feitas: HashMap<String, ImageData> = prontas
                .iter()
                .filter_map(|f| Some((f.id.clone(), miniatura(&f.revelada)?)))
                .collect();
            if let Ok(mut m) = self.miniaturas.lock() {
                *m = feitas;
            }
        }
        self.mudar(acordar, |s| {
            s.fotos = match resultado {
                Ok(prontas) if prontas.is_empty() => Fotos::Falhou(match self.origem {
                    Origem::Sessao(_) => "Esta sessão não tem fotos neste computador. Use \"Trocar fotos\" para escolher fotos de outras sessões, ou importe as desta no VintageLightbox de sempre.".into(),
                    Origem::Fotos(_) => "Nenhuma das fotos escolhidas revelou. Use \"Trocar fotos\" para escolher outras.".into(),
                }),
                Ok(prontas) => Fotos::Prontas(prontas),
                Err(motivo) => Fotos::Falhou(motivo),
            }
        });
    }

    fn fotos_da_montagem(&self, montagem: &Montagem) -> Vec<PathBuf> {
        let prontas = match self.ler(|e| e.fotos.clone()) {
            Some(Fotos::Prontas(prontas)) => prontas,
            _ => return Vec::new(),
        };
        montagem
            .ordem
            .iter()
            .filter_map(|id| {
                prontas
                    .iter()
                    .find(|f| &f.id == id)
                    .map(|f| f.revelada.clone())
            })
            .collect()
    }

    fn laco_da_previa(&self, pedidos: &Receiver<Pedido>, acordar: &Acordar) {
        let pasta = self.pasta.join(".previa");
        let mut sessao: Option<Session> = None;
        let mut fila: Vec<u64> = Vec::new();
        loop {
            // Junta o que chegou: a montagem mais nova vale, e os quadros vão do mais novo.
            let primeiro = if fila.is_empty() {
                match pedidos.recv() {
                    Ok(p) => Some(p),
                    Err(_) => return,
                }
            } else {
                pedidos.try_recv().ok()
            };
            let mut montar = None;
            for pedido in primeiro.into_iter().chain(pedidos.try_iter()) {
                match pedido {
                    Pedido::Montar(m) => {
                        montar = Some(m);
                        fila.clear();
                    }
                    Pedido::Quadro(ms) => fila.push(ms),
                    Pedido::Gerar { .. } => {}
                }
            }
            if let Some(montagem) = montar {
                let revisao = self.revisao.load(Ordering::Acquire);
                let resultado = self.montar_a_previa(&pasta, &montagem, &mut sessao);
                if self.revisao.load(Ordering::Acquire) == revisao {
                    self.mudar(acordar, |s| {
                        s.previa = match resultado {
                            Ok((duracao_ms, slides)) => Previa::Pronta { duracao_ms, slides },
                            Err(motivo) => Previa::Falhou(motivo),
                        }
                    });
                }
                continue;
            }
            let Some(ms) = fila.pop() else { continue };
            let Some(s) = sessao.as_mut() else { continue };
            let revisao = self.revisao.load(Ordering::Acquire);
            let quadro = s
                .frame_png(ms as f64 / 1000.0, LADO_DA_PREVIA)
                .ok()
                .and_then(|png| image::load_from_memory(&png).ok())
                .and_then(|img| {
                    let rgba = img.to_rgba8();
                    ImageData::from_rgba8(rgba.width(), rgba.height(), rgba.into_raw())
                });
            if let Some(quadro) = quadro
                && self.revisao.load(Ordering::Acquire) == revisao
            {
                if let Ok(mut q) = self.quadros.lock() {
                    q.insert(ms, quadro);
                }
                acordar();
            }
        }
    }

    fn montar_a_previa(
        &self,
        pasta: &Path,
        montagem: &Montagem,
        sessao: &mut Option<Session>,
    ) -> Result<(u64, usize), String> {
        // Uma sessão nova a cada montagem: o projeto começa do zero, sem composições velhas.
        *sessao = None;
        let fotos = self.fotos_da_montagem(montagem);
        let aberta = motor::abrir_previa(pasta, &fotos, montagem.modelo, montagem.segundos)?;
        *sessao = Some(aberta.sessao);
        Ok(((aberta.segundos * 1000.0) as u64, aberta.slides))
    }

    fn laco_da_geracao(&self, pedidos: &Receiver<Pedido>, acordar: &Acordar) {
        while let Ok(pedido) = pedidos.recv() {
            let Pedido::Gerar { montagem, formatos } = pedido else {
                continue;
            };
            let fotos = self.fotos_da_montagem(&montagem);
            let carrossel = match motor::montar_carrossel(&self.pasta, &fotos) {
                Ok(c) => c,
                Err(motivo) => {
                    self.mudar(acordar, |s| {
                        s.geracao = Geracao::Parada;
                        s.avisos.push(Aviso {
                            titulo: "O vídeo não saiu".into(),
                            texto: motivo,
                            erro: true,
                        });
                    });
                    continue;
                }
            };
            let total = formatos.len();
            for (i, formato) in formatos.into_iter().enumerate() {
                if self.cancelar.load(Ordering::Acquire) {
                    break;
                }
                self.mudar(acordar, |s| {
                    s.geracao = Geracao::Gerando {
                        atual: i + 1,
                        total,
                        formato,
                        fracao: 0.0,
                        passo: "Montando a projeção…".into(),
                    }
                });
                let nome = motor::nome_do_video(&self.titulo, montagem.modelo, formato);
                let final_ = self.pasta.join(&nome);
                let gerando = self.pasta.join(nome.replace(".mp4", " (gerando).mp4"));
                let mut andamento = |fracao: Option<f64>, passo: &str| {
                    let passo = passo.to_owned();
                    self.mudar(acordar, |s| {
                        if let Geracao::Gerando {
                            fracao: f,
                            passo: p,
                            ..
                        } = &mut s.geracao
                        {
                            if let Some(fracao) = fracao {
                                *f = fracao;
                            }
                            *p = passo;
                        }
                    });
                };
                let resultado = motor::gerar(
                    &self.pasta,
                    &carrossel,
                    motor::Versao {
                        modelo: montagem.modelo,
                        formato,
                        segundos: montagem.segundos,
                    },
                    &gerando,
                    &self.cancelar,
                    &mut andamento,
                )
                .and_then(|mut pronto| {
                    let _ = std::fs::remove_file(&final_);
                    std::fs::rename(&gerando, &final_).map_err(|e| Falha::Motor(e.to_string()))?;
                    let projeto = final_.with_extension("ecproj");
                    let _ = std::fs::rename(gerando.with_extension("ecproj"), &projeto);
                    pronto.arquivo = final_.clone();
                    Ok(pronto)
                });
                match resultado {
                    Ok(pronto) => self.mudar(acordar, |s| {
                        s.avisos.push(Aviso {
                            titulo: "Vídeo pronto".into(),
                            texto: format!(
                                "{} · {}",
                                formato.nome(),
                                duracao(pronto.fatos.seconds)
                            ),
                            erro: false,
                        });
                        s.prontos.push(pronto);
                    }),
                    Err(Falha::Cancelado) => {
                        let _ = std::fs::remove_file(&gerando);
                        self.mudar(acordar, |s| {
                            s.avisos.push(Aviso {
                                titulo: "Geração cancelada".into(),
                                texto: "O vídeo pela metade saiu; os prontos ficaram.".into(),
                                erro: false,
                            })
                        });
                        break;
                    }
                    Err(Falha::Motor(motivo)) => {
                        let _ = std::fs::remove_file(&gerando);
                        self.mudar(acordar, |s| {
                            s.avisos.push(Aviso {
                                titulo: format!("O vídeo {} não saiu", formato.nome()),
                                texto: motivo,
                                erro: true,
                            })
                        });
                    }
                }
            }
            self.mudar(acordar, |s| s.geracao = Geracao::Parada);
        }
    }
}

/// A miniatura de uma foto para a tira e para a escolha.
pub fn miniatura(revelada: &Path) -> Option<ImageData> {
    let imagem = image::open(revelada).ok()?.thumbnail(240, 160).to_rgba8();
    ImageData::from_rgba8(imagem.width(), imagem.height(), imagem.into_raw())
}

/// "2 min 14 s".
pub fn duracao(segundos: f64) -> String {
    let total = segundos.round() as u64;
    match total / 60 {
        0 => format!("{total} s"),
        minutos => format!("{minutos} min {} s", total % 60),
    }
}

/// Os `… (gerando).mp4` de uma Beta que fechou no meio saem ao abrir a Projeção.
pub fn limpar_pela_metade(pasta: &Path) {
    let Ok(itens) = std::fs::read_dir(pasta) else {
        return;
    };
    for item in itens.flatten() {
        let nome = item.file_name().to_string_lossy().into_owned();
        if nome.contains(" (gerando).") {
            let _ = std::fs::remove_file(item.path());
        }
    }
}

/// O espaço livre do disco da pasta, quando o sistema diz.
fn espaco_livre(pasta: &Path) -> Option<u64> {
    let saida = std::process::Command::new("df")
        .arg("-k")
        .arg(pasta)
        .output()
        .ok()?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    let linha = texto.lines().nth(1)?;
    let kb: u64 = linha.split_whitespace().nth(3)?.parse().ok()?;
    Some(kb * 1024)
}

/// Abre a pasta no gerenciador de arquivos do sistema.
pub fn abrir_pasta(pasta: &Path) {
    let programa = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(programa).arg(pasta).spawn();
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_duracao_e_dita_como_gente() {
        assert_eq!(duracao(12.4), "12 s");
        assert_eq!(duracao(134.0), "2 min 14 s");
    }

    #[test]
    fn o_video_pela_metade_sai_ao_abrir() {
        let pasta = tempfile::tempdir().unwrap();
        std::fs::write(
            pasta
                .path()
                .join("Ensaio — projeção prata 16x9 (gerando).mp4"),
            b"x",
        )
        .unwrap();
        std::fs::write(pasta.path().join("Ensaio — projeção prata 9x16.mp4"), b"x").unwrap();
        limpar_pela_metade(pasta.path());
        let sobrou: Vec<_> = std::fs::read_dir(pasta.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(sobrou, ["Ensaio — projeção prata 9x16.mp4"]);
    }
}

/// 🎬 O projetor inteiro, de ponta a ponta, como a tela o usa: catálogo de verdade, fotos
/// reveladas, prévia montada no motor, um quadro desenhado e um vídeo gerado. Pesado: roda com
/// `VLB_MOTOR_DE_VERDADE=1` (em `--release`).
#[cfg(test)]
mod ponta_a_ponta {
    use std::time::{Duration, Instant};

    use super::*;
    use domain::entities::Photo;
    use domain::repositories::PhotoRepository;

    fn esperar(o_que: &str, segundos: u64, mut pronto: impl FnMut() -> bool) {
        let ate = Instant::now() + Duration::from_secs(segundos);
        while !pronto() {
            assert!(Instant::now() < ate, "não chegou a tempo: {o_que}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn da_sessao_ao_video() {
        if std::env::var_os("VLB_MOTOR_DE_VERDADE").is_none() {
            return;
        }
        let catalogo = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let banco = catalogo.path().join("vintage_lightbox.db");
            let pool = infrastructure::create_pool(&format!("sqlite:{}?mode=rwc", banco.display()))
                .await
                .unwrap();
            infrastructure::run_migrations(&pool).await.unwrap();
            let repositorio = infrastructure::PhotoRepositoryImpl::new(pool);
            for i in 0..4u32 {
                let caminho = catalogo.path().join(format!("IMG_{i}.jpg"));
                image::RgbImage::from_fn(1600, 1066, |x, y| {
                    image::Rgb([
                        (x * 255 / 1600) as u8,
                        (y * 255 / 1066) as u8,
                        (i * 60) as u8,
                    ])
                })
                .save(&caminho)
                .unwrap();
                let mut foto =
                    Photo::new(domain::value_objects::FilePath::try_from(caminho).unwrap());
                foto.definir_sessao(Some("sessao-1".into()));
                repositorio.save(&foto).await.unwrap();
            }
        });
        let acordou = Arc::new(AtomicU64::new(0));
        let contador = acordou.clone();
        let projetor = Projetor::abrir(
            catalogo.path(),
            "Ensaio de ponta a ponta",
            Origem::Sessao("sessao-1".into()),
            Arc::new(move || {
                contador.fetch_add(1, Ordering::Relaxed);
            }),
        );
        esperar("as fotos reveladas", 120, || {
            matches!(projetor.ler(|e| e.fotos.clone()), Some(Fotos::Prontas(_)))
        });
        let Some(Fotos::Prontas(prontas)) = projetor.ler(|e| e.fotos.clone()) else {
            unreachable!()
        };
        assert_eq!(prontas.len(), 4);
        assert!(
            projetor.miniatura(&prontas[0].id).is_some(),
            "a tira sem miniatura"
        );
        let ordem: Vec<String> = prontas.iter().rev().map(|f| f.id.clone()).collect();
        let montagem = Montagem {
            modelo: Modelo::SalaEscura3d,
            segundos: 2.0,
            ordem,
        };
        projetor.montar(montagem.clone());
        esperar("a prévia", 120, || {
            matches!(
                projetor.ler(|e| e.previa.clone()),
                Some(Previa::Pronta { .. })
            )
        });
        assert_eq!(
            projetor.ler(|e| e.previa.clone()),
            Some(Previa::Pronta {
                duracao_ms: (4.0 * (2.0 + projector::DARK) * 1000.0) as u64,
                slides: 4
            })
        );
        let mut quadro = None;
        esperar("um quadro da prévia", 60, || {
            quadro = projetor.quadro(1_200);
            quadro.is_some()
        });
        assert_eq!(quadro.map(|q| q.width()), Some(LADO_DA_PREVIA));
        projetor
            .gerar(montagem.clone(), vec![Formato::Celular])
            .unwrap();
        assert!(
            projetor.gerar(montagem, vec![Formato::Tv]).is_err(),
            "dois vídeos ao mesmo tempo"
        );
        esperar("o vídeo", 300, || {
            projetor
                .ler(|e| e.geracao == Geracao::Parada && !e.prontos.is_empty())
                .unwrap_or(false)
        });
        let pronto = projetor.ler(|e| e.prontos[0].clone()).unwrap();
        assert_eq!((pronto.fatos.width, pronto.fatos.height), (720, 1280));
        assert!(
            pronto
                .arquivo
                .ends_with("Ensaio de ponta a ponta — projeção sala 3D 9x16.mp4")
        );
        assert!(pronto.arquivo.with_extension("ecproj").is_file());
        assert!(
            !std::fs::read_dir(&projetor.pasta)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().contains("(gerando)"))
        );
        let avisos = projetor.avisos();
        assert!(
            avisos.iter().any(|a| a.titulo == "Vídeo pronto" && !a.erro),
            "{avisos:?}"
        );
        assert!(
            acordou.load(Ordering::Relaxed) > 0,
            "a janela nunca foi acordada"
        );
    }
}
