//! 📸 A Beta desenhada na textura da GPU e gravada em PNG, sem janela — o
//! mesmo caminho dos testes visuais do RavenRS (`crates/ravenrs/tests/suite/visual.rs`).
//! É a captura que vai lado a lado com a prancheta.
//!
//!   VLB_CAPTURAS=<pasta> cargo test --manifest-path crates/ui-ravenrs/Cargo.toml capturas
//!
//! Sem `VLB_CAPTURAS` (ou sem GPU) o teste só confere que a tela se monta.

use std::sync::Arc;

use biblioteca_core::local::LocalDaSessao;
use biblioteca_core::sessoes::{ContagemDeFotos, PagoNoCaixa, SessaoFotografica, Totais};
use ravenrs::movie::RecentErrors;
use ravenrs::prelude::*;
use ravenrs::render::{GpuContext, Renderer, wgpu};

use crate::dados::{Carga, Conta, Lista};
use crate::tela::{Beta, Compartilhado, dia_de_hoje};

const FORMATO: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const TAMANHO: Size = Size {
    width: 1440.0,
    height: 900.0,
};

fn gpu() -> Option<GpuContext> {
    let instancia =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    pollster::block_on(GpuContext::new(&instancia, None)).ok()
}

fn desenhar(gpu: &GpuContext, vista: impl View + 'static) -> image::RgbaImage {
    desenhar_com(gpu, vista, TAMANHO, |_| {})
}

