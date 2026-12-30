//! Lo que Windows abre al iniciar sesión: claves Run, carpetas de Inicio y tareas de las apps de la tienda.
use super::info::{ancha, pcwstr};
use super::paquetes;
use std::collections::HashMap;
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::Storage::FileSystem::SearchPathW;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR, PWSTR, Result, w};

/// De dónde se leen las entradas. Las pruebas usan claves y carpetas propias.
pub struct Lugares {
    /// (raíz, clave Run, clave de StartupApproved)
    pub run: Vec<(HKEY, String, String)>,
    /// (carpeta, raíz, clave de StartupApproved)
    pub carpetas: Vec<(PathBuf, HKEY, String)>,
    /// Clave de HKCU con las tareas de inicio de las apps de la tienda.
    pub tareas: Option<String>,
}

impl Lugares {
    pub fn del_sistema() -> Lugares {
        const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
        const APROBADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
        let inicio = r"Microsoft\Windows\Start Menu\Programs\Startup";
        let carpeta = |variable: &str| std::env::var_os(variable).map(|v| PathBuf::from(v).join(inicio));
        let mut carpetas = Vec::new();
        if let Some(c) = carpeta("APPDATA") {
            carpetas.push((c, HKEY_CURRENT_USER, format!(r"{APROBADO}\StartupFolder")));
        }
        if let Some(c) = carpeta("ProgramData") {
            carpetas.push((c, HKEY_LOCAL_MACHINE, format!(r"{APROBADO}\StartupFolder")));
        }
        Lugares {
            run: vec![
                (HKEY_CURRENT_USER, RUN.into(), format!(r"{APROBADO}\Run")),
                (HKEY_LOCAL_MACHINE, RUN.into(), format!(r"{APROBADO}\Run")),
                (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run".into(), format!(r"{APROBADO}\Run32")),
            ],
            carpetas,
            tareas: Some(r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Origen {
    /// Valor de una clave Run o acceso de una carpeta de Inicio: se habilita en StartupApproved.
    Aprobado { raiz: isize, clave: String, valor: String },
    /// Tarea de inicio de una app de la tienda (clave de HKCU con su "State").
    Tarea { clave: String },
}

pub struct Entrada {
    pub nombre: String,
    pub editor: String,
    pub ruta: Option<String>,
    /// Identificador de aplicación, para las de la tienda.
    pub aumid: Option<String>,
    pub habilitada: bool,
    pub origen: Origen,
}

fn abrir(raiz: HKEY, clave: &str) -> Option<HKEY> {
    let c = ancha(clave);
    let mut h = HKEY::default();
    let r = unsafe { RegOpenKeyExW(raiz, pcwstr(&c), None, KEY_READ | KEY_WOW64_64KEY, &mut h) };
    r.is_ok().then_some(h)
}

/// (nombre, tipo, datos) de cada valor de una clave.
fn valores(raiz: HKEY, clave: &str) -> Vec<(String, u32, Vec<u8>)> {
    let Some(h) = abrir(raiz, clave) else { return Vec::new() };
    let mut lista = Vec::new();
    let mut nombre = vec![0u16; 16384];
    let mut datos = vec![0u8; 32 * 1024];
    for i in 0.. {
        let (mut n, mut tipo, mut bytes) = (nombre.len() as u32, 0u32, datos.len() as u32);
        let r = unsafe { RegEnumValueW(h, i, Some(PWSTR(nombre.as_mut_ptr())), &mut n, None, Some(&mut tipo), Some(datos.as_mut_ptr()), Some(&mut bytes)) };
        if r.is_err() {
            break;
        }
        lista.push((String::from_utf16_lossy(&nombre[..n as usize]), tipo, datos[..bytes as usize].to_vec()));
    }
    unsafe {
        let _ = RegCloseKey(h);
    }
    lista
}

fn subclaves(raiz: HKEY, clave: &str) -> Vec<String> {
    let Some(h) = abrir(raiz, clave) else { return Vec::new() };
    let mut lista = Vec::new();
    let mut nombre = [0u16; 256];
    for i in 0.. {
        let mut n = nombre.len() as u32;
        if unsafe { RegEnumKeyExW(h, i, Some(PWSTR(nombre.as_mut_ptr())), &mut n, None, None, None, None) }.is_err() {
            break;
        }
        lista.push(String::from_utf16_lossy(&nombre[..n as usize]));
    }
    unsafe {
        let _ = RegCloseKey(h);
    }
    lista
}

fn numero(raiz: HKEY, clave: &str, valor: &str) -> Option<u32> {
    let (c, v) = (ancha(clave), ancha(valor));
    let mut dato = 0u32;
    let mut bytes = 4u32;
    let r = unsafe { RegGetValueW(raiz, pcwstr(&c), pcwstr(&v), RRF_RT_REG_DWORD, None, Some((&raw mut dato).cast()), Some(&mut bytes)) };
    r.is_ok().then_some(dato)
}

fn texto_de(datos: &[u8]) -> String {
    let u: Vec<u16> = datos.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u)
}

fn expandir(s: &str) -> String {
    let origen = ancha(s);
    let mut salida = vec![0u16; 4096];
    let n = unsafe { ExpandEnvironmentStringsW(pcwstr(&origen), Some(&mut salida)) } as usize;
    if n == 0 || n > salida.len() { s.to_string() } else { String::from_utf16_lossy(&salida[..n - 1]) }
}

/// El programa de una línea de comandos, con o sin comillas y aunque la ruta tenga espacios.
pub fn ejecutable(comando: &str) -> String {
    let c = expandir(comando.trim());
    if let Some(resto) = c.strip_prefix('"') {
        return resto.split('"').next().unwrap_or_default().to_string();
    }
    let bajo = c.to_ascii_lowercase();
    let fin = bajo.match_indices(".exe").map(|(i, _)| i + 4).find(|&f| f == bajo.len() || bajo[f..].starts_with(' '));
    match fin {
        Some(f) => c[..f].to_string(),
        None => c.split(' ').next().unwrap_or_default().to_string(),
    }
}

/// La ruta completa de un programa nombrado sin carpeta ("powershell.exe").
fn completar(programa: &str) -> String {
    if programa.contains('\\') {
        return programa.to_string();
    }
    let nombre = ancha(programa);
    let mut salida = [0u16; 1024];
    let n = unsafe { SearchPathW(PCWSTR::null(), pcwstr(&nombre), w!(".exe"), Some(&mut salida), None) } as usize;
    if n == 0 || n > salida.len() { programa.to_string() } else { String::from_utf16_lossy(&salida[..n]) }
}

fn destino_de_acceso(acceso: &std::path::Path) -> Option<String> {
    unsafe {
        let enlace: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let archivo = ancha(&acceso.to_string_lossy());
        enlace.cast::<IPersistFile>().ok()?.Load(pcwstr(&archivo), STGM_READ).ok()?;
        let mut ruta = [0u16; 1024];
        enlace.GetPath(&mut ruta, std::ptr::null_mut(), 0).ok()?;
        let n = ruta.iter().position(|&c| c == 0)?;
        (n > 0).then(|| String::from_utf16_lossy(&ruta[..n]))
    }
}

/// Sin dato, o con el primer byte par, está habilitada.
fn aprobada(aprobados: &[(String, u32, Vec<u8>)], valor: &str) -> bool {
    aprobados.iter().find(|a| a.0.eq_ignore_ascii_case(valor)).and_then(|a| a.2.first()).is_none_or(|b| b % 2 == 0)
}

fn nombre_de_archivo(ruta: &str) -> String {
    std::path::Path::new(ruta).file_stem().map_or_else(|| ruta.to_string(), |n| n.to_string_lossy().into_owned())
}

pub fn listar(l: &Lugares) -> Vec<Entrada> {
    let mut entradas = Vec::new();
    for (raiz, run, clave) in &l.run {
        let aprobados = valores(*raiz, clave);
        for (valor, tipo, datos) in valores(*raiz, run) {
            if valor.is_empty() || (tipo != REG_SZ.0 && tipo != REG_EXPAND_SZ.0) {
                continue;
            }
            let ruta = completar(&ejecutable(&texto_de(&datos)));
            if ruta.is_empty() {
                continue;
            }
            entradas.push(Entrada {
                nombre: nombre_de_archivo(&ruta),
                editor: String::new(),
                habilitada: aprobada(&aprobados, &valor),
                origen: Origen::Aprobado { raiz: raiz.0 as isize, clave: clave.clone(), valor },
                ruta: Some(ruta),
                aumid: None,
            });
        }
    }
    for (carpeta, raiz, clave) in &l.carpetas {
        let aprobados = valores(*raiz, clave);
        let Ok(archivos) = std::fs::read_dir(carpeta) else { continue };
        for archivo in archivos.flatten() {
            let valor = archivo.file_name().to_string_lossy().into_owned();
            if valor.eq_ignore_ascii_case("desktop.ini") || archivo.path().is_dir() {
                continue;
            }
            let ruta = archivo.path();
            let es_acceso = ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            let destino = es_acceso.then(|| destino_de_acceso(&ruta)).flatten().unwrap_or_else(|| ruta.to_string_lossy().into_owned());
            entradas.push(Entrada {
                nombre: nombre_de_archivo(&valor),
                editor: String::new(),
                habilitada: aprobada(&aprobados, &valor),
                origen: Origen::Aprobado { raiz: raiz.0 as isize, clave: clave.clone(), valor },
                ruta: Some(destino),
                aumid: None,
            });
        }
    }
    if let Some(base) = &l.tareas {
        for familia in subclaves(HKEY_CURRENT_USER, base) {
            let mut paquete = None;
            for tarea in subclaves(HKEY_CURRENT_USER, &format!(r"{base}\{familia}")) {
                let clave = format!(r"{base}\{familia}\{tarea}");
                let Some(estado) = numero(HKEY_CURRENT_USER, &clave, "State") else { continue };
                let p = paquete.get_or_insert_with(|| paquetes::de_familia(&familia));
                let Some(p) = p.as_ref() else { continue };
                let Some(t) = p.tarea_de_inicio(&tarea) else { continue };
                entradas.push(Entrada {
                    nombre: t.nombre,
                    editor: p.editor(),
                    ruta: (!t.ejecutable.is_empty()).then(|| format!(r"{}\{}", p.carpeta, t.ejecutable)),
                    aumid: Some(format!("{}!{}", p.familia, t.aplicacion)),
                    // 2 = habilitada, 4 = habilitada por directiva.
                    habilitada: estado == 2 || estado == 4,
                    origen: Origen::Tarea { clave },
                });
            }
        }
    }
    entradas
}

pub fn habilitar(origen: &Origen, si: bool) -> Result<()> {
    unsafe {
        match origen {
            Origen::Aprobado { raiz, clave, valor } => {
                // El mismo formato que escribe Windows: estado y fecha en que se deshabilitó.
                let mut dato = [0u8; 12];
                dato[0] = if si { 2 } else { 3 };
                if !si {
                    let t = GetSystemTimeAsFileTime();
                    dato[4..8].copy_from_slice(&t.dwLowDateTime.to_le_bytes());
                    dato[8..].copy_from_slice(&t.dwHighDateTime.to_le_bytes());
                }
                let (c, v) = (ancha(clave), ancha(valor));
                RegSetKeyValueW(HKEY(*raiz as *mut _), pcwstr(&c), pcwstr(&v), REG_BINARY.0, Some(dato.as_ptr().cast()), 12).ok()
            }
            Origen::Tarea { clave } => {
                let c = ancha(clave);
                let estado: u32 = if si { 2 } else { 1 };
                RegSetKeyValueW(HKEY_CURRENT_USER, pcwstr(&c), w!("State"), REG_DWORD.0, Some((&raw const estado).cast()), 4).ok()
            }
        }
    }
}

/// Lo que tardó la BIOS en el último arranque, en milisegundos.
pub fn tiempo_de_bios() -> Option<u32> {
    numero(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "FwPOSTTime").filter(|&t| t > 0)
}

/// Lo que consumió un programa mientras Windows arrancaba.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Consumo {
    pub cpu_us: u64,
    pub disco: u64,
}

/// Los umbrales que publica Microsoft para "Impacto de inicio".
pub fn impacto(c: Option<Consumo>, habilitada: bool) -> &'static str {
    match c {
        _ if !habilitada => "Ninguno",
        None => "No medido",
        Some(c) if c.cpu_us > 1_000_000 || c.disco > 3 << 20 => "Alto",
        Some(c) if c.cpu_us >= 300_000 || c.disco >= 300 << 10 => "Medio",
        Some(_) => "Bajo",
    }
}

fn mi_sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut datos = [0u64; 32];
        let mut largo = 0;
        let r = GetTokenInformation(token, TokenUser, Some(datos.as_mut_ptr().cast()), size_of_val(&datos) as u32, &mut largo);
        let _ = CloseHandle(token);
        r.ok()?;
        let usuario = &*(datos.as_ptr() as *const TOKEN_USER);
        let mut texto = PWSTR::null();
        ConvertSidToStringSidW(usuario.User.Sid, &mut texto).ok()?;
        let sid = texto.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(texto.0.cast())));
        sid
    }
}

