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

## As fases

| Fase | O que entra | Issue |
|---|---|---|
| 0 | Popup, casca da Beta, Sessões (só leitura), relato de problema, ida e volta | #51 |
| 1 | Abrir a sessão (detalhe, tira, atendimento), menu da conta, Caixa, Chatbot, Agendamentos | — |
| 2 | Biblioteca e importação | — |
| 3 | Revelação | — |
| 4 | Editor em camadas, impressão, exportação | — |
| — | Projeção vintage, função nova só da Beta | #63 |
| 5 | O RavenRS vira o padrão, só com paridade, um período sem relatos e o ok do dono | — |

As pranchetas ficam no canvas "VintageLightbox · Beta RavenRS (RCB)" do Claude Design, cada uma ao
lado da captura do app de hoje.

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
- **Fase 0 só lê.** As fases seguintes gravam pelos mesmos casos de uso e rotas que o `ui-gpui` já usa.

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
pela lib `ravenrs-effects-video-cli` do RavenRS, no mesmo processo e no mesmo `rev`. É função
nova, só da Beta: exceção declarada à decisão 0 da #51. O app de sempre não ganha nada, e a regra 0
continua valendo.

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
