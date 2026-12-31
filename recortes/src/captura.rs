//! Captura de todas las pantallas y de las ventanas que hay en ellas.
use kit::imagenes::{self, Pixeles};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetSystemMetrics, IsIconic, IsWindowVisible, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows::core::BOOL;

/// x, y, ancho y alto en píxeles de la imagen.
pub type Caja = (i32, i32, i32, i32);

pub struct Pantalla {
    /// Esquina del escritorio completo en coordenadas de Windows.
    pub x: i32,
    pub y: i32,
    pub px: Pixeles,
    /// De la de más arriba a la de más abajo.
    pub ventanas: Vec<Caja>,
    /// La pantalla principal, donde van los botones.
    pub principal: Caja,
}

/// La primera ventana (la de más arriba) que contiene el punto.
pub fn ventana_en(ventanas: &[Caja], x: i32, y: i32) -> Option<Caja> {
    ventanas.iter().copied().find(|c| x >= c.0 && x < c.0 + c.2 && y >= c.1 && y < c.1 + c.3)
}

struct Lista {
    propia: HWND,
    origen: (i32, i32),
    ventanas: Vec<Caja>,
}

unsafe extern "system" fn anotar(v: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let lista = &mut *(l.0 as *mut Lista);
        if v == lista.propia || !IsWindowVisible(v).as_bool() || IsIconic(v).as_bool() {
            return true.into();
        }
        let mut oculta = 0u32;
        let _ = DwmGetWindowAttribute(v, DWMWA_CLOAKED, (&raw mut oculta).cast(), 4);
        let mut clase = [0u16; 32];
        let n = GetClassNameW(v, &mut clase) as usize;
        // El escritorio no es una ventana que se elija: para eso está la pantalla completa.
        if oculta != 0 || matches!(String::from_utf16_lossy(&clase[..n]).as_str(), "Progman" | "WorkerW") {
            return true.into();
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(v, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_ok() && r.right > r.left && r.bottom > r.top {
            lista.ventanas.push((r.left - lista.origen.0, r.top - lista.origen.1, r.right - r.left, r.bottom - r.top));
        }
        true.into()
    }
}

/// Los píxeles de todo el escritorio.
fn pantalla(x: i32, y: i32, ancho: i32, alto: i32) -> Option<Pixeles> {
    unsafe {
        let dc = GetDC(None);
        let memoria = CreateCompatibleDC(Some(dc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: ancho, biHeight: -alto, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let mapa = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let mut salida = None;
        if let Ok(mapa) = mapa {
            let antes = SelectObject(memoria, mapa.into());
            if BitBlt(memoria, 0, 0, ancho, alto, Some(dc), x, y, SRCCOPY | CAPTUREBLT).is_ok() && !bits.is_null() {
                let mut datos = std::slice::from_raw_parts(bits as *const u8, ancho as usize * alto as usize * 4).to_vec();
                datos.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                salida = Some(Pixeles { ancho: ancho as u32, alto: alto as u32, datos });
            }
            SelectObject(memoria, antes);
            let _ = DeleteObject(mapa.into());
        }
        let _ = DeleteDC(memoria);
        ReleaseDC(None, dc);
        salida
    }
}

pub fn capturar(propia: HWND) -> Option<Pantalla> {
    // Para las pruebas: una imagen hace de pantalla, así no se captura nada del usuario.
    if let Some(ruta) = std::env::var_os("SUITE_CAPTURA") {
        let px = imagenes::cargar(std::path::Path::new(&ruta), 16384).ok()?.cuadros.into_iter().next()?.0;
        let (w, h) = (px.ancho as i32, px.alto as i32);
        return Some(Pantalla { x: 0, y: 0, px, ventanas: vec![(60, 120, 260, 160), (200, 200, 300, 180)], principal: (0, 0, w, h) });
    }
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (ancho, alto) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let px = pantalla(x, y, ancho, alto)?;
        let mut lista = Lista { propia, origen: (x, y), ventanas: Vec::new() };
        let _ = EnumWindows(Some(anotar), LPARAM(&raw mut lista as isize));
        let principal = (-x, -y, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        Some(Pantalla { x, y, px, ventanas: lista.ventanas, principal })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Solo se miran las medidas: lo que haya en la pantalla no se guarda ni se muestra.
    #[test]
    fn la_captura_cubre_el_escritorio() {
        if std::env::var_os("SUITE_CAPTURA").is_some() {
            return;
        }
        let Some(p) = capturar(HWND::default()) else { return };
        assert_eq!(p.px.datos.len(), (p.px.ancho * p.px.alto * 4) as usize);
        assert!(p.principal.2 > 0 && p.principal.2 as u32 <= p.px.ancho);
        assert!(p.px.datos.chunks_exact(4).all(|c| c[3] == 255));
    }

    #[test]
    fn elige_la_de_arriba() {
        let v = [(10, 10, 20, 20), (0, 0, 100, 100)];
        assert_eq!(ventana_en(&v, 15, 15), Some(v[0]));
        assert_eq!(ventana_en(&v, 50, 50), Some(v[1]));
        assert_eq!(ventana_en(&v, 100, 0), None);
    }
}
