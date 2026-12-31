//! El lienzo en pantalla: la imagen, la cuadrícula, las reglas, las asas y las barras.
use crate::dibujo::sin_noche;
use crate::{Accion, Herramienta, Paint, Z};
use kit::{Color, Estilo, Lienzo, Rect, tema};

pub const MARGEN: f32 = 10.0;
/// A la izquierda queda lugar para las barras de tamaño y opacidad.
pub const IZQUIERDA: f32 = 52.0;
/// Ancho del panel de capas.
pub const PANEL: f32 = 170.0;
const REGLA: f32 = 20.0;
const BARRA: f32 = 10.0;

/// Línea punteada en blanco y negro, que se ve sobre cualquier color (también de noche).
fn punteada(l: &Lienzo, a: (f32, f32), b: (f32, f32)) {
    sin_noche(|| {
        l.linea(a.0, a.1, b.0, b.1, Color::rgb(0xFFFFFF), 1.0);
        let largo = (b.0 - a.0).hypot(b.1 - a.1);
        let (ux, uy) = if largo > 0.0 { ((b.0 - a.0) / largo, (b.1 - a.1) / largo) } else { (0.0, 0.0) };
        let mut t = 0.0;
        while t < largo {
            let f = (t + 4.0).min(largo);
            l.linea(a.0 + ux * t, a.1 + uy * t, a.0 + ux * f, a.1 + uy * f, Color::rgb(0x000000), 1.0);
            t += 8.0;
        }
    });
}
