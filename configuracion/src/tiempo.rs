//! Hora e idioma: fecha y zona horaria, región y formatos, escritura y voz.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use std::cell::RefCell;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, GetDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTime};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

const INTERNACIONAL: &str = r"Control Panel\International";
const TECLADO: &str = r"Software\Microsoft\TabletTip\1.7";
const ENTRADA: &str = r"Software\Microsoft\Input\Settings";
const ZONAS: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones";
const AVANZADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

/// La fecha de `t` con un formato, o la larga de la región.
fn fecha_con(t: &SYSTEMTIME, formato: Option<&str>) -> String {
    let mut s = [0u16; 128];
    let f = formato.map(HSTRING::from);
    let n = unsafe {
        match &f {
            Some(f) => GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(t), f, Some(&mut s), PCWSTR::null()),
            None => GetDateFormatEx(PCWSTR::null(), DATE_LONGDATE, Some(t), PCWSTR::null(), Some(&mut s), PCWSTR::null()),
        }
    };
    if n > 0 { de_ancho(&s) } else { String::new() }
}

fn hora_con(t: &SYSTEMTIME, formato: &str) -> String {
    let mut s = [0u16; 128];
    let f = HSTRING::from(formato);
    let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_FORMAT_FLAGS(0), Some(t), &f, Some(&mut s)) };
    if n > 0 { de_ancho(&s) } else { String::new() }
}

/// La fecha local de un momento en segundos desde 1970.
pub fn fecha_de_unix(s: i64) -> String {
    let ticks = (s + 11_644_473_600) as u64 * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
    }
    fecha_con(&local, None)
}

fn ahora() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "hora" => {
            let t = ahora();
            vec![valor('\u{E823}', fecha_con(&t, None), hora_con(&t, "HH:mm"))]
        }
        "hora/fecha" => fecha_y_hora(),
        "hora/idioma" => idioma(),
        "hora/escritura" => escritura(),
        "hora/voz" => voz(),
        _ => Vec::new(),
    }
}

// ---------- fecha y hora ----------

/// (clave, nombre, diferencia con UTC en minutos) de cada zona horaria, de oeste a este.
fn zonas() -> Vec<(String, String)> {
    let mut v: Vec<(String, String, i32)> = cambios::subclaves(Raiz::Equipo, ZONAS)
        .into_iter()
        .map(|clave| {
            let ruta = format!(r"{ZONAS}\{clave}");
            let nombre = cambios::leer_texto(Raiz::Equipo, &ruta, "Display").unwrap_or_else(|| clave.clone());
            let diferencia = diferencia(&nombre);
            (clave, nombre, diferencia)
        })
        .collect();
    v.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
    v.into_iter().map(|z| (z.0, z.1)).collect()
}

/// Los minutos de "(UTC-03:00) …".
pub fn diferencia(nombre: &str) -> i32 {
    let Some(resto) = nombre.split("UTC").nth(1) else { return 0 };
    let signo = match resto.chars().next() {
        Some('+') => 1,
        Some('-') => -1,
        _ => return 0,
    };
    let horas: i32 = resto.get(1..3).and_then(|h| h.parse().ok()).unwrap_or(0);
    let minutos: i32 = resto.get(4..6).and_then(|m| m.parse().ok()).unwrap_or(0);
    signo * (horas * 60 + minutos)
}

fn zona_actual() -> String {
    if let Some(z) = cambios::falso("zona_horaria") {
        return z;
    }
    let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
    unsafe { GetDynamicTimeZoneInformation(&mut z) };
    de_ancho(&z.TimeZoneKeyName)
}
