# 13 — A migração para o RavenRS (Beta)

> *"Eu quero deixar a UI do VintageLightBox com gpkit e RavenRS, na abertura do sistema ele informa
> que estamos num processo de migração para RavenRS em estágio Beta teste e que podem testar quando
> quiser"* · *"O usuário tem que conseguir voltar para a UI com GPKIT a hora que ele quiser"* — dono,
> 25/11/2026 (alexkads/VintageLightbox#51).

O app de sempre (`crates/ui-gpui`, gpui-kit) é a casa. A Beta (`crates/ui-ravenrs`, RavenRS) é uma
visita: o operador a abre quando quer e volta quando quer. É **o mesmo sistema com outra biblioteca de
componentes**: as mesmas telas, nomes, textos, ações e fluxos. Só a peça muda, para o componente do
RCB (RavenComponentBook). Segue o roteiro da migração anterior (`docs/historico/10-MIGRACAO-GPUI.md`):
as duas interfaces compilam e rodam lado a lado, e abandonar a Beta custa zero.

## Onde estamos (16/12/2026, Beta da 0.1.209)

> *"nem tem como testar por não funcionar quase nada"* — dono, 16/12/2026.

A fase 0 entregou a casca e a ida e volta, mas a Beta ainda não serve para um atendimento:

| Na Beta hoje | Situação |
|---|---|
| Lista de Sessões (tabela, totais, busca, "Hoje", "Limpar") | ✅ só leitura |
| Relatar problema, Voltar ao VintageLightbox, ida e volta, pânico | ✅ |
| Projeção vintage (escolha, prévia, vídeo) | ✅ (#63, só da Beta) |
| Abrir uma sessão | ❌ o duplo clique na linha abre a Projeção, não a sessão |
| "Nova sessão", "Gráficos", "Retenção", "Espaço" | ❌ desligados |
| Caixa, Chatbot, Agendamentos, Recuperar cartão (barra lateral) | ❌ desligados |
| Recortes por situação e escolha de período da lista | ❌ só a aba "Todas" e o "Hoje" |
| Biblioteca, Importação, Revelação, Editor, Impressão, Exportação | ❌ não existem na Beta |

O tamanho do que falta, contado no `ui-gpui` (linhas de Rust, testes do módulo inclusos):

| Tela do app de sempre | Módulo | Linhas |
|---|---|---|
| Sessões (lista, sessão aberta, atendimento, nova sessão, retenção) | `sessoes/` | 35 210 |
| Caixa | `caixa/` | 14 975 |
| Chatbot | `chatbot/` | 8 966 |
| Agendamentos | `agenda/` | 3 418 |
| Backup (acervo no R2) | `backup/` | 3 821 |
| Recuperar cartão | `recuperacao/` | 1 494 |
| Segunda tela do cliente e balcão | `cliente.rs`, `cliente/`, `balcao/` | 4 254 |
| Biblioteca e Importação | `biblioteca/`, `importacao/` | 11 270 |
| Revelação | `revelacao/` | 43 486 |
| Editor em camadas | `editor/` | 24 836 |
| Exportação, Impressão, PDF | `exportacao/`, `impressao/`, `pdf/` | 8 372 |

A Beta tem 5 125 linhas. A migração é longa: o plano abaixo põe primeiro o que o balcão usa o dia
inteiro, para a Beta ficar testável cedo, e deixa a Revelação e o Editor (68 mil linhas, motor na GPU)
para o fim.

## As fases (revistas em 16/12/2026)

Cada fase termina com **um fluxo inteiro testável na Beta**, de ponta a ponta, com dados reais. Uma
fase só começa depois da anterior juntada no `dev`. Uma issue por fase (ou por parte, quando a fase é
grande), criada no começo dela, com o modelo completo (história, contexto, o que fazer, telas,
critérios de aceite).

| Fase | O que entra | Base no `ui-gpui` | Componentes do RCB | Issue |
|---|---|---|---|---|
| 0 | Popup, casca, Sessões só leitura, relato, ida e volta | `beta_ravenrs.rs` | `Sidebar`, `PageHeader`, `DataGrid`, `StatusBar`, `BugReporter` | #51 ✅ |
| — | Projeção vintage, função nova só da Beta | — | `VideoPreview`, `Filmstrip`, `RadioGroup` | #63 ✅ |
| 1A | **Abrir a sessão:** grade das fotos do site, recortes (Todas, Classificadas, Sinalizadas, À venda, Compradas, Apagadas, Rejeitadas, Sem nota), nota, rejeitar, sinalizar, copiar o link, avisar o cliente, dados do cliente. Na lista: recortes por situação, período e "Espaço" | `sessoes/detalhe.rs`, `sessoes/tela.rs`, `sessoes/periodo.rs`, `detalhes_da_galeria.rs` | `Grid` de `Card` + `Image` + `Rating` + `Badge`, `Tabs` Segmented, `Dialog`, `FormLayout`, `DateTimePicker` | #73 |
| 1B | **Atendimento no balcão:** tira de fotos, a segunda tela do cliente (foto grande e números), venda na hora (balcão), QR do bot | `sessoes/atendimento.rs`, `tira_de_fotos.rs`, `cliente.rs`, `balcao/`, `qr_do_bot.rs` | `Filmstrip`, `ImageLightbox`, `KeyBar`, `Barcode` (QR) | #90 (parte 1: tela do cliente), #92 (parte 2: negociação no balcão), #94 (parte 3: QR do bot) |
| 1C | **Caixa:** abrir e fechar, vendas, sangria, estorno, caixa flutuante (F9) | `caixa/` | `KeyBar`, `NumberField`, `Receipt`, `DataGrid`, `ConfirmDialog` | a criar |
| 1D | **Agendamentos:** a agenda dos ensaios, pedidos, tempo real | `agenda/`, `tempo_real/` | `Scheduler`, `EventCalendar`, `Timeline` | a criar |
| 1E | **Chatbot:** conversas, anexos, áudio, tempo real e avisos sonoros | `chatbot/`, `tempo_real/`, `sons/` | `Chat`, `AttachmentStrip`, `AudioPlayerButton`, `FloatingPanel` | a criar |
| 1F | **Nova sessão** (assistente de sete etapas), **Retenção**, **Gráficos**, **Backup**, **Recuperar cartão** | `sessoes/nova/`, `retencao.rs`, `backup/`, `recuperacao/` | `Wizard`, `StepIndicator`, `DropZone`, `FileBrowser`, `Chart` | a criar |
| 2 | **Biblioteca e Importação:** grade do catálogo, importar do cartão, ejeção | `biblioteca/`, `importacao/` | `VirtualList`/`Grid`, `FileBrowser`, `ProgressBar` | a criar |
| 3 | **Revelação:** painel de parâmetros, histograma, curvas, rodas de cor, corte, máscaras, antes e depois | `revelacao/` | `Histogram`, `CurveEditor`, `ColorWheel`, `CropOverlay`, `CompareView`, `ZoomPanView`, `DockArea` | a criar |
| 4 | **Editor em camadas, Exportação, Impressão, PDF do fotolivro** | `editor/`, `exportacao/`, `impressao/`, `pdf/` | `DockArea`, `TransformHandles`, `RubberBand`, `PagedDocumentView` | a criar |
| 5 | O RavenRS vira o padrão: só com paridade, um período sem relatos e o ok do dono | — | — | — |

**Por que esta ordem.** 1A é o que o balcão abre o dia inteiro, e sem ela nada mais se testa na Beta.
1B fecha o atendimento com o cliente na frente. O Caixa (1C) vem logo depois porque mexe em dinheiro
e é o que mais precisa de tempo de teste. Agenda (1D) e Chatbot (1E) dividem o tempo real. 1F junta o
que se usa uma vez por sessão ou por semana. Biblioteca, Revelação e Editor ficam por último: são
os maiores, dependem do motor da foto na GPU e o fotógrafo os usa no `ui-gpui` sem prejuízo enquanto
isso.

### Desenho completo antes do código (dono, 16/12/2026)

> *"passe um pente fino antes em todas essas interfaces, para deixar tudo bem desenhadinho"*.

Nenhuma fase vira código antes de **todas** as telas dela estarem desenhadas no canvas, com o
gabarito do app de hoje ao lado, e aprovadas pelo dono. A lista de telas, peça por peça, com o
componente do RCB de cada uma e as lacunas, é o
[`14-INVENTARIO-DE-TELAS-RAVENRS.md`](14-INVENTARIO-DE-TELAS-RAVENRS.md). O canvas tem uma página
por grupo desse inventário.

### Pronto, em cada fase

O passo a passo de cada fase (abrir, desenvolver, testar, fechar) está na skill
`migracao-ravenrs` (`.claude/skills/migracao-ravenrs/SKILL.md`).


1. **Prancheta antes do código**, no canvas "VintageLightbox · Beta RavenRS (RCB)": cada tela com
   a captura do app de hoje à esquerda e a prancheta RCB à direita, só com componentes, histórias e
   ajustes do RCB.
2. **Lacunas do RavenRS antes da tela:** o que a prancheta precisa e o RCB não tem vira issue e PR
   no RavenRS, com cartão no RCB. Depois do merge, a Beta sobe o `rev` (hoje `ab2e58bc`, 93 commits
   atrás do `master` em 16/12/2026).
3. **Nenhum controle mudo:** cada botão da tela faz o que diz. O que ainda não foi portado aparece
   desligado e diz onde está ("Ainda só no VintageLightbox de sempre"), nunca um clique sem resposta.
4. **Grava pelas mesmas rotas e casos de uso** do `ui-gpui`, sem tocar na API nem nas camadas
   internas (regra 0).
5. **Testes:** cenário no Raven Test Studio com a sessão de teste, captura PNG da tela pelo
   `captura.rs`, e uma rodada manual com a Beta compilada no perfil dev, contra a pilha local.
6. **Lado a lado:** o mesmo gesto no app de sempre e na Beta dá o mesmo resultado no site.

### Decisões que as fases pedem

| Decisão | Fase | Padrão adotado até o dono dizer outra coisa |
|---|---|---|
| **Gesto sem internet.** A fila offline mora em `ui-gpui/src/sincronizacao/` (4 051 linhas), e a regra 0 não deixa mudá-la de lugar | 1A | Na Beta o gesto precisa de internet: sem rede, o toast diz isso e nada muda. Levar a fila para uma camada comum seria mudar o `ui-gpui`, e só se faz com o ok do dono |
| **Segunda tela do cliente.** O RavenRS precisa abrir uma segunda janela num monitor escolhido | 1B | ✅ Feito no RavenRS (#1368 e #1375, 17/12/2026): `Windows::screen_info` dá os monitores com nome e um id que não muda, e `ChildWindow::full_screen(id)` abre em tela cheia no escolhido. No Wayland segue o que o app de hoje aprendeu no Fedora (a janela só chega a outro monitor em tela cheia e fica nela). Resta no macOS a moldura que volta ao sair da tela cheia (RavenRS#1373); a tela do cliente fica em tela cheia e não depende disso. Beta na rev nova pela #88 |
| **Caixa na Beta com dinheiro de verdade** | 1C | A Beta só abre o caixa depois do e2e do ciclo rodar contra ela; até lá, caixa só leitura |
| **Motor da Revelação na tela do RavenRS.** A prévia é uma textura wgpu do núcleo da foto | 3 | Conferir se o `Image` do RavenRS aceita textura da GPU sem cópia; se não, lacuna no RavenRS antes da fase 3 |

As pranchetas ficam no canvas "VintageLightbox · Beta RavenRS (RCB)" do Claude Design
(https://claude.ai/artifact/CcRXTHWMPhjWKfWMUQeJ6q), cada uma ao lado da captura do app de hoje.

## As regras (garantias da #51)

- **Regra 0: o RavenRS se adapta ao que existe.** Nenhuma linha muda na API nem nas camadas internas
  (`domain`, `use-cases`, `adapters`, `infrastructure`, `controle-local`, `biblioteca-core`) por causa
  da Beta. No `ui-gpui` entram só o `src/beta_ravenrs.rs` e as linhas que o chamam (`lib.rs`, a raiz
  e as Configurações).
- **O que falta ao RavenRS é feito no RavenRS**, com issue, PR e cartão no RCB. Depois do merge, a
  Beta sobe o `rev` fixado no `crates/ui-ravenrs/Cargo.toml`. Nada de componente montado nem de cópia
  de código do RavenRS no `ui-ravenrs`.
- **RCB sem adaptação.** No `ui-ravenrs` não há cor, medida, raio, fonte nem estilo próprio: só os
  componentes do RavenRS com os ajustes que o cartão lista. A tabela peça → componente fica no topo de
  `crates/ui-ravenrs/src/tela.rs`.
- **Workspace à parte.** O `crates/ui-ravenrs` está no `exclude` da raiz, com `Cargo.lock` e `target`
  próprios: o RavenRS nunca mexe nas versões que o `ui-gpui` resolve.
- **A atualização do app de sempre não compila a Beta.** O instalador e a atualização seguem com
  `-p ui-gpui --bin ui-gpui`. O `make producao`, o e2e do ciclo e a bateria noturna não a compilam:
  uma Beta quebrada nunca segura uma correção do gpui-kit.
- **Fase 0 só lê.** Da fase 1A em diante a Beta grava, pelos mesmos casos de uso e rotas que o
  `ui-gpui` já usa.

## Como funciona

### O popup e o item (`crates/ui-gpui/src/beta_ravenrs.rs`)

- Aparece **uma vez**, depois das novidades e antes de qualquer trabalho. Fechado por qualquer botão,
  grava `interface.json` (ao lado do catálogo, `{"popup_visto": 1}`) e não volta. Para anunciar uma
  etapa nova, suba `VERSAO_DO_POPUP`.
- "Agora não" é a saída do `Esc`, e o `Enter` não tem botão: uma tecla apertada sem querer nunca tira
  o operador do gpui-kit.
- **A Beta está sempre à mão** (#66; dono, 12/12/2026: *"um botão para clicar e abrir a versão beta
  em qualquer momento"*):
  - o botão **"Testar Beta"** no pé da barra lateral, logo acima da conta (o espelho do "Voltar ao
    VintageLightbox" da Beta);
  - o item **"Testar a interface RavenRS (Beta)"** das Configurações.

  Os dois aparecem sempre, sem depender de chave nem de rede.
- **A chave do dono** é o [`docs/beta-ravenrs.json`](beta-ravenrs.json) do `main`
  (`{"ativa": true}`), lido em segundo plano, e decide o **popup de anúncio** e a **preparação
  automática** (#70). Com `ativa: false`, sem o arquivo ou sem rede, nenhum dos dois acontece; o
  botão e o item continuam, e o clique prepara a Beta. Desligar não pede versão nova. Em
  desenvolvimento, `VLB_BETA_RAVENRS=1` liga sem ler o `main`.

### A ida

- **"Testar agora"** confirma com um texto fixo, abre o `vintagelightbox-raven` (passando `VLB_APP_DE_SEMPRE` com o caminho do app) e sai de verdade
  (`segundo_plano::sair_agora`), sem ir para a bandeja, para soltar a trava do catálogo.
- **A Beta fica pronta antes do clique** (#70; dono, 14/12/2026: *"preciso que ao clicar no ícone
  … já esteja disponível para uso"*). Sem a Beta desta versão ao lado do app, o
  `scripts/preparar-beta-ravenrs.sh` (`.ps1` no Windows), embutido no app, roda sozinho e em
  silêncio:
  - **só com o balcão parado** (10 min sem tecla nem clique, regra da 0.1.173). Se o operador volta,
    o `cargo` e os `rustc` param, e ela recomeça na próxima parada;
  - **depois de uma atualização**, com a versão nova à espera do "Reabrir", a Beta preparada já é a
    da versão nova;
  - **com a chave do dono ligada** (`docs/beta-ravenrs.json`) e num app instalado pelo script de
    compilação. O app de pacote não tem o código da Beta, e nele ela não se prepara.
- **O clique antes disso** começa a preparação na hora e vai até o fim, como o botão "Atualizar". O
  botão passa a dizer "Preparando Beta…", e um toast avisa quando ficar pronta.
- **Onde fica:** ao lado do app no Windows e no Linux. No macOS, em
  `~/.vintagelightbox/beta/VintageLightbox Beta.app`: um arquivo a mais dentro do `.app` de sempre
  quebra o selo da assinatura dele, e a atualização o apagaria.
- **Quanto leva:** 26 min 44 s do zero no Mac do dono (14/12/2026, 4 compilações por vez). As
  seguintes reaproveitam o que já foi compilado.
- **Nunca junto com a atualização do app**: com o `atualizando.trava` no ar, a Beta espera (o
  instalador troca a pasta `fonte-gpui`, que é a que ela compila).
- **Se falhar:** a saída fica em `~/.vintagelightbox/registros/beta-ravenrs.log` (a da última
  tentativa) e vira ocorrência com a origem `ravenrs-beta/preparo`. Só quem clicou vê o aviso, com o
  motivo. Sozinha, a mesma versão é tentada de novo em 24 h (`~/.vintagelightbox/beta-ravenrs.json`).
- ⚠️ **Teste o script com o ambiente do ícone, e não só do terminal.** Aberto pelo Finder, o app
  recebe `PATH=/usr/bin:/bin:/usr/sbin:/sbin`, sem o `cargo`. Até a 0.1.208 a Beta nunca ficava
  pronta no macOS por isso:

  ```bash
  env -i HOME=$HOME PATH=/usr/bin:/bin:/usr/sbin:/sbin sh scripts/preparar-beta-ravenrs.sh /tmp/beta
  ```
- O script compila do código que o instalador já baixou (`~/.vintagelightbox/fonte-gpui`, o mesmo
  commit do app instalado), com `nice`, num `~/.vintagelightbox/target-beta` próprio. Com menos de
  10 GB livres ele não compila. Ele confere o `--versao` do binário novo antes de pô-lo ao lado do app.

### A volta, a qualquer hora e sem pergunta

- **"Voltar ao VintageLightbox"** no pé da barra (e na tela "sem sessão"), **fechar a janela** ou
  **a Beta cair**: ela abre o app de sempre com `--reabertura` e sai. O app espera a trava, como na
  reabertura depois de atualizar.
- **O atalho do app com a Beta aberta**: o app de sempre acha a trava presa, escreve em
  `vintagelightbox.acordar` e sai, como hoje. A Beta vê o carimbo, abre o app de sempre e sai.
- Se o app de sempre não abrir, a Beta fica aberta e diz por quê: as duas nunca fecham juntas.
- Toda abertura do VintageLightbox (atalho, bandeja, atualização) abre o gpui-kit.

### Uma interface por vez

As duas interfaces usam o mesmo arquivo de trava (`vintagelightbox.trava`, `File::try_lock`) e o mesmo
`vintagelightbox.acordar` do `crates/ui-gpui/src/copia_unica.rs`, que não muda. O protocolo está
repetido em `crates/ui-ravenrs/src/troca.rs`, e o teste cruzado
`troca::testes::o_app_de_sempre_ve_a_trava_da_beta` roda o binário de verdade do app
(`VLB_UI_GPUI=<binário>`).

### O relato de problema

- O botão **"Relatar problema"** do rodapé abre o `BugReporter` do RavenRS em português, com o filme
  dos últimos 4 minutos (`FlightRecorder`) e os últimos erros (`RecentErrors`).
- O relato inteiro fica em `relatos-beta/<id>.ravenbug`, ao lado do catálogo, por 30 dias. Ele se
  abre no `raven-movie-editor`.
- O texto vai pela rota que já existe, `POST /app-desktop/ocorrencias`, com `tipo: erro` e
  `origem: ravenrs-beta/relato/<algo-errado|confuso|sugestao>`. No painel de ocorrências do site,
  filtre pela origem `ravenrs-beta`.
- Sem internet, a ocorrência espera em `relatos-beta/fila/` e sobe na próxima abertura da Beta e a
  cada 15 minutos com ela aberta. O `id` é o do arquivo, então reenviar não duplica.
- O pânico da Beta vira ocorrência `panico` (origem `ravenrs-beta`), e o operador volta ao app de sempre.

## 🎞️ A Projeção vintage (#63)

As fotos do cliente viram o vídeo de um projetor de slides antigo, com a troca do carrossel, o
clack, a luz da lâmpada e a cor de filme. Usa o motor do EffectCraft embutido (`ravenrs-effects`),
pela lib `ravenrs-effects-video-cli` do RavenRS, no mesmo processo e no mesmo `rev`. Nasceu
como função só da Beta (exceção declarada à decisão 0 da #51).

🎞️ **Desde a #99 (dono, 18/12/2026) ela existe também no app de sempre**, com a tela em gpui-kit
(`crates/ui-gpui/src/projecao/`, janela própria aberta pelo botão "Projeção vintage" do pé da barra
lateral). O motor não entra no `ui-gpui`: roda no `vintagelightbox-projetor` (`crates/projetor`,
workspace à parte, o mesmo `rev`), que o instalador compila depois do app e põe ao lado dele. Uma
falha dessa compilação não segura a atualização: a Projeção só diz que não está disponível na
máquina. O programa conversa por linhas JSON (`previa`, `gerar`, cancelar fechando a entrada); o
cabeçalho de `crates/projetor/src/main.rs` é o contrato. A regra das fotos e dos nomes dos vídeos é
a mesma nas duas interfaces.

- **Não fica presa a uma sessão** (#68; dono, 12/12/2026: *"eu poderia pegar várias fotos de
  outras sessões para fazer um compilado e colocar em nosso Instagram"*).
- **Entradas:**
  - **"Projeção", na barra lateral:** a escolha livre (`projecao/escolha.rs`). À esquerda, as
    sessões que têm fotos neste computador; à direita, as fotos da sessão aberta, com uma caixa
    de marcar em cada uma; embaixo, as escolhidas, na ordem do vídeo (arraste ou Alt + setas),
    e o nome do vídeo (sem nome, "Compilado de <dia>"). "Montar projeção" abre o projetor.
  - **"Projeção da sessão", no cabeçalho das Sessões:** o atalho, com as fotos da sessão marcada
    na lista (ou duplo clique na linha). Sem linha marcada, abre a escolha livre.
  - **"Trocar fotos", dentro da Projeção:** volta à escolha com as fotos do vídeo marcadas.
- **Fotos:** as escolhidas, de qualquer sessão, na ordem da escolha; no atalho, as da sessão sem
  as marcadas como Reject, na ordem da importação. Cada uma sai **revelada** pelo
  `ExportPhotoUseCase` (o "Exportar" do app) para `<catálogo>/Projeção/.fotos/`, que todas as
  projeções dividem: uma foto já exportada se reaproveita enquanto a revelação não muda. O bruto e
  os parâmetros nunca mudam.
- **Modelos de projetor** (`projecao/motor.rs`):

  | Modelo | Cor | Onde projeta | Lente e poeira |
  |---|---|---|---|
  | Carrossel quente | quente | parede de reboco | sim |
  | Desbotado anos 60 | desbotado | tela de projeção | sim |
  | Prata | preto e branco | escuro | só poeira |
  | Sala escura 3D | quente | sala em 3D | — |

- **Prévia:** o motor monta a projeção em 16:9, e o `VideoPreview` toca os quadros a 640 px, de
  meio em meio segundo. A tira reordena por arrasto ou Alt + setas.
- **Gerar vídeo:** 16:9 (TV), 9:16 (Reels e Stories) e 1:1 (feed do Instagram), uma versão por vez, com andamento e
  "Cancelar". O operador continua trabalhando enquanto gera. Antes de começar, o espaço livre é
  conferido.
- **Pasta:** `<catálogo>/Projeção/<nome do vídeo>/` (o título da sessão, no atalho). Nela ficam:
  - os vídeos `<título> — projeção <modelo> <formato>.mp4`;
  - o `.ecproj` de cada vídeo, que abre no EffectCraft.

  Cada vídeo é gravado como `… (gerando).mp4` e só ganha o nome final quando termina. Se a Beta
  fechar no meio, o arquivo pela metade sai na próxima abertura.
- **Rust 1.95 só para a Beta:** o motor pede 1.95 (`rust-version` do `crates/ui-ravenrs`). Se o
  compilador do balcão for mais velho, o `scripts/preparar-beta-ravenrs.*` instala o 1.95 (perfil
  mínimo) e compila só a Beta com ele. O instalador e a atualização do gpui-kit seguem no 1.92.

O teste que gera os vídeos de verdade (cada modelo, os três formatos, conferidos no próprio MP4)
é pesado e roda à parte:

```bash
VLB_MOTOR_DE_VERDADE=1 cargo test --release --manifest-path crates/ui-ravenrs/Cargo.toml projecao::motor
```

## 🧪 Teste com o Raven Test Studio (RTS)

A Beta tem o canal de teste do RavenRS (`crates/ui-ravenrs/src/e2e.rs`): com `--e2e-serve`, ela
abre sobre duas sessões de teste e um catálogo temporário com fotos inventadas, sem ler o catálogo,
o Chaveiro nem o site de quem usa. Os cenários ficam em `crates/ui-ravenrs/tests/e2e/` e vão
embutidos no binário. O de hoje monta um compilado de duas sessões, troca o modelo e gera o vídeo.

```bash
# no checkout do RavenRS, no mesmo rev do Cargo.toml da Beta
cargo build --manifest-path tools/raven-test-studio/Cargo.toml
# com a janela à vista, devagar, e aberta no fim para olhar
VLB_BETA=<binário da Beta> raven-test-studio --project crates/ui-ravenrs --run-all \
  --headed --slow-mo 900 --keep-open always
```

## Para desenvolver

```bash
# compilar e testar a Beta (workspace à parte)
cargo build --manifest-path crates/ui-ravenrs/Cargo.toml
cargo test  --manifest-path crates/ui-ravenrs/Cargo.toml
cargo clippy --manifest-path crates/ui-ravenrs/Cargo.toml --all-targets -- -D warnings

# as telas da Beta em PNG, pela textura da GPU (para o lado a lado com a prancheta)
VLB_CAPTURAS=/tmp/capturas cargo test --manifest-path crates/ui-ravenrs/Cargo.toml capturas

# abrir a Beta sem o chaveiro do sistema: catálogo próprio e sessão em arquivo (só em debug)
VLB_CATALOG=/tmp/catalogo VLB_SESSAO_ARQUIVO=/tmp/sessao.json VLB_POS_VENDA_URL=http://127.0.0.1:8080 \
  crates/ui-ravenrs/target/debug/vintagelightbox-raven
```

⚠️ Sem `VLB_SESSAO_ARQUIVO`, a Beta lê a sessão do chaveiro, e no macOS um binário novo lendo o item
de outro programa abre o diálogo de permissão do chaveiro.

## Como voltar atrás

- **Desligar para todos, sem versão:** `{"ativa": false}` no `docs/beta-ravenrs.json` do `main`.
- **Tirar a Beta do código:** apagar `crates/ui-ravenrs`, `crates/ui-gpui/src/beta_ravenrs.rs`, os
  scripts `preparar-beta-ravenrs.*`, a chave e as linhas que chamam o módulo. Nada mais depende dela.
- **Num balcão:** apagar `~/.vintagelightbox/target-beta` e o `vintagelightbox-raven` ao lado do app
  (no macOS, a pasta `~/.vintagelightbox/beta`).
