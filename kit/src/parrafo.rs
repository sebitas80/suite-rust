//! Texto de varias filas con cursor y selección (DirectWrite). Las posiciones van en unidades UTF-16.
use crate::lienzo::Rect;
use std::cell::RefCell;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Fuente {
    pub familia: String,
    pub tam: f32,
    pub negrita: bool,
    pub cursiva: bool,
}

/// Arma párrafos sin necesitar la ventana: sirve tanto al pintar como al mover el cursor.
pub struct Tipografo {
    dw: IDWriteFactory,
    formato: RefCell<Option<(Fuente, IDWriteTextFormat, f32)>>,
}

pub struct Parrafo {
    pub(crate) d: IDWriteTextLayout,
    /// Ancho de la fila más larga.
    pub ancho: f32,
    pub alto: f32,
    /// Posición donde empieza cada fila.
    filas: Vec<usize>,
}
