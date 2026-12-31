//! Juegos y Accesibilidad.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::personalizacion::{aplicar_tema, carpeta_de_recursos, temas_en};
use std::ffi::c_void;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

