//! Todo lo que cambia algo en Windows pasa por acá. En las pruebas (`SUITE_DATOS`,
//! `SUITE_DISCRETO` o `SUITE_PRUEBA`) no se toca nada: se anota lo que se habría hecho y se
//! recuerda el valor, para que la app muestre lo mismo que mostraría de verdad.
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

static FALSOS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub fn en_prueba() -> bool {
    static PRUEBA: OnceLock<bool> = OnceLock::new();
    *PRUEBA.get_or_init(|| ["SUITE_DATOS", "SUITE_DISCRETO", "SUITE_PRUEBA"].iter().any(|v| std::env::var_os(v).is_some()))
}

pub fn carpeta() -> PathBuf {
    std::env::var_os("SUITE_DATOS")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("SuiteRust")))
        .unwrap_or_else(std::env::temp_dir)
        .join("Configuracion")
}

fn anotar(linea: &str) {
    let d = carpeta();
    let _ = std::fs::create_dir_all(&d);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("cambios.txt")) {
        let _ = writeln!(f, "{linea}");
    }
}

/// El valor que se "puso" en una prueba, si lo hubo.
pub fn falso(clave: &str) -> Option<String> {
    FALSOS.lock().ok()?.as_ref()?.get(clave).cloned()
}

/// Aplica un cambio con `f`; en las pruebas solo lo anota y recuerda `valor` para esa clave.
pub fn aplicar(clave: &str, valor: impl ToString, f: impl FnOnce() -> bool) -> bool {
    if !en_prueba() {
        return f();
    }
    let valor = valor.to_string();
    anotar(&format!("{clave} = {valor}"));
    if let Ok(mut m) = FALSOS.lock() {
        m.get_or_insert_default().insert(clave.to_string(), valor);
    }
    true
}

/// Un texto de Windows (UTF-16 con un cero al final).
pub fn de_ancho(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

// ---------- registro ----------

#[derive(Clone, Copy, PartialEq)]
pub enum Raiz {
    Usuario,
    Equipo,
}

impl Raiz {
    pub fn hkey(self) -> HKEY {
        match self {
            Raiz::Usuario => HKEY_CURRENT_USER,
            Raiz::Equipo => HKEY_LOCAL_MACHINE,
        }
    }

    fn nombre(self) -> &'static str {
        match self {
            Raiz::Usuario => "HKCU",
            Raiz::Equipo => "HKLM",
        }
    }
}

fn clave(r: Raiz, ruta: &str, nombre: &str) -> String {
    format!(r"reg:{}\{ruta}\{nombre}", r.nombre())
}

fn leer(r: Raiz, ruta: &str, nombre: &str, tipos: REG_ROUTINE_FLAGS) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
    let (ruta, nombre) = (HSTRING::from(ruta), HSTRING::from(nombre));
    unsafe {
        let mut largo = 0u32;
        let mut tipo = REG_VALUE_TYPE::default();
        if RegGetValueW(r.hkey(), &ruta, &nombre, tipos, Some(&mut tipo), None, Some(&mut largo)) != ERROR_SUCCESS {
            return None;
        }
        let mut d = vec![0u8; largo as usize + 2];
        if RegGetValueW(r.hkey(), &ruta, &nombre, tipos, Some(&mut tipo), Some(d.as_mut_ptr().cast()), Some(&mut largo)) != ERROR_SUCCESS {
            return None;
        }
        d.truncate(largo as usize);
        Some((tipo, d))
    }
}

pub fn leer_u32(r: Raiz, ruta: &str, nombre: &str) -> Option<u32> {
    if let Some(v) = falso(&clave(r, ruta, nombre)) {
        return v.parse().ok();
    }
    let (_, d) = leer(r, ruta, nombre, RRF_RT_REG_DWORD)?;
    Some(u32::from_le_bytes(d.get(..4)?.try_into().ok()?))
}

