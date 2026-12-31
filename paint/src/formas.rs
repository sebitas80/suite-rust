//! Las formas de Paint: cada una es un contorno dentro del rectángulo que se arrastra.
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Forma {
    Linea,
    Curva,
    Ovalo,
    Rectangulo,
    Redondeado,
    Poligono,
    Triangulo,
    TrianguloRectangulo,
    Rombo,
    Pentagono,
    Hexagono,
    FlechaDerecha,
    FlechaIzquierda,
    FlechaArriba,
    FlechaAbajo,
    Estrella4,
    Estrella5,
    Estrella6,
    GloboRedondeado,
    GloboOvalado,
    GloboNube,
    Corazon,
    Rayo,
}

impl Forma {
    pub const TODAS: [Forma; 23] = [
        Forma::Linea,
        Forma::Curva,
        Forma::Ovalo,
        Forma::Rectangulo,
        Forma::Redondeado,
        Forma::Poligono,
        Forma::Triangulo,
        Forma::TrianguloRectangulo,
        Forma::Rombo,
        Forma::Pentagono,
        Forma::Hexagono,
        Forma::FlechaDerecha,
        Forma::FlechaIzquierda,
        Forma::FlechaArriba,
        Forma::FlechaAbajo,
        Forma::Estrella4,
        Forma::Estrella5,
        Forma::Estrella6,
        Forma::GloboRedondeado,
        Forma::GloboOvalado,
        Forma::GloboNube,
        Forma::Corazon,
        Forma::Rayo,
    ];

}
