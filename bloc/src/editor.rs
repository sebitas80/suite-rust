//! La vista del texto: filas, cursor, selección, desplazamiento y el mouse sobre las letras.
//! Solo se arma lo que se ve, así un archivo enorme pesa casi lo mismo que uno chico.
use crate::texto::{Pos, Texto};
use kit::parrafo::{Fuente, Parrafo, Tipografo};
use kit::{Color, Lienzo, Rect};
use std::collections::HashMap;
use std::rc::Rc;

const IZQ: f32 = 12.0;
const ARRIBA: f32 = 4.0;
const DER: f32 = 16.0;

#[derive(Clone, Copy, Default)]
pub struct Vista {
    pub cursor: Pos,
    pub ancla: Pos,
    /// El cursor está al final de una fila cortada, y no al principio de la siguiente.
    atras: bool,
    /// La columna que se intenta conservar al subir y bajar.
    x_deseada: Option<f32>,
    /// Primer renglón a la vista y cuánto quedó arriba de él.
    pub arriba: usize,
    dentro: f32,
    pub izquierda: f32,
}
