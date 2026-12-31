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
