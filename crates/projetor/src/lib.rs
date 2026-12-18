//! 🎞️ O projetor de slides antigo, pelo motor do EffectCraft embutido (`ravenrs-effects`), sem
//! tela (alexkads/VintageLightbox#99): os modelos de projetor, o carrossel na ordem do operador,
//! a prévia e o vídeo gerado.
//!
//! É o mesmo motor da Projeção da Beta (`crates/ui-ravenrs/src/projecao/motor.rs`, #63), no mesmo
//! `rev` do RavenRS, para o app de sempre chamar como programa à parte (`src/main.rs`). A mesma
//! entrada dá o mesmo vídeo nas duas interfaces.
//!
//! O motor só lê e grava dentro da pasta da Projeção (`Session::start` confina a sessão a ela):
//! por isso o carrossel (`.carrossel/`) e os vídeos ficam lá dentro.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ravenrs_effects_video_cli::engine::{Advance, Engine, Session, Watch};
use ravenrs_effects_video_cli::projector::{self, Format, Options, Order, Style, Wall};
use ravenrs_effects_video_cli::video::{self, VideoFacts};

/// Os modelos de projetor da prancha (P1, "Modelos"). Cada um é um jeito de o motor montar a
/// projeção: a cor do filme, onde a luz bate, a lente e a poeira.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modelo {
    /// O carrossel de slides em cor quente, projetado na parede de reboco, com lente e poeira.
    CarrosselQuente,
    /// O filme desbotado de décadas (pretos levantados, magenta), na tela de projeção.
    DesbotadoAnos60,
    /// Preto e branco prateado, no escuro, com poeira.
    Prata,
    /// A sala escura em 3D: o feixe atravessa a sala até a parede do fundo.
    SalaEscura3d,
}

impl Modelo {
    /// Todos, na ordem da prancha.
    pub const TODOS: [Modelo; 4] = [
        Self::CarrosselQuente,
        Self::DesbotadoAnos60,
        Self::Prata,
        Self::SalaEscura3d,
    ];

    /// O nome na tela.
    pub fn nome(self) -> &'static str {
        match self {
            Self::CarrosselQuente => "Carrossel quente",
            Self::DesbotadoAnos60 => "Desbotado anos 60",
            Self::Prata => "Prata",
            Self::SalaEscura3d => "Sala escura 3D",
        }
    }

    /// A linha de baixo, na tela.
    pub fn descricao(self) -> &'static str {
        match self {
            Self::CarrosselQuente => "Luz quente, grão médio, clack",
            Self::DesbotadoAnos60 => "Pretos levantados, magenta",
            Self::Prata => "Preto e branco, grão fino",
            Self::SalaEscura3d => "O feixe de luz atravessa a sala",
        }
    }

    /// O pedaço do nome do arquivo de vídeo.
    pub fn no_arquivo(self) -> &'static str {
        match self {
            Self::CarrosselQuente => "carrossel quente",
            Self::DesbotadoAnos60 => "desbotado",
            Self::Prata => "prata",
            Self::SalaEscura3d => "sala 3D",
        }
    }

    /// A palavra da linha de comando (`--modelo`), que o app de sempre manda.
    pub fn chave(self) -> &'static str {
        match self {
            Self::CarrosselQuente => "carrossel-quente",
            Self::DesbotadoAnos60 => "desbotado",
            Self::Prata => "prata",
            Self::SalaEscura3d => "sala-3d",
        }
    }

    /// O modelo de uma palavra da linha de comando.
    pub fn da_chave(chave: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|m| m.chave() == chave)
    }

    /// O preset do modelo: o ponto de partida, que o operador troca peça por peça ([`Ajustes`]).
    pub fn ajustes(self) -> Ajustes {
        let (estilo, parede, lente, poeira) = match self {
            Self::CarrosselQuente => (Style::Quente, Wall::Parede, true, true),
            Self::DesbotadoAnos60 => (Style::Desbotado, Wall::Tela, true, true),
            Self::Prata => (Style::Prata, Wall::Escuro, false, true),
            Self::SalaEscura3d => (Style::Quente, Wall::Sala3d, false, false),
        };
        Ajustes {
            estilo,
            parede,
            lente,
            poeira,
            chuvisco: true,
        }
    }

    /// O que o motor recebe com o preset do modelo, sem troca nenhuma.
    pub fn opcoes(self, carrossel: &Path, formato: Formato, segundos: f64) -> Options {
        self.ajustes().opcoes(carrossel, formato, segundos)
    }
}

