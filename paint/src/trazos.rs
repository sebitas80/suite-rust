//! Lo que se hace sobre el lienzo con el ratón: trazos, formas, balde, selector y lupa.
use crate::formas::{self, Forma};
use crate::mapa::{Mapa, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::pinceles::{self, Azar};
use crate::{Accion, Herramienta, Paint};
use kit::Respuesta;

/// Un trazo en curso: la capa como estaba y por dónde pasó.
pub struct Trazo {
    mascara: Mascara,
    original: Mapa,
    ultimo: (f32, f32),
    color: u32,
    /// El borrador sobre una capa de arriba deja transparente en vez de pintar.
    borra: bool,
    azar: Azar,
}
