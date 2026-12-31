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
