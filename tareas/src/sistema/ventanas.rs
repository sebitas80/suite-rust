//! Ventanas de aplicación abiertas: deciden qué procesos van en "Aplicaciones".
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

fn pid_de(v: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(v, Some(&mut pid)) };
    pid
}

fn clase(v: HWND) -> String {
    let mut t = [0u16; 128];
    let n = unsafe { GetClassNameW(v, &mut t) };
    String::from_utf16_lossy(&t[..n.max(0) as usize])
}

/// Las apps de la tienda viven dentro de ApplicationFrameHost: el proceso real es el de la ventana hija.
unsafe extern "system" fn buscar_nucleo(v: HWND, l: LPARAM) -> BOOL {
    if clase(v) == "Windows.UI.Core.CoreWindow" {
        unsafe { *(l.0 as *mut u32) = pid_de(v) };
        return false.into();
    }
    true.into()
}

unsafe extern "system" fn una(v: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let lista = &mut *(l.0 as *mut HashMap<u32, Vec<(isize, String)>>);
        if !IsWindowVisible(v).as_bool() {
            return true.into();
        }
        let extendido = GetWindowLongPtrW(v, GWL_EXSTYLE) as u32;
        let con_duenio = GetWindow(v, GW_OWNER).is_ok_and(|d| !d.is_invalid());
        if extendido & WS_EX_TOOLWINDOW.0 != 0 || (con_duenio && extendido & WS_EX_APPWINDOW.0 == 0) {
            return true.into();
        }
        let mut tapada = 0u32;
        let _ = DwmGetWindowAttribute(v, DWMWA_CLOAKED, (&raw mut tapada).cast(), 4);
        if tapada != 0 {
            return true.into();
        }
        let mut t = [0u16; 512];
        let n = GetWindowTextW(v, &mut t);
        if n <= 0 {
            return true.into();
        }
        let tipo = clase(v);
        if matches!(tipo.as_str(), "Progman" | "Shell_TrayWnd" | "WorkerW") {
            return true.into();
        }
        let mut pid = pid_de(v);
        if tipo == "ApplicationFrameWindow" {
            let mut real = 0u32;
            let _ = EnumChildWindows(Some(v), Some(buscar_nucleo), LPARAM((&raw mut real) as isize));
            if real != 0 {
                pid = real;
            }
        }
        lista.entry(pid).or_default().push((v.0 as isize, String::from_utf16_lossy(&t[..n as usize])));
        true.into()
    }
}

/// pid → sus ventanas: manejador y título.
pub fn listar() -> HashMap<u32, Vec<(isize, String)>> {
    let mut lista: HashMap<u32, Vec<(isize, String)>> = HashMap::new();
    unsafe {
        let _ = EnumWindows(Some(una), LPARAM((&raw mut lista) as isize));
    }
    lista
}
