# Evidências — Beta RavenRS, fase 0 (#51)

Conferido em 12/12/2026 no macOS, com dados de teste inventados (API falsa local) e nenhuma conta real.

| # | O que | Como | Resultado |
|---|---|---|---|
| 01 | Sessões da Beta, lista cheia | `VLB_CAPTURAS=… cargo test capturas` (textura da GPU) | Casca, cartões e grade de 13 colunas, como na prancheta Main |
| 02 | Sessões da Beta, lista vazia | idem | Estado vazio |
| 03 | Beta sem sessão | idem | "Entre pelo VintageLightbox para usar a Beta" + Voltar, como na prancheta SemSessao |
| 04 | Popup na abertura do app de sempre | roteiro do `ui-gpui` (`VLB_BETA_RAVENRS=1`) | Aparece depois da pergunta do estúdio, nunca empilhado com ela |
| 05 | "Testar agora" | clique pelo roteiro | Confirmação "Abrir a versão Beta?" |
| 06 | `Esc` no popup | tecla pelo roteiro | Fecha como "Agora não", grava `interface.json` e não volta na abertura seguinte; o `Enter` não faz nada |
| — | Ida | "Abrir a Beta" pelo roteiro | O app de sempre sai e a Beta abre com a trava do catálogo |
| — | Volta pelo atalho | abrir o app com a Beta aberta | "já está aberto", a Beta acorda, abre o app com `--reabertura` e sai |
| — | Trava cruzada | `VLB_UI_GPUI=<binário> cargo test o_app_de_sempre` | ok contra o binário real |
| — | Pânico | `VLB_PANICO_DE_TESTE=1` (só debug) | Sai com 101, ocorrência `panico` na fila; sobe à API na abertura seguinte e sai da fila |
| — | Testes | `cargo test` (Beta) e `cargo test -p ui-gpui --lib beta_ravenrs` | 10/10 e 9/9 |
| — | Lint | `cargo clippy --all-targets -D warnings` nos dois | sem aviso |
