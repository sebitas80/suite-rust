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

pub struct Documento {
    /// De la de abajo a la de arriba.
    pub capas: Vec<Capa>,
    pub activa: usize,
    /// Las capas juntas: como se ven y como se guardan.
    pub vista: EnPantalla,
    /// Hay partes transparentes (se dibuja un damero detrás).
    pub translucida: bool,
    hechos: Vec<(u64, Paso)>,
    deshechos: Vec<(u64, Paso)>,
    numero: u64,
    /// El paso en que estaba al guardar (0 = sin tocar).
    guardado: u64,
}

impl Documento {
    pub fn nuevo(fondo: Mapa) -> Documento {
        let mut d = Documento {
            vista: EnPantalla::nueva(fondo.a_pixeles()),
            capas: vec![Capa { mapa: fondo, visible: true }],
            activa: 0,
            translucida: false,
            hechos: Vec::new(),
            deshechos: Vec::new(),
            numero: 0,
            guardado: 0,
        };
        d.rehacer_vista();
        d
    }

    pub fn ancho(&self) -> i32 {
        self.capas[0].mapa.ancho
    }

    pub fn alto(&self) -> i32 {
        self.capas[0].mapa.alto
    }

    pub fn entera(&self) -> Zona {
        self.capas[0].mapa.entera()
    }

    /// La capa en la que se pinta.
    pub fn mapa(&self) -> &Mapa {
        &self.capas[self.activa].mapa
    }

    pub fn mapa_mut(&mut self) -> &mut Mapa {
        &mut self.capas[self.activa].mapa
    }

}
