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

fn fecha_y_hora() -> Vec<Fila> {
    let t = ahora();
    let zonas = zonas();
    let actual = zona_actual();
    let elegida = zonas.iter().position(|z| z.0 == actual);
    let claves: Vec<String> = zonas.iter().map(|z| z.0.clone()).collect();
    let tipo = cambios::leer_texto(Raiz::Equipo, r"SYSTEM\CurrentControlSet\Services\W32Time\Parameters", "Type").unwrap_or_default();
    let automatica = cambios::falso("hora:automatica").map_or(tipo != "NoSync", |v| v == "true");
    vec![
        valor('\u{E823}', fecha_con(&t, None), hora_con(&t, "HH:mm")),
        interruptor('\u{E895}', "Establecer la hora automáticamente", "Con un servidor de hora (pide permiso)", automatica, |si| {
            let tipo = if si { "NTP" } else { "NoSync" };
            cambios::aplicar("hora:automatica", si, || {
                cambios::como_admin("cmd.exe", &format!(r#"/c reg add HKLM\SYSTEM\CurrentControlSet\Services\W32Time\Parameters /v Type /t REG_SZ /d {tipo} /f && w32tm /config /update"#))
            });
        }),
        boton('\u{E72C}', "Sincronizar el reloj ahora", "Pide permiso de administrador", "Sincronizar", || {
            cambios::como_admin("cmd.exe", "/c net start w32time & w32tm /resync");
        }),
        lista('\u{E774}', "Zona horaria", "", zonas.iter().map(|z| z.1.clone()).collect(), elegida, move |i| {
            let clave = claves[i].clone();
            cambios::aplicar("zona_horaria", clave.clone(), || cambios::consola("tzutil.exe", &["/s", &clave]));
        }),
        original('\u{E81D}', "Establecer la zona horaria automáticamente", "Usa la ubicación", "ms-settings:dateandtime"),
        boton('\u{E787}', "Cambiar la fecha y la hora a mano", "Con la hora automática apagada", "Cambiar", || {
            cambios::abrir_programa("control.exe", "timedate.cpl");
        }),
        grupo("En la barra de tareas"),
        reg_avisa('\u{E823}', "Mostrar la fecha y la hora", "", AVANZADO, "ShowSystrayDateTimeValueName", true, "TraySettings"),
        reg_avisa('\u{E916}', "Mostrar los segundos", "", AVANZADO, "ShowSecondsInSystemClock", false, "TraySettings"),
        boton('\u{E917}', "Relojes adicionales", "Ver la hora de otras ciudades", "Abrir", || {
            cambios::abrir_programa("control.exe", "timedate.cpl,,1");
        }),
    ]
}

// ---------- idioma y región ----------

fn idiomas() -> Vec<String> {
    let (mut cuantos, mut n) = (0u32, 0u32);
    unsafe {
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut cuantos, None, &mut n);
        let mut t = vec![0u16; n as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut cuantos, Some(PWSTR(t.as_mut_ptr())), &mut n).is_err() {
            return Vec::new();
        }
        t.split(|&c| c == 0)
            .filter(|p| !p.is_empty())
            .map(|p| {
                let codigo = HSTRING::from_wide(p);
                let mut s = [0u16; 128];
                GetLocaleInfoEx(&codigo, LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut s));
                de_ancho(&s)
            })
            .collect()
    }
}

thread_local! {
    static PAISES: RefCell<Vec<(i32, String)>> = const { RefCell::new(Vec::new()) };
}

fn nombre_de_pais(id: i32) -> String {
    let mut s = [0u16; 128];
    unsafe { GetGeoInfoW(id, GEO_FRIENDLYNAME, Some(&mut s), 0) };
    de_ancho(&s)
}

unsafe extern "system" fn juntar_pais(id: i32) -> BOOL {
    PAISES.with_borrow_mut(|p| p.push((id, nombre_de_pais(id))));
    true.into()
}

