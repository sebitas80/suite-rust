//! Cuentas: tu información, el inicio de sesión y los demás usuarios.
use crate::cambios::{self, Raiz};
use crate::energia::{self, CONTRASENA_AL_DESPERTAR, SIN_SUBGRUPO};
use crate::filas::*;
use windows::Win32::NetworkManagement::NetManagement::*;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::WindowsProgramming::GetUserNameW;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const WINLOGON: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";

fn usuario() -> String {
    let mut t = [0u16; 257];
    let mut n = t.len() as u32;
    unsafe {
        let _ = GetUserNameW(Some(PWSTR(t.as_mut_ptr())), &mut n);
    }
    crate::cambios::de_ancho(&t)
}
