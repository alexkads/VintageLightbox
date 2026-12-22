//! 📋 A lista de sessões, a sessão nova, a retenção e o caixa da rota.

use biblioteca_core::sessoes::Situacao;
use gpui_kit::{TestAppContext, VisualTestContext};

use super::{abrir_o_app, abrir_o_ensaio, Cenario, GALERIA};
use crate::app::Tela;

/// 🎬 **A lista**: chega do site, a busca acha sem acento, o recorte por
/// situação filtra, "Limpar" devolve tudo, e recarregar pede de novo.
#[gpui_kit::test]
fn a_lista_busca_recorta_e_recarrega(cx: &mut TestAppContext) {
    let e = abrir_o_app(cx, Cenario::default());
    e.entrar_na_conta(cx);

    e.app(cx, |app, window, cx| {
        assert_eq!(app.tela(), Tela::Sessoes);
        app.sessoes.update(cx, |tela, cx| {
            assert_eq!(tela.quantas(), 2, "as duas sessões do site");
            assert_eq!(tela.id_na_posicao(1).as_deref(), Some(GALERIA));
            // 📅 **A lista abre em hoje** (dono, 18/set/2026). As deste cenário
            // são de outro dia, então o primeiro gesto é o que o operador faria
            // para ver o arquivo: "Tudo" no seletor de período.
            assert!(tela.filtrando(cx), "hoje é um recorte");
            tela.escolher_periodo_para_teste(None, cx);
            assert!(!tela.filtrando(cx));

            // "joao" acha "João".
            tela.buscar("joao", window, cx);
            assert!(tela.filtrando(cx));
            assert_eq!(tela.titulos_visiveis(cx), vec!["Casamento do João"]);

            // A busca e o recorte juntos: nenhuma das duas está "aberta pelo
            // cliente".
            tela.buscar("", window, cx);
            tela.filtrar_por(Some(Situacao::AbertaPeloCliente), cx);
            assert!(tela.filtrando(cx));
            assert!(tela.titulos_visiveis(cx).is_empty());

            // ⚠️ **"Limpar" devolve o padrão, e o padrão é hoje** — ver
            // `limpar_filtros`. Para o arquivo inteiro é o "Tudo" do seletor.
            tela.limpar_filtros(window, cx);
            tela.escolher_periodo_para_teste(None, cx);
            assert!(!tela.filtrando(cx));
            assert_eq!(tela.titulos_visiveis(cx).len(), 2);
        });
    });

    // `Esc` na lista não leva a lugar nenhum — nem à Biblioteca.
    e.teclar(cx, "escape");
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.tela(), Tela::Sessoes, "Esc fica na lista")
    });

    // Recarregar (o menu "Sessões fotográficas" também recarrega) vê a
    // sessão que alguém abriu pelo site nesse meio tempo.
    e.site
        .galerias
        .lock()
        .unwrap()
        .push(super::galeria_do_painel("g3", "Batizado do Pedro", None));
    e.app(cx, |app, window, cx| app.ir_para(Tela::Sessoes, window, cx));
    e.esperar(cx);
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.sessoes.read(cx).quantas(), 3, "a lista foi relida");
    });
}

