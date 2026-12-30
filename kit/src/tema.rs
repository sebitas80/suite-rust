//! Colores del tema claro, medidos sobre las capturas de las apps originales.
use crate::lienzo::Color;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
use windows::core::w;

pub const TINTA: Color = Color::rgb(0x1A1A1A);
pub const TINTA_TABLA: Color = Color::rgb(0x000000);
pub const TINTA_SUAVE: Color = Color::rgb(0x5D5D5D);
pub const TINTA_APAGADA: Color = Color::rgb(0xA0A0A0);
/// Color del fondo cuando no hay Mica (misma que la Mica con un fondo claro).
pub const FONDO: Color = Color::rgb(0xF3F3F3);
pub const TARJETA: Color = Color::rgb(0xFFFFFF);
pub const BORDE_TARJETA: Color = Color::rgb(0xE5E5E5);
pub const DIVISOR: Color = Color::rgb(0xE9E9E9);
pub const RESALTE: Color = Color::alfa(0x000000, 0.037);
pub const RESALTE_PULSADO: Color = Color::alfa(0x000000, 0.024);
pub const EMERGENTE: Color = Color::rgb(0xF9F9F9);

/// Color de acento de Windows (la variante oscura, la que usa el tema claro).
pub fn acento() -> Color {
    let mut paleta = [0u8; 32];
    let mut largo = paleta.len() as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
            w!("AccentPalette"),
            RRF_RT_REG_BINARY,
            None,
            Some(paleta.as_mut_ptr().cast()),
            Some(&mut largo),
        )
    };
    if r.is_ok() && largo == 32 {
        let c = &paleta[16..19];
        Color::rgb(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32)
    } else {
        Color::rgb(0x005FB8)
    }
}
