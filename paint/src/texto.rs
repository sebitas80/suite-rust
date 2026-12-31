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

/// Escribe el texto en un cuadro de `ancho` píxeles; `cursor` es su lugar en bytes dentro del texto.
pub fn escribir(texto: &str, f: &Fuente, ancho: i32, cursor: usize) -> Escrito {
    let ancho = ancho.clamp(1, 16384);
    unsafe {
        let dc = CreateCompatibleDC(None);
        let letra = CreateFontW(
            -((f.tamano * 96 + 36) as i32 / 72),
            0,
            0,
            0,
            if f.negrita { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            u32::from(f.cursiva),
            u32::from(f.subrayado),
            u32::from(f.tachado),
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            &HSTRING::from(f.familia.as_str()),
        );
        let anterior = SelectObject(dc, letra.into());
        let medir = |s: &str| {
            let u: Vec<u16> = s.encode_utf16().collect();
            let mut t = SIZE::default();
            if !u.is_empty() {
                let _ = GetTextExtentPoint32W(dc, &u, &mut t);
            }
            t.cx
        };
        let mut medidas = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut medidas);
        let alto_renglon = (medidas.tmHeight + medidas.tmExternalLeading).max(1);
        let filas = renglones(texto, ancho, medir);
        let alto = (alto_renglon * filas.len() as i32).min(16384);
        let mut mascara = Mascara::nueva(ancho, alto);
        let i = filas.iter().rposition(|r| r.0 <= cursor).unwrap_or(0);
        let x = medir(&texto[filas[i].0..cursor.clamp(filas[i].0, filas[i].1)]);
        let lugar = (x.min(ancho - 1), i as i32 * alto_renglon, alto_renglon);

        // Blanco sobre negro: cualquier canal es la cobertura.
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: ancho, biHeight: -alto, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        if let Ok(mapa) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let antes = SelectObject(dc, mapa.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            for (n, &(desde, hasta)) in filas.iter().enumerate() {
                let u: Vec<u16> = texto[desde..hasta].encode_utf16().collect();
                if !u.is_empty() {
                    let _ = TextOutW(dc, 0, n as i32 * alto_renglon, &u);
                }
            }
            let _ = GdiFlush();
            let pixeles = std::slice::from_raw_parts(bits as *const u8, (ancho * alto) as usize * 4);
            for (v, p) in mascara.v.iter_mut().zip(pixeles.chunks_exact(4)) {
                *v = p[1];
            }
            mascara.usada = mascara.entera();
            SelectObject(dc, antes);
            let _ = DeleteObject(mapa.into());
        }
        SelectObject(dc, anterior);
        let _ = DeleteObject(letra.into());
        let _ = DeleteDC(dc);
        Escrito { mascara, cursor: lugar }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corta_por_palabras() {
        let letras = |s: &str| s.len() as i32;
        let t = "uno dos tres\ncuatro";
        let r: Vec<&str> = renglones(t, 8, letras).into_iter().map(|(a, b)| &t[a..b]).collect();
        assert_eq!(r, ["uno dos ", "tres", "cuatro"]);
        let r: Vec<&str> = renglones("abcdefghij", 4, letras).into_iter().map(|(a, b)| &"abcdefghij"[a..b]).collect();
        assert_eq!(r, ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn escribe_algo() {
        let e = escribir("Hola", &Fuente::default(), 200, 4);
        assert!(e.mascara.v.iter().any(|&c| c > 128));
        assert!(e.cursor.0 > 10 && e.cursor.2 > 10);
    }
}
