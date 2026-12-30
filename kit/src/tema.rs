//! Colores del tema claro, medidos sobre las capturas de las apps originales.
use crate::lienzo::Color;
use std::sync::atomic::{AtomicBool, Ordering};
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

/// Los colores de un tema, para lo que se dibuja igual en claro y en oscuro.
#[derive(Clone, Copy)]
pub struct Paleta {
    pub tinta: Color,
    pub tinta_suave: Color,
    pub tinta_apagada: Color,
    pub emergente: Color,
    pub borde: Color,
    pub divisor: Color,
    pub resalte: Color,
}

pub const CLARO: Paleta = Paleta {
    tinta: TINTA,
    tinta_suave: TINTA_SUAVE,
    tinta_apagada: TINTA_APAGADA,
    emergente: EMERGENTE,
    borde: BORDE_TARJETA,
    divisor: BORDE_TARJETA,
    resalte: RESALTE,
};

pub const OSCURO: Paleta = Paleta {
    tinta: Color::rgb(0xFFFFFF),
    tinta_suave: Color::rgb(0xC5C5C5),
    tinta_apagada: Color::rgb(0x717171),
    emergente: Color::rgb(0x2C2C2C),
    borde: Color::rgb(0x1C1C1C),
    divisor: Color::rgb(0x3D3D3D),
    resalte: Color::alfa(0xFFFFFF, 0.061),
};

static DE_NOCHE: AtomicBool = AtomicBool::new(false);

/// Con el tema oscuro puesto, todo lo que se dibuja pasa por `de_noche`.
pub fn poner_oscuro(si: bool) {
    DE_NOCHE.store(si, Ordering::Relaxed);
}

pub fn oscuro() -> bool {
    DE_NOCHE.load(Ordering::Relaxed)
}

/// Luminosidad de un gris claro → la del mismo gris en oscuro.
const GRISES: [(f32, f32); 10] =
    [(0.0, 1.0), (0.10, 1.0), (0.36, 0.77), (0.54, 0.62), (0.63, 0.45), (0.89, 0.22), (0.91, 0.20), (0.953, 0.125), (0.976, 0.17), (1.0, 0.153)];

/// El mismo color en el tema oscuro: los grises se dan vuelta, los velos negros pasan a blancos y
/// los colores se oscurecen (fondos) o se aclaran (tinta y bordes) sin cambiar de tono.
pub(crate) fn de_noche(c: Color) -> Color {
    let (maximo, minimo) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let l = (maximo + minimo) / 2.0;
    let de_color = maximo - minimo >= 0.06;
    let mover = |nueva: f32, k: f32| {
        let canal = |v: f32| (nueva + (v - l) * k).clamp(0.0, 1.0);
        Color { r: canal(c.r), g: canal(c.g), b: canal(c.b), a: c.a }
    };
    if de_color && l >= 0.6 {
        return mover(0.22 + (1.0 - l) * 0.6, 1.2);
    }
    if c.a < 1.0 {
        return match (de_color, l < 0.5) {
            (true, _) => c,
            // Las sombras muy tenues de los menús siguen siendo sombras.
            (false, true) if c.a < 0.02 => c,
            (false, true) => Color { r: 1.0, g: 1.0, b: 1.0, a: (c.a * 1.7).min(1.0) },
            (false, false) => Color { r: 0.125, g: 0.125, b: 0.125, a: c.a },
        };
    }
    if de_color {
        return mover((1.0 - 0.9 * l).clamp(l.min(0.85), 0.85), 1.0);
    }
    let v = GRISES
        .windows(2)
        .find(|t| l <= t[1].0)
        .map_or(GRISES[9].1, |t| t[0].1 + (t[1].1 - t[0].1) * ((l - t[0].0) / (t[1].0 - t[0].0)).clamp(0.0, 1.0));
    Color { r: v, g: v, b: v, a: c.a }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn bytes(c: Color) -> [u8; 3] {
        [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8)
    }

    #[test]
    fn colores_de_noche() {
        assert_eq!(bytes(de_noche(TINTA)), [255, 255, 255]);
        assert_eq!(bytes(de_noche(TARJETA)), [39, 39, 39]);
        assert_eq!(bytes(de_noche(FONDO)), [32, 32, 32]);
        // El acento se aclara y sigue siendo azul.
        let [r, g, b] = bytes(de_noche(Color::rgb(0x005FB8)));
        assert!(r < g && g < b && b == 255, "{r} {g} {b}");
        // Los fondos de color se oscurecen sin perder el tono.
        let [r, g, b] = bytes(de_noche(Color::rgb(0xD6F1FF)));
        assert!(r < g && g < b && b < 130, "{r} {g} {b}");
        assert_eq!(de_noche(RESALTE).r, 1.0);
        assert_eq!(de_noche(Color::alfa(0, 0.01)).r, 0.0);
    }
}

/// Color de acento de Windows (la variante oscura, la que usa el tema claro).
pub fn acento() -> Color {
    de_la_paleta(4, 0x005FB8)
}

/// El acento del tema oscuro (la variante clara).
pub fn acento_en_oscuro() -> Color {
    de_la_paleta(1, 0x4CC2FF)
}

fn de_la_paleta(indice: usize, si_no: u32) -> Color {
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
        let c = &paleta[indice * 4..indice * 4 + 3];
        Color::rgb(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32)
    } else {
        Color::rgb(si_no)
    }
}