/// 🎬 **Sessão nova**: só o título é obrigatório, o e-mail pela metade é
/// recusado na tela, e criar **entra** na sessão criada.
#[gpui_kit::test]
fn abrir_sessao_nova_e_entrar_nela(cx: &mut TestAppContext) {
    let e = abrir_o_app(cx, Cenario::default());
    e.entrar_na_conta(cx);

    e.app(cx, |app, window, cx| {
        app.sessoes.update(cx, |tela, cx| {
            tela.comecar_nova(window, cx);
            assert!(tela.abrindo_nova());
            // Sem faixa escolhida não sai: o preço nasce vazio (dono, 2026-10-03).
            tela.criar(cx);
            assert!(
                tela.erro_para_teste().is_some(),
                "sem preço por foto não sai"
            );
            tela.escolher_estudio("e1".into(), cx);
            // O e-mail pela metade não sai daqui.
            tela.preencher_para_teste("Aniversário da Bia", "bia@", window, cx);
            tela.criar(cx);
            assert_eq!(
                tela.erro_para_teste().as_deref(),
                Some("o e-mail do cliente não parece completo")
            );
            // Sem contato, sai.
            tela.preencher_para_teste("Aniversário da Bia", "", window, cx);
            tela.criar(cx);
        });
    });
    e.esperar(cx);

    let criadas = e.site.criadas();
    assert_eq!(criadas.len(), 1, "uma sessão pedida ao site: {criadas:?}");
    assert_eq!(criadas[0].titulo, "Aniversário da Bia");
    assert_eq!(criadas[0].email, None, "o contato fica para o fim");
    assert_eq!(criadas[0].estudio_id.as_deref(), Some("e1"));
    assert_eq!(
        criadas[0].produto_id, "p1",
        "a faixa é a escolhida, nunca a da última"
    );

    e.app(cx, |app, _w, cx| {
        assert_eq!(app.tela(), Tela::Sessao, "criar entra na sessão criada");
        assert!(!app.sessoes.read(cx).abrindo_nova());
        assert_eq!(app.sessao_aberta_para_teste(), Some("g1"));
    });
    // A criada vira "g1" no site de mentira, e a lista a mostra de volta.
    assert!(e.site.abertas().contains(&"g1".to_string()));
}

/// 🎬 **Retenção**: abre com a política do servidor, recusa o que não passa
/// na conferência do site, grava o que passa (`PUT`) e volta às sessões.
#[gpui_kit::test]
fn a_retencao_le_recusa_e_grava(cx: &mut TestAppContext) {
    let e = abrir_o_app(cx, Cenario::default());
    e.entrar_na_conta(cx);

    e.app(cx, |app, window, cx| {
        app.ir_para(Tela::Retencao, window, cx)
    });
    e.esperar(cx);
    let leituras: Vec<String> = e
        .site
        .pedidos_json()
        .into_iter()
        .filter(|p| p.rotulo == "retencao")
        .map(|p| format!("{} {}", p.metodo, p.caminho))
        .collect();
    assert_eq!(leituras, vec!["GET /pos-venda/configuracao"]);

    // Um prazo em branco não grava.
    e.app(cx, |app, window, cx| {
        assert_eq!(app.tela(), Tela::Retencao);
        app.retencao.update(cx, |tela, cx| {
            tela.digitar(["", "60", "7", "15"], window, cx);
            tela.salvar(window, cx);
            assert!(
                tela.erros()[0].is_some(),
                "o prazo vazio é recusado na tela"
            );
        });
    });
    assert!(
        e.site.pedidos_json().iter().all(|p| p.metodo == "GET"),
        "a recusa local não vai ao site"
    );

    e.app(cx, |app, window, cx| {
        app.retencao.update(cx, |tela, cx| {
            tela.digitar(["45", "60", "7", "15"], window, cx);
            tela.salvar(window, cx);
            assert_eq!(tela.erros(), [None; 4]);
        });
    });
    e.esperar(cx);
    let gravacoes: Vec<_> = e
        .site
        .pedidos_json()
        .into_iter()
        .filter(|p| p.metodo != "GET")
        .collect();
    assert_eq!(gravacoes.len(), 1, "{gravacoes:?}");
    assert_eq!(gravacoes[0].metodo, "PUT");
    assert_eq!(gravacoes[0].caminho, "/pos-venda/configuracao");
    let corpo = gravacoes[0].corpo.clone().expect("o corpo do PUT");
    assert_eq!(corpo["dias_a_venda"], 45);
    assert_eq!(
        corpo["apagar_automaticamente"], true,
        "o que veio do servidor fica"
    );

    e.teclar(cx, "escape");
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.tela(), Tela::Retencao, "Esc fica na retenção")
    });

    // "← Sessões fotográficas".
    e.app(cx, |app, _w, cx| {
        app.retencao.update(cx, |_tela, cx| {
            cx.emit(crate::sessoes::retencao::PedidoDaRetencao::Voltar)
        });
    });
    e.app(cx, |app, _w, _cx| assert_eq!(app.tela(), Tela::Sessoes));
}

