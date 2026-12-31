//! Cambiar tamaño e inclinar, propiedades de la imagen y editar colores.
use crate::colores::{a_hsv, de_hex, de_hsv};
use crate::dibujo::sin_noche;
use crate::{Accion, Paint, Z};
use kit::campo::Campo;
use kit::controles::{boton, radio};
use kit::{Color, Estilo, Evento, Lienzo, Rect, Respuesta, Ventana, tema};

pub enum Dialogo {
    /// Horizontal, vertical, inclinación horizontal y vertical.
    Tamano { campos: [Campo; 4], pixeles: bool, proporcion: bool, foco: usize },
    /// Ancho y alto del lienzo.
    Propiedades { campos: [Campo; 2], foco: usize },
    Colores { h: f32, s: f32, v: f32, hex: Campo },
}

fn campo(texto: impl ToString) -> Campo {
    let t = texto.to_string();
    let mut c = Campo::default();
    c.poner(&t, t.chars().count());
    c
}
