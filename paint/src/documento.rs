//! La imagen abierta: sus capas, cómo se ven juntas y lo que se puede deshacer.
use crate::mapa::{Mapa, TRANSPARENTE, Zona, sobre};
use kit::imagenes::EnPantalla;

/// Cuántos pasos se recuerdan, como Paint, y cuánta memoria pueden ocupar.
const PASOS: usize = 50;
const MEMORIA: usize = 256 << 20;

#[derive(Clone)]
pub struct Capa {
    pub mapa: Mapa,
    pub visible: bool,
}