/// Consumo por programa (ruta en minúsculas) del último arranque. Windows solo deja leerlo a administradores.
pub fn consumos() -> HashMap<String, Consumo> {
    let carpeta = expandir(r"%SystemRoot%\System32\wdi\LogFiles\StartupInfo");
    let Some(sid) = mi_sid() else { return HashMap::new() };
    let Ok(archivos) = std::fs::read_dir(carpeta) else { return HashMap::new() };
    let ultimo = archivos
        .flatten()
        .filter(|a| a.file_name().to_string_lossy().starts_with(&sid))
        .max_by_key(|a| a.metadata().and_then(|m| m.modified()).ok());
    ultimo.and_then(|a| std::fs::read(a.path()).ok()).map_or_else(HashMap::new, |b| leer_informe(&b))
}

fn leer_informe(bytes: &[u8]) -> HashMap<String, Consumo> {
    let texto = match bytes {
        [0xFF, 0xFE, resto @ ..] => {
            let u: Vec<u16> = resto.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
            String::from_utf16_lossy(&u)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    let mut mapa: HashMap<String, Consumo> = HashMap::new();
    for bloque in texto.split("<Process ").skip(1) {
        let etiqueta = format!(" {}", bloque.split('>').next().unwrap_or_default());
        let Some(nombre) = paquetes::atributo(&etiqueta, "Name") else { continue };
        let numero = |elemento: &str| -> u64 {
            bloque
                .split("</Process>")
                .next()
                .and_then(|b| b.split_once(&format!("<{elemento}")))
                .and_then(|(_, resto)| resto.split_once('>'))
                .and_then(|(_, resto)| resto.split('<').next()?.trim().parse().ok())
                .unwrap_or(0)
        };
        let c = mapa.entry(paquetes::sin_entidades(nombre).to_lowercase()).or_default();
        c.cpu_us += numero("CpuUsage");
        c.disco += numero("DiskUsage");
    }
    mapa
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn linea_de_comandos() {
        assert_eq!(ejecutable(r#""C:\a b\x.exe" --y"#), r"C:\a b\x.exe");
        assert_eq!(ejecutable(r"D:\Programas\Mi app\Lanzador.exe -silencio"), r"D:\Programas\Mi app\Lanzador.exe");
        assert_eq!(ejecutable("powershell.exe -NoProfile -Command \"a.exe\""), "powershell.exe");
        assert_eq!(ejecutable(r"C:\x\y.EXE"), r"C:\x\y.EXE");
        assert!(completar("cmd.exe").to_lowercase().ends_with(r"\system32\cmd.exe"));
    }

    #[test]
    fn informe_de_arranque() {
        let xml = concat!(
            r#"<StartupData><Process Name="C:\A\uno.exe" PID="1"><DiskUsage Units="bytes">100</DiskUsage><CpuUsage Units="us">2000000</CpuUsage></Process>"#,
            r#"<Process Name="C:\A\dos.exe" PID="2"><DiskUsage Units="bytes">400000</DiskUsage><CpuUsage Units="us">10</CpuUsage></Process></StartupData>"#
        );
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(xml.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for bytes in [xml.as_bytes().to_vec(), utf16] {
            let m = leer_informe(&bytes);
            assert_eq!(m[r"c:\a\uno.exe"], Consumo { cpu_us: 2_000_000, disco: 100 });
            assert_eq!(impacto(m.get(r"c:\a\uno.exe").copied(), true), "Alto");
            assert_eq!(impacto(m.get(r"c:\a\dos.exe").copied(), true), "Medio");
            assert_eq!(impacto(m.get("otro").copied(), true), "No medido");
            assert_eq!(impacto(None, false), "Ninguno");
        }
    }

    /// Habilitar y deshabilitar de punta a punta, solo en una clave propia que se borra al final.
    #[test]
    fn habilitar_y_deshabilitar() {
        const BASE: &str = r"Software\SuiteRust\Prueba";
        let poner = |clave: &str, valor: &str, texto: &str| {
            let (c, v, t) = (ancha(clave), ancha(valor), ancha(texto));
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, pcwstr(&c), pcwstr(&v), REG_SZ.0, Some(t.as_ptr().cast()), (t.len() * 2) as u32).ok().unwrap() };
        };
        let run = format!(r"{BASE}\Run");
        poner(&run, "Uno", r#""C:\Windows\System32\cmd.exe" /c exit"#);
        let lugares = Lugares { run: vec![(HKEY_CURRENT_USER, run, format!(r"{BASE}\Aprobado"))], carpetas: Vec::new(), tareas: None };
        let leer = || {
            let e = listar(&lugares);
            assert_eq!(e.len(), 1);
            (e[0].nombre.clone(), e[0].habilitada, e[0].origen.clone())
        };
        let (nombre, habilitada, origen) = leer();
        assert_eq!((nombre.as_str(), habilitada), ("cmd", true));
        habilitar(&origen, false).unwrap();
        assert!(!leer().1);
        habilitar(&origen, true).unwrap();
        assert!(leer().1);
        let c = ancha(BASE);
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, pcwstr(&c)).ok().unwrap() };
        assert!(listar(&lugares).is_empty());
    }
}
