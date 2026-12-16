---
name: migracao-ravenrs
description: Coordena a migração do VintageLightbox para o RavenRS (a Beta, `crates/ui-ravenrs`, #51) fase a fase, pelo roteiro de `docs/13-MIGRACAO-RAVENRS.md` — qual é a próxima fase, o que fazer antes de escrever código (issue, prancheta "antes e depois" no canvas do Claude Design, lacunas no RavenRS, subir o `rev`), como desenvolver sem tocar no gpui-kit nem na API, como testar e o que conta como fase pronta. Usar SEMPRE que o dono falar em Beta, RavenRS, "nova interface", migração, "terminar as telas da Beta", portar uma tela do `ui-gpui` para a Beta, fase 1A/1B/…/5, RCB, prancheta da Beta, ou pedir o andamento da migração; e antes de qualquer mudança em `crates/ui-ravenrs` ou em `crates/ui-gpui/src/beta_ravenrs.rs`.
---

# Migração para o RavenRS (a Beta)

> Dono, 25/11/2026: *"O usuário tem que conseguir voltar para a UI com GPKIT a hora que ele
> quiser"* e *"não vou tolerar adaptações"* (RCB). Dono, 16/12/2026: *"nem tem como testar por não
> funcionar quase nada"*, e no mesmo dia: *"Não desenvolve nada ainda! Somente atualize o
> planejamento"*.

O roteiro (o que é cada fase, a ordem, o tamanho e as decisões em aberto) está em
[`docs/13-MIGRACAO-RAVENRS.md`](../../../docs/13-MIGRACAO-RAVENRS.md), seções "Onde estamos" e "As
fases". **Esta skill não repete o roteiro: ela diz como andar nele.** Se o roteiro e esta skill
discordarem, vale o roteiro, e a skill se corrige no mesmo PR.

## 0. Antes de tudo: o dono pediu código ou plano?

- "Planejar", "atualizar o planejamento", "como está a migração": **só documento**. Nada em
  `crates/`, nenhuma compilação. Atualize o roteiro e as issues.
- "Faz a fase X", "termina a tela Y", "pode seguir": código, pelo caminho abaixo.
- Na dúvida entre os dois, é plano. Em 16/12/2026 uma sessão começou a escrever a sessão aberta
  (1A) e o dono a parou; o rascunho ficou no branch local `claude/beta-abrir-sessao-73`.

## 1. Saber onde a migração está

1. Leia a tabela "As fases" do `docs/13-MIGRACAO-RAVENRS.md` e as issues abertas:
   `gh issue list --search "Beta RavenRS" --state open`.
2. A próxima fase é a primeira da tabela sem ✅, na ordem da tabela. Não pule fase: cada uma deixa
   um fluxo testável, e a seguinte depende dele (1B precisa da sessão aberta da 1A, por exemplo).
3. Confira o que a Beta tem de fato no `dev`: `crates/ui-ravenrs/src/tela.rs` (a tabela peça →
   componente no topo) e os módulos ao lado. O roteiro pode estar atrás do código; corrija-o.

## 2. Abrir a fase (antes de qualquer linha de código)

Na ordem, cada passo só depois do anterior:

1. **Issue da fase** no `alexkads/VintageLightbox`, completa (regra global de work item): história,
   contexto com os arquivos reais do `ui-gpui`, o que fazer, telas, dependências, critérios de
   aceite. Fase grande vira partes (1A, 1A-2…), uma issue cada. Ponha o número na tabela do roteiro.
2. **Prancheta "antes e depois"** no canvas "VintageLightbox · Beta RavenRS (RCB)"
   (https://claude.ai/artifact/CcRXTHWMPhjWKfWMUQeJ6q): à esquerda a captura do app de hoje (pelo
   roteiro do `ui-gpui`, `VLB_ROTEIRO`, catálogo próprio e sessão de mentira), à direita a
   prancheta. Toda peça da prancheta tem par no RCB: componente, história e ajustes do cartão
   (`project/components/<C>/README.md`), medidas do `preview.html`. Nada inventado: o que não existe
   vai para a nota *Missing from the library*. Antes de publicar, a tabela peça → componente
   conferida linha a linha.
3. **Mostre a prancheta ao dono** e espere o ok. É decisão de produto e muda o que ele vai testar.
4. **Lacunas no RavenRS:** cada item de *Missing from the library* vira issue e PR no
   `alexkads/RavenRS`, com cartão no RCB. O app não ganha componente próprio, nem cópia de código do
   RavenRS, nem cor, medida ou estilo seu.
5. **Suba o `rev`** do RavenRS no `crates/ui-ravenrs/Cargo.toml` (as três linhas: `ravenrs`,
   `ravenrs-effects-video-cli`, `ravenrs-e2e`/`-wire`) para o `master` com as lacunas resolvidas, num
   PR próprio que só compila e roda os testes da Beta.
6. Decisões da tabela "Decisões que as fases pedem" que tocam a fase: siga o padrão adotado ali; se
   o dono decidiu outra coisa, atualize a tabela.

## 3. Desenvolver a fase

- **Worktree e branch:** `claude/beta-<assunto>-<issue>` em `.claude/worktrees/<assunto>`, a partir
  do `origin/dev`. O checkout principal é dividido entre sessões: nunca edite lá.
- **Regra 0:** nenhuma linha muda na API, no `domain`, `use-cases`, `adapters`, `infrastructure`,
  `controle-local` nem `biblioteca-core` por causa da Beta. No `ui-gpui`, só
  `src/beta_ravenrs.rs` e as linhas que o chamam. Precisa de algo que só o `ui-gpui` tem (a fila
  offline, por exemplo)? Pare e leve ao dono; não copie nem mova.
- **Referência de comportamento:** a tela do `ui-gpui` (e, acima dela, o site). Mesmos nomes,
  textos, recortes e gestos. Regra de negócio já está em `biblioteca-core`/`use-cases`: chame, não
  reescreva. Nos textos, "revelar" e "editar" seguem `REVELAR_E_EDITAR.md` do e-commerce.
- **Grava pelas mesmas rotas** (`PosVendaApi`, os casos de uso). O padrão da Beta é uma porta
  (`trait`) que bloqueia numa thread, com versão de teste: a tela nunca chama tokio nem chaveiro.
- **Nenhum controle mudo:** o que ainda não foi portado fica desligado e diz "Ainda só no
  VintageLightbox de sempre".
- **Antes de escrever contra a API do RavenRS**, leia o código no `rev` fixado
  (`git -C ~/Projects/RavenRS show <rev>:crates/<crate>/src/<arquivo>`) ou o MCP do RavenRS
  (`cargo ravenrs mcp`). Nada de adivinhar assinatura por grep.
- **Atualize a tabela peça → componente** no topo do módulo da tela.

## 4. Compilar e testar

- **Perfil dev**, sempre (regra global de 15/12/2026). `--release` só para medir ou empacotar.
  Se a janela ficar lenta, `[profile.dev.package."*"] opt-level = 2` no `crates/ui-ravenrs/Cargo.toml`.
- Workspace à parte: `cargo build|test|clippy --manifest-path crates/ui-ravenrs/Cargo.toml`
  (`clippy --all-targets -- -D warnings`). O `make testar` não a inclui.
- `CARGO_INCREMENTAL=0`, um build da Beta por vez, com `nice -n 10 -j 4`. Antes, `df -h
  /System/Volumes/Data` e a vigilância de `/private/tmp/claude-501`.
- **Captura** da tela nova em `captura.rs` (`VLB_CAPTURAS=<pasta> cargo test … capturas`) e
  comparação com a prancheta, lado a lado, nunca de memória.
- **Raven Test Studio:** cenário novo em `crates/ui-ravenrs/tests/e2e/` para o fluxo da fase, com a
  sessão de teste do `e2e.rs` (ponha nela os dados que a fase precisa).
- **Rodada manual** com o binário dev contra a pilha local (`VLB_CATALOG`, `VLB_SESSAO_ARQUIVO`,
  `VLB_POS_VENDA_URL`; ver "Para desenvolver" no roteiro). O mesmo gesto no `ui-gpui` e na Beta
  tem de dar o mesmo resultado no site.
- Evidências (capturas, log) em `docs/evidencias/` e no chat.

## 5. Fechar a fase

1. PR para o `dev` com `Closes #N` (descrição e commit), pelo template; commit no padrão
   `commit-com-tempo`, sem trailer de coautoria.
2. No mesmo PR: ✅ e número da issue na tabela "As fases", "Onde estamos" atualizado, decisões novas
   na tabela delas.
3. Merge só com o ok do dono no chat. A Beta não entra no `make producao`: ela chega aos balcões
   pela preparação sozinha (`scripts/preparar-beta-ravenrs.*`) quando a versão do app sobe.
4. Novidades da versão: a Beta entra como "nova interface em teste", sem detalhe de segurança.
5. Limpeza: `cargo clean` na worktree só ao removê-la (PR juntado), e o resto da regra global.

## 6. Relatar o andamento

Quando o dono perguntar como vai a migração: a tabela "As fases" com o estado de cada uma, a fase
em curso (issue, PR, o que falta), as lacunas abertas no RavenRS e as decisões que esperam por ele.
Curto, sem repetir o que ele já sabe.
