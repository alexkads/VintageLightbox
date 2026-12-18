//! 🔊 O som do projetor na prévia (dono, 18/12/2026: *"ainda não vi as transições e nem os
//! áudios de projetor"*): o motor grava o som da prévia (`.previa/.projetor/projetor.wav`: o
//! ventilador, as engrenagens, o motor do avanço, a catraca e o clack de cada troca), e a janela o
//! toca junto dos quadros, do momento em que a prévia está.
//!
//! O som segue o relógio da prévia, e não o contrário: tocar parte do momento pedido, parar para
//! quando a prévia pausa ou espera um quadro. Sem saída de áudio no computador, a prévia segue
//! muda, sem aviso: o vídeo gerado leva o som do mesmo jeito.

use std::num::NonZero;
use std::path::Path;
use std::sync::Arc;

use rodio::Source;

/// O som carregado e, enquanto toca, o tocador.
#[derive(Default)]
pub struct SomDaPrevia {
    amostras: Option<(Arc<Vec<f32>>, u16, u32)>,
    saida: Option<rodio::MixerDeviceSink>,
    tocador: Option<rodio::Player>,
}

impl SomDaPrevia {
    /// Lê o WAV da prévia; sem ele (o motor não gravou), a prévia fica muda.
    pub fn carregar(&mut self, wav: &Path) {
        self.parar();
        self.amostras = std::fs::File::open(wav)
            .ok()
            .and_then(|f| rodio::Decoder::new(std::io::BufReader::new(f)).ok())
            .map(|d| {
                let (canais, taxa) = (d.channels().get(), d.sample_rate().get());
                (Arc::new(d.collect::<Vec<f32>>()), canais, taxa)
            });
    }

    /// Esquece o som (a prévia vai ser montada de novo).
    pub fn esquecer(&mut self) {
        self.parar();
        self.amostras = None;
    }

    pub fn tocando(&self) -> bool {
        self.tocador.as_ref().is_some_and(|t| !t.empty())
    }

    /// Toca a partir de `ms` da prévia.
    pub fn tocar_de(&mut self, ms: u64) {
        self.parar();
        let Some((amostras, canais, taxa)) = self.amostras.clone() else {
            return;
        };
        if self.saida.is_none() {
            self.saida = rodio::DeviceSinkBuilder::open_default_sink()
                .ok()
                .map(|mut s| {
                    s.log_on_drop(false);
                    s
                });
        }
        let Some(saida) = self.saida.as_ref() else {
            return;
        };
        let inicio =
            ((ms as u128 * taxa as u128 / 1000) as usize * canais as usize).min(amostras.len());
        let (Some(c), Some(t)) = (NonZero::new(canais), NonZero::new(taxa)) else {
            return;
        };
        let tocador = rodio::Player::connect_new(saida.mixer());
        tocador.append(rodio::buffer::SamplesBuffer::new(
            c,
            t,
            amostras[inicio..].to_vec(),
        ));
        self.tocador = Some(tocador);
    }

    pub fn parar(&mut self) {
        if let Some(t) = self.tocador.take() {
            t.stop();
        }
    }
}