fn paises() -> Vec<(i32, String)> {
    PAISES.with_borrow_mut(Vec::clear);
    unsafe {
        let _ = EnumSystemGeoID(GEOCLASS_NATION.0 as u32, 0, Some(juntar_pais));
    }
    let mut v = PAISES.with_borrow_mut(std::mem::take);
    v.sort_by_key(|p| p.1.to_lowercase());
    v
}

fn pais_actual() -> i32 {
    cambios::falso("pais").and_then(|v| v.parse().ok()).unwrap_or_else(|| unsafe { GetUserGeoID(GEOCLASS_NATION) })
}

/// Guarda un formato de la región (`SetLocaleInfoW`).
fn poner_formato(tipo: u32, nombre: &str, valor: &str) {
    cambios::aplicar(&format!("formato:{nombre}"), valor, || unsafe { SetLocaleInfoW(LOCALE_USER_DEFAULT, tipo, &HSTRING::from(valor)).is_ok() });
    cambios::avisar("intl");
}

fn formato(tipo: u32, nombre: &'static str) -> String {
    cambios::falso(&format!("formato:{nombre}")).unwrap_or_else(|| {
        let mut s = [0u16; 128];
        unsafe { GetLocaleInfoEx(PCWSTR::null(), tipo, Some(&mut s)) };
        de_ancho(&s)
    })
}

