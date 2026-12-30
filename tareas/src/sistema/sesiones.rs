//! Sesiones abiertas en el equipo, para la pestaña "Usuarios".
use windows::Win32::NetworkManagement::NetManagement::{NetApiBufferFree, NetUserGetInfo, USER_INFO_24};
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::{PCWSTR, PWSTR, Result};

pub struct Sesion {
    pub id: u32,
    pub usuario: String,
    pub dominio: String,
    /// El correo, si la cuenta está vinculada a una cuenta Microsoft.
    pub correo: Option<String>,
    pub desconectada: bool,
}

impl Sesion {
    /// Como lo muestra Windows: el correo de la cuenta Microsoft o el nombre de usuario.
    pub fn nombre(&self, completo: bool) -> String {
        match (&self.correo, completo) {
            (_, true) if !self.dominio.is_empty() => format!(r"{}\{}", self.dominio, self.usuario),
            (Some(c), false) => c.clone(),
            _ => self.usuario.clone(),
        }
    }
}

fn dato(id: u32, clase: WTS_INFO_CLASS) -> String {
    let mut texto = PWSTR::null();
    let mut bytes = 0;
    unsafe {
        if WTSQuerySessionInformationW(None, id, clase, &mut texto, &mut bytes).is_err() {
            return String::new();
        }
        let s = texto.to_string().unwrap_or_default();
        WTSFreeMemory(texto.0.cast());
        s
    }
}

fn correo(usuario: &str) -> Option<String> {
    let nombre: Vec<u16> = usuario.encode_utf16().chain([0]).collect();
    let mut datos = std::ptr::null_mut();
    unsafe {
        if NetUserGetInfo(PCWSTR::null(), PCWSTR(nombre.as_ptr()), 24, &mut datos) != 0 {
            return None;
        }
        let u = &*(datos as *const USER_INFO_24);
        let correo = (u.usri24_internet_identity.as_bool() && !u.usri24_internet_principal_name.is_null())
            .then(|| u.usri24_internet_principal_name.to_string().unwrap_or_default())
            .filter(|c| !c.is_empty());
        NetApiBufferFree(Some(datos.cast()));
        correo
    }
}

/// Las sesiones con alguien dentro. `correos` guarda los ya consultados.
pub fn listar(correos: &mut std::collections::HashMap<String, Option<String>>) -> Vec<Sesion> {
    let mut sesiones = Vec::new();
    unsafe {
        let mut lista = std::ptr::null_mut();
        let mut cuantas = 0;
        if WTSEnumerateSessionsW(None, 0, 1, &mut lista, &mut cuantas).is_err() {
            return sesiones;
        }
        for s in std::slice::from_raw_parts(lista, cuantas as usize) {
            let usuario = dato(s.SessionId, WTSUserName);
            if usuario.is_empty() {
                continue;
            }
            let correo = correos.entry(usuario.clone()).or_insert_with(|| correo(&usuario)).clone();
            sesiones.push(Sesion {
                id: s.SessionId,
                dominio: dato(s.SessionId, WTSDomainName),
                correo,
                usuario,
                desconectada: s.State == WTSDisconnected,
            });
        }
        WTSFreeMemory(lista.cast());
    }
    sesiones
}

/// La sesión en la que corre la app.
pub fn propia() -> u32 {
    let mut id = 0;
    unsafe {
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut id);
    }
    id
}

pub fn desconectar(id: u32) -> Result<()> {
    unsafe { WTSDisconnectSession(None, id, false) }
}

pub fn cerrar(id: u32) -> Result<()> {
    unsafe { WTSLogoffSession(None, id, false) }
}
