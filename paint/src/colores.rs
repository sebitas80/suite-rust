//! La paleta de Paint y las cuentas entre RGB y matiz, saturación y brillo.

/// Los veinte colores de Paint: la fila de arriba y la de abajo.
pub const PALETA: [u32; 20] = [
    0x000000, 0x7F7F7F, 0x880015, 0xED1C24, 0xFF7F27, 0xFFF200, 0x22B14C, 0x00A2E8, 0x3F48CC, 0xA349A4, //
    0xFFFFFF, 0xC3C3C3, 0xB97A57, 0xFFAEC9, 0xFFC90E, 0xEFE4B0, 0xB5E61D, 0x99D9EA, 0x7092BE, 0xC8BFE7,
];

/// (matiz de 0 a 360, saturación y brillo de 0 a 1).
pub fn a_hsv(rgb: u32) -> (f32, f32, f32) {
    let [_, r, g, b] = rgb.to_be_bytes().map(|c| c as f32 / 255.0);
    let (mayor, menor) = (r.max(g).max(b), r.min(g).min(b));
    let d = mayor - menor;
    let h = if d == 0.0 {
        0.0
    } else if mayor == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mayor == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mayor == 0.0 { 0.0 } else { d / mayor }, mayor)
}

pub fn de_hsv(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let canal = |n: f32| ((n + v - c) * 255.0).round() as u32;
    canal(r) << 16 | canal(g) << 8 | canal(b)
}

/// "#RRGGBB" (con o sin el numeral) a color.
pub fn de_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok()).flatten()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        for c in PALETA {
            let (h, s, v) = a_hsv(c);
            assert_eq!(de_hsv(h, s, v), c, "{c:06X}");
        }
        assert_eq!((de_hex("#3f48cc"), de_hex("abc")), (Some(0x3F48CC), None));
    }
}
