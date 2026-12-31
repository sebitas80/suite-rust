//! La sección Sistema.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::{audio, energia, pantalla};
use kit::shell;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const CV: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const AVANZADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const NOTIFICACIONES: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const ALMACEN: &str = r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy";

fn equipo(ruta: &str, nombre: &str) -> String {
    cambios::leer_texto(Raiz::Equipo, ruta, nombre).unwrap_or_default().trim().to_string()
}

pub fn nombre_del_equipo() -> String {
    let mut n = [0u16; 256];
    let mut largo = n.len() as u32;
    unsafe {
        let _ = GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(n.as_mut_ptr())), &mut largo);
    }
    String::from_utf16_lossy(&n[..largo as usize])
}

fn compilacion() -> (u32, u32) {
    let b = equipo(CV, "CurrentBuild").parse().unwrap_or(0);
    (b, cambios::leer_u32(Raiz::Equipo, CV, "UBR").unwrap_or(0))
}

/// "Windows 11 Pro": el registro sigue diciendo 10 en Windows 11.
pub fn edicion() -> String {
    let n = equipo(CV, "ProductName");
    if compilacion().0 >= 22000 { n.replace("Windows 10", "Windows 11") } else { n }
}

fn modelo() -> String {
    let ruta = r"SYSTEM\CurrentControlSet\Control\SystemInformation";
    let m = format!("{} {}", equipo(ruta, "SystemManufacturer"), equipo(ruta, "SystemProductName"));
    m.replace("System manufacturer System Product Name", "PC de escritorio").replace("To Be Filled By O.E.M.", "").trim().to_string()
}

fn procesador() -> String {
    equipo(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
}

fn memoria() -> String {
    let mut kb = 0u64;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        let _ = GetPhysicallyInstalledSystemMemory(&mut kb);
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    let gib = |b: u64| format!("{:.1} GB", b as f64 / f64::from(1 << 30)).replace('.', ",").replace(",0 GB", " GB");
    format!("{} ({} utilizable)", gib(kb * 1024), gib(m.ullTotalPhys))
}

/// Lo de arriba de la portada.
pub fn resumen() -> Vec<Fila> {
    vec![
        valor('\u{E7F8}', nombre_del_equipo(), modelo()),
        crate::filas::pagina('\u{E946}', edicion(), format!("{} · {}", procesador(), memoria()), "sistema/acercade"),
        crate::filas::pagina('\u{E895}', "Windows Update", "Buscar actualizaciones", "update"),
    ]
}

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "sistema" => vec![
            original('\u{E708}', "Concentración", "Sesiones de concentración y no molestar", "ms-settings:quiethours"),
            original('\u{E90F}', "Solucionar problemas", "Solucionadores recomendados y otros", "ms-settings:troubleshoot"),
            original('\u{E8AF}', "Proyectar en este equipo", "Permisos, PIN, detectabilidad", "ms-settings:project"),
            original('\u{E8AF}', "Escritorio remoto", "Conectarse a este equipo desde otro", "ms-settings:remotedesktop"),
        ],
        "sistema/pantalla" => pantalla::pagina(),
        "sistema/sonido" => audio::pagina(),
        "sistema/sonido/mezclador" => audio::mezclador(),
        "sistema/notificaciones" => notificaciones(),
        "sistema/energia" => energia::pagina(),
        "sistema/almacenamiento" => almacenamiento(),
        "sistema/compartir" => vec![
            reg_lista('\u{E72D}', "Uso compartido cercano", "Con quién se puede compartir", r"Software\Microsoft\Windows\CurrentVersion\CDP", "CdpSessionUserAuthzPolicy", 0, &[("Desactivado", 0), ("Solo mis dispositivos", 1), ("Todos los que estén cerca", 2)], "Policy"),
            original('\u{E8B7}', "Guardar los archivos recibidos en", "La carpeta de descargas, si no se cambia", "ms-settings:crossdevice"),
        ],
        "sistema/multitarea" => multitarea(),
        "sistema/programadores" => programadores(),
        "sistema/activacion" => vec![
            valor('\u{E73E}', "Edición", edicion()),
            valor('\u{E8D7}', "Id. del producto", equipo(CV, "ProductId")),
            original('\u{E73E}', "Estado de activación", "Ver y solucionar la activación", "ms-settings:activation"),
            boton('\u{E8D7}', "Cambiar la clave de producto", "Abre el asistente de Windows", "Cambiar", || {
                cambios::abrir_programa("slui.exe", "3");
            }),
        ],
        "sistema/recuperacion" => recuperacion(),
        "sistema/portapapeles" => portapapeles(),
        "sistema/acercade" => acerca_de(),
        _ => Vec::new(),
    }
}