/// 🎬 💵 **"Fechar venda" na coluna do caixa** leva ao Caixa com a sessão já
/// escolhida — o `/dashboard/caixa?sessao={id}` do site.
///
/// 🔑 É a junta que nenhum teste de unidade pega: a decisão da célula está no
/// `biblioteca-core` e a navegação, na raiz. Entre as duas há um evento, e
/// evento sem assinante falha calado.
#[gpui_kit::test]
fn fechar_venda_na_lista_abre_o_caixa_na_sessao(cx: &mut TestAppContext) {
    let e = abrir_o_app(cx, Cenario::default());
    e.entrar_na_conta(cx);

    e.app(cx, |app, _w, cx| {
        assert_eq!(app.tela(), Tela::Sessoes);
        app.sessoes.update(cx, |_tela, cx| {
            cx.emit(crate::sessoes::tela::FecharVendaPedida(GALERIA.into()))
        });
    });
    e.esperar(cx);
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.tela(), Tela::Caixa, "o convite leva ao caixa");
        assert_eq!(
            app.caixa.read(cx).sessao_escolhida(),
            Some(GALERIA),
            "e com a sessão já escolhida: quem clicou não a procura de novo"
        );
    });
}

/// 🎬 **O caixa da rota**: o menu leva a ele, ele carrega o estúdio, os
/// funcionários e o catálogo, e escolher uma sessão lá abre a galeria dela —
/// cuja volta é para o caixa.
#[gpui_kit::test]
fn o_caixa_da_rota_abre_a_galeria_e_a_volta_e_para_ele(cx: &mut TestAppContext) {
    let e = abrir_o_app(cx, Cenario::default());
    e.entrar_na_conta(cx);

    e.app(cx, |app, window, cx| app.ir_para(Tela::Caixa, window, cx));
    e.esperar(cx);
    let rotulos: Vec<&str> = e.site.pedidos_json().iter().map(|p| p.rotulo).collect();
    for esperado in ["estudios", "galerias", "funcionarios", "catalogo"] {
        assert!(
            rotulos.contains(&esperado),
            "o caixa pediu {esperado}: {rotulos:?}"
        );
    }
    e.teclar(cx, "escape");
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.tela(), Tela::Caixa, "Esc fica no caixa");
        assert!(!app.caixa.read(cx).flutuante(), "a rota é a tela inteira");
        assert_eq!(app.caixa.read(cx).estudio_do_caixa(), Some("e1"));
    });

    // "Abrir sessão" no caixa: a galeria abre, e o Voltar dela é para o caixa.
    e.app(cx, |app, _w, cx| {
        app.caixa.update(cx, |_tela, cx| {
            cx.emit(crate::caixa::tela::PedidoDoCaixa::AbrirSessao(
                GALERIA.into(),
            ))
        });
    });
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.tela(), Tela::Sessao);
        assert!(app.pode_trabalhar());
    });
    e.detalhe(cx, |_tela, _w, cx| {
        cx.emit(crate::sessoes::detalhe::Pedido::Voltar)
    });
    e.esperar(cx);
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.tela(), Tela::Caixa, "a volta é para de onde se veio");
        assert!(!app.pode_trabalhar(), "sair da galeria fecha a sessão");
        assert_eq!(app.caixa.read(cx).sessao_escolhida(), Some(GALERIA));
    });
}

/// 🎬 **Uma guia por sessão, com as teclas do navegador.** Abrir outra sessão
/// abre outra guia com o nome dela; `Ctrl+Tab` e `⌘1` andam entre elas pela
/// tecla de verdade, e `⌘W` fecha a da frente e leva à vizinha — até a lista,
/// quando não sobra nenhuma.
#[gpui_kit::test]
fn cada_sessao_abre_numa_guia_e_as_teclas_do_navegador_andam_entre_elas(cx: &mut TestAppContext) {
    let e = abrir_o_ensaio(cx, Cenario::default());
    e.app(cx, |app, _w, cx| app.entrar_na_sessao("g2".into(), cx));
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.guias_para_teste(), [GALERIA, "g2"]);
        assert_eq!(
            app.titulos_das_guias_para_teste(),
            [
                Some("Ensaio da Ana".to_string()),
                Some("Casamento do João".to_string())
            ],
            "cada guia leva o nome da sessão"
        );
    });

    e.teclar(cx, "ctrl-tab");
    e.esperar(cx);
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.sessao_aberta_para_teste(), Some(GALERIA), "dá a volta");
        assert_eq!(app.detalhe.read(cx).galeria_id(), Some(GALERIA));
    });

    e.teclar(cx, "cmd-2");
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.sessao_aberta_para_teste(), Some("g2"))
    });

    e.teclar(cx, "cmd-w");
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.guias_para_teste(), [GALERIA]);
        assert_eq!(
            app.sessao_aberta_para_teste(),
            Some(GALERIA),
            "a vizinha assume"
        );
        assert_eq!(app.tela(), Tela::Sessao);
    });

    e.teclar(cx, "cmd-w");
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert!(app.guias_para_teste().is_empty());
        assert_eq!(app.tela(), Tela::Sessoes, "sem guia, volta à lista");
    });
}

