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

/// Lo que se muestra arriba de la barra lateral. En las pruebas, datos de ejemplo.
pub fn resumen() -> (String, String) {
    if cambios::en_prueba() {
        return ("Usuario".into(), "Cuenta local".into());
    }
    let cuenta = usuario();
    let (completo, _) = datos(&cuenta);
    let nombre = if completo.is_empty() { cuenta } else { completo };
    (nombre, correo().unwrap_or_else(|| "Cuenta local".into()))
}

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "cuentas" => vec![original('\u{E716}', "Tu familia", "Control parental y tiempo de pantalla", "ms-settings:family-group")],
        "cuentas/informacion" => informacion(),
        "cuentas/sesion" => sesion(),
        "cuentas/correo" => vec![original('\u{E715}', "Cuentas de correo, calendario y contactos", "Agregar o quitar cuentas", "ms-settings:emailandaccounts")],
        "cuentas/otros" => otros(),
        "cuentas/copia" => vec![original('\u{E896}', "Copia de seguridad de Windows", "Carpetas, aplicaciones y preferencias en la nube", "ms-settings:backup")],
        "cuentas/trabajo" => vec![original('\u{E821}', "Conectar con el trabajo o la escuela", "", "ms-settings:workplace")],
        _ => Vec::new(),
    }
}

fn informacion() -> Vec<Fila> {
    let (nombre, correo_o_local) = resumen();
    let cuenta = if cambios::en_prueba() { "usuario".to_string() } else { usuario() };
    let admin = datos(&usuario()).1;
    let mut f = vec![valor('\u{E77B}', "Nombre", nombre), valor('\u{E77B}', "Usuario", cuenta), valor('\u{E716}', "Tipo de cuenta", tipo(admin)), valor('\u{E715}', "Cuenta", correo_o_local)];
    f.push(original('\u{E722}', "Cambiar la foto", "Elegir un archivo o sacarse una", "ms-settings:yourinfo"));
    f.push(boton('\u{E8D4}', "Administrar mi cuenta de Microsoft", "En el navegador", "Abrir", || {
        cambios::abrir_programa("https://account.microsoft.com/", "");
    }));
    f.push(boton('\u{E716}', "Cambiar el nombre o el tipo de cuenta", "La ventana de cuentas de usuario", "Abrir", || {
        cambios::abrir_programa("netplwiz.exe", "");
    }));
    f
}

fn sesion() -> Vec<Fila> {
    let pide = energia::leer(&SIN_SUBGRUPO, &CONTRASENA_AL_DESPERTAR, true).unwrap_or(1) != 0;
    vec![
        grupo("Formas de iniciar sesión"),
        original('\u{E8D7}', "Reconocimiento facial, huella, PIN o llave de seguridad", "Windows Hello", "ms-settings:signinoptions"),
        original('\u{E72E}', "Contraseña", "Cambiarla o quitarla", "ms-settings:signinoptions-password"),
        grupo("Más"),
        lista('\u{E708}', "Pedir que inicies sesión de nuevo", "Cuando el equipo despierta de la suspensión", textos(&["Nunca", "Al despertar"]), Some(usize::from(pide)), |i| {
            energia::poner(&SIN_SUBGRUPO, &CONTRASENA_AL_DESPERTAR, true, i as u32);
            energia::poner(&SIN_SUBGRUPO, &CONTRASENA_AL_DESPERTAR, false, i as u32);
        }),
        reg('\u{E702}', "Bloqueo dinámico", "Bloquear cuando el teléfono emparejado se aleja", WINLOGON, "EnableGoodbye", false),
        reg('\u{E72C}', "Volver a abrir las aplicaciones al iniciar sesión", "Las que estaban abiertas y se pueden reiniciar", WINLOGON, "RestartApps", false),
        boton('\u{E72E}', "Bloquear el equipo", "También con Windows+L", "Bloquear", || {
            cambios::aplicar("bloquear", 1, || unsafe { LockWorkStation().is_ok() });
        }),
    ]
}

/// (usuario, nombre completo, administrador) de las cuentas activas del equipo.
fn cuentas_locales() -> Vec<(String, String, bool)> {
    let mut p: *mut u8 = std::ptr::null_mut();
    let (mut leidas, mut total) = (0u32, 0u32);
    let mut v = Vec::new();
    unsafe {
        if NetUserEnum(PCWSTR::null(), 0, FILTER_NORMAL_ACCOUNT, &mut p, u32::MAX, &mut leidas, &mut total, None) != 0 || p.is_null() {
            return v;
        }
        let todos = std::slice::from_raw_parts(p.cast::<USER_INFO_0>(), leidas as usize);
        for u in todos {
            let nombre = u.usri0_name.to_string().unwrap_or_default();
            let c = HSTRING::from(nombre.as_str());
            let mut q: *mut u8 = std::ptr::null_mut();
            if NetUserGetInfo(PCWSTR::null(), &c, 1, &mut q) == 0 && !q.is_null() {
                let i = &*q.cast::<USER_INFO_1>();
                if i.usri1_flags.0 & UF_ACCOUNTDISABLE.0 == 0 {
                    v.push((nombre.clone(), datos(&nombre).0, i.usri1_priv == USER_PRIV_ADMIN));
                }
                NetApiBufferFree(Some(q.cast()));
            }
        }
        NetApiBufferFree(Some(p.cast()));
    }
    v
}

fn otros() -> Vec<Fila> {
    let yo = usuario();
    let mut f = vec![grupo("Cuentas de este equipo")];
    if cambios::en_prueba() {
        f.push(valor('\u{E77B}', "Usuario (vos)", "Administrador"));
    } else {
        for (cuenta, completo, admin) in cuentas_locales() {
            let nombre = if completo.is_empty() { cuenta.clone() } else { completo };
            let nombre = if cuenta.eq_ignore_ascii_case(&yo) { format!("{nombre} (vos)") } else { nombre };
            f.push(valor('\u{E77B}', nombre, tipo(admin)));
        }
    }
    f.push(original('\u{E710}', "Agregar un usuario", "Con cuenta de Microsoft o local", "ms-settings:otherusers"));
    f.push(boton('\u{E716}', "Administrar las cuentas", "Contraseñas, tipo y grupos", "Abrir", || {
        cambios::abrir_programa("netplwiz.exe", "");
    }));
    f.push(boton('\u{E716}', "Usuarios y grupos locales", "Solo en las ediciones Pro", "Abrir", || {
        cambios::abrir_programa("lusrmgr.msc", "");
    }));
    f
}
