//! La barra lateral, el título con su camino y las filas de cada página.
use crate::filas::{Control, Fila};
use crate::indice::{self, SECCIONES};
use crate::{Config, Z};
use kit::controles::{boton, desplegable, interruptor, tarjeta};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

