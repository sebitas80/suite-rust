//! La lógica de las teclas, como la calculadora de Windows: la estándar encadena de izquierda a
//! derecha; la científica y la de programador respetan la precedencia y los paréntesis.
use crate::numero::{Error, Num, Resultado, agrupar};

