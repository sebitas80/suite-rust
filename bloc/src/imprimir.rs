//! Imprimir y configurar página, con los cuadros de Windows.
use kit::parrafo::Fuente;
use windows::Win32::Foundation::{GlobalFree, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::core::{HSTRING, PCWSTR};

/// Márgenes en centésimas de milímetro: izquierdo, arriba, derecho, abajo.
pub type Margenes = [i32; 4];
pub const MARGENES: Margenes = [2000, 2500, 2000, 2500];

pub fn configurar_pagina(v: HWND, m: Margenes) -> Option<Margenes> {
    let mut d = PAGESETUPDLGW {
        lStructSize: size_of::<PAGESETUPDLGW>() as u32,
        hwndOwner: v,
        Flags: PSD_MARGINS | PSD_INHUNDREDTHSOFMILLIMETERS,
        rtMargin: RECT { left: m[0], top: m[1], right: m[2], bottom: m[3] },
        ..Default::default()
    };
    let hecho = unsafe { PageSetupDlgW(&mut d) }.as_bool();
    unsafe { soltar(d.hDevMode, d.hDevNames) };
    hecho.then(|| [d.rtMargin.left, d.rtMargin.top, d.rtMargin.right, d.rtMargin.bottom])
}

unsafe fn soltar(modo: windows::Win32::Foundation::HGLOBAL, nombres: windows::Win32::Foundation::HGLOBAL) {
    unsafe {
        for h in [modo, nombres] {
            if !h.is_invalid() {
                let _ = GlobalFree(Some(h));
            }
        }
    }
}

/// Muestra el cuadro de imprimir y manda el texto; cancelar no es un error. `puntos`: tamaño de letra.
pub fn imprimir(v: HWND, nombre: &str, texto: &str, fuente: &Fuente, puntos: f32, m: Margenes) -> Result<(), &'static str> {
    let mut d = PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, hwndOwner: v, Flags: PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE, nCopies: 1, ..Default::default() };
    if !unsafe { PrintDlgW(&mut d) }.as_bool() {
        return Ok(());
    }
    let dc = d.hDC;
    let hecho = unsafe { en(dc, nombre, texto, fuente, puntos, m) };
    unsafe {
        let _ = DeleteDC(dc);
        soltar(d.hDevMode, d.hDevNames);
    }
    hecho
}

unsafe fn en(dc: HDC, nombre: &str, texto: &str, fuente: &Fuente, puntos: f32, m: Margenes) -> Result<(), &'static str> {
    unsafe {
        let medida = |i: GET_DEVICE_CAPS_INDEX| GetDeviceCaps(Some(dc), i);
        let (ppx, ppy) = (medida(LOGPIXELSX), medida(LOGPIXELSY));
        let (corrido_x, corrido_y) = (medida(PHYSICALOFFSETX), medida(PHYSICALOFFSETY));
        let en_puntos = |centesimas: i32, ppp: i32| (centesimas as i64 * ppp as i64 / 2540) as i32;
        let x0 = en_puntos(m[0], ppx) - corrido_x;
        let x1 = medida(PHYSICALWIDTH) - en_puntos(m[2], ppx) - corrido_x;
        let y0 = en_puntos(m[1], ppy) - corrido_y;
        let y1 = medida(PHYSICALHEIGHT) - en_puntos(m[3], ppy) - corrido_y;
        let (ancho, familia) = (x1 - x0, HSTRING::from(&fuente.familia));
        let letra = CreateFontW(
            -(puntos * ppy as f32 / 72.0).round() as i32,
            0,
            0,
            0,
            if fuente.negrita { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            fuente.cursiva as u32,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            0,
            PCWSTR(familia.as_ptr()),
        );
        let anterior = SelectObject(dc, letra.into());
        let mut tm = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut tm);
        let alto = (tm.tmHeight + tm.tmExternalLeading).max(1);
        SetBkMode(dc, TRANSPARENT);
        let titulo = HSTRING::from(nombre);
        let documento = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(titulo.as_ptr()), ..Default::default() };
        let mut bien = StartDocW(dc, &documento) > 0;
        let centrado = |s: &str, y: i32| {
            let w: Vec<u16> = s.encode_utf16().collect();
            let mut t = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &w, &mut t);
            let _ = TextOutW(dc, x0 + (ancho - t.cx) / 2, y, &w);
        };
        let (mut pagina, mut y, mut abierta) = (0, y0, false);
        'renglones: for renglon in texto.split_terminator('\n') {
            let renglon: Vec<u16> = renglon.trim_end_matches('\r').replace('\t', "        ").encode_utf16().collect();
            let mut resto = &renglon[..];
            loop {
                if !abierta || y + alto > y1 {
                    if abierta {
                        bien &= EndPage(dc) > 0;
                    }
                    bien &= StartPage(dc) > 0;
                    if !bien {
                        break 'renglones;
                    }
                    pagina += 1;
                    abierta = true;
                    y = y0;
                    centrado(nombre, (y0 - alto * 2).max(0));
                    centrado(&format!("Página {pagina}"), y1 + alto);
                }
                // Cuántas letras entran; se corta en el último espacio.
                let mut n = 0;
                let mut t = SIZE::default();
                if !resto.is_empty() {
                    let _ = GetTextExtentExPointW(dc, PCWSTR(resto.as_ptr()), resto.len().min(i32::MAX as usize) as i32, ancho, Some(&mut n), None, &mut t);
                }
                let mut n = (n.max(1) as usize).min(resto.len());
                if n < resto.len() {
                    if let Some(espacio) = resto[..n].iter().rposition(|&c| c == b' ' as u16) {
                        n = espacio + 1;
                    }
                }
                if n > 0 {
                    let _ = TextOutW(dc, x0, y, &resto[..n]);
                }
                y += alto;
                resto = &resto[n..];
                if resto.is_empty() {
                    break;
                }
            }
        }
        if abierta {
            bien &= EndPage(dc) > 0;
        }
        bien &= EndDoc(dc) > 0;
        SelectObject(dc, anterior);
        let _ = DeleteObject(letra.into());
        if bien { Ok(()) } else { Err("La impresora no aceptó el documento.") }
    }
}
