//! Números decimales de 40 cifras, como la calculadora de Windows: 0,1 + 0,2 da 0,3 y 1 ÷ 3 × 3 da 1.
use std::cmp::Ordering;

pub const PRECISION: usize = 40;
/// Más allá de 10^10000 la calculadora dice "Desbordamiento".
const MAX_EXP: i32 = 10_000;

const PI: &str = "3.141592653589793238462643383279502884197169399375105820975";
const E: &str = "2.718281828459045235360287471352662497757247093699959574966";
const LN10: &str = "2.302585092994045684017991454684364207601101488628772976033";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    DivisionPorCero,
    Invalida,
    Desbordamiento,
}

impl Error {
    pub fn mensaje(self) -> &'static str {
        match self {
            Error::DivisionPorCero => "No se puede dividir por cero",
            Error::Invalida => "Entrada no válida",
            Error::Desbordamiento => "Desbordamiento",
        }
    }
}

pub type Resultado = Result<Num, Error>;

/// Valor = ±`cifras` × 10^`exp`. Las cifras van de la menos a la más significativa, sin ceros en las
/// puntas; vacío es cero.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Num {
    neg: bool,
    d: Vec<u8>,
    exp: i32,
}
