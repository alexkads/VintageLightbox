---
name: migracao-ravenrs
description: Coordena a migração do VintageLightbox para o RavenRS (a Beta, `crates/ui-ravenrs`, #51) — onde ela está, o que desenhar e em que página do canvas "VintageLightbox · Beta RavenRS (RCB)", como casar cada peça com um componente que existe no RCB, quando é permitido escrever código, como testar e o que conta como pronto. Tem os portões que impedem os erros que já aconteceram (código sem prancheta, componente inventado, canvas bagunçado, API do RavenRS adivinhada). Usar SEMPRE que o dono falar em Beta, RavenRS, "nova interface", migração, "terminar as telas da Beta", canvas da Beta, prancheta, antes e depois, gabarito, RCB, design system RavenRS, fase 1A/1B/…/5, ou pedir o andamento da migração; e antes de qualquer mudança em `crates/ui-ravenrs`, em `crates/ui-gpui/src/beta_ravenrs.rs` ou no canvas da Beta.
---

# Migração para o RavenRS (a Beta)

> Dono, 25/11/2026: *"O usuário tem que conseguir voltar para a UI com GPKIT a hora que ele
> quiser"* e *"não vou tolerar adaptações"* (RCB). Dono, 16/12/2026: *"Não desenvolve nada ainda!
> Somente atualize o planejamento"*, *"passe um pente fino antes em todas essas interfaces, para
> deixar tudo bem desenhadinho"*, *"para não desenhar a tela com componentes que não existem"*, e
> sobre o antes e depois: *"desse jeito mostrando antes e depois é bem interessante que seja
> assim"*.

## As três fontes, e para que serve cada uma

| Fonte | Responde | Quem muda |
|---|---|---|
| **Canvas** "VintageLightbox · Beta RavenRS (RCB)" — https://claude.ai/artifact/CcRXTHWMPhjWKfWMUQeJ6q | **Como cada tela vai ficar** e em que situação está cada prancheta ([pronta], [rasa], [a desenhar]) | quem desenha |
| [`docs/14-INVENTARIO-DE-TELAS-RAVENRS.md`](../../../docs/14-INVENTARIO-DE-TELAS-RAVENRS.md) | **Quais telas existem**, peça por peça, e qual componente do RCB serve a cada uma; as lacunas | quem acha tela ou lacuna nova |
| [`docs/13-MIGRACAO-RAVENRS.md`](../../../docs/13-MIGRACAO-RAVENRS.md) | **Em que ordem** se constrói (fases), as regras da #51 e como a Beta funciona | quem fecha ou reordena fase |

Situação de prancheta muda **nos dois** no mesmo passo: a nota cinza da página do canvas e a linha
do `docs/14`. Se discordarem, o canvas vale para o desenho e o `docs/14` para a lista de telas; o
outro se corrige na hora.

O design system é o **RavenRS** do Claude Design (https://claude.ai/artifact/DcR2ESGVavCXhcSTL56AgL),
versionado no RavenRS em `docs/design-system/export/project/components/<Componente>/README.md`. A
página "Design system RavenRS" do canvas lista os componentes por família.

## Portão 0: plano, desenho ou código?

| O dono disse | O que se faz | O que **não** se faz |
|---|---|---|
| "planeja", "atualiza o planejamento", "como está" | documento e issues | nada em `crates/`, nada no canvas além de notas |
| "desenha", "pente fino", "completa o canvas" | pranchetas e notas no canvas, `docs/14` | nenhum código, nenhuma compilação da Beta |
| "faz a fase X", "implementa a tela Y" | código, **só se o Portão 2 abrir** | — |

Na dúvida, é o de menos efeito (plano antes de desenho, desenho antes de código).

## Portão 1: componente que existe

Antes de pôr qualquer peça numa prancheta ou num código:

```bash
cd ~/Projects/RavenRS && git fetch -q origin master
git ls-tree -d --name-only origin/master docs/design-system/export/project/components/ | xargs -n1 basename
git show origin/master:docs/design-system/export/project/components/<Componente>/README.md
```

- O nome tem de estar na lista. A história e os ajustes têm de estar no cartão (`README.md`), e as
  medidas no `preview.html` dele. O que o cartão não diz que o componente faz, ele não faz.
- Não está, ou o cartão não cobre o que a tela pede: é **lacuna**. Ela vai para a nota laranja da
  página e para a tabela "As lacunas" do `docs/14`, e vira issue no `alexkads/RavenRS` (com cartão no
  RCB) **antes** da prancheta que a usa. A prancheta nunca desenha a lacuna por conta própria.
- Composição é permitida (um `Card` com `Image`, `Rating` e `Badge`). Peça montada à mão, cor,
  medida, raio ou fonte própria, não.

## Portão 2: código só com o desenho completo

Uma tela só vira código quando a prancheta dela, e as dos diálogos, gavetas, menus e estados dela
(vazio, carregando, erro, sem rede), estão **[pronta]** no canvas, e quando as lacunas dela estão
fechadas no RavenRS e o `rev` da Beta já as tem. Prancheta [rasa] fecha o portão. O dono vê as
pranchetas pelo link no PR e no relatório; o portão **não** espera o ok dele (ver "Autonomia").

Hoje (16/12/2026) nenhuma tela da fase 1A em diante passa: Caixa, Chatbot e Agendamentos estão
[rasa], o resto está [a desenhar], e as lacunas RavenRS#1340 a #1351 (mais a #629) estão abertas.

## Autonomia: a migração anda sem o dono (dono, 16/12/2026)

> *"essa migração está demorando muito e ela precisa de mais coordenação e ação"*, *"ela está muito
> codependente de mim"*, *"é só migração […] a parte de back-end já está feita […] dá muito bem para
> desenvolver por duas, três horas direto, sem depender de perguntar para mim. Porque os testes
> end-to-end já estão prontos"*.

- **Sem perguntar:** escolher a próxima lacuna ou tela pela ordem do `docs/14`, abrir issue (completa),
  worktree, branch e PR, desenhar e publicar pranchetas, construir componentes no RavenRS, subir o
  `rev` da Beta, escrever código da Beta que passou nos portões, rodar testes e e2e, corrigir o
  que quebrar, e passar ao item seguinte da fila.
- **Só com o dono:** juntar PR (ele aprova no chat), produção e versão do app, mudar a API ou as
  camadas internas (regra 0), apagar o que não é desta sessão, decisão de produto que muda o que o
  balcão faz (texto, fluxo ou regra diferente do app de hoje).
- Dúvida que não trava: siga pela opção mais fiel ao app de hoje e registre no PR.
- Ao parar (fim do tempo, PR aberto à espera de merge), deixe o relatório curto: o que andou, links
  dos PRs e pranchetas, o que espera por ele.

## A fila de trabalho

Na ordem, sempre o primeiro item que não está bloqueado:

1. **Lacunas do RavenRS**, na ordem das fases: #1340 (grade de miniaturas), #1341, #629, depois as
   da Revelação (#1342 a #1346) e as da Edição (#1347 a #1351). No RavenRS segue-se o `CLAUDE.md`
   de lá (issue, PR, cartão no RCB, `./scripts/check.sh`).
2. **Pranchetas** que nenhuma lacuna aberta bloqueia, página por página, na ordem do `docs/14`.
3. **Subir o `rev`** da Beta a cada lacuna juntada no `master` do RavenRS.
4. **Código das telas** que passaram no Portão 2, fase por fase.

## Desenhar no canvas

### Como o canvas está organizado

- Uma página por grupo do inventário: Leia antes, 0 · Casca, 1 · Sessões, 2 · Nova sessão,
  3 · Dentro da sessão, 4 · Revelação, 5 · Edição, 6 · Caixa, 7 · Chatbot, 8 · Agendamentos,
  9 · Biblioteca e arquivos, 10 · Backup e Recuperar cartão, Design system RavenRS.
- Em cada página, uma linha por tela: **à esquerda o gabarito** (captura do app de hoje,
  `Gabarito<Id>.dc.html`, x = 0) e **à direita a prancheta** RavenRS (`<Id>.dc.html`, x = 1520),
  1440 de largura cada; linhas a cada 1300 em y, com um título (`kind: title1`) 300 acima.
- Ao lado (x = 3080): nota azul (peça → componente, com a história do cartão), verde (lacunas
  fechadas), laranja (lacunas abertas). A nota cinza "A desenhar nesta página" é a lista de
  trabalho da página.
- Os nomes (`Id`) são os da coluna Id do `docs/14`.

### O passo a passo de uma prancheta

1. **Leia o tipo do canvas uma vez por sessão:** `read_file` do `SKILL.md` do artefato, e o
   `artifact-type/reference/format.md` antes da primeira prancheta.
2. **Gabarito:** a captura do app de hoje, tirada pelo roteiro do `ui-gpui` (`VLB_ROTEIRO`, catálogo
   próprio, sessão de mentira, API desligada; ver a memória "testar o app eu mesmo"). Um build de
   depuração do app por vez, e o `target` sai depois das capturas. O gabarito entra como imagem
   enviada ao artefato dentro do `Gabarito<Id>.dc.html`. Estado de teste (toast vermelho, "Sem
   internet") é dito numa nota; a prancheta mostra o estado normal, ou o estado que ela representa.
3. **Prancheta:** só peças que passaram no Portão 1, com os textos, a ordem e os nomes do app de
   hoje (nada de botão, texto ou estado que o app não tem). Uma prancheta por estado que muda o
   desenho.
4. **Tabela peça → componente** na nota azul, e conferência dela linha a linha contra os cartões
   antes de publicar.
5. **Publicar sem estragar o canvas:** releia o `project/canvas.json` logo antes; mude só as suas
   chaves (o `boards` da prancheta com `page`, `x`, `y`, `w`, `h`, `title`; o `order`; as notas da
   página); nenhuma prancheta por cima de outra; nunca tire nota ou prancheta de outra pessoa. Uma
   publicação por vez, com a `base_version` da anterior.
6. **Situação:** mude para [pronta] na nota cinza da página e no `docs/14` (✅), no mesmo passo.
7. **Link da prancheta** (`<url>#artboard-<Id>`) no relatório e no PR da fase, para o dono ver
   quando puder. Não espere o ok para seguir (ver "Autonomia").

### A ordem do desenho

A do `docs/14`, seção "A ordem do desenho": conferências e lacunas; completar o que está [rasa]
(Caixa, Chatbot, Agendamentos); Dentro da sessão; Nova sessão e o resto da lista; Revelação;
Biblioteca e arquivos.

**A Edição (o editor em camadas, §5) fica em gpui-kit** (dono, 16/12/2026): abre numa janela à parte,
já parece o Photoshop, e o núcleo do balcão é a Revelação. A Beta abre o editor de hoje; não desenhe
nem code a Edição em RavenRS até o dono pedir.

## Construir uma fase (depois do Portão 2)

1. **Issue da fase** completa (regra global de work item), com o link de cada prancheta. Ponha o
   número na tabela "As fases" do `docs/13`.
2. **Suba o `rev`** do RavenRS no `crates/ui-ravenrs/Cargo.toml` (`ravenrs`,
   `ravenrs-effects-video-cli`, `ravenrs-e2e`, `ravenrs-e2e-wire`) para o `master` que tem as
   lacunas fechadas, num PR próprio que só compila e testa a Beta.
3. **Worktree e branch:** `claude/beta-<assunto>-<issue>` em `.claude/worktrees/<assunto>`, a partir
   do `origin/dev`. Nunca edite o checkout principal: ele é dividido entre sessões.
4. **Regra 0:** nada muda na API, no `domain`, `use-cases`, `adapters`, `infrastructure`,
   `controle-local` nem `biblioteca-core`; no `ui-gpui`, só `src/beta_ravenrs.rs` e as linhas que o
   chamam. Precisa de algo que só o `ui-gpui` tem (a fila offline, por exemplo)? Pare e leve ao
   dono.
5. **A API do RavenRS se lê, não se adivinha:** `git -C ~/Projects/RavenRS show
   <rev>:crates/<crate>/src/<arquivo>` ou `cargo ravenrs mcp`, no `rev` fixado.
6. **O código segue a prancheta:** os mesmos componentes, histórias e ajustes. A tabela peça →
   componente vai no topo do módulo da tela.
7. **Comportamento do `ui-gpui`** (e, acima dele, do site): mesmos nomes, textos, recortes e gestos;
   regra de negócio de `biblioteca-core`/`use-cases`, chamada, não reescrita. Grava pelas mesmas
   rotas, por uma porta (`trait`) com versão de teste. Nenhum controle mudo: o que não foi portado
   fica desligado e diz "Ainda só no VintageLightbox de sempre".
8. **Testes:** perfil dev (nunca `--release` para testar), `cargo build|test|clippy
   --manifest-path crates/ui-ravenrs/Cargo.toml`, `CARGO_INCREMENTAL=0`, um build por vez, `nice -n
   10 -j 4`, disco conferido antes. Captura PNG pelo `captura.rs` **lado a lado com a prancheta**,
   cenário no Raven Test Studio, rodada manual contra a pilha local. Evidências em `docs/evidencias/`
   e no chat.
9. **Fechar:** PR para o `dev` com `Closes #N`, commit no padrão `commit-com-tempo` sem trailer, ✅ na
   tabela "As fases"; merge só com o ok do dono; limpeza da regra global.

## Os erros que já aconteceram (e o portão que os segura)

| Quando | O que aconteceu | Portão |
|---|---|---|
| 18–19/11/2026 | Pranchetas inventavam peças (bolhas, menu azul); o dono criou o RCB por isso | 1 |
| 18–19/11/2026 | API do RavenRS adivinhada por grep: 22 erros na primeira compilação | Construir, passo 5 |
| 21/11/2026 | Prancheta com peças fora do RCB (quadrado na marca, rodapé com avatar, números no fluxograma) | 1 |
| 16/12/2026 | Código da sessão aberta começado sem prancheta, e o dono parou: "Não desenvolve nada ainda!" | 0 e 2 |
| 16/12/2026 | Canvas com tudo numa página e só as telas principais: "muito superficial", "desorganizado" | Desenhar |

## Relatar o andamento

Curto, nesta ordem: quantas pranchetas [pronta], [rasa] e [a desenhar] por página do canvas; as
lacunas abertas no RavenRS (com número); a fase em código, se houver, e o que falta; as decisões que
esperam pelo dono (tabela "Decisões que as fases pedem" do `docs/13`).
