//! Los pinceles de Paint: cada uno deja su marca en una máscara de cobertura.
use crate::mapa::Zona;
use crate::mascara::Mascara;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pincel {
    Redondo,
    Caligrafia1,
    Caligrafia2,
    Aerografo,
    Oleo,
    Crayon,
    Rotulador,
    LapizNatural,
    Acuarela,
}

impl Pincel {
    pub const TODOS: [Pincel; 9] =
        [Pincel::Redondo, Pincel::Caligrafia1, Pincel::Caligrafia2, Pincel::Aerografo, Pincel::Oleo, Pincel::Crayon, Pincel::Rotulador, Pincel::LapizNatural, Pincel::Acuarela];

    pub fn nombre(self) -> &'static str {
        match self {
            Pincel::Redondo => "Pincel",
            Pincel::Caligrafia1 => "Pluma caligráfica 1",
            Pincel::Caligrafia2 => "Pluma caligráfica 2",
            Pincel::Aerografo => "Aerógrafo",
            Pincel::Oleo => "Pincel de óleo",
            Pincel::Crayon => "Crayón",
            Pincel::Rotulador => "Rotulador",
            Pincel::LapizNatural => "Lápiz natural",
            Pincel::Acuarela => "Pincel de acuarela",
        }
    }
}

/// Números al azar que se repiten igual con la misma semilla.
pub struct Azar(u32);

impl Azar {
    pub fn nuevo(semilla: u32) -> Azar {
        Azar(semilla | 1)
    }

    /// Entre 0 y 1 (sin llegar a 1).
    pub fn parte(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Grano fijo de cada píxel (de 0 a 255), como el del papel.
fn grano(x: i32, y: i32) -> u32 {
    let h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) & 255
}
