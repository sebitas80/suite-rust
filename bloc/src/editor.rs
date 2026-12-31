//! La vista del texto: filas, cursor, selección, desplazamiento y el mouse sobre las letras.
//! Solo se arma lo que se ve, así un archivo enorme pesa casi lo mismo que uno chico.
use crate::texto::{Pos, Texto};
use kit::parrafo::{Fuente, Parrafo, Tipografo};
use kit::{Color, Lienzo, Rect};
use std::collections::HashMap;
use std::rc::Rc;

