//! La imagen abierta: sus capas, cómo se ven juntas y lo que se puede deshacer.
use crate::mapa::{Mapa, TRANSPARENTE, Zona, sobre};
use kit::imagenes::EnPantalla;

/// Cuántos pasos se recuerdan, como Paint, y cuánta memoria pueden ocupar.
const PASOS: usize = 50;
const MEMORIA: usize = 256 << 20;

#[derive(Clone)]
pub struct Capa {
    pub mapa: Mapa,
    pub visible: bool,
}

#[derive(Clone)]
struct Estado {
    capas: Vec<Capa>,
    activa: usize,
}

enum Paso {
    /// Se pintó una zona de una capa.
    Pintura { capa: usize, zona: Zona, antes: Mapa, despues: Mapa },
    /// Cambió la imagen entera: tamaño, giro o capas.
    Entero { antes: Estado, despues: Estado },
}

impl Paso {
    fn bytes(&self) -> usize {
        match self {
            Paso::Pintura { antes, despues, .. } => (antes.px.len() + despues.px.len()) * 4,
            Paso::Entero { antes, despues } => antes.capas.iter().chain(&despues.capas).map(|c| c.mapa.px.len() * 4).sum(),
        }
    }
}
