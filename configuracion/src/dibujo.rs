//! La barra lateral, el título con su camino y las filas de cada página.
use crate::filas::{Control, Fila};
use crate::indice::{self, SECCIONES};
use crate::{Config, Z};
use kit::controles::{boton, desplegable, interruptor, tarjeta};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

pub const TITULO: f32 = 40.0;
pub const OPCION: f32 = 34.0;
/// Dónde empiezan las filas.
const ARRIBA: f32 = 108.0;

fn alto(f: &Fila) -> f32 {
    match f.control {
        Control::Grupo => 40.0,
        _ if f.detalle.is_empty() => 54.0,
        _ => 66.0,
    }
}