pub fn leer_texto(r: Raiz, ruta: &str, nombre: &str) -> Option<String> {
    if let Some(v) = falso(&clave(r, ruta, nombre)) {
        return Some(v);
    }
    let (_, d) = leer(r, ruta, nombre, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ)?;
    let w: Vec<u16> = d.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
    Some(String::from_utf16_lossy(&w).trim_end_matches('\0').to_string())
}

pub fn leer_bytes(r: Raiz, ruta: &str, nombre: &str) -> Option<Vec<u8>> {
    if let Some(v) = falso(&clave(r, ruta, nombre)) {
        return Some(v.split(',').filter_map(|x| x.parse().ok()).collect());
    }
    Some(leer(r, ruta, nombre, RRF_RT_REG_BINARY)?.1)
}

fn escribir(r: Raiz, ruta: &str, nombre: &str, tipo: REG_VALUE_TYPE, datos: &[u8]) -> bool {
    let (ruta, nombre) = (HSTRING::from(ruta), HSTRING::from(nombre));
    unsafe { RegSetKeyValueW(r.hkey(), &ruta, &nombre, tipo.0, Some(datos.as_ptr().cast()), datos.len() as u32) == ERROR_SUCCESS }
}

pub fn poner_u32(r: Raiz, ruta: &str, nombre: &str, v: u32) -> bool {
    aplicar(&clave(r, ruta, nombre), v, || {
        if r == Raiz::Equipo {
            elevado(&["--registro", ruta, nombre, "dword", &v.to_string()])
        } else {
            escribir(r, ruta, nombre, REG_DWORD, &v.to_le_bytes())
        }
    })
}

pub fn poner_texto(r: Raiz, ruta: &str, nombre: &str, v: &str) -> bool {
    aplicar(&clave(r, ruta, nombre), v, || {
        if r == Raiz::Equipo {
            elevado(&["--registro", ruta, nombre, "sz", v])
        } else {
            let w: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            escribir(r, ruta, nombre, REG_SZ, &w)
        }
    })
}

pub fn poner_bytes(r: Raiz, ruta: &str, nombre: &str, v: &[u8]) -> bool {
    let texto = v.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    aplicar(&clave(r, ruta, nombre), texto.clone(), || {
        if r == Raiz::Equipo { elevado(&["--registro", ruta, nombre, "bin", &texto]) } else { escribir(r, ruta, nombre, REG_BINARY, v) }
    })
}

pub fn borrar_valor(r: Raiz, ruta: &str, nombre: &str) -> bool {
    aplicar(&clave(r, ruta, nombre), "(borrado)", || {
        let (ruta, nombre) = (HSTRING::from(ruta), HSTRING::from(nombre));
        unsafe { RegDeleteKeyValueW(r.hkey(), &ruta, &nombre) == ERROR_SUCCESS }
    })
}

fn abrir(r: Raiz, ruta: &str) -> Option<HKEY> {
    let mut k = HKEY::default();
    unsafe { (RegOpenKeyExW(r.hkey(), &HSTRING::from(ruta), None, KEY_READ, &mut k) == ERROR_SUCCESS).then_some(k) }
}

