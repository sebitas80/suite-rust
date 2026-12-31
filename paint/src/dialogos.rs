//! Cambiar tamaño e inclinar, propiedades de la imagen y editar colores.
use crate::colores::{a_hsv, de_hex, de_hsv};
use crate::dibujo::sin_noche;
use crate::{Accion, Paint, Z};
use kit::campo::Campo;
use kit::controles::{boton, radio};
use kit::{Color, Estilo, Evento, Lienzo, Rect, Respuesta, Ventana, tema};

