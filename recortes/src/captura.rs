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
