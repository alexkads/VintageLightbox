//! 🎞️ A Projeção vintage (#63): as fotos do cliente viram o vídeo de um projetor de slides
//! antigo, com o motor do EffectCraft embutido (`ravenrs-effects`) e vários modelos de projetor.
//!
//! | Peça | O que faz |
//! |---|---|
//! | [`escolha`] | A escolha das fotos, de uma ou de várias sessões, para o mesmo vídeo. |
//! | [`fotos`] | As fotos escolhidas (ou as de uma sessão), reveladas, numa pasta comum. |
//! | [`motor`] | Os modelos de projetor, o carrossel e o vídeo gerado pelo motor. |
//! | [`projetor`] | O motor em segundo plano: fotos, prévia e vídeos, sem segurar a janela. |
//! | [`tela`] | A tela (P1, P3 e P4 da prancha), só com componentes do RavenRS. |

pub mod escolha;
pub mod fotos;
pub mod motor;
pub mod projetor;
pub mod tela;
