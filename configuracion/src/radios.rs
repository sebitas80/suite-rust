//! Las radios del equipo (Wi-Fi, Bluetooth, datos móviles): prenderlas y apagarlas.
use crate::cambios;
use crate::fondo::en_otro_hilo;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};

#[derive(Clone)]
pub struct Antena {
    pub clase: RadioKind,
    pub nombre: String,
    pub encendida: bool,
    /// Apagada desde afuera (un botón del equipo o la configuración del sistema).
    pub bloqueada: bool,
}

fn clave(clase: RadioKind) -> String {
    format!("radio:{}", clase.0)
}