/// 🎛️ As peças de um preset, cada uma trocável (dono, 18/12/2026: *"tem que ter opção de ligar e
/// desligar o chuvisco"* e *"possibilitar a troca de presets"*): a cor do filme, onde a luz cai,
/// o chuvisco, a poeira e a lente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ajustes {
    pub estilo: Style,
    pub parede: Wall,
    pub lente: bool,
    pub poeira: bool,
    pub chuvisco: bool,
}

impl Ajustes {
    /// O que o motor recebe: as fotos do carrossel, as peças e o formato.
    pub fn opcoes(self, carrossel: &Path, formato: Formato, segundos: f64) -> Options {
        let mut opcoes = Options::new(carrossel);
        // O carrossel já está na ordem do operador (`001.jpg`, `002.jpg`…).
        opcoes.order = Order::Name;
        opcoes.format = formato.do_motor();
        opcoes.seconds = segundos;
        opcoes.style = self.estilo;
        opcoes.wall = self.parede;
        opcoes.lens = self.lente;
        opcoes.dust = self.poeira;
        opcoes.grain = self.chuvisco;
        opcoes
    }
}

/// As versões do vídeo: todos os formatos que o TikTok, o Instagram e o YouTube publicam, em
/// 1080 (dono, 18/12/2026: *"temos que ter todos os formatos de vídeos do TikTok, Instagram e
/// Youtube"*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    /// 16:9, 1920 × 1080: YouTube e TV.
    Tv,
    /// 9:16, 1080 × 1920: TikTok, Reels, Stories e Shorts.
    Celular,
    /// 4:5, 1080 × 1350: o feed do Instagram e do Facebook.
    Retrato,
    /// 1:1, 1080 × 1080: o quadrado do feed.
    Quadrado,
}

impl Formato {
    /// Todos, na ordem da tela: o vertical primeiro.
    pub const TODOS: [Formato; 4] = [Self::Celular, Self::Retrato, Self::Quadrado, Self::Tv];

    /// O nome na tela.
    pub fn nome(self) -> &'static str {
        match self {
            Self::Tv => "16:9 · YouTube e TV",
            Self::Celular => "9:16 · TikTok, Reels, Stories e Shorts",
            Self::Retrato => "4:5 · feed do Instagram",
            Self::Quadrado => "1:1 · quadrado do feed",
        }
    }

    /// O pedaço do nome do arquivo.
    pub fn no_arquivo(self) -> &'static str {
        self.chave()
    }

    /// A palavra da linha de comando (`--formato`).
    pub fn chave(self) -> &'static str {
        match self {
            Self::Tv => "16x9",
            Self::Celular => "9x16",
            Self::Retrato => "4x5",
            Self::Quadrado => "1x1",
        }
    }

    /// O formato de uma palavra da linha de comando.
    pub fn da_chave(chave: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|f| f.chave() == chave)
    }

    fn do_motor(self) -> Format {
        match self {
            Self::Tv => Format::Wide,
            Self::Celular => Format::Tall,
            Self::Retrato => Format::Portrait,
            Self::Quadrado => Format::Square,
        }
    }
}

/// Segundos de cada slide, por padrão (o do motor).
pub const SEGUNDOS_POR_SLIDE: f64 = 5.0;

/// Monta o carrossel: `pasta/.carrossel/001.jpg`, `002.jpg`… na ordem de `fotos`, cada um um
/// link para a foto revelada (ou uma cópia, onde o sistema não liga). O carrossel anterior sai.
pub fn montar_carrossel(pasta: &Path, fotos: &[PathBuf]) -> Result<PathBuf, String> {
    if fotos.is_empty() {
        return Err("nenhuma foto no carrossel".into());
    }
    let carrossel = pasta.join(".carrossel");
    if carrossel.exists() {
        std::fs::remove_dir_all(&carrossel).map_err(|e| format!("{}: {e}", carrossel.display()))?;
    }
    std::fs::create_dir_all(&carrossel).map_err(|e| format!("{}: {e}", carrossel.display()))?;
    for (i, foto) in fotos.iter().enumerate() {
        let extensao = foto
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("jpg")
            .to_lowercase();
        let destino = carrossel.join(format!("{:03}.{extensao}", i + 1));
        if std::fs::hard_link(foto, &destino).is_err() {
            std::fs::copy(foto, &destino).map_err(|e| format!("{}: {e}", foto.display()))?;
        }
    }
    Ok(carrossel)
}

