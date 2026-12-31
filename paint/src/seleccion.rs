//! La selección que se mueve y se estira, el cuadro de texto y los cambios a toda la imagen.
use crate::documento::Capa;
use crate::mapa::{Color, Mapa, TRANSPARENTE, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::texto;
use crate::{Accion, Herramienta, Paint};

pub struct Seleccion {
    /// Dónde está ahora, en píxeles.
    pub caja: Zona,
    /// Contorno de la selección libre, en fracciones de la caja.
    pub contorno: Option<Vec<(f32, f32)>>,
    /// Los píxeles levantados (a su tamaño original), si ya se movió algo.
    pub flotante: Option<Mapa>,
    /// La capa sin lo levantado, y como estaba antes de todo.
    base: Option<Mapa>,
    antes: Option<Mapa>,
    /// Todo lo que se tocó de la capa.
    tocada: Zona,
}

impl Seleccion {
    fn nueva(caja: Zona, contorno: Option<Vec<(f32, f32)>>) -> Seleccion {
        Seleccion { caja, contorno, flotante: None, base: None, antes: None, tocada: Zona::default() }
    }

    /// El contorno en píxeles de la imagen.
    pub fn puntos(&self) -> Vec<(f32, f32)> {
        let c = self.caja;
        let (x, y, w, h) = (c.x0 as f32, c.y0 as f32, c.ancho() as f32, c.alto() as f32);
        match &self.contorno {
            Some(p) => p.iter().map(|q| (x + q.0 * w, y + q.1 * h)).collect(),
            None => vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        }
    }
}

/// Deja transparente lo que queda fuera del contorno (en fracciones del mapa).
fn enmascarar(m: &mut Mapa, contorno: &[(f32, f32)]) {
    let mut mascara = Mascara::nueva(m.ancho, m.alto);
    let puntos: Vec<(f32, f32)> = contorno.iter().map(|p| (p.0 * m.ancho as f32, p.1 * m.alto as f32)).collect();
    mascara.poligono(&puntos, 255);
    for (c, &v) in m.px.iter_mut().zip(&mascara.v) {
        *c = atenuar(*c, v);
    }
}

/// El cuadro donde se escribe.
pub struct Cuadro {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
    pub texto: String,
    pub cursor: usize,
    /// Dónde se ve el cursor, respecto de la esquina del cuadro: (x, y, alto).
    pub lugar: (i32, i32, i32),
    original: Mapa,
    pintado: Zona,
}
