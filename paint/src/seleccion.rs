//! La selección que se mueve y se estira, el cuadro de texto y los cambios a toda la imagen.
use crate::documento::Capa;
use crate::mapa::{Color, Mapa, TRANSPARENTE, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::texto;
use crate::{Accion, Herramienta, Paint};

