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

/// (nombre completo, es administrador)
fn datos(cuenta: &str) -> (String, bool) {
    let c = HSTRING::from(cuenta);
    let mut p: *mut u8 = std::ptr::null_mut();
    unsafe {
        if NetUserGetInfo(PCWSTR::null(), &c, 11, &mut p) != 0 || p.is_null() {
            return (String::new(), false);
        }
        let u = &*p.cast::<USER_INFO_11>();
        let r = (u.usri11_full_name.to_string().unwrap_or_default(), u.usri11_priv == USER_PRIV_ADMIN);
        NetApiBufferFree(Some(p.cast()));
        r
    }
}

/// El correo de la cuenta de Microsoft, si hay una.
fn correo() -> Option<String> {
    cambios::subclaves(Raiz::Usuario, r"Software\Microsoft\IdentityCRL\UserExtendedProperties").into_iter().find(|c| c.contains('@'))
}

fn tipo(admin: bool) -> &'static str {
    if admin { "Administrador" } else { "Usuario estándar" }
}