/// 🎬 **As guias ficam em cima da Revelação, e cada uma lembra o modo em que
/// ficou** (dono, 24/set/2026), como as abas do navegador. A da frente é a
/// sessão da foto aberta, e clicar nela não tira ninguém do editor; `⌘W` não
/// fecha nada ali. O clique de verdade na outra guia grava o ajuste feito e
/// mostra a outra sessão como ela estava; voltar reabre a Revelação na mesma
/// foto — inclusive depois de a outra sessão ter revelado no meio, e
/// inclusive quando a saída foi pelo menu lateral, que fica na Revelação.
#[gpui_kit::test]
fn a_revelacao_mostra_as_guias_e_cada_guia_volta_no_modo_em_que_ficou(cx: &mut TestAppContext) {
    let e = abrir_o_ensaio(cx, Cenario::default());
    e.app(cx, |app, _w, cx| app.entrar_na_sessao("g2".into(), cx));
    e.esperar(cx);
    e.teclar(cx, "cmd-1");
    e.esperar(cx);
    e.revelar_a_do_site(cx, "b");

    let mut visual = gpui_kit::VisualTestContext::from_window(e.raiz.into(), cx);
    let da_frente = visual
        .debug_bounds("guia-g1")
        .expect("a guia da sessão aberta está sobre a Revelação");
    let outra = visual.debug_bounds("guia-g2").expect("a outra guia também");
    let menu = visual
        .debug_bounds("menu-Sessões fotográficas")
        .expect("o menu lateral fica na Revelação");

    visual.simulate_click(da_frente.center(), gpui_kit::Modifiers::none());
    cx.run_until_parked();
    e.teclar(cx, "cmd-w");
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(
            app.tela(),
            Tela::Revelacao,
            "a guia da frente não sai do editor"
        );
        assert_eq!(
            app.guias_para_teste(),
            [GALERIA, "g2"],
            "⌘W não fecha guia na Revelação"
        );
    });

    // Para a outra guia: ela estava na grade, e é na grade que aparece.
    e.revelacao(cx, |tela, _w, cx| tela.arrastar_slider(0, 1.5, cx));
    let mut visual = gpui_kit::VisualTestContext::from_window(e.raiz.into(), cx);
    visual.simulate_click(outra.center(), gpui_kit::Modifiers::none());
    cx.run_until_parked();
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.tela(), Tela::Sessao);
        assert_eq!(app.sessao_aberta_para_teste(), Some("g2"));
        assert_eq!(app.detalhe.read(cx).galeria_id(), Some("g2"));
    });
    assert!(
        e.gravador.gravado().iter().any(|(id, _, _)| id == "site:b"),
        "o ajuste da foto aberta foi junto"
    );

    // E de volta: a Revelação, na mesma foto — pela tecla, de dentro dela.
    e.teclar(cx, "cmd-1");
    e.esperar(cx);
    let voltou_na_revelacao = |e: &super::Estudio, cx: &mut TestAppContext| {
        e.app(cx, |app, _w, _cx| {
            assert_eq!(app.tela(), Tela::Revelacao, "a guia volta no editor");
            assert_eq!(app.sessao_aberta_para_teste(), Some(GALERIA));
        });
        e.revelacao(cx, |tela, _w, _cx| {
            assert_eq!(tela.foto_aberta().map(|f| f.id.as_str()), Some("site:b"));
            assert_eq!(tela.ajustes().exposure, 1.5, "com o ajuste feito");
        });
    };
    voltou_na_revelacao(&e, cx);

    // A outra sessão revela no meio: a tela da Revelação passa a ser dela, e
    // a guia de cá reabre a tira que guardou.
    e.teclar(cx, "cmd-2");
    e.esperar(cx);
    e.revelar_pela_barra(cx);
    e.teclar(cx, "cmd-1");
    e.esperar(cx);
    voltou_na_revelacao(&e, cx);

    // Pelo menu lateral: a lista abre, e a guia continua na Revelação.
    let mut visual = gpui_kit::VisualTestContext::from_window(e.raiz.into(), cx);
    visual.simulate_click(menu.center(), gpui_kit::Modifiers::none());
    cx.run_until_parked();
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.tela(), Tela::Sessoes);
        assert!(app.guia_em_revelacao_para_teste(GALERIA));
        assert!(
            app.guia_em_revelacao_para_teste("g2"),
            "a g2 também ficou no editor"
        );
    });
    e.teclar(cx, "cmd-1");
    e.esperar(cx);
    voltou_na_revelacao(&e, cx);
}

