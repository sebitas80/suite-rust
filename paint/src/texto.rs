//! El texto se escribe con GDI en una máscara de cobertura, y así queda en la imagen como se ve.
use crate::mascara::Mascara;
use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::core::HSTRING;

/// Las familias que ofrece la lista (las que trae Windows).
pub const FAMILIAS: [&str; 10] = ["Calibri", "Arial", "Times New Roman", "Segoe UI", "Consolas", "Courier New", "Georgia", "Verdana", "Comic Sans MS", "Impact"];
pub const TAMANOS: [u32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 28, 36, 48, 72, 96];

#[derive(Clone, PartialEq)]
pub struct Fuente {
    pub familia: String,
    /// En puntos.
    pub tamano: u32,
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
    pub tachado: bool,
}

impl Default for Fuente {
    fn default() -> Fuente {
        Fuente { familia: "Calibri".into(), tamano: 12, negrita: false, cursiva: false, subrayado: false, tachado: false }
    }
}

pub struct Escrito {
    pub mascara: Mascara,
    /// Dónde va el cursor y cuánto mide, dentro de la máscara.
    pub cursor: (i32, i32, i32),
}
