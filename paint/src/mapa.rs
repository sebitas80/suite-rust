//! Un mapa de píxeles y lo que se le puede hacer: eso es cada capa de la imagen.
use kit::imagenes::{self, Pixeles};

/// Color premultiplicado 0xAARRGGBB (en memoria B, G, R, A, como lo quiere Windows).
pub type Color = u32;

pub const TRANSPARENTE: Color = 0;
pub const BLANCO: Color = 0xFFFF_FFFF;

pub fn opaco(rgb: u32) -> Color {
    0xFF00_0000 | rgb
}

/// Multiplica los cuatro canales por `k`/255.
pub fn atenuar(c: Color, k: u8) -> Color {
    match k {
        255 => c,
        0 => 0,
        _ => {
            let canal = |n: u32| (((c >> n) & 255) * k as u32 + 127) / 255;
            canal(24) << 24 | canal(16) << 16 | canal(8) << 8 | canal(0)
        }
    }
}

/// `arriba` encima de `abajo` (los dos premultiplicados).
pub fn sobre(abajo: Color, arriba: Color) -> Color {
    match arriba >> 24 {
        255 => arriba,
        0 => abajo,
        a => arriba + atenuar(abajo, (255 - a) as u8),
    }
}

/// Un rectángulo en píxeles; el borde derecho y el de abajo quedan fuera.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Zona {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}
