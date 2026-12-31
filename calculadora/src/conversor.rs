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

const fn t(nombre: &'static str, num: &'static str, den: &'static str, corrimiento: &'static str) -> Unidad {
    Unidad { nombre, num, den, corrimiento }
}

pub struct Categoria {
    pub nombre: &'static str,
    pub glifo: char,
    pub unidades: &'static [Unidad],
    /// Las dos que aparecen elegidas al entrar.
    pub par: (usize, usize),
}