/// [`desenhar`] num tamanho escolhido, com o `Ui` preparado antes do primeiro quadro (os
/// monitores da pergunta da tela do cliente, por exemplo).
fn desenhar_com(
    gpu: &GpuContext,
    vista: impl View + 'static,
    tamanho: Size,
    preparar: impl FnOnce(&Ui),
) -> image::RgbaImage {
    let mut ui = Ui::new(vista, Theme::default());
    ui.set_viewport(tamanho, 1.0);
    preparar(&ui);
    ui.update();
    ui.update();
    let (w, h) = (tamanho.width as u32, tamanho.height as u32);
    let textura = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("captura"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMATO,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let alvo = textura.create_view(&wgpu::TextureViewDescriptor::default());
    let mut pintor = Renderer::new(&gpu.device, &gpu.queue, FORMATO);
    pintor.render(ui.scene(), &alvo, (w, h), 1.0);
    let linha =
        (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("leitura"),
        size: u64::from(linha * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut codificador = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    codificador.copy_texture_to_buffer(
        textura.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(linha),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit(Some(codificador.finish()));
    let fatia = buffer.slice(..);
    fatia.map_async(wgpu::MapMode::Read, |r| r.expect("leitura"));
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let dados = fatia.get_mapped_range().expect("mapa da leitura");
    let mut imagem = image::RgbaImage::new(w, h);
    for y in 0..h {
        let inicio = (y * linha) as usize;
        let fim = inicio + (w * 4) as usize;
        for (x, px) in dados[inicio..fim].as_chunks::<4>().0.iter().enumerate() {
            imagem.put_pixel(x as u32, y, image::Rgba([px[0], px[1], px[2], px[3]]));
        }
    }
    imagem
}

fn sessao(id: &str, titulo: &str, levadas: u32, caixa: Option<PagoNoCaixa>) -> SessaoFotografica {
    SessaoFotografica {
        id: id.into(),
        titulo: titulo.into(),
        email: Some(format!("{id}@exemplo.com")),
        whatsapp: None,
        criada_em_iso: format!("{}T13:00:00Z", dia_de_hoje()),
        expira_em: None,
        user_id: None,
        fotos: ContagemDeFotos {
            levadas_no_balcao: levadas,
            disponiveis: 10,
            compradas: 1,
            apagadas: 0,
        },
        totais: Some(Totais {
            balcao: i64::from(levadas) * 3000,
            pos_venda: 4000,
        }),
        caixa,
        fotolivro: None,
        sem_estudio: false,
        local: LocalDaSessao::Estudio,
        como_conheceu: None,
        parceiro: None,
    }
}

fn beta(carga: Carga) -> Beta {
    let compartilhado = Arc::new(Compartilhado::default());
    compartilhado.entregar(carga);
    compartilhado.entregar_espaco("1,20 GB nesta máquina".into());
    Beta::new(compartilhado, RecentErrors::default(), |_| String::new())
}

/// A Beta com a Projeção de uma sessão de 8 fotos inventadas (degradês), a prévia num quadro.
fn com_a_projecao(beta: Beta, pasta: &std::path::Path) -> Beta {
    use crate::projecao::fotos::FotoDaProjecao;
    use crate::projecao::projetor::Projetor;
    use crate::projecao::tela::TelaDaProjecao;
    let prontas: Vec<FotoDaProjecao> = (0..8u32)
        .map(|i| {
            let (w, h) = if i % 3 == 1 { (400, 600) } else { (600, 400) };
            let imagem = image::RgbImage::from_fn(w, h, |x, y| {
                image::Rgb([
                    (120 + x * 135 / w) as u8,
                    (60 + y * 120 / h) as u8,
                    (i * 30 % 200) as u8,
                ])
            });
            let revelada = pasta.join(format!("{i}.jpg"));
            imagem.save(&revelada).expect("foto");
            FotoDaProjecao {
                id: format!("f{i}"),
                nome: format!("IMG_{:04}.JPG", 100 + i),
                revelada,
            }
        })
        .collect();
    let quadro = ravenrs::prelude::ImageData::from_fn(640, 360, |x, y| {
        let luz = 1.0
            - (((x as f32 - 320.0) / 320.0).powi(2) + ((y as f32 - 180.0) / 180.0).powi(2))
                .min(1.0)
                * 0.7;
        ravenrs::prelude::Color::rgb(0.85 * luz, 0.62 * luz, 0.38 * luz)
    })
    .expect("quadro");
    let projetor = Projetor::de_teste(pasta, "Ensaio teste A", prontas, quadro, 42_000);
    beta.com_projecao(TelaDaProjecao::new(projetor))
}

/// Os dois monitores da prancheta `MonitorDoCliente`: o do Mac, onde o app está, e o LG.
fn dois_monitores(ui: &Ui) {
    let janelas = ui.windows();
    janelas.set_supported(true);
    let mac = ScreenInfo::new(
        "Built-in Retina Display",
        Rect::new(0.0, 0.0, 1352.0, 878.0),
        (2704, 1756),
        2.0,
        true,
    );
    let lg = ScreenInfo::new(
        "LG FULL HD",
        Rect::new(1352.0, 0.0, 1920.0, 1080.0),
        (1920, 1080),
        1.0,
        false,
    );
    janelas.set_screen_info(vec![mac.clone(), lg]);
    janelas.set_screen_of(janelas.current(), Some(mac.id));
}

/// Uma foto inventada (degradê), na proporção pedida.
fn degrade(w: u32, h: u32, tom: f32) -> ravenrs::prelude::ImageData {
    ravenrs::prelude::ImageData::from_fn(w, h, |x, y| {
        ravenrs::prelude::Color::rgb(
            tom + x as f32 / w as f32 * 0.3,
            tom * 0.8 + y as f32 / h as f32 * 0.2,
            tom * 0.6,
        )
    })
    .expect("foto")
}

/// 🖥️ As três pranchetas da tela do cliente (#90): a pergunta do monitor, a foto única e a
/// grade, em 1920 × 1080 como no monitor do cliente.
fn capturas_da_tela_do_cliente(pasta: &std::path::Path, gpu: &GpuContext) {
    use crate::cliente::{ConteudoDoCliente, FotoNaTela, Quadro};
    let sessao = crate::sessao::TelaDaSessao::pronta(crate::sessao::testes::galeria(
        "Família Souza",
        None,
        24,
    ));
    for i in 0..24u32 {
        let (w, h) = if i % 4 == 1 { (300, 400) } else { (400, 300) };
        sessao.com_miniatura(&format!("f{i}"), degrade(w, h, 0.35 + (i % 5) as f32 * 0.1));
    }
    sessao.escolher(&[0]);
    sessao
        .cliente
        .marcado
        .set(Some(ravenrs::prelude::ScreenId::new(
            "LG FULL HD · 1920 × 1080",
        )));
    sessao.cliente.escolhendo.set(true);
    let pergunta = desenhar_com(
        gpu,
        beta(Carga::SemSessao).com_sessao(sessao.clone()),
        TAMANHO,
        dois_monitores,
    );
    pergunta
        .save(pasta.join("beta-monitor-do-cliente.png"))
        .expect("gravar o PNG");
    sessao.cliente.escolhendo.set(false);

    let fotos: Vec<FotoNaTela> = (0..8usize)
        .map(|i| FotoNaTela {
            id: format!("f{i}"),
            arquivo: format!("IMG_{}.jpg", 4101 + i),
            numero: i + 1,
            nota: [5, 4, 0, 0, 3, 0, 0, 0][i],
            escolhida: i < 3,
            ajustes: None,
            miniatura: Some(degrade(
                if i % 4 == 1 { 300 } else { 400 },
                if i % 4 == 1 { 400 } else { 300 },
                0.35 + (i % 5) as f32 * 0.1,
            )),
        })
        .collect();
    let cliente = sessao.cliente.clone();
    cliente.com_revelada(&fotos[0], degrade(1440, 1080, 0.45));
    let monitor = Size::new(1920.0, 1080.0);
    let quadro = Quadro {
        fotos,
        foco: Some(0),
        posicao: Some((1, 24)),
        // 📸 O QR do bot no canto, ligado como a sessão nasce (#94).
        convite: Some(crate::bot::ConviteNaTela {
            codigo: "RF-DBWS69".into(),
            url: "https://recordarfotos.com.br/s/RF-DBWS69".into(),
        }),
    };
    for (nome, grade) in [
        ("beta-tela-do-cliente", false),
        ("beta-tela-do-cliente-grade", true),
    ] {
        cliente.grade.set(grade);
        let imagem = desenhar_com(
            gpu,
            ConteudoDoCliente {
                tela: cliente.clone(),
                quadro: quadro.clone(),
            },
            monitor,
            |_| {},
        );
        imagem
            .save(pasta.join(format!("{nome}.png")))
            .expect("gravar o PNG");
    }
}

/// 🤝 As duas pranchetas da negociação (#92): a cortesia e o "já paga em outro site".
fn capturas_do_balcao(pasta: &std::path::Path, gpu: &GpuContext) {
    use crate::balcao::{FotoNegociavel, abertura};
    use biblioteca_core::negociacao::Tipo;
    for (nome, tipo) in [
        ("beta-balcao", Tipo::Cortesia),
        ("beta-balcao-parceiro", Tipo::Parceiro),
    ] {
        let mut galeria = crate::sessao::testes::galeria("Família Souza", None, 24);
        galeria.fotos[0].estado = domain::services::pos_venda::EstadoDaFotoNoSite::LevadaNoBalcao;
        let sessao = crate::sessao::TelaDaSessao::pronta(galeria);
        for i in 0..24u32 {
            let (w, h) = if i % 4 == 1 { (300, 400) } else { (400, 300) };
            sessao.com_miniatura(&format!("f{i}"), degrade(w, h, 0.35 + (i % 5) as f32 * 0.1));
        }
        sessao.escolher(&[0]);
        let foto = FotoNegociavel {
            id: "f0".into(),
            preco_negociado: None,
            observacao: None,
            preco_da_faixa: Some(4000),
        };
        sessao
            .balcao
            .abrir(abertura(&[foto], true).expect("uma foto"));
        sessao.balcao.preencher(tipo, 0, None, "", "");
        let imagem = desenhar(gpu, beta(Carga::SemSessao).com_sessao(sessao));
        imagem
            .save(pasta.join(format!("{nome}.png")))
            .expect("gravar o PNG");
    }
}

#[test]
fn capturas() {
    let pago = PagoNoCaixa {
        vendas: 1,
        bruto_centavos: 9000,
        estornado_centavos: 0,
        liquido_centavos: 9000,
        ..PagoNoCaixa::default()
    };
    let conta = Conta {
        nome: Some("Balcão de teste".into()),
        email: "balcao@exemplo.com".into(),
        acesso: None,
    };
    let cheia = Carga::Pronta(Box::new(Lista {
        sessoes: vec![
            sessao("a", "Ensaio teste A", 3, Some(pago)),
            sessao("b", "Ensaio teste B", 2, Some(PagoNoCaixa::default())),
            sessao("c", "Ensaio teste C", 0, None),
        ],
        conta: Some(conta.clone()),
        estudio: None,
    }));
    let vazia = Carga::Pronta(Box::new(Lista {
        sessoes: Vec::new(),
        conta: Some(conta),
        estudio: None,
    }));
    let cheia_7_dias = cheia.clone();
    let cheia_espaco = cheia.clone();
    let telas = [
        ("beta-sessoes", cheia),
        ("beta-sessoes-vazia", vazia),
        ("beta-sem-sessao", Carga::SemSessao),
    ];
    let pasta = std::env::var_os("VLB_CAPTURAS").map(std::path::PathBuf::from);
    let gpu = pasta.as_ref().and_then(|_| gpu());
    let fotos_da_projecao = tempfile::tempdir().expect("pasta");
    let mut telas: Vec<(&str, Beta)> = telas.into_iter().map(|(n, c)| (n, beta(c))).collect();
    let sessao_aberta = crate::sessao::TelaDaSessao::pronta(crate::sessao::testes::galeria(
        "Família Souza",
        None,
        24,
    ));
    for i in 0..24u32 {
        let (w, h) = if i % 4 == 1 { (300, 400) } else { (400, 300) };
        let dados = ravenrs::prelude::ImageData::from_fn(w, h, |x, y| {
            let tom = 0.35 + (i % 5) as f32 * 0.1;
            ravenrs::prelude::Color::rgb(
                tom + x as f32 / w as f32 * 0.3,
                tom * 0.8 + y as f32 / h as f32 * 0.2,
                tom * 0.6,
            )
        })
        .expect("miniatura");
        sessao_aberta.com_miniatura(&format!("f{i}"), dados);
    }
    sessao_aberta.escolher(&[1]);
    telas.push((
        "beta-sessao",
        beta(Carga::SemSessao).com_sessao(sessao_aberta),
    ));
    let com_dados = crate::sessao::TelaDaSessao::pronta(crate::sessao::testes::galeria(
        "Família Souza",
        None,
        12,
    ));
    com_dados.abrir_formulario(crate::sessao::Motivo::Editar);
    telas.push((
        "beta-sessao-cliente",
        beta(Carga::SemSessao).com_sessao(com_dados),
    ));
    telas.push((
        "beta-sessao-vazia",
        beta(Carga::SemSessao).com_sessao(crate::sessao::TelaDaSessao::pronta(
            crate::sessao::testes::galeria("Casal Oliveira", Some("a@b.c"), 0),
        )),
    ));
    let sete_dias = crate::periodo::atalhos(crate::periodo::hoje())[2].1;
    telas.push((
        "beta-periodo",
        beta(cheia_7_dias).com_periodo(Some(sete_dias)),
    ));
    telas.push((
        "beta-espaco",
        beta(cheia_espaco).com_espaco_aberto(crate::espaco::testes::medidas()),
    ));
    telas.push((
        "beta-projecao",
        com_a_projecao(beta(Carga::SemSessao), fotos_da_projecao.path()),
    ));
    if let (Some(pasta), Some(gpu)) = (&pasta, &gpu) {
        capturas_da_tela_do_cliente(pasta, gpu);
        capturas_do_balcao(pasta, gpu);
    }
    for (nome, tela) in telas {
        match (&pasta, &gpu) {
            (Some(pasta), Some(gpu)) => {
                let imagem = desenhar(gpu, tela);
                imagem
                    .save(pasta.join(format!("{nome}.png")))
                    .expect("gravar o PNG");
            }
            _ => {
                let mut ui = Ui::new(tela, Theme::default());
                ui.set_viewport(TAMANHO, 1.0);
                ui.update();
            }
        }
    }
}
