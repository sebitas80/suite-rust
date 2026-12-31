//! Conversor de unidades. Cada unidad es su valor en la unidad base, como fracción exacta.
use crate::numero::{Num, Resultado};

pub struct Unidad {
    pub nombre: &'static str,
    num: &'static str,
    /// "pi" en los radianes.
    den: &'static str,
    /// Lo que se suma antes de multiplicar (temperaturas).
    corrimiento: &'static str,
}

const fn u(nombre: &'static str, num: &'static str, den: &'static str) -> Unidad {
    Unidad { nombre, num, den, corrimiento: "0" }
}
