//! Las radios del equipo (Wi-Fi, Bluetooth, datos móviles): prenderlas y apagarlas.
use crate::cambios;
use crate::fondo::en_otro_hilo;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};

