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

/// Parte `texto` en renglones de hasta `ancho`, cortando por palabras cuando se puede.
/// `medir` dice cuánto ocupa un pedazo. Cada renglón es (desde, hasta) en bytes.
fn renglones(texto: &str, ancho: i32, medir: impl Fn(&str) -> i32) -> Vec<(usize, usize)> {
    let mut r = Vec::new();
    let mut inicio = 0;
    for parrafo in texto.split('\n') {
        let fin = inicio + parrafo.len();
        let mut desde = inicio;
        loop {
            let resto = &texto[desde..fin];
            if medir(resto) <= ancho {
                r.push((desde, fin));
                break;
            }
            // Hasta dónde entra, letra por letra (al menos una).
            let mut entra = 0;
            for (i, c) in resto.char_indices() {
                let hasta = i + c.len_utf8();
                if entra > 0 && medir(&resto[..hasta]) > ancho {
                    break;
                }
                entra = hasta;
            }
            // Mejor cortar después de un espacio.
            let corte = resto[..entra].rfind(' ').map(|i| i + 1).filter(|_| entra < resto.len()).unwrap_or(entra);
            r.push((desde, desde + corte));
            desde += corte;
            if desde >= fin {
                break;
            }
        }
        inicio = fin + 1;
    }
    r
}