/// 🎬 **A guia se arruma como aba de navegador.** Arrastada com o mouse de
/// verdade, passa por cima da vizinha e troca de lugar; pelo menu, ganha um
/// nome só dela (o nome inteiro já vem selecionado, e digitar troca), uma cor,
/// e "Fechar as outras" traz à frente a do menu antes de fechar as demais.
#[gpui_kit::test]
fn a_guia_se_arrasta_se_renomeia_ganha_cor_e_fecha_as_outras(cx: &mut TestAppContext) {
    let e = abrir_o_ensaio(cx, Cenario::default());
    e.app(cx, |app, _w, cx| app.entrar_na_sessao("g2".into(), cx));
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.guias_para_teste(), [GALERIA, "g2"])
    });

    // O arrasto: aperta na primeira, passa pela segunda, solta.
    let mut visual = gpui_kit::VisualTestContext::from_window(e.raiz.into(), cx);
    let de = visual
        .debug_bounds("guia-g1")
        .expect("a primeira guia está na faixa");
    let para = visual
        .debug_bounds("guia-g2")
        .expect("a segunda guia está na faixa");
    visual.simulate_mouse_down(
        de.center(),
        gpui_kit::MouseButton::Left,
        gpui_kit::Modifiers::none(),
    );
    for passo in 1..=8 {
        let t = passo as f32 / 8.;
        let x = de.center().x + (para.center().x - de.center().x) * t;
        visual.simulate_mouse_move(
            gpui_kit::point(x, de.center().y),
            Some(gpui_kit::MouseButton::Left),
            gpui_kit::Modifiers::none(),
        );
    }
    visual.simulate_mouse_up(
        para.center(),
        gpui_kit::MouseButton::Left,
        gpui_kit::Modifiers::none(),
    );
    cx.run_until_parked();
    e.app(cx, |app, _w, _cx| {
        assert_eq!(
            app.guias_para_teste(),
            ["g2", GALERIA],
            "a arrastada tomou o lugar da vizinha"
        );
        assert_eq!(
            app.sessao_aberta_para_teste(),
            Some("g2"),
            "arrastar não é clicar: a da frente não mudou"
        );
    });

    // Renomear: o campo nasce com o nome todo selecionado.
    e.app(cx, |app, w, cx| {
        app.comecar_a_renomear_guia(GALERIA.into(), w, cx)
    });
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.renomeando_guia_para_teste(), Some(GALERIA))
    });
    e.teclar(cx, "P r o v a enter");
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.renomeando_guia_para_teste(), None, "Enter confirma");
        assert_eq!(
            app.apelidos_das_guias_para_teste(),
            [None, Some("Prova".to_string())]
        );
        assert_eq!(
            app.titulos_das_guias_para_teste()[1].as_deref(),
            Some("Ensaio da Ana"),
            "a sessão continua com o nome dela"
        );
    });

    // Esc desiste sem mexer no nome.
    e.app(cx, |app, w, cx| {
        app.comecar_a_renomear_guia(GALERIA.into(), w, cx)
    });
    e.esperar(cx);
    e.teclar(cx, "X escape");
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.renomeando_guia_para_teste(), None);
        assert_eq!(
            app.apelidos_das_guias_para_teste()[1].as_deref(),
            Some("Prova")
        );
    });

    e.app(cx, |app, _w, cx| {
        app.colorir_guia("g2", Some(domain::value_objects::ColorLabel::Purple), cx)
    });
    e.app(cx, |app, _w, _cx| {
        assert_eq!(
            app.cores_das_guias_para_teste(),
            [Some("purple".to_string()), None]
        );
    });

    // "Fechar as outras" na de trás: ela vem à frente, e só ela fica.
    e.app(cx, |app, w, cx| {
        let fecham = vec!["g2".to_string()];
        app.fechar_guias(GALERIA.into(), fecham, w, cx);
    });
    e.esperar(cx);
    e.app(cx, |app, _w, cx| {
        assert_eq!(app.guias_para_teste(), [GALERIA]);
        assert_eq!(app.sessao_aberta_para_teste(), Some(GALERIA));
        assert_eq!(app.detalhe.read(cx).galeria_id(), Some(GALERIA));
    });
}

