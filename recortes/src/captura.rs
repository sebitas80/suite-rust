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
