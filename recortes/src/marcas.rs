//! Lo que se dibuja sobre la captura (bolígrafo, resaltador y formas) y su paso a píxeles.
use kit::imagenes::Pixeles;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Forma {
    Linea,
    Flecha,
    Rectangulo,
    Elipse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    Boli,
    Resaltador,
    Forma(Forma),
}
