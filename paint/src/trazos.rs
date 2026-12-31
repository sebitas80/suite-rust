//! Lo que se hace sobre el lienzo con el ratón: trazos, formas, balde, selector y lupa.
use crate::formas::{self, Forma};
use crate::mapa::{Mapa, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::pinceles::{self, Azar};
use crate::{Accion, Herramienta, Paint};
use kit::Respuesta;