fn fila_de_formato(icono: char, titulo: &str, tipo: u32, nombre: &'static str, opciones: &'static [&'static str], muestra: impl Fn(&str) -> String) -> Fila {
    let actual = formato(tipo, nombre);
    let mut todas: Vec<String> = opciones.iter().map(|s| s.to_string()).collect();
    if !todas.contains(&actual) {
        todas.insert(0, actual.clone());
    }
    let ejemplos = todas.iter().map(|f| muestra(f)).collect();
    let elegida = todas.iter().position(|f| *f == actual);
    lista(icono, titulo, "", ejemplos, elegida, move |i| poner_formato(tipo, nombre, &todas[i]))
}

fn idioma() -> Vec<Fila> {
    // Un ejemplo que se reconozca: lunes 5 de enero.
    let ejemplo = SYSTEMTIME { wYear: 2026, wMonth: 1, wDay: 5, wDayOfWeek: 1, wHour: 14, wMinute: 7, wSecond: 9, wMilliseconds: 0 };
    let paises = paises();
    let actual = pais_actual();
    let elegido = paises.iter().position(|p| p.0 == actual);
    let ids: Vec<i32> = paises.iter().map(|p| p.0).collect();
    let primer = cambios::leer_texto(Raiz::Usuario, INTERNACIONAL, "iFirstDayOfWeek").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let primer = cambios::falso("formato:primer_dia").and_then(|v| v.parse().ok()).unwrap_or(primer);
    let mut f = vec![grupo("Idiomas instalados")];
    f.extend(idiomas().into_iter().map(|i| valor('\u{E775}', i, "")));
    f.push(original('\u{E710}', "Agregar un idioma o cambiar el de Windows", "", "ms-settings:regionlanguage"));
    f.push(grupo("Región"));
    f.push(lista('\u{E774}', "País o región", "Las aplicaciones lo usan para mostrar contenido local", paises.into_iter().map(|p| p.1).collect(), elegido, move |i| {
        let id = ids[i];
        cambios::aplicar("pais", id, || unsafe { SetUserGeoID(id).is_ok() });
    }));
    f.push(grupo("Formatos"));
    f.push(fila_de_formato('\u{E787}', "Fecha corta", LOCALE_SSHORTDATE, "fecha_corta", &["d/M/yyyy", "dd/MM/yyyy", "dd/MM/yy", "yyyy-MM-dd", "M/d/yyyy", "dd.MM.yyyy"], move |x| fecha_con(&ejemplo, Some(x))));
    f.push(fila_de_formato('\u{E787}', "Fecha larga", LOCALE_SLONGDATE, "fecha_larga", &["dddd, d 'de' MMMM 'de' yyyy", "d 'de' MMMM 'de' yyyy", "dddd, MMMM d, yyyy", "d MMMM yyyy"], move |x| fecha_con(&ejemplo, Some(x))));
    f.push(fila_de_formato('\u{E823}', "Hora corta", LOCALE_SSHORTTIME, "hora_corta", &["H:mm", "HH:mm", "h:mm tt", "hh:mm tt"], move |x| hora_con(&ejemplo, x)));
    f.push(fila_de_formato('\u{E823}', "Hora larga", LOCALE_STIMEFORMAT, "hora_larga", &["H:mm:ss", "HH:mm:ss", "h:mm:ss tt", "hh:mm:ss tt"], move |x| hora_con(&ejemplo, x)));
    f.push(lista('\u{E787}', "Primer día de la semana", "", textos(&["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"]), Some(primer), |i| {
        poner_formato(LOCALE_IFIRSTDAYOFWEEK, "primer_dia", &i.to_string());
    }));
    f.push(boton('\u{E713}', "Más formatos", "Números, moneda y configuración regional", "Abrir", || {
        cambios::abrir_programa("control.exe", "intl.cpl");
    }));
    f
}

// ---------- escritura y voz ----------

fn escritura() -> Vec<Fila> {
    vec![
        grupo("Teclado táctil y físico"),
        reg('\u{E8E3}', "Autocorregir las palabras mal escritas", "", TECLADO, "EnableAutocorrection", true),
        reg('\u{E73E}', "Resaltar las palabras mal escritas", "", TECLADO, "EnableSpellchecking", true),
        reg('\u{E765}', "Mostrar sugerencias de texto al escribir", "En el teclado táctil", TECLADO, "EnableTextPrediction", true),
        reg('\u{E765}', "Sugerencias de texto en el teclado físico", "", ENTRADA, "EnableHwkbTextPrediction", false),
        reg('\u{E8E3}', "Sugerencias de texto en varios idiomas", "Según los idiomas instalados", ENTRADA, "MultilingualEnabled", false),
        reg('\u{E8E3}', "Agregar un espacio después de elegir una sugerencia", "", TECLADO, "EnablePredictionSpaceInsertion", true),
        reg('\u{E8E3}', "Punto y espacio al tocar dos veces la barra", "", TECLADO, "EnableDoubleTapSpace", true),
        reg('\u{E720}', "Tecla de dictado en el teclado táctil", "", ENTRADA, "IsVoiceTypingKeyEnabled", true),
        original('\u{E713}', "Más opciones de escritura", "Diccionario y atajos", "ms-settings:typing"),
    ]
}

fn voz() -> Vec<Fila> {
    const VOCES: &str = r"SOFTWARE\Microsoft\Speech_OneCore\Voices\Tokens";
    let mut f = vec![original('\u{E775}', "Idioma de voz", "Para hablar con Windows y para que te hable", "ms-settings:speech"), grupo("Voces instaladas")];
    for t in cambios::subclaves(Raiz::Equipo, VOCES) {
        let nombre = cambios::leer_texto(Raiz::Equipo, &format!(r"{VOCES}\{t}"), "").unwrap_or(t);
        f.push(valor('\u{E720}', nombre, ""));
    }
    f.push(original('\u{E720}', "Micrófono", "Configurarlo para hablar con Windows", "ms-settings:speech"));
    f
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn zonas_en_orden() {
        assert_eq!(diferencia("(UTC-03:00) Buenos Aires"), -180);
        assert_eq!(diferencia("(UTC+05:30) Chennai"), 330);
        assert_eq!(diferencia("(UTC) Hora universal"), 0);
        assert!(fecha_de_unix(0).contains("19"));
    }
}
