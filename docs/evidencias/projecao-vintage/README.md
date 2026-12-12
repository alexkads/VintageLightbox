# Evidências — Projeção vintage na Beta RavenRS (#63)

Conferido em 12/12/2026 no macOS (Apple Silicon), com fotos inventadas (degradês) e nenhuma foto de cliente.

| # | O que | Como | Resultado |
|---|---|---|---|
| 01 | A tela da Projeção na casca da Beta | `VLB_CAPTURAS=… cargo test capturas` (textura da GPU) | Modelos, palco com a prévia, ajustes, tira reordenável e "Gerar vídeo…", como na prancha P1 |
| 02 | Os quatro modelos no vídeo de verdade | `VLB_MOTOR_DE_VERDADE=1 cargo test --release projecao::motor` (quadros a 1,0 s, 3,5 s e 6,0 s) | De cima para baixo: Carrossel quente 16:9 (parede de reboco), Desbotado anos 60 9:16 (tela de projeção), Prata 1:1 (escuro, P&B) e Sala escura 3D 16:9 |
| — | Vídeos conferidos no próprio MP4 | idem | 1280×720, 720×1280 e 1080×1080; 11,25 s para 5 slides de 2 s; com o som do projetor; `.ecproj` ao lado. Os 4 vídeos em 55 s |
| — | Cancelar | idem | Sai `Cancelado` e nenhum arquivo pela metade |
| — | Prévia | idem | O motor monta e desenha o quadro a 640×360 |
| — | Fotos do catálogo | `cargo test catalogo_de_verdade` (SQLite com as migrations do app) | Só as da sessão e sem Reject; reveladas em JPEG de 1920 px; a segunda abertura reaproveita |
| — | De ponta a ponta | `VLB_MOTOR_DE_VERDADE=1 cargo test --release ponta_a_ponta` | Catálogo → fotos → prévia (Sala 3D, ordem invertida) → quadro → vídeo 9:16, em 9,4 s; dois vídeos ao mesmo tempo são recusados |
| — | Testes e lint | `cargo test` e `cargo clippy --all-targets -D warnings` | 21/21, sem aviso |
