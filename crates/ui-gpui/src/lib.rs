//! A interface do VintageLightbox em GPUI.
//!
//! Foi construída ao lado do `crates/ui` (egui), que saiu do workspace em
//! 17/ago/2026 com a migração concluída — a história está em
//! `docs/10-MIGRACAO-GPUI.md`. Hoje é a única interface, e o alvo deixou de ser
//! o app antigo: é o Lightroom (`docs/00-OBJETIVO.md`).

pub mod acesso_da_conta;
pub mod agenda;
pub mod app;
/// A atualização automática — o app não passa por loja e se atualiza sozinho.
pub mod atualizacao;
pub mod autenticador_da_conta;
pub mod backup;
pub mod balcao;
/// O ícone na bandeja do sistema, com os envios à vista.
pub mod bandeja;
/// 🧪 A Beta RavenRS vista daqui: o popup, o item e a ida (#51).
pub mod beta_ravenrs;
pub mod biblioteca;
/// O caixa do balcão numa tela inteira, como a rota `/dashboard/caixa`.
pub mod caixa;
pub mod campo;
pub mod chatbot;
pub mod cliente;
pub mod configuracoes;
/// Canal local explicitamente habilitado para inspeção e comandos via SSH.
pub mod controle;
/// Uma cópia só do app por catálogo; a segunda acorda a primeira e sai.
pub mod copia_unica;
/// Fotografar a janela e seguir um roteiro, só em build de depuração.
pub mod depuracao;
// ⏱️ A ferramenta de medição do rodapé: quadros, etapas de CPU e GPU, máquina.
pub mod desempenho;
pub mod dialogo;
/// As colunas que se puxam pela borda e se recolhem pelas setas (o dock).
pub mod docas;
/// O app inteiro de ponta a ponta, com as portas de mentira. Só testes.
#[cfg(test)]
mod e2e;
/// Quando o app acaba — fechar a janela principal encerra o processo.
/// 🖌️ O editor em camadas: a janela, a porta das edições e o contrato com a
/// Revelação (docs/editor-em-camadas/).
pub mod editor;
pub mod encerramento;
pub mod entrada;
/// As peças do shadcn do site (botões, selos, cabeçalho de página).
pub mod envios;
pub mod erro_da_api;
pub mod estilo;
/// O estresse: volume, repetição e desordem, com números medidos. Só testes.
#[cfg(test)]
mod estresse;
pub mod exportacao;
/// O fluxo dos onze passos, de ponta a ponta. Só testes.
#[cfg(test)]
mod fluxo;
pub mod imagem;
pub mod importacao;
pub mod impressao;
/// Os gestos da janela que o Linux deixa a cargo do app (mover, maximizar).
pub mod janela;
/// O menu do app no macOS (Sobre, Ocultar, Sair).
pub mod menu;
/// O contrato de toda sobreposição: abrir guarda o foco, fechar o devolve.
pub mod modal;
/// 🔩 O catálogo e as portas ligados como no balcão — o `main.rs` e o e2e do
/// ciclo de vida montam o app pela mesma função.
pub mod montagem;
pub mod pdf;
pub mod pos_venda;
pub mod projecao;
pub mod recuperacao;
/// Os ícones do site e as imagens da capa, embutidos.
pub mod recursos;
pub mod regua;
pub mod revelacao;
/// O trabalho que continua com a janela minimizada ou fechada (a bandeja).
pub mod segundo_plano;
/// As marcas da triagem desenhadas: nota, etiqueta, sinalizador e balcão.
/// Vivem na raiz porque duas telas as usam — a grade da Biblioteca e a do ensaio.
pub mod selos;
pub mod sessoes;
pub mod sincronizacao;
pub mod slider_da_casa;
pub mod sons;
pub mod telemetria;
pub mod tema;
pub mod tempo_real;
