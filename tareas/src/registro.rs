//! Ajustes que se recuerdan entre una vez y otra, en HKCU\Software\SuiteRust.
use crate::sistema::info::{ancha, pcwstr};
use windows::Win32::System::Registry::*;
use windows::core::{PCWSTR, w};

const CLAVE: PCWSTR = w!(r"Software\SuiteRust\AdministradorDeTareas");

pub fn leer(nombre: &str) -> Option<String> {
    let mut texto = [0u16; 2048];
    let mut bytes = size_of_val(&texto) as u32;
    let nombre = ancha(nombre);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, CLAVE, pcwstr(&nombre), RRF_RT_REG_SZ, None, Some(texto.as_mut_ptr().cast()), Some(&mut bytes)) };
    r.is_ok().then(|| String::from_utf16_lossy(&texto[..(bytes as usize / 2).saturating_sub(1)]))
}

pub fn escribir(nombre: &str, valor: &str) {
    let (nombre, valor) = (ancha(nombre), ancha(valor));
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CLAVE, pcwstr(&nombre), REG_SZ.0, Some(valor.as_ptr().cast()), (valor.len() * 2) as u32);
    }
}