pub fn subclaves(r: Raiz, ruta: &str) -> Vec<String> {
    let Some(k) = abrir(r, ruta) else { return Vec::new() };
    let mut salida = Vec::new();
    for i in 0.. {
        let mut nombre = [0u16; 512];
        let mut n = nombre.len() as u32;
        if unsafe { RegEnumKeyExW(k, i, Some(PWSTR(nombre.as_mut_ptr())), &mut n, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        salida.push(String::from_utf16_lossy(&nombre[..n as usize]));
    }
    unsafe {
        let _ = RegCloseKey(k);
    }
    salida
}

/// Los nombres de los valores de una clave.
pub fn nombres(r: Raiz, ruta: &str) -> Vec<String> {
    let Some(k) = abrir(r, ruta) else { return Vec::new() };
    let mut salida = Vec::new();
    for i in 0.. {
        let mut nombre = vec![0u16; 16384];
        let mut n = nombre.len() as u32;
        if unsafe { RegEnumValueW(k, i, Some(PWSTR(nombre.as_mut_ptr())), &mut n, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        salida.push(String::from_utf16_lossy(&nombre[..n as usize]));
    }
    unsafe {
        let _ = RegCloseKey(k);
    }
    salida
}

// ---------- avisos a Windows y programas ----------

/// Avisa a todas las ventanas que cambió un ajuste (`WM_SETTINGCHANGE`).
pub fn avisar(que: &str) {
    if en_prueba() {
        return;
    }
    let que: Vec<u16> = que.encode_utf16().chain([0]).collect();
    unsafe {
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(que.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    }
}

/// Lee un ajuste de `SystemParametersInfo` en `destino`.
pub fn spi_leer<T>(accion: SYSTEM_PARAMETERS_INFO_ACTION, ui: u32, destino: &mut T) -> bool {
    unsafe { SystemParametersInfoW(accion, ui, Some(std::ptr::from_mut(destino).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok() }
}

/// Un número de `SystemParametersInfo`, con lo que se haya puesto en una prueba.
pub fn spi_numero(accion: SYSTEM_PARAMETERS_INFO_ACTION) -> u32 {
    if let Some(v) = falso(&format!("spi:{}", accion.0)) {
        return v.parse().unwrap_or(0);
    }
    let mut v = 0u32;
    spi_leer(accion, 0, &mut v);
    v
}

/// En las pruebas un ajuste se recuerda con el número de la acción que lo lee, que es la
/// anterior a la que lo escribe.
fn clave_spi(escribe: SYSTEM_PARAMETERS_INFO_ACTION) -> String {
    format!("spi:{}", escribe.0 - 1)
}

/// Lo que se "puso" en una prueba, buscado por la acción que lee.
pub fn spi_falso(lee: SYSTEM_PARAMETERS_INFO_ACTION) -> Option<String> {
    falso(&format!("spi:{}", lee.0))
}

/// Pone un ajuste de `SystemParametersInfo`. Según la acción el valor viaja en `ui`
/// (un número) o en `puntero` (un número hecho puntero).
pub fn spi_poner(accion: SYSTEM_PARAMETERS_INFO_ACTION, ui: u32, puntero: usize, valor: u32) -> bool {
    aplicar(&clave_spi(accion), valor, || unsafe {
        SystemParametersInfoW(accion, ui, Some(puntero as *mut c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok()
    })
}

/// Pone un ajuste que se pasa como puntero a una estructura o a un número.
pub fn spi_estructura<T>(accion: SYSTEM_PARAMETERS_INFO_ACTION, ui: u32, v: &mut T, valor: impl ToString) -> bool {
    let p = std::ptr::from_mut(v).cast::<c_void>();
    aplicar(&clave_spi(accion), valor, || unsafe { SystemParametersInfoW(accion, ui, Some(p), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() })
}

/// Corre un programa de consola sin mostrar la ventana y dice si salió bien.
pub fn consola(programa: &str, argumentos: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    aplicar(&format!("consola:{programa} {}", argumentos.join(" ")), 1, || {
        std::process::Command::new(programa).args(argumentos).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
    })
}

fn lanzar(verbo: PCWSTR, programa: &str, parametros: &str, esperar: bool) -> bool {
    let (programa, parametros) = (HSTRING::from(programa), HSTRING::from(parametros));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if esperar { SEE_MASK_NOCLOSEPROCESS } else { 0 },
        lpVerb: verbo,
        lpFile: PCWSTR(programa.as_ptr()),
        lpParameters: PCWSTR(parametros.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() {
            return false;
        }
        if esperar && !info.hProcess.is_invalid() {
            use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
            WaitForSingleObject(info.hProcess, 30_000);
            let mut codigo = 1;
            let _ = GetExitCodeProcess(info.hProcess, &mut codigo);
            let _ = windows::Win32::Foundation::CloseHandle(info.hProcess);
            return codigo == 0;
        }
    }
    true
}

/// Abre un programa, un archivo o una dirección (`ms-settings:`, `.msc`, `.cpl`).
pub fn abrir_programa(programa: &str, parametros: &str) -> bool {
    aplicar(&format!("abrir:{programa} {parametros}"), 1, || lanzar(w!("open"), programa, parametros, false))
}

/// Ejecuta como administrador (Windows pide permiso) y espera.
pub fn como_admin(programa: &str, parametros: &str) -> bool {
    aplicar(&format!("admin:{programa} {parametros}"), 1, || lanzar(w!("runas"), programa, parametros, true))
}

fn comillas(a: &str) -> String {
    format!("\"{}\"", a.replace('"', "\\\""))
}

/// Vuelve a abrir esta app como administrador para hacer una sola cosa.
fn elevado(argumentos: &[&str]) -> bool {
    let Ok(yo) = std::env::current_exe() else { return false };
    let p = argumentos.iter().map(|a| comillas(a)).collect::<Vec<_>>().join(" ");
    lanzar(w!("runas"), &yo.to_string_lossy(), &p, true)
}

/// Las únicas claves de HKLM que la copia con permisos acepta escribir: las que usan
/// las páginas. Así no sirve para escribir cualquier cosa como administrador.
fn permitida(ruta: &str, nombre: &str, tipo: &str, valor: &str) -> bool {
    const UPDATE: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
    const NUMEROS: [(&str, &str); 12] = [
        (r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities"),
        (r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry"),
        (r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "AllowDevelopmentWithoutDevLicense"),
        (r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled"),
        (r"SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo", "Enabled"),
        (UPDATE, "IsContinuousInnovationOptedIn"),
        (UPDATE, "AllowMUUpdateService"),
        (UPDATE, "RestartNotificationsAllowed2"),
        (UPDATE, "AllowAutoWindowsUpdateDownloadOverMeteredNetwork"),
        (UPDATE, "IsExpedited"),
        (UPDATE, "ActiveHoursStart"),
        (UPDATE, "ActiveHoursEnd"),
    ];
    const PERMISOS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\";
    const ARRANQUE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";
    match tipo {
        "dword" => NUMEROS.iter().any(|(r, n)| *r == ruta && *n == nombre),
        "sz" if ruta == r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer" => nombre == "AicEnabled" && ["Anywhere", "Recommendations", "PreferStore", "StoreOnly"].contains(&valor),
        "sz" => nombre == "Value" && ["Allow", "Deny"].contains(&valor) && ruta.strip_prefix(PERMISOS).is_some_and(|c| !c.is_empty() && !c.contains('\\')),
        "bin" => ruta.strip_prefix(ARRANQUE).is_some_and(|l| ["Run", "Run32", "StartupFolder"].contains(&l)) && valor.split(',').count() == 12,
        _ => false,
    }
}

/// Lo que hace la copia con permisos: `--registro ruta nombre tipo valor` (siempre en HKLM).
pub fn como_copia_elevada(a: &[String]) -> Option<i32> {
    let ["--registro", ruta, nombre, tipo, valor] = a.iter().map(String::as_str).collect::<Vec<_>>()[..] else { return None };
    if !permitida(ruta, nombre, tipo, valor) {
        return Some(2);
    }
    let bien = match tipo {
        "dword" => valor.parse::<u32>().is_ok_and(|v| escribir(Raiz::Equipo, ruta, nombre, REG_DWORD, &v.to_le_bytes())),
        "bin" => {
            let b: Vec<u8> = valor.split(',').filter_map(|x| x.parse().ok()).collect();
            escribir(Raiz::Equipo, ruta, nombre, REG_BINARY, &b)
        }
        _ => {
            let w: Vec<u8> = valor.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            escribir(Raiz::Equipo, ruta, nombre, REG_SZ, &w)
        }
    };
    Some(i32::from(!bien))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_las_pruebas_solo_se_recuerda() {
        // SAFETY: es la única prueba que toca el ambiente, antes de leerlo.
        unsafe { std::env::set_var("SUITE_PRUEBA", "1") };
        unsafe { std::env::set_var("SUITE_DATOS", std::env::temp_dir().join("suite-config-pruebas")) };
        assert!(en_prueba());
        assert!(poner_u32(Raiz::Usuario, r"Software\NoExiste", "Valor", 7));
        assert_eq!(leer_u32(Raiz::Usuario, r"Software\NoExiste", "Valor"), Some(7));
        assert_eq!(leer(Raiz::Usuario, r"Software\NoExiste", "Valor", RRF_RT_REG_DWORD), None);
        assert!(poner_bytes(Raiz::Usuario, r"Software\NoExiste", "B", &[2, 0, 255]));
        assert_eq!(leer_bytes(Raiz::Usuario, r"Software\NoExiste", "B"), Some(vec![2, 0, 255]));
    }

    #[test]
    fn el_registro_se_escribe_de_verdad() {
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW};
        // Una clave propia, que se borra al final: no es ningún ajuste de Windows.
        const CLAVE: &str = r"Software\SuiteRustPruebas";
        let texto: Vec<u8> = "año".encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        assert!(escribir(Raiz::Usuario, CLAVE, "N", REG_DWORD, &7u32.to_le_bytes()));
        assert!(escribir(Raiz::Usuario, CLAVE, "T", REG_SZ, &texto));
        assert!(escribir(Raiz::Usuario, CLAVE, "B", REG_BINARY, &[3, 0, 255]));
        let numero = leer(Raiz::Usuario, CLAVE, "N", RRF_RT_REG_DWORD).map(|v| v.1);
        let escrito = leer(Raiz::Usuario, CLAVE, "T", RRF_RT_REG_SZ).map(|v| v.1);
        let bytes = leer(Raiz::Usuario, CLAVE, "B", RRF_RT_REG_BINARY).map(|v| v.1);
        let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(CLAVE)) };
        assert_eq!(numero, Some(vec![7, 0, 0, 0]));
        assert_eq!(escrito, Some(texto));
        assert_eq!(bytes, Some(vec![3, 0, 255]));
    }

    #[test]
    fn argumentos_de_la_copia_elevada() {
        let a: Vec<String> = ["--otra"].map(String::from).to_vec();
        assert!(como_copia_elevada(&a).is_none());
        // Una clave que no es de ninguna página se rechaza sin escribir nada.
        let a: Vec<String> = ["--registro", r"SOFTWARE\NoExiste", "Run", "sz", "algo.exe"].map(String::from).to_vec();
        assert_eq!(como_copia_elevada(&a), Some(2));
    }

    #[test]
    fn la_copia_elevada_solo_escribe_lo_suyo() {
        const CONSENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
        const APROBADAS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
        assert!(permitida(r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", "dword", "1"));
        assert!(permitida(&format!(r"{CONSENT}\webcam"), "Value", "sz", "Deny"));
        assert!(permitida(&format!(r"{APROBADAS}\Run"), "Programa", "bin", "3,0,0,0,0,0,0,0,0,0,0,0"));
        assert!(!permitida(&format!(r"{CONSENT}\webcam\otra"), "Value", "sz", "Deny"));
        assert!(!permitida(&format!(r"{CONSENT}\webcam"), "Value", "sz", "algo"));
        assert!(!permitida(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", "Algo", "sz", "algo.exe"));
        assert!(!permitida(r"SYSTEM\CurrentControlSet\Control\FileSystem", "Otra", "dword", "1"));
    }
}
