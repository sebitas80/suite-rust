//! Todo lo que se ve.
use crate::conversor::CATEGORIAS;
use crate::fecha::{self, Fecha, MESES};
use crate::motor::{Op, Tecla, Unaria};
use crate::numero::Num;
use crate::{Calculadora, Flotante, Pantalla, Z, hoy};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

pub const TITULO: f32 = 32.0;
pub const CABECERA: f32 = 40.0;
/// Alto de una opción de las listas desplegables.
pub const OPCION: f32 = 32.0;
const COSTADO: f32 = 320.0;
const NAV: f32 = 260.0;

#[derive(Clone, Copy)]
struct Colores {
    fondo: Color,
    numero: [Color; 3],
    funcion: [Color; 3],
    borde: Color,
    tinta: Color,
    suave: Color,
    apagada: Color,
    acento: Color,
    sobre_acento: Color,
    panel: Color,
    resalte: Color,
    linea: Color,
}