/// 🧊 **Galeria e Contato congeladas** (dono, 03/out/2026), agora pelo
/// `DataTable` do gpui-kit: numa janela estreita o grid rola na horizontal, a
/// Galeria não sai do lugar e segue na altura da sua linha; o ícone do
/// cabeçalho ordena, e o clique na linha abre a sessão.
#[gpui_kit::test]
fn as_duas_primeiras_colunas_ficam_congeladas_na_rolagem_horizontal(cx: &mut TestAppContext) {
    let e = abrir_o_app(cx, Cenario::default());
    e.entrar_na_conta(cx);
    // Estreita o bastante para as colunas não caberem.
    let visual = VisualTestContext::from_window(e.raiz.into(), cx);
    visual.simulate_resize(gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(800.)));
    e.app(cx, |app, _window, cx| {
        app.sessoes
            .update(cx, |tela, cx| tela.escolher_periodo_para_teste(None, cx));
    });
    e.esperar(cx);
    let mut visual = VisualTestContext::from_window(e.raiz.into(), cx);
    visual.update(|window, _| window.refresh());
    visual.run_until_parked();

    // O seletor do GPUI é `&'static str`; o vazamento é só deste teste.
    let seletor = |nome: String| -> &'static str { Box::leak(nome.into_boxed_str()) };
    let galeria = seletor(format!("sessao-galeria-{GALERIA}"));
    let situacao = seletor(format!("sessao-situacao-{GALERIA}"));
    let medir = |visual: &mut VisualTestContext, s: &'static str| {
        visual
            .debug_bounds(s)
            .unwrap_or_else(|| panic!("{s} está desenhado"))
    };

    let (antes_g, antes_l) = (medir(&mut visual, galeria), medir(&mut visual, situacao));
    assert_eq!(
        antes_g.center().y,
        antes_l.center().y,
        "as células da mesma sessão na mesma altura"
    );
    assert!(
        antes_l.left() >= antes_g.right(),
        "a Situação vem depois da Galeria"
    );
    // 📣 "Como conheceu" logo à direita da Situação, com o rótulo da lista
    // fixa (dono, 21/dez/2026).
    let como = medir(
        &mut visual,
        seletor(format!("sessao-como-conheceu-{GALERIA}")),
    );
    assert_eq!(como.center().y, antes_l.center().y, "na mesma linha");
    assert!(
        como.left() >= antes_l.right() && como.left() - antes_l.right() < gpui_kit::px(40.),
        "Como conheceu encosta na Situação ({antes_l:?} → {como:?})"
    );
    assert_eq!(
        e.app(cx, |app, _w, cx| app
            .sessoes
            .read(cx)
            .como_conheceu_na_tabela(cx)),
        vec![Some("Instagram".to_string()), Some("Rádio".to_string())]
    );
    let mut visual = VisualTestContext::from_window(e.raiz.into(), cx);

    // 🖱️ A roda horizontal sobre a parte que rola — pouco, para a Situação
    // seguir à vista (o kit só desenha as colunas visíveis).
    let sobre = gpui_kit::point(antes_l.center().x, antes_l.center().y);
    visual.simulate_mouse_move(sobre, None, gpui_kit::Modifiers::default());
    visual.simulate_event(gpui_kit::ScrollWheelEvent {
        position: sobre,
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(-60.), gpui_kit::px(0.))),
        ..Default::default()
    });
    visual.run_until_parked();

    let (depois_g, depois_l) = (medir(&mut visual, galeria), medir(&mut visual, situacao));
    assert!(
        depois_l.left() < antes_l.left(),
        "a parte que rola andou ({antes_l:?} → {depois_l:?})"
    );
    assert_eq!(
        depois_g, antes_g,
        "a Galeria não sai do lugar na rolagem horizontal"
    );

    // ↕️ O ícone de ordenar fica logo à direita do título "Galeria": um
    // clique ordena de Z a A, e o segundo de A a Z.
    let cabecalho = medir(&mut visual, "cabecalho-Galeria");
    let icone = gpui_kit::point(cabecalho.right() + gpui_kit::px(8.), cabecalho.center().y);
    let titulos = |e: &super::Estudio, cx: &mut TestAppContext| {
        e.app(cx, |app, _w, cx| app.sessoes.read(cx).titulos_na_tabela(cx))
    };
    let do_site = titulos(&e, cx);
    let mut visual = VisualTestContext::from_window(e.raiz.into(), cx);
    visual.simulate_click(icone, gpui_kit::Modifiers::none());
    visual.run_until_parked();
    let mut z_a = do_site.clone();
    z_a.sort_by_key(|t| std::cmp::Reverse(t.to_lowercase()));
    assert_eq!(titulos(&e, cx), z_a, "o primeiro clique ordena de Z a A");
    let mut visual = VisualTestContext::from_window(e.raiz.into(), cx);
    visual.simulate_click(icone, gpui_kit::Modifiers::none());
    visual.run_until_parked();
    let mut a_z = z_a.clone();
    a_z.reverse();
    assert_eq!(titulos(&e, cx), a_z, "o segundo, de A a Z");

    // 🖱️ O clique na linha abre a sessão, como antes.
    let mut visual = VisualTestContext::from_window(e.raiz.into(), cx);
    let linha = medir(&mut visual, galeria);
    visual.simulate_click(linha.center(), gpui_kit::Modifiers::none());
    visual.run_until_parked();
    e.esperar(cx);
    e.app(cx, |app, _w, _cx| {
        assert_eq!(app.sessao_aberta_para_teste(), Some(GALERIA));
        // 🪟 A tabela sumiu com o clique: o foco não pode ter ido com ela.
        assert_eq!(app.focos_perdidos, 0, "o foco não caiu com a tabela");
    });
}

