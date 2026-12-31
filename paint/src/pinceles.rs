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

}
