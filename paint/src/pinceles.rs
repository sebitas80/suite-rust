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
