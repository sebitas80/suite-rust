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

#[derive(Clone, PartialEq, Debug)]
pub struct Marca {
    pub tipo: Tipo,
    /// 0xRRGGBB
    pub color: u32,
    pub grosor: f32,
    /// En píxeles de la captura sin recortar. Las formas guardan de dónde a dónde.
    pub puntos: Vec<(f32, f32)>,
}
