//! Un mapa de píxeles y lo que se le puede hacer: eso es cada capa de la imagen.
use kit::imagenes::{self, Pixeles};

/// Color premultiplicado 0xAARRGGBB (en memoria B, G, R, A, como lo quiere Windows).
pub type Color = u32;

pub const TRANSPARENTE: Color = 0;
pub const BLANCO: Color = 0xFFFF_FFFF;

pub fn opaco(rgb: u32) -> Color {
    0xFF00_0000 | rgb
}
