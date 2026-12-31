//! Todo lo que se ve: la barra, la captura con sus anotaciones y la capa para elegir qué recortar.
use crate::captura;
use crate::marcas::{Forma, Marca, Tipo};
use crate::{COLORES, Fase, Herramienta, Modo, Recortes, Seleccion, Z};
use kit::controles::deslizador;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

const TITULO: f32 = 32.0;
const HERRAMIENTAS: f32 = 56.0;
/// Alto de la barra de título más la de herramientas.
pub const BARRAS: f32 = TITULO + HERRAMIENTAS;

/// El grosor más chico y el más grande de cada herramienta, en píxeles.
pub fn limites(h: Herramienta) -> (f32, f32) {
    match h {
        Herramienta::Resaltador => (8.0, 60.0),
        _ => (1.0, 24.0),
    }
}
