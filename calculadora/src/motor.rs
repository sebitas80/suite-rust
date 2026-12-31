//! La lógica de las teclas, como la calculadora de Windows: la estándar encadena de izquierda a
//! derecha; la científica y la de programador respetan la precedencia y los paréntesis.
use crate::numero::{Error, Num, Resultado, agrupar};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    Estandar,
    Cientifica,
    Programador,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Sumar,
    Restar,
    Multiplicar,
    Dividir,
    Mod,
    Potencia,
    Raiz,
    Log,
    Y,
    O,
    Oex,
    Noy,
    Noo,
    Izquierda,
    Derecha,
}

impl Op {
    pub fn simbolo(self) -> &'static str {
        match self {
            Op::Sumar => "+",
            Op::Restar => "−",
            Op::Multiplicar => "×",
            Op::Dividir => "÷",
            Op::Mod => "Mod",
            Op::Potencia => "^",
            Op::Raiz => "yroot",
            Op::Log => "log base",
            Op::Y => "AND",
            Op::O => "OR",
            Op::Oex => "XOR",
            Op::Noy => "NAND",
            Op::Noo => "NOR",
            Op::Izquierda => "Lsh",
            Op::Derecha => "Rsh",
        }
    }
    fn precedencia(self) -> u8 {
        match self {
            Op::O | Op::Noo => 1,
            Op::Oex => 2,
            Op::Y | Op::Noy => 3,
            Op::Izquierda | Op::Derecha => 4,
            Op::Sumar | Op::Restar => 5,
            Op::Multiplicar | Op::Dividir | Op::Mod => 6,
            Op::Potencia | Op::Raiz | Op::Log => 7,
        }
    }
}
