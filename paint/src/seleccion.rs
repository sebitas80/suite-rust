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