/// O nome do vídeo: `<título> — projeção <modelo> <formato>.mp4`, sem os caracteres que um
/// sistema recusa num nome de arquivo.
pub fn nome_do_video(titulo: &str, modelo: Modelo, formato: Formato) -> String {
    let titulo: String = titulo
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let titulo = titulo.trim();
    let titulo = if titulo.is_empty() { "Sessão" } else { titulo };
    format!(
        "{titulo} — projeção {} {}.mp4",
        modelo.no_arquivo(),
        formato.no_arquivo()
    )
}

/// A prévia aberta no motor: a sessão (com a composição que vai ao vídeo ativa), a duração em
/// segundos e quantos slides.
pub struct PreviaAberta {
    pub sessao: Session,
    pub segundos: f64,
    pub slides: usize,
}

/// Monta a prévia do `modelo` no `formato` do vídeo, numa sessão nova confinada a `pasta`, com
/// as fotos na ordem dada. Os quadros saem de `sessao.frame_png`.
pub fn abrir_previa(
    pasta: &Path,
    fotos: &[PathBuf],
    ajustes: Ajustes,
    formato: Formato,
    segundos: f64,
) -> Result<PreviaAberta, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    let carrossel = montar_carrossel(pasta, fotos)?;
    let mut sessao = Session::start(&Engine::Embedded, pasta, false)
        .map_err(|e| format!("o motor não abriu: {e}"))?;
    let opcoes = ajustes.opcoes(&carrossel, formato, segundos);
    let galeria = projector::plan(&opcoes, pasta)?;
    projector::build(&mut sessao, &galeria, &opcoes).map_err(|e| e.to_string())?;
    let comp = projector::output_comp(&mut sessao).map_err(|e| e.to_string())?;
    sessao
        .command("comp.open", serde_json::json!({ "comp": comp }))
        .map_err(|e| e.to_string())?;
    Ok(PreviaAberta {
        sessao,
        segundos: galeria.length,
        slides: galeria.slides.len(),
    })
}

/// O que um vídeo pronto tem, lido do próprio MP4.
#[derive(Clone, Debug, PartialEq)]
pub struct Pronto {
    /// Onde ficou.
    pub arquivo: PathBuf,
    /// Duração, tamanho, quadros e som.
    pub fatos: VideoFacts,
    /// Quantos slides.
    pub slides: usize,
}

/// Por que um vídeo não saiu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    /// O operador cancelou: o arquivo pela metade já saiu (o motor o apaga).
    Cancelado,
    /// O motor recusou, com o motivo.
    Motor(String),
}

impl std::fmt::Display for Falha {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelado => f.write_str("cancelado"),
            Self::Motor(motivo) => f.write_str(motivo),
        }
    }
}

/// Uma versão do vídeo: o modelo de projetor, o formato e quantos segundos cada slide fica.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Versao {
    /// O preset de partida (dá o nome do arquivo).
    pub modelo: Modelo,
    /// As peças como o operador deixou.
    pub ajustes: Ajustes,
    pub formato: Formato,
    pub segundos: f64,
}