/// 🤝 **"Parceiro" diz qual** (dono, 22/dez/2026): o nome vem embaixo da
/// resposta, dentro da linha; a sessão de outra origem não mostra parceiro.
#[gpui_kit::test]
fn como_conheceu_por_parceiro_mostra_o_nome_dele(cx: &mut TestAppContext) {
    let e = abrir_o_app(
        cx,
        Cenario {
            site: Box::new(|site| {
                let mut galerias = site.galerias.lock().unwrap();
                galerias[0].como_conheceu = Some("parceiro".into());
                galerias[0].parceiro_nome = Some("Pousada do Vale".into());
                // Nome que sobrou de outra resposta não aparece.
                galerias[1].parceiro_nome = Some("Hotel Serra".into());
            }),
            ..Default::default()
        },
    );
    e.entrar_na_conta(cx);
    e.app(cx, |app, _window, cx| {
        app.sessoes
            .update(cx, |tela, cx| tela.escolher_periodo_para_teste(None, cx));
    });
    e.esperar(cx);
    let mut visual = VisualTestContext::from_window(e.raiz.into(), cx);
    visual.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(800.)));
    visual.update(|window, _| window.refresh());
    visual.run_until_parked();

    let seletor = |nome: String| -> &'static str { Box::leak(nome.into_boxed_str()) };
    let celula = visual
        .debug_bounds(seletor(format!("sessao-como-conheceu-{GALERIA}")))
        .expect("a célula está desenhada");
    let nome = visual
        .debug_bounds(seletor(format!("sessao-parceiro-{GALERIA}")))
        .expect("o nome do parceiro está desenhado");
    assert!(
        nome.top() > celula.top() && nome.bottom() <= celula.bottom(),
        "o nome cabe na linha ({celula:?} ⊇ {nome:?})"
    );
    assert!(nome.center().y > celula.center().y, "embaixo da resposta");
    assert!(visual.debug_bounds("sessao-parceiro-g2").is_none());
}
