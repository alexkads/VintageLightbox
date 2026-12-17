# 14 — Inventário das telas para a Beta RavenRS

> *"está muito superficial esse desenho […] para não ter nenhuma surpresa com o RavenRS e não
> desenhar a tela com componentes que não existem, é importante que isso aqui esteja organizado"*
> e *"dentro da sessão de fotos tem muito mais telas lá dentro: a tela da própria sessão, da
> revelação, da edição de foto"* — dono, 16/12/2026.

Este é o **pente fino** que vem antes de qualquer prancheta nova e de qualquer código (fases em
[`13-MIGRACAO-RAVENRS.md`](13-MIGRACAO-RAVENRS.md)). Ele lista **todas** as telas do app de sempre
(`crates/ui-gpui`), cada uma com as sub-telas, diálogos, gavetas e painéis, e casa cada peça com um
componente que **existe** no RCB. O que não existe aparece como lacuna, para virar issue no RavenRS
antes da prancheta.

## Artefatos

| Artefato | Para quê | Endereço |
|---|---|---|
| Canvas "VintageLightbox · Beta RavenRS (RCB)" | As pranchetas, cada uma ao lado da captura do app de hoje ("antes e depois") | https://claude.ai/artifact/CcRXTHWMPhjWKfWMUQeJ6q |
| Design system "RavenRS" (Claude Design) | Os 203 componentes do RCB com cartão, histórias, ajustes e medidas | https://claude.ai/artifact/DcR2ESGVavCXhcSTL56AgL |
| Export do design system no RavenRS | A mesma lista, versionada: `docs/design-system/export/project/components/<C>/README.md` | `alexkads/RavenRS` (`master`) |
| Canvas "VintageLightbox · Caixa do dia" | O portão do caixa (#52), já no app de sempre | prancheta **Main** |

### O que o canvas da Beta tem hoje (16/12/2026, noite)

> Pranchetas de período, Espaço, menu da foto, sessão vazia e carregando **aprovadas pelo dono em 16/12/2026**
> ("sim", no chat, depois de vê-las no canvas). Subindo e arrastando, aprovadas no mesmo dia.
> As da fase 1B (balcão, monitor e tela do cliente) foram desenhadas e aprovadas em 17/12/2026 (#87).

Os 16 gabaritos capturados em 16/12 têm, cada um, a prancheta da Beta ao lado.


| Prancheta | Gabarito (antes) | Situação |
|---|---|---|
| Sessões, barra aberta (`Main`) | `GabaritoAberta` | ✅ fase 0, conferida |
| Sessões, barra recolhida (`Recolhida`) | `GabaritoRecolhida` | ✅ fase 0 |
| Relatar problema (`Relatar`) | — (só da Beta) | ✅ fase 0 |
| Beta sem sessão (`SemSessao`) | — (só da Beta) | ✅ fase 0 |
| Peças: Sidebar aberta, recolhida, StatusBar | — | ✅ fase 0 |
| Menu da conta (`Conta`) | `GabaritoConta` | 🟡 só o menu aberto |
| Caixa (`Caixa`) | `GabaritoCaixa` | 🟡 só a tela fechada; nenhum dos 8 diálogos, nem o flutuante, nem a tela cheia |
| Chatbot (`Chatbot`) | `GabaritoChatbot` | 🟡 só a lista vazia; sem conversa, balões, mídia e diálogos |
| Agendamentos (`Agenda`) | `GabaritoAgenda` | 🟡 só o mês; sem semana, dia, detalhe e lista de hoje |
| Sessão aberta (`Sessao`), com `ImageGrid`, `DocumentTabs`, `Filmstrip` e o QR (`Barcode::qr`) | `GabaritoSessao` | ✅ estado com fotos |
| Sessão sem fotos (`SessaoVazia`): `EmptyState` com a ação Importar fotos | `GabaritoSessaoVazia` | ✅ |
| Sessão carregando (`SessaoCarregando`): `Skeleton` nas células do `ImageGrid` | — (dura menos de um segundo no app de hoje; o roteiro não o fotografa) | ✅ |
| Fotos subindo (`SessaoSubindo`): `Badge` "No disco" e `Spinner` na célula, `ProgressBar` na faixa, o envio no `StatusBar` | `GabaritoSessaoSubindo` | ✅ |
| Arrastando fotos para dentro (`SessaoArrastando`): a faixa acesa e o `DropZone` (`fill`) sobre a grade | — (o roteiro não simula arquivos arrastados de fora) | ✅ proposta: no app de hoje só a faixa acende |
| Botão direito na foto (`SessaoMenu`): `ContextMenu` com `MenuItem` (ícone, tecla, submenu da Nota, Excluir destrutivo) | `GabaritoSessaoMenu` | ✅ |
| Foto em foco (`SessaoFoco`): o painel da foto, com o Bot recolhido no pé | `GabaritoSessaoFoco` | ✅ |
| Detalhes da sessão (`SessaoDetalhes`), `Popover` com `PropertyRow` | `GabaritoSessaoDetalhes` | ✅ |
| Atendimento (`SessaoAtendimento`), `Sheet` à direita | `GabaritoSessaoAtendimento` | ✅ |
| Dados do cliente (`SessaoCliente`) | `GabaritoSessaoCliente` | ✅ |
| Negociação no balcão (`Balcao`): `Dialog` com os quatro tipos num `CardView` de duas colunas e o motivo | `GabaritoBalcao` | ✅ aprovada em 17/12; código na #92 |
| Negociação, já paga em outro site (`BalcaoParceiro`): `Select` do site, cupom, `NumberField::money` com a faixa ao lado | `GabaritoBalcaoParceiro` | ✅ aprovada em 17/12; código na #92 |
| Em qual monitor abrir a tela do cliente (`MonitorDoCliente`): `Dialog` com um cartão por monitor no `CardView`, `Kbd` e `Enter` | `GabaritoMonitorDoCliente` | ✅ aprovada em 17/12; código na #90 |
| Tela do cliente (`TelaDoCliente`): `ChildWindow` em tela cheia, `Image` inteira, nota, selo e o QR no canto | `GabaritoTelaDoCliente` | ✅ aprovada em 17/12; código na #90; o QR no canto na #94 |
| Tela do cliente em grade (`TelaDoClienteGrade`): a mesma janela com `ImageGrid` numerada (4 por linha), nota, selo, foco e o QR | `GabaritoTelaDoClienteGrade` | ✅ aprovada em 17/12; o gabarito sai com o modo "Grade" gravado antes de abrir no `tela-do-cliente.json` do catálogo (`{"grade":true,"por_linha":4}`), sem passo novo no roteiro |
| Importar fotos na sessão (`SessaoImportar`), `DropZone` | `GabaritoSessaoImportar` | ✅ o diálogo de entrada |
| Nova sessão, etapa 3 (`NovaCliente`) e etapa 4 (`NovaAssociacoes`) | `GabaritoNovaCliente`, `GabaritoNovaAssociacoes` | ✅ |
| Retenção (`Retencao`), `NumberField` e `Checkbox` | `GabaritoRetencao` | ✅ |
| Gráficos (`Graficos`), `Dialog` com três `Chart` | `GabaritoGraficos` | ✅ |
| Revelação, Enquadrar (`RevelacaoEnquadrar`), `CropOverlay` e `Protractor` | `GabaritoRevelacaoEnquadrar` | ✅ desenho; a foto ao vivo depende da #1342 e as guias da #1345 |
| Escolher o período (`Periodo`): `DateRangePicker` com os atalhos (`preset`) e o `Calendar` num `Popover` | `GabaritoPeriodo` | ✅ |
| Espaço nesta máquina (`Espaco`): o diálogo das Configurações na aba Armazenamento | `GabaritoEspaco` | ✅ |
| Sessões com dados (`MainComDados`): `DataGrid` e os recortes no `SegmentedControl` que vira `ComboBox` com a barra aberta | `GabaritoMainComDados` | ✅ |
| Nova sessão, etapa 2 sem fotos (`NovaFotos`) e cheia (`NovaFotosCheia`): `DropZone`, `ProgressBar`, `ImageGrid` dos presets | `GabaritoNovaFotos`, `GabaritoNovaFotosCheia` | ✅ falta a janela do cartão |
| Revelação, Básico (`Revelacao`) e os painéis rolados (`RevelacaoPaineis`): `Slider.inline_label` com `track_colors`, `Eyedropper`, `Accordion` | `GabaritoRevelacao`, `GabaritoRevelacaoPaineis` | ✅ desenho; a prévia ao vivo depende da #1342 |
| Todo o resto deste inventário | — | ⬜ falta |

As lacunas que as pranchetas da fase 1 acharam (RavenRS#1002 a #1011) estão **todas fechadas**.

## Como ler as tabelas

- **Id**: o nome da prancheta no canvas (e do gabarito, com o prefixo `Gabarito`).
- **Componentes do RCB**: só nomes da lista do RCB. Composição (um `Card` com `Image`, `Rating` e
  `Badge` dentro) é permitida; componente montado no app, não.
- ❓ **a conferir**: o componente existe, mas falta ver no cartão se ele faz o que a tela pede.
- ❌ **lacuna**: nada no RCB faz isso. Vira issue no RavenRS antes da prancheta.
- **Estados**: cada um vira uma prancheta própria (ou um quadro na mesma) quando o desenho muda.

---

## 0. A casca (todas as telas)

Base: `app/painel.rs`, `app/rodape.rs`, `app/guias.rs`, `app.rs`, `entrada.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Entrada` | Entrar na conta (navegador, e-mail e senha, link no e-mail, Authenticator) | `Card`, `TextField`, `Button`, `InputOtp`, `Tabs`, `Alert`, `Spinner` | esperando o navegador, código errado, sem rede | — |
| `Main` / `Recolhida` | Barra lateral, cabeçalho, conta | `Sidebar`, `SidebarBrand`, `IconTile`, `Avatar`, `PageHeader` | aberta, recolhida | ✅ |
| `Conta` | Menu da conta (tema, Configurações, Backup, Sair) | `DropdownMenu` | — | ✅ lacunas fechadas |
| `Guias` | Guias de sessão (uma por cliente), arrastar, renomear, cor, fechar | `DocumentTabs`, `ContextMenu`, `ColorSwatch` | muitas guias, guia com fila de "Salvar" | ❓ `DocumentTabs` com cor por guia |
| `Rodape` | Versão, envios, WhatsApp bloqueado, limpeza, faixa de atualização, tela, servidor | `StatusBar`, `ProgressBar`, `Dot` | atualizando, recusados, fora da produção (âmbar) | — |
| `Recusas` | Lista dos envios recusados | `Dialog`, `List` | — | — |
| `WhatsappBloqueado` | O que parou, desde quando, link de pagamento | `Dialog`, `Alert`, `PropertyRow`, `Button` | — | — |
| `Ejecao` | "Pode retirar o cartão" / "NÃO retire" | `ConfirmDialog`, `Icon` | os dois | — |
| `Novidades` | Novidades da versão e histórico | `Dialog`, `ReleaseNotes`, `Pagination` | — | — |
| `CaixaDoDia` | Portão: abrir o caixa de hoje / fechar o de ontem | `Dialog`, `NumberField`, `TextArea` | aberto, atrasado, nenhum | — |
| `Configuracoes` | Abas: Avisos sonoros, Armazenamento (cache, limpar por período), Conta (Authenticator), Temas | `Dialog`, `Tabs`, `Toggle`, `Slider`, `Select`, `Stat`, `DateRangePicker`, `ProgressBar`, `Barcode` (QR do Authenticator), `InputOtp`, `ThemePicker` | limpando, sem Authenticator | — |
| `Desempenho` | Ferramenta de medição do rodapé | `Dialog`, `Chart`, `DataGrid`, `Tabs` | — | só no app de sempre: fica fora da Beta |

## 1. Sessões fotográficas (lista)

Base: `sessoes/tela.rs`, `tabela_de_sessoes.rs`, `periodo.rs`, `retencao.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Main` | Lista, barra, totais, tabela | `TextField`, `Tabs`, `Card`, `Stat`, `DataGrid` | vazia, com sessões | ✅ |
| `Periodo` | Escolher período (Hoje, Ontem, 7 dias, 30 dias, Trimestre, Semestre, Ano, Tudo; calendário em português) | `DateRangePicker` (`preset`), `Popover`, `Calendar` | — | ✅ os atalhos são o `preset` do `DateRangePicker` |
| `Situacoes` | Recortes por situação com contagem | `Tabs` Segmented | — | — |
| `Graficos` | Gráficos do recorte | `Dialog`, `Chart`, `ChartCard` | — | — |
| `Espaco` | Espaço das fotos e das prévias nesta máquina: o botão abre as Configurações na aba Armazenamento (não um popover, como estava aqui antes da captura) | `Dialog`, `Tabs` Underline, `Card`, `Stat`, `SegmentedControl`, `Button`, `Alert` | nada a limpar (Limpar desligado) | ✅ |
| `Retencao` | Política de retenção (faixas, avisos, quem não leu) | `FormLayout`, `NumberField`, `Select`, `Toggle`, `Alert` | erro do site | — |

## 2. Nova sessão (assistente de sete etapas)

Base: `sessoes/nova/` (desenho, estado, amostras, associações, parâmetros), `origem_das_fotos.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `NovaEtapas` | Os passos e a navegação | `Wizard`, `StepIndicator` | etapa atual, etapa com erro | — |
| `NovaCliente` | Título, e-mail, WhatsApp, estúdio, produto | `FormLayout`, `TextField`, `MaskedField`, `Select` | inválido | — |
| `NovaFotos` | Do cartão ou pasta, a janela de escolher as fotos, a grade | `SplitButton`/`DropdownMenu` (cartões montados), `Dialog`, `FileBrowser`, `Grid`, `Image`, `Checkbox`, `DropZone` | sem cartão, importando | ❓ `FileBrowser` com miniaturas |
| `NovaRevelacao` | Preset e corte padrão, amostras reveladas | `Grid`, `Card`, `Image`, `SegmentedControl` | revelando amostras | — |
| `NovaAssociacoes` | Agendamento, voucher, compra antecipada, parceiro, como conheceu | `Card`, `LookupField`, `Dialog` (busca), `ToggleGroup` (pílulas), `FormLayout` (parceiro rápido) | vazio ("Buscar…"), escolhido ("Trocar/Remover") | — |
| `NovaResumo` | Resumo e criar | `PropertyRow`, `Button`, `ProgressBar` (barra da importação) | criando, falhou | — |

## 3. Dentro da sessão

Base: `sessoes/detalhe.rs` (15 mil linhas), `detalhe/menu_da_tira.rs`, `atendimento.rs`,
`associacao.rs`, `detalhes_da_galeria.rs`, `qr_do_bot.rs`, `tira_de_fotos.rs`, `balcao/tela.rs`,
`cliente.rs`, `caixa/flutuante.rs`, `caixa/tela_cheia.rs`, `app/resgate.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Sessao` | Cabeçalho (cliente, contato, avisar, copiar link, lápis do título), barra de recortes, zoom, grade das fotos do site | `DocumentTabs`, `Toolbar`, `ButtonGroup`, `Select`, `ZoomControl`, `ImageGrid`, `Rating`, `Badge`, `Dot`, `Barcode`, `Kbd`, `Filmstrip`, `FloatingPanel` | carregando, vazia, foto apagada, foto subindo, importando, arrastando arquivos | ✅ `ImageGrid` (RavenRS#1340) |
| `SessaoSelos` | Selos da célula: nota, etiqueta de cor, sinalizada, balcão, número do cliente | `Rating`, `Dot`, `Badge`, `OverlayBadge` | — | — |
| `SessaoTira` | Modo tira (a mesma da Revelação) | `Filmstrip` | — | ✅ é o `Filmstrip` da prancheta `Sessao` |
| `SessaoMenu` | Botão direito na grade e na tira (itens de `detalhe/menu_da_tira.rs`) | `ContextMenu`, `MenuItem` (`icon`, `shortcut`, itens aninhados, `destructive`) | uma, várias, comprada | ✅ quatro ícones sem par na RavenIcons usam o mais próximo do conjunto: `folder-input` → `share`, `shopping-bag` → `shopping-cart`, `square-check` → `circle-check`, `handshake` → `tag` |
| `SessaoEnvio` | Importar fotos (levadas × à venda), a mesma janela da nova sessão | `Dialog`, `SegmentedControl`, `FileBrowser`, `DropZone`, `ProgressBar` | — | — |
| `SessaoDetalhes` | Detalhes da galeria (validade, faixas, avisos, links) | `Popover`, `PropertyRow`, `Link` | — | — |
| `SessaoAtendimento` | Gaveta do atendimento (o que o bot gravou, associações, como conheceu, revelação padrão) | `Sheet`, `Card`, `LookupField`, `ToggleGroup`, `Grid` de `Image` | recusado pelo site | — |
| `SessaoCliente` | Editar dados do cliente | `Dialog`, `FormLayout`, `TextField`, `MaskedField` | — | — |
| `SessaoLocal` | Corrigir o local (Estúdio/Externo) e o aviso das vendas movidas | `Dialog`, `RadioGroup`, `Alert` | — | — |
| `SessaoChamado` | Mensagem de chamado | `Dialog`, `TextArea` | — | — |
| `SessaoExcluir` | Excluir fotos, rejeitar o que já subiu (resgate) | `ConfirmDialog`, `List` | — | — |
| `SessaoLote` | Faixa e preço do lote | `Dialog`, `Select`, `NumberField` | — | — |
| `SessaoQr` | QR do bot no canto (tecla `i` esconde), "cliente iniciou a conversa" | `Barcode` (`qr`), `Card`, `Toaster` | escondido, cliente no bot | ✅ o cartão "Bot da sessão" da `Sessao` e o canto da `TelaDoCliente`; `i` alterna o QR na tela do cliente; código na #94 (o "Novo QR" e o chamado pelo WhatsApp ficam para o Atendimento) |
| `Balcao` | Negociação no balcão: tipo em cartões (cortesia, desconto, outro site, outro), preço, site parceiro, cupom | `Dialog`, `CardView`/`Card` selecionável, `NumberField`, `Select`, `TextField` | foto que não subiu | — |
| `CaixaFlutuante` | Caixa da negociação por cima da grade e da Revelação | `FloatingPanel`, `Receipt`, `KeyBar` | minimizado, compacto | ❓ `FloatingPanel` arrastável e sempre por cima |
| `CaixaTelaCheia` | Cupom, foto em foco, pessoas, desconto, pagamento, vendas da sessão (F10) | `SplitPanes`, `Receipt`, `Image`, `NumberField`, `RadioGroup`, `DataGrid` | — | — |
| `TelaDoCliente` | Segunda tela: a foto grande em fundo preto, numeração, grade para o cliente, QR | `ChildWindow`, `Image`, `Grid`, `Rating`, `Badge`, `Barcode` | foto (`TelaDoCliente`), grade com números (`TelaDoClienteGrade`) | ✅ código na #90 (foto única e grade); o QR no canto na #94 |
| `MonitorDoCliente` | Em qual monitor a tela do cliente abre | `Dialog`, `CardView`, `Kbd` (o `RadioGroup` não mostra o desenho do monitor) | um monitor (abre direto), o da última vez marcado | ✅ componentes prontos: `Windows::screen_info` com nome e `ScreenId` para lembrar, `screen_of` para "onde está o app" (RavenRS#1368, #1375); código na #90 |

## 4. Revelação (os parâmetros, "Lightroom")

Base: `revelacao/tela.rs` (10 mil linhas) e `revelacao/tela/*`, `revelacao/controles.rs`,
`app/atalhos_da_revelacao.rs`, `app/favoritas.rs`, `app/resolucao_cheia.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Revelacao` | Palco da foto, colunas recolhíveis (predefinições à esquerda, painéis à direita), tira embaixo | `DockArea`/`SplitPanes`, `ZoomPanView`, `Image` | foto comprada (aviso), carregando o bruto | ❌ prévia direto de textura wgpu do núcleo da foto, sem cópia (fase 3) |
| `RevelacaoPaineis` | Cabeçalho "N ajustes fora do neutro", Zerar tudo, painéis sanfonados: Básico, Curva de tons, HSL (matiz, saturação, luminância), Correção de cores, Detalhe (nitidez, ruído), Lente, Efeitos (vinheta, granulação, vinheta do darktable), Preto e branco, Tonalização, Calibração | `Accordion`, `Slider`, `ValueSlider`, `Toggle`, `Tabs`, `Button` | painel aberto e fechado, ajuste fora do neutro | ❓ slider com duplo clique que zera e realce do valor fora do neutro |
| `RevelacaoHistograma` | Histograma recolhível por cima da coluna | `Histogram`, `Collapse` | — | — |
| `RevelacaoCurva` | Curva de tons (paramétrica e por pontos, canais) | `CurveEditor`, `SegmentedControl` | — | — |
| `RevelacaoRodas` | Correção de cores com rodas (sombras, meios, realces, global) | `ColorWheel` | — | — |
| `RevelacaoBalanco` | Conta-gotas do balanço de branco | `Eyedropper` | — | — |
| `RevelacaoPredefinicoes` | Coluna das predefinições: grupos, favoritas, prévia ao passar o mouse, `+`, renomear, apagar, ordenar, menu (atualizar, duplicar, exportar) | `TreeView`/`SortableList`, `InlineRename`, `FavoriteToggle`, `ContextMenu`, `ConfirmDialog` | sem predefinições do operador | — |
| `RevelacaoLightroom` | Importar `.lrtemplate`/`.xmp` | `Dialog`, `FileUpload`, `List` | — | — |
| `RevelacaoHistorico` | Painel Histórico (desfazer e refazer por passo) | `List`, `Chronology` | — | — |
| `RevelacaoTira` | Recortes, puxador, miniaturas com selos, menu | `Filmstrip`, `Tabs`, `SplitHandle`, `ContextMenu` | milhares de fotos | — |
| `RevelacaoZoom` | Zoom no ponto, arrastar, caixa, pinça, Navegador | `ZoomPanView`, `Minimap`, `ZoomControl` | — | — |
| `RevelacaoEnquadrar` | Retângulo com alças, proporções, girar, espelhar, transferidor | `CropOverlay`, `Protractor`, `RuleOfThirdsGrid`, `ToggleGroup`, `QuarterTurn` | — | — |
| `RevelacaoPerspectiva` | Perspectiva guiada (Upright guiado) | `CropOverlay` | — | ❌ guias de perspectiva arrastáveis sobre a foto |
| `RevelacaoLocal` | Máscaras: pincel, gradiente linear, radial, laço; retoque: carimbo, band-aid, Content-Aware; lista de máscaras com a exposição de cada | `ToolRail`, `List`, `Slider`, `Marquee` (laço) | pincelando, máscara escolhida | ❌ cursor do pincel (círculo de tamanho e pena) sobre a foto; ❌ alças dos gradientes linear e radial; ❓ `Marquee` para o laço poligonal |
| `RevelacaoComparar` | Duas fotos lado a lado (⇧C) e antes e depois | `CompareView` | — | — |
| `RevelacaoSincronizar` | Caixa do "Sincronizar N" com as flags do Lightroom | `Dialog`, `Checkbox`, `Accordion` | — | — |
| `RevelacaoDescartar` | Descartar a edição não salva | `ConfirmDialog` | — | — |
| `RevelacaoAtalhos` | Folha de atalhos | `ShortcutSheet`, `Kbd` | — | — |

## 5. Edição (o editor em camadas, "Photoshop")

Base: `editor/janela.rs` (8 mil linhas) e `editor/janela/*`, `editor/giro.rs`, `app/editor.rs`.
É uma janela própria por foto.

> **Fica em gpui-kit por enquanto (decisão do dono, 16/12/2026).** A Edição abre numa janela à
> parte e já tem o visual do Photoshop; o núcleo do balcão é a Revelação. A Beta abre a mesma
> janela do editor de hoje, sem migrá-la. Não desenhe nem code esta seção em RavenRS até o dono
> pedir: as peças abaixo ficam como referência, e os componentes da Edição feitos no RavenRS
> (#1347 a #1351) servem para quando chegar a vez dela.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Editor` | A janela: menus, opções da ferramenta, aba do documento, palco em ladrilhos, painéis, barra de status | `TitleBar`, `Menubar`, `Toolbar`, `DocumentTabs`, `Canvas`, `DockArea`, `StatusBar` | não salvo, salvando | ❓ `Canvas` para a foto em ladrilhos na GPU |
| `EditorMenus` | Arquivo, Editar, Camada, Selecionar, Filtro, Visualizar, Janela, Ajuda, com atalhos | `Menubar`, `Kbd` | item apagado | — |
| `EditorFerramentas` | Barra de ferramentas em uma ou duas colunas, grupos com flyout (Mover, Seleção retangular e elíptica, Laço, Laço poligonal, Varinha mágica, Pincel, Pincel misturador, Borracha, Lata de tinta, Degradê, Carimbo, Pincel de recuperação, Pincel de correção para manchas, Remendo, Desfoque, Nitidez, Subexposição, Superexposição, Caneta e variantes, Seleção de caminho, Seleção direta, Lupa, Girar vista), as duas cores | `ToolRail`, `DropdownMenu` (flyout), `ColorPair` | — | ❓ grupo de ferramentas com flyout no `ToolRail` |
| `EditorOpcoes` | Opções da ferramenta escolhida (tamanho, dureza, modo, opacidade, fluxo…) | `Toolbar`, `NumberField`, `ValueSlider`, `Select`, `Toggle` | uma por ferramenta | — |
| `EditorPaineis` | Cor, Amostras, Propriedades, Pincel, Histórico, Navegador, Info | `DockArea`, `ColorPicker`, `SwatchGrid`, `PropertyRow`, `List`, `Minimap` | recolhido em ícones | — |
| `EditorCamadas` | Painel Camadas: miniatura, visível, cadeados, máscara, modo, opacidade, arrastar para ordenar | `SortableList`, `Image`, `Toggle`, `Select`, `ValueSlider` | camada de ajuste, máscara de corte | ❓ linha de camada com miniatura da máscara; pode virar lacuna |
| `EditorMascara` | Propriedades da máscara | `PropertyRow`, `Slider` | — | — |
| `EditorReguas` | Réguas e guias | `Ruler` | — | ❓ guias arrastadas da régua |
| `EditorSelecao` | Formigas da seleção, transformar seleção | `Marquee`, `TransformHandles`, `RubberBand` | — | — |
| `EditorTransformar` | Transformação livre e Deformar | `TransformHandles` | — | ❌ malha do Deformar |
| `EditorCaneta` | Caminhos com pontos de ancoragem | `Canvas` | — | ❌ edição de caminho de Bézier (pontos e alças) |
| `EditorFiltros` | Desfoque gaussiano, Máscara de nitidez, Ruído, Liquidificar, Separação de frequências | `Dialog`, `ValueSlider`, `CompareView` | prévia | ❌ ferramentas do Liquidificar sobre a foto |
| `EditorAjustes` | Níveis, Curvas, Matiz/Saturação, Brilho/Contraste, Preto e branco | `Dialog`, `Histogram`, `CurveEditor`, `Slider` | — | — |
| `EditorPreenchimento` | Preenchimento sensível ao conteúdo: painel, área de amostra, prévia | `Sheet`/`Dialog`, `Slider`, `CompareView` | calculando (IA local) | — |
| `EditorPele` | Painel Tratamento de pele | `List`, `Button`, `Slider` | — | — |
| `EditorAtalhos` | Atalhos do editor | `ShortcutSheet` | — | — |

## 6. Caixa

Base: `caixa/tela.rs`, `caixa/dialogos.rs` (Atalhos, Abrir, Desconto, Pessoas, Pagamento,
Movimento, Vendas, Fechar), `caixa/ponto.rs`, `caixa/portao.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Caixa` | Estúdio e caixa no cabeçalho, sessões, cupom, movimento | `PageHeader`, `Select`, `SplitPanes`, `Receipt`, `DataGrid`, `KeyBar` | fechado, aberto, sem estúdio | 🟡 desenhada só fechada |
| `CaixaAbrir` | Abrir o caixa (fundo de troco) | `Dialog`, `NumberField` | — | ⬜ |
| `CaixaDesconto` | Desconto | `Dialog`, `NumberField`, `SegmentedControl` | — | ⬜ |
| `CaixaPessoas` | Pessoas da venda | `Dialog`, `NumberField`, `List` | — | ⬜ |
| `CaixaPagamento` | Formas de pagamento, troco | `Dialog`, `RadioGroup`, `NumberField`, `Stat` | — | ⬜ |
| `CaixaMovimento` | Sangria e suprimento | `Dialog`, `NumberField`, `TextArea` | — | ⬜ |
| `CaixaVendas` | Vendas do caixa e estorno | `Dialog`, `DataGrid`, `ConfirmDialog` | — | ⬜ |
| `CaixaFechar` | Fechamento (conferência por forma) | `Dialog`, `PropertyRow`, `NumberField` | atrasado | ⬜ |
| `CaixaAtalhos` | Folha de atalhos F | `ShortcutSheet`, `Kbd` | — | ⬜ |

## 7. Chatbot

Base: `chatbot/desenho.rs`, `tela.rs`, `modelo.rs`, `midia.rs`, `formatacao.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Chatbot` | Lista dos canais (WhatsApp, Instagram, Telegram, Messenger, bot web) e a conversa | `Card`, `Tabs`, `List`, `Chat`, `Dot` (tempo real) | vazia | 🟡 desenhada só vazia |
| `ChatbotConversa` | Balões, horários, quem atende, formatação do WhatsApp (negrito, itálico) | `Chat`, `RichText`, `DaySeparator`, `Avatar` | bot falando, humano assumiu | ⬜ |
| `ChatbotMidia` | Foto, áudio, documento recebidos; anexar e enviar | `AttachmentStrip`, `AudioPlayerButton`, `ImageLightbox` | enviando, falhou | ⬜ |
| `ChatbotUrgencias` | Urgências e resolver | `Dialog`, `List`, `OverlayBadge` | — | ⬜ |
| `ChatbotAssumir` | Assumir a conversa e calar o bot | `ConfirmDialog` | — | ⬜ |
| `ChatbotDescartar` | Descartar alerta | `ConfirmDialog` | — | ⬜ |
| `ChatbotExcluir` | Excluir histórico | `ConfirmDialog` | — | ⬜ |

## 8. Agendamentos

Base: `agenda/desenho.rs`, `tela.rs`, `modelo.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Agenda` | Indicadores, calendário mês | `Stat`, `EventCalendar`, `Select` | — | 🟡 desenhada só o mês |
| `AgendaSemana` / `AgendaDia` | Listas por horário | `EventCalendar` (Semana, Dia, Agenda) | — | ⬜ |
| `AgendaHoje` | Agendamentos de hoje | `List`, `Card` | vazio | ⬜ |
| `AgendaDetalhe` | Detalhe do agendamento | `Sheet`, `PropertyRow`, `Button` | — | ⬜ |

## 9. Biblioteca, Importação, Exportação, Impressão, PDF

Base: `biblioteca/`, `importacao/`, `exportacao/`, `impressao/`, `pdf/`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Biblioteca` | Grade do catálogo, quatro painéis (pastas, coleções, filtros, informações), dock | `DockArea`, `TreeView`, `VirtualList`/`Grid`, `FilterBuilder`, `Stat` | vazia | — |
| `Importacao` | Origem, o que entra (grade se completando), destino, ejeção | `Dialog`, `FileBrowser`, `Grid`, `Image`, `Checkbox`, `Select`, `ProgressBar` | varrendo, duplicatas | — |
| `Exportacao` | Formato, qualidade, tamanho, marca d'água, Salvar em, para o WhatsApp, lote com parar e mostrar na pasta | `Dialog`, `SegmentedControl`, `Slider`, `ImageField`, `FileBrowser`, `ProgressBar`, `Combobox` (contato) | exportando, falhas | — |
| `Impressao` | Papel, células, prévia da folha | `Dialog`/tela, `Select`, `NumberField`, `PagedDocumentView` | — | — |
| `Pdf` | Visualizador do fotolivro (página, zoom, pasta, links) | `PagedDocumentView`, `ZoomControl`, `Toolbar` | — | — |

## 10. Backup e Recuperar cartão

Base: `backup/tela.rs`, `recuperacao/tela.rs`.

| Id | Tela / peça | Componentes do RCB | Estados | Lacunas e conferências |
|---|---|---|---|---|
| `Backup` | Caminho, WebP ao lado, soltar pastas, envio, lista de arquivos, apagar, baixar compactada | `Breadcrumb`, `Toggle`, `NumberField`, `DropZone`, `ProgressBar`, `FileBrowser`/`DataGrid`, `ConfirmDialog` | enviando, vazio | — |
| `Recuperacao` | Qual cartão, para onde, recuperar, importar | `Stepper`/`StepIndicator`, `List`, `FileBrowser`, `ProgressBar`, `Button` | sem cartão, pedindo administrador, recuperando, fim | — |

---

## A paridade de componentes (conferida em 16/12/2026)

> *"Não tem um componente, nem começa a fazer nada"* — dono, 16/12/2026. Compilar componente no
> RavenRS no meio do desenvolvimento para tudo; a paridade se resolve antes.

Cada peça marcada ❓ ou ❌ acima foi conferida no cartão do RCB e no código do RavenRS (`master`).

**Já existe (a conferência fechou):** atalhos de período (`DateRangePicker::preset`), painel
flutuante arrastável (`FloatingPanel::movable`), slider com neutro (`Slider::neutral`), seleção
múltipla com Shift e ⌘ (`SelectionMode::Multiple`), segunda janela sem moldura
(`ChildWindow`; a tela cheia num monitor escolhido e os nomes dos monitores vieram na
RavenRS#1368 e na #1375, em 17/12), histograma por canal
(`HistogramChannel`), conta-gotas sobre a foto (`EyedropperArea`), linha de camada composta no
`SortableList`, as visões Agenda, Ano e Estação do `EventCalendar`, mídia na conversa (`ChatMedia`).

**Lacunas abertas no RavenRS** (cada uma bloqueia as pranchetas e a fase das telas dela):

| Issue | Lacuna | Telas | Fase |
|---|---|---|---|
| RavenRS#1340 | Grade de miniaturas virtual com seleção múltipla e teclado: o `ImageGrid` (PRs RavenRS#1352, a camada, e RavenRS#1353, a vitrine) | `Sessao`, `NovaFotos`, `Importacao`, `Biblioteca` | 1A, 2 |
| RavenRS#1341 | `DocumentTabs` com cor por aba: a faixa de cor e o menu do app **já existem** (`DocumentTab::color`, `DocumentTabs::menu`); o nome falado da cor (`DocumentTab::color_name`) e a história no RCB estão no PR RavenRS#1354 | `Guias` | 0 |
| RavenRS#629 (já existia) | `Chat` com participantes (cliente, bot, atendente), lado de quem é "eu" e recibos. A parte 1 (`ChatParticipant`, `viewer`, `controlled`, nota interna, recibos, `on_retry`) está no PR RavenRS#1355; respostas rápidas e galeria ficam na parte 2 | `ChatbotConversa` | 1E |
| RavenRS#1342 | `ImageData` em BGRA para a prévia ao vivo: `ImageData::from_bgra8` e `streaming_bgra`, enviados à GPU sem conversão (PR RavenRS#1356; ~13 ms a menos por quadro de 24 MP) | `Revelacao`, `Editor` | 3, 4 |
| RavenRS#1343 | Pincel sobre a foto: o `BrushOverlay`, com cursor de tamanho e pena, traço em pixels da foto e máscara à vista (PR RavenRS#1357) | `RevelacaoLocal`, `EditorFerramentas` | 3, 4 |
| RavenRS#1344 | Alças dos gradientes linear e radial: o `GradientHandles` (PR RavenRS#1358) | `RevelacaoLocal` | 3 |
| RavenRS#1345 | Guias de perspectiva arrastáveis: o `GuideLines`, com lupa (PR RavenRS#1359) | `RevelacaoPerspectiva` | 3 |
| RavenRS#1346 | Curva paramétrica com divisores de região: a `ParametricCurve`, com a mesma conta do motor (PR RavenRS#1360) | `RevelacaoCurva` | 3 |
| RavenRS#1347 | `ToolRail` com grupos e flyout: `ToolRail::shortcut_keys` e o triângulo do grupo (PR RavenRS#1361) | `EditorFerramentas` | 4 |
| RavenRS#1348 | Guias puxadas da `Ruler`: `RulerGuides` (PR RavenRS#1362) | `EditorReguas` | 4 |
| RavenRS#1349 | Edição de caminhos de Bézier (Caneta): `PathEditor` (PR RavenRS#1363) | `EditorCaneta` | 4 |
| RavenRS#1350 | Malha do Deformar: `WarpHandles` (PR RavenRS#1364) | `EditorTransformar` | 4 |
| RavenRS#1351 | Liquidificar com pincéis de deformação: `LiquifyBrush` sobre o `BrushOverlay` (PR empilhado no RavenRS#1357) | `EditorFiltros` | 4 |
| RavenRS#1367 | Monitores com nome, escala e identificador estável (`Windows::screen_info`), e `ChildWindow` em tela cheia no monitor escolhido: ✅ PRs RavenRS#1368, #1375 e a página #1376; a moldura ao sair da tela cheia no macOS ficou na #1373 | `MonitorDoCliente`, `TelaDoCliente`, `TelaDoClienteGrade` | 1B |

**Ainda a conferir na prancheta** (o cartão não diz, e só o desenho mostra se falta): `FileBrowser`
sem miniatura (a janela de escolher fotos usa a grade da #1340), `Canvas` para a foto em ladrilhos
do editor (depende da #1342).

## A ordem do desenho

1. **Lacunas fechadas no RavenRS** (tabela acima), na ordem das fases: a #1340 antes de tudo.
2. **Completar o que está raso** (🟡): Caixa, Chatbot e Agendamentos com todos os diálogos e estados.
3. **A sessão por dentro** (§3), que é a fase 1A e a 1B.
4. **Nova sessão** (§2), Retenção, Gráficos, Backup e Recuperar cartão.
5. **Revelação** (§4), com todos os painéis e ferramentas. A **Edição** (§5) fica em gpui-kit,
   aberta pela Beta, até o dono pedir a migração.
6. Biblioteca, Importação, Exportação, Impressão e PDF (§9).

Cada prancheta só entra no canvas com o gabarito ao lado (captura do app de hoje pelo roteiro) e a
tabela peça → componente conferida. Uma prancheta pronta marca ✅ na coluna dela aqui.