/// Gera um vídeo: monta a projeção do `modelo` com as fotos do `carrossel` (dentro de `pasta`),
/// grava o projeto ao lado (`.ecproj`, para abrir no EffectCraft) e renderiza `saida` em H.264
/// com o som do projetor. `cancelar` é olhado a cada décimo de segundo, e `andamento` ouve cada
/// passo do motor (de 0 a 1, com o que ele diz).
pub fn gerar(
    pasta: &Path,
    carrossel: &Path,
    versao: Versao,
    saida: &Path,
    cancelar: &AtomicBool,
    andamento: &mut dyn FnMut(Option<f64>, &str),
) -> Result<Pronto, Falha> {
    if !saida.starts_with(pasta) {
        return Err(Falha::Motor(format!(
            "o vídeo precisa ficar dentro da pasta da Projeção ({})",
            pasta.display()
        )));
    }
    let mut sessao = Session::start(&Engine::Embedded, pasta, false)
        .map_err(|e| Falha::Motor(format!("o motor não abriu: {e}")))?;
    let opcoes = versao
        .ajustes
        .opcoes(carrossel, versao.formato, versao.segundos);
    let mut parar = || cancelar.load(Ordering::Relaxed);
    let mut ouvir = |passo: &Advance| andamento(passo.fraction(), &passo.message);
    let mut olhar = Watch {
        cancelled: &mut parar,
        advance: &mut ouvir,
    };
    let galeria = projector::make_watching(&mut sessao, &opcoes, saida, Some(&mut olhar));
    drop(sessao);
    let galeria = match galeria {
        Ok(galeria) => galeria,
        Err(_) if cancelar.load(Ordering::Relaxed) => {
            let _ = std::fs::remove_file(saida);
            return Err(Falha::Cancelado);
        }
        Err(motivo) => return Err(Falha::Motor(motivo)),
    };
    let fatos = video::probe(saida).map_err(Falha::Motor)?;
    Ok(Pronto {
        arquivo: saida.to_path_buf(),
        fatos,
        slides: galeria.slides.len(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_quatro_modelos_sao_projetores_diferentes() {
        let pasta = Path::new("/tmp/carrossel");
        let opcoes: Vec<_> = Modelo::TODOS
            .iter()
            .map(|m| m.opcoes(pasta, Formato::Tv, 5.0))
            .collect();
        for (i, a) in opcoes.iter().enumerate() {
            for b in &opcoes[i + 1..] {
                assert_ne!(a, b, "dois modelos montam o mesmo projetor");
            }
        }
        assert!(
            opcoes
                .iter()
                .all(|o| o.order == Order::Name && o.photos == pasta)
        );
    }

    #[test]
    fn o_carrossel_segue_a_ordem_do_operador() {
        let pasta = tempfile::tempdir().unwrap();
        let fotos: Vec<PathBuf> = ["c.jpg", "a.JPG", "b.png"]
            .iter()
            .map(|n| {
                let p = pasta.path().join(n);
                std::fs::write(&p, n.as_bytes()).unwrap();
                p
            })
            .collect();
        let carrossel = montar_carrossel(pasta.path(), &fotos).unwrap();
        let mut nomes: Vec<_> = std::fs::read_dir(&carrossel)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        nomes.sort();
        assert_eq!(nomes, ["001.jpg", "002.jpg", "003.png"]);
        assert_eq!(std::fs::read(carrossel.join("001.jpg")).unwrap(), b"c.jpg");
        // Remontar troca o carrossel inteiro.
        let carrossel = montar_carrossel(pasta.path(), &fotos[..1]).unwrap();
        assert_eq!(std::fs::read_dir(&carrossel).unwrap().count(), 1);
        assert!(montar_carrossel(pasta.path(), &[]).is_err());
    }

    #[test]
    fn as_chaves_vao_e_voltam() {
        for m in Modelo::TODOS {
            assert_eq!(Modelo::da_chave(m.chave()), Some(m));
        }
        for f in Formato::TODOS {
            assert_eq!(Formato::da_chave(f.chave()), Some(f));
        }
        assert_eq!(Modelo::da_chave("outro"), None);
    }

    #[test]
    fn o_nome_do_video_cabe_em_qualquer_sistema() {
        assert_eq!(
            nome_do_video("Ensaio: Souza/2026", Modelo::Prata, Formato::Celular),
            "Ensaio- Souza-2026 — projeção prata 9x16.mp4"
        );
        assert_eq!(
            nome_do_video("  ", Modelo::CarrosselQuente, Formato::Tv),
            "Sessão — projeção carrossel quente 16x9.mp4"
        );
    }

    /// 🎬 O vídeo de verdade, pelo motor embutido: cinco fotos, cada modelo e os três formatos
    /// conferidos no próprio MP4 (tamanho, duração, som). Pesado: roda com
    /// `VLB_MOTOR_DE_VERDADE=1` (e `VLB_VIDEOS=<pasta>` para guardar os vídeos).
    #[test]
    fn o_motor_gera_o_video_do_projetor() {
        if std::env::var_os("VLB_MOTOR_DE_VERDADE").is_none() {
            eprintln!("VLB_MOTOR_DE_VERDADE não definida: o vídeo de verdade não roda");
            return;
        }
        let pasta = tempfile::tempdir().unwrap();
        let fotos = fotos_de_teste(pasta.path(), 5);
        let carrossel = montar_carrossel(pasta.path(), &fotos).unwrap();
        let guardar = std::env::var_os("VLB_VIDEOS").map(PathBuf::from);
        let casos = [
            (Modelo::CarrosselQuente, Formato::Tv),
            (Modelo::DesbotadoAnos60, Formato::Celular),
            (Modelo::Prata, Formato::Quadrado),
            (Modelo::SalaEscura3d, Formato::Tv),
        ];
        for (modelo, formato) in casos {
            let saida = pasta
                .path()
                .join(nome_do_video("Ensaio de teste", modelo, formato));
            let nao = AtomicBool::new(false);
            let mut passos = 0;
            let versao = Versao {
                modelo,
                ajustes: modelo.ajustes(),
                formato,
                segundos: 2.0,
            };
            let pronto = gerar(
                pasta.path(),
                &carrossel,
                versao,
                &saida,
                &nao,
                &mut |_, _| {
                    passos += 1;
                },
            )
            .unwrap_or_else(|e| panic!("{}: {e}", modelo.nome()));
            let (largura, altura) = formato.do_motor().size();
            assert_eq!(
                (pronto.fatos.width, pronto.fatos.height),
                (largura, altura),
                "{}",
                modelo.nome()
            );
            assert_eq!(pronto.slides, 5);
            // Cinco slides de 2 s, cada um com o escuro da troca do carrossel.
            let esperado = 5.0 * (2.0 + projector::DARK);
            assert!(
                (pronto.fatos.seconds - esperado).abs() < 0.2,
                "{} durou {}",
                modelo.nome(),
                pronto.fatos.seconds
            );
            assert!(
                pronto.fatos.audio,
                "{} sem o som do projetor",
                modelo.nome()
            );
            assert!(passos > 0, "o motor não disse o andamento");
            assert!(
                saida.with_extension("ecproj").is_file(),
                "o projeto não ficou ao lado"
            );
            if let Some(destino) = &guardar {
                std::fs::create_dir_all(destino).unwrap();
                std::fs::copy(&saida, destino.join(saida.file_name().unwrap())).unwrap();
            }
        }
    }

    /// 👁️ A prévia de verdade: o motor monta e desenha um quadro a 640 px.
    #[test]
    fn a_previa_desenha_quadros_a_640() {
        if std::env::var_os("VLB_MOTOR_DE_VERDADE").is_none() {
            return;
        }
        let pasta = tempfile::tempdir().unwrap();
        let fotos = fotos_de_teste(pasta.path(), 3);
        let previa = pasta.path().join(".previa");
        let mut aberta = abrir_previa(
            &previa,
            &fotos,
            Modelo::DesbotadoAnos60.ajustes(),
            Formato::Retrato,
            3.0,
        )
        .unwrap();
        assert_eq!(aberta.slides, 3);
        assert!((aberta.segundos - 3.0 * (3.0 + projector::DARK)).abs() < 0.01);
        let png = aberta.sessao.frame_png(1.5, 640).unwrap();
        let quadro = image::load_from_memory(&png).unwrap();
        assert_eq!((quadro.width(), quadro.height()), (640, 360));
    }

    /// 🛑 Cancelar no meio não deixa arquivo pela metade.
    #[test]
    fn cancelar_apaga_o_video_pela_metade() {
        if std::env::var_os("VLB_MOTOR_DE_VERDADE").is_none() {
            return;
        }
        let pasta = tempfile::tempdir().unwrap();
        let fotos = fotos_de_teste(pasta.path(), 3);
        let carrossel = montar_carrossel(pasta.path(), &fotos).unwrap();
        let saida = pasta.path().join("cancelado.mp4");
        let cancelar = AtomicBool::new(false);
        let versao = Versao {
            modelo: Modelo::Prata,
            ajustes: Ajustes {
                chuvisco: false,
                ..Modelo::Prata.ajustes()
            },
            formato: Formato::Tv,
            segundos: 3.0,
        };
        let falha = gerar(
            pasta.path(),
            &carrossel,
            versao,
            &saida,
            &cancelar,
            &mut |_, _| {
                cancelar.store(true, Ordering::Relaxed);
            },
        );
        assert_eq!(falha, Err(Falha::Cancelado));
        assert!(!saida.exists());
    }

    /// Fotos inventadas: degradês de cores diferentes, em pé e deitadas.
    fn fotos_de_teste(pasta: &Path, quantas: u32) -> Vec<PathBuf> {
        let reveladas = pasta.join("fotos");
        std::fs::create_dir_all(&reveladas).unwrap();
        (0..quantas)
            .map(|i| {
                let (w, h) = if i % 2 == 0 { (1200, 800) } else { (800, 1200) };
                let imagem = image::RgbImage::from_fn(w, h, |x, y| {
                    image::Rgb([
                        (x * 255 / w) as u8,
                        (y * 255 / h) as u8,
                        (i * 50 % 256) as u8,
                    ])
                });
                let caminho = reveladas.join(format!("foto-{i}.jpg"));
                imagem.save(&caminho).unwrap();
                caminho
            })
            .collect()
    }
}