/// De una clave de notificaciones de una app, un nombre que se entienda.
pub fn nombre_de_clave(clave: &str) -> String {
    let c = clave.split('!').next().unwrap_or(clave);
    let c = c.rsplit('\\').next().unwrap_or(c);
    let c = c.split('_').next().unwrap_or(c);
    let c = c.strip_suffix(".exe").unwrap_or(c);
    // Fuera los prefijos y los códigos de editor como "5319275A".
    let relleno = |p: &str| ["Microsoft", "Windows", "com", "org", "io", "gg", "net", "app"].contains(&p) || (p.len() >= 6 && p.chars().all(|c| c.is_ascii_hexdigit()));
    let partes: Vec<&str> = c.split('.').filter(|p| !relleno(p)).collect();
    if partes.is_empty() { c.to_string() } else { partes.join(" ") }
}

fn nombre_de_app(clave: &str) -> String {
    crate::apps::nombre_visible(clave).or_else(|| crate::apps::nombre_visible(&format!("{clave}!App"))).unwrap_or_else(|| nombre_de_clave(clave))
}

fn notificaciones() -> Vec<Fila> {
    let todas = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
    let mut f = vec![
        reg_avisa('\u{EA8F}', "Notificaciones", "Avisos de aplicaciones y otros remitentes", todas, "ToastEnabled", true, "Policy"),
        reg('\u{E767}', "Permitir que las notificaciones reproduzcan sonidos", "", NOTIFICACIONES, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND", true),
        reg('\u{E72E}', "Mostrar notificaciones en la pantalla de bloqueo", "", NOTIFICACIONES, "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK", true),
        reg('\u{E717}', "Mostrar recordatorios y llamadas en la pantalla de bloqueo", "", NOTIFICACIONES, "NOC_GLOBAL_SETTING_ALLOW_CRITICAL_TOASTS_ABOVE_LOCK", true),
        original('\u{E708}', "No molestar", "Reglas automáticas y prioridades", "ms-settings:notifications"),
        grupo("Notificaciones de cada aplicación"),
    ];
    let mut apps = cambios::subclaves(Raiz::Usuario, NOTIFICACIONES);
    apps.retain(|a| !a.starts_with("Windows.SystemToast"));
    let mut apps: Vec<(String, String)> = apps.into_iter().map(|a| (nombre_de_app(&a), a)).collect();
    apps.sort_by_key(|a| a.0.to_lowercase());
    for (nombre, a) in apps {
        let ruta = format!(r"{NOTIFICACIONES}\{a}");
        let si = cambios::leer_u32(Raiz::Usuario, &ruta, "Enabled").is_none_or(|v| v != 0);
        f.push(interruptor('\u{ECAA}', nombre, "", si, move |si| {
            cambios::poner_u32(Raiz::Usuario, &ruta, "Enabled", u32::from(si));
        }));
    }
    f
}

fn tamano(b: u64) -> String {
    let (v, u) = if b >= 1 << 40 { (b as f64 / (1u64 << 40) as f64, "TB") } else if b >= 1 << 30 { (b as f64 / f64::from(1 << 30), "GB") } else { (b as f64 / f64::from(1 << 20), "MB") };
    format!("{v:.1} {u}").replace('.', ",")
}

/// Cuánto ocupa una carpeta, sin meterse en enlaces y con un tope de archivos.
fn peso(carpeta: &std::path::Path, cupo: &mut u32) -> u64 {
    let Ok(lista) = std::fs::read_dir(carpeta) else { return 0 };
    let mut total = 0;
    for e in lista.flatten() {
        if *cupo == 0 {
            break;
        }
        *cupo -= 1;
        match e.file_type() {
            Ok(t) if t.is_dir() => total += peso(&e.path(), cupo),
            Ok(t) if t.is_file() => total += e.metadata().map_or(0, |m| m.len()),
            _ => {}
        }
    }
    total
}
