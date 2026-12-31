//! Aplicaciones: instaladas, predeterminadas, las que arrancan solas y las opciones avanzadas.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use crate::fondo;
use kit::shell;
use std::path::PathBuf;
use std::sync::Mutex;
use windows::ApplicationModel::PackageSignatureKind;
use windows::Management::Deployment::PackageManager;
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, IShellItem, OAIF_ALLOW_REGISTRATION, OAIF_REGISTER_EXT, OPENASINFO, SHCreateItemFromParsingName, SHOpenWithDialog, SIGDN_NORMALDISPLAY};
use windows::core::{HSTRING, PCWSTR, PWSTR};

const DESINSTALAR: [(Raiz, &str); 3] = [
    (Raiz::Equipo, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (Raiz::Equipo, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (Raiz::Usuario, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
];

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "apps" => vec![
            original('\u{E707}', "Mapas sin conexión", "", "ms-settings:maps"),
            original('\u{E774}', "Aplicaciones para sitios web", "Qué sitios se abren en una app", "ms-settings:appsforwebsites"),
            original('\u{E714}', "Reproducción de video", "", "ms-settings:videoplayback"),
        ],
        "apps/instaladas" => instaladas(),
        "apps/predeterminadas" => predeterminadas(),
        "apps/inicio" => de_inicio(),
        "apps/opcionales" => vec![
            boton('\u{E710}', "Características de Windows", "Hyper-V, .NET 3.5, Subsistema Linux…", "Abrir", || {
                cambios::abrir_programa("optionalfeatures.exe", "");
            }),
            original('\u{E896}', "Características opcionales", "Idiomas, herramientas y fuentes para agregar", "ms-settings:optionalfeatures"),
        ],
        "apps/avanzadas" => avanzadas(),
        _ => Vec::new(),
    }
}

/// El nombre con el que Windows muestra una aplicación, a partir de su identificador.
pub fn nombre_visible(id: &str) -> Option<String> {
    let ruta = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
    let elemento: IShellItem = unsafe { SHCreateItemFromParsingName(&ruta, None::<&IBindCtx>) }.ok()?;
    let p = unsafe { elemento.GetDisplayName(SIGDN_NORMALDISPLAY) }.ok()?;
    let nombre = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0.cast())) };
    nombre.filter(|n| !n.is_empty() && n != id)
}

/// El nombre con el que se muestra el paquete de una familia (lo que guardan los permisos).
pub fn nombre_de_familia(familia: &str) -> Option<String> {
    let paquetes = PackageManager::new().ok()?.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(familia)).ok()?;
    let nombre = paquetes.into_iter().next()?.DisplayName().ok()?.to_string();
    Some(nombre).filter(|n| !n.is_empty() && !n.starts_with("ms-resource:"))
}

// ---------- instaladas ----------

#[derive(Clone)]
enum Quitar {
    Comando(String),
    Paquete(String),
}

#[derive(Clone)]
struct Instalada {
    nombre: String,
    editor: String,
    version: String,
    /// En KB.
    tamano: u64,
    /// `aaaammdd`
    fecha: String,
    quitar: Quitar,
}

static INSTALADAS: fondo::Guardado<Vec<Instalada>> = fondo::Guardado::nuevo();
static ORDEN: Mutex<usize> = Mutex::new(0);
static FILTRO: Mutex<String> = Mutex::new(String::new());

fn del_registro() -> Vec<Instalada> {
    let mut v = Vec::new();
    for (raiz, ruta) in DESINSTALAR {
        for clave in cambios::subclaves(raiz, ruta) {
            let k = format!(r"{ruta}\{clave}");
            let texto = |n: &str| cambios::leer_texto(raiz, &k, n).unwrap_or_default();
            let nombre = texto("DisplayName");
            let comando = texto("UninstallString");
            let tipo = texto("ReleaseType");
            if nombre.is_empty() || comando.is_empty() || cambios::leer_u32(raiz, &k, "SystemComponent") == Some(1) || !texto("ParentKeyName").is_empty() || tipo.contains("Update") || tipo == "Hotfix" {
                continue;
            }
            v.push(Instalada { nombre, editor: texto("Publisher"), version: texto("DisplayVersion"), tamano: cambios::leer_u32(raiz, &k, "EstimatedSize").map_or(0, u64::from), fecha: texto("InstallDate"), quitar: Quitar::Comando(comando) });
        }
    }
    v
}

fn de_la_tienda() -> windows::core::Result<Vec<Instalada>> {
    let gestor = PackageManager::new()?;
    let mut v = Vec::new();
    for p in gestor.FindPackagesByUserSecurityId(&HSTRING::new())? {
        if p.IsFramework()? || p.IsResourcePackage()? || p.SignatureKind()? == PackageSignatureKind::System {
            continue;
        }
        let Ok(nombre) = p.DisplayName() else { continue };
        let id = p.Id()?;
        let ver = id.Version()?;
        if nombre.is_empty() {
            continue;
        }
        v.push(Instalada {
            nombre: nombre.to_string(),
            editor: p.PublisherDisplayName().map(|s| s.to_string()).unwrap_or_default(),
            version: format!("{}.{}.{}.{}", ver.Major, ver.Minor, ver.Build, ver.Revision),
            tamano: 0,
            fecha: String::new(),
            quitar: Quitar::Paquete(id.FullName()?.to_string()),
        });
    }
    Ok(v)
}

fn todas() -> Vec<Instalada> {
    let mut v = del_registro();
    v.extend(de_la_tienda().unwrap_or_default());
    v.sort_by_key(|a| a.nombre.to_lowercase());
    v.dedup_by(|a, b| a.nombre == b.nombre && a.version == b.version);
    v
}

/// El programa y sus argumentos dentro de un `UninstallString`.
pub fn partir(comando: &str) -> (String, String) {
    let c = comando.trim();
    if let Some(r) = c.strip_prefix('"')
        && let Some((p, resto)) = r.split_once('"')
    {
        return (p.to_string(), resto.trim().to_string());
    }
    match c.to_ascii_lowercase().find(".exe") {
        Some(i) => (c[..i + 4].to_string(), c[i + 4..].trim().to_string()),
        None => (c.to_string(), String::new()),
    }
}

fn desinstalar(nombre: String, quitar: Quitar) {
    if !shell::preguntar(crate::hwnd(), "Configuración", &format!("¿Desinstalar \"{nombre}\"?"), "Esta aplicación y su información se van a quitar.", "Desinstalar") {
        return;
    }
    match quitar {
        Quitar::Comando(c) => {
            let (programa, parametros) = partir(&c);
            cambios::abrir_programa(&programa, &parametros);
            INSTALADAS.olvidar();
        }
        Quitar::Paquete(id) => {
            cambios::aplicar(&format!("desinstalar:{id}"), 1, || {
                fondo::lanzar(move || {
                    if let Ok(g) = PackageManager::new() {
                        let _ = g.RemovePackageAsync(&HSTRING::from(id)).and_then(|o| o.join());
                    }
                    INSTALADAS.olvidar();
                });
                true
            });
        }
    }
}

fn tamano(kb: u64) -> String {
    match kb {
        0 => String::new(),
        k if k >= 1 << 20 => format!("{:.1} GB", k as f64 / f64::from(1 << 20)).replace('.', ","),
        k if k >= 1024 => format!("{:.0} MB", k as f64 / 1024.0),
        k => format!("{k} KB"),
    }
}

fn fecha(f: &str) -> String {
    match (f.get(..4), f.get(4..6), f.get(6..8)) {
        (Some(a), Some(m), Some(d)) => format!("{d}/{m}/{a}"),
        _ => String::new(),
    }
}

fn instaladas() -> Vec<Fila> {
    let orden = ORDEN.lock().map(|o| *o).unwrap_or(0);
    let filtro = FILTRO.lock().map(|f| f.clone()).unwrap_or_default();
    let mut f = vec![
        texto('\u{E721}', "Buscar en la lista", "Parte del nombre y Entrar", filtro.clone(), |t| {
            if let Ok(mut f) = FILTRO.lock() {
                *f = t.trim().to_string();
            }
        }),
        lista('\u{E8CB}', "Ordenar por", "", textos(&["Nombre", "Tamaño", "Fecha de instalación"]), Some(orden), |i| {
            if let Ok(mut o) = ORDEN.lock() {
                *o = i;
            }
        }),
    ];
    let Some(mut v) = INSTALADAS.pedir(todas) else {
        f.push(valor('\u{E895}', "Buscando las aplicaciones…", ""));
        return f;
    };
    let q = filtro.to_lowercase();
    v.retain(|a| q.is_empty() || a.nombre.to_lowercase().contains(&q));
    match orden {
        1 => v.sort_by_key(|a| std::cmp::Reverse(a.tamano)),
        2 => v.sort_by(|a, b| b.fecha.cmp(&a.fecha)),
        _ => {}
    }
    f.push(grupo(format!("{} aplicaciones", v.len())));
    for a in v {
        let detalle = [a.editor.as_str(), a.version.as_str(), &tamano(a.tamano), &fecha(&a.fecha)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        let (nombre, quitar) = (a.nombre.clone(), a.quitar);
        f.push(boton('\u{E71D}', a.nombre, detalle, "Desinstalar", move || desinstalar(nombre.clone(), quitar.clone())));
    }
    f.push(boton('\u{E72C}', "Actualizar la lista", "", "Actualizar", || INSTALADAS.olvidar()));
    f
}

// ---------- predeterminadas ----------

/// Qué app abre una extensión o un protocolo.
fn abre(que: &str) -> String {
    let que = HSTRING::from(que);
    let mut t = vec![0u16; 512];
    let mut n = t.len() as u32;
    let r = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, &que, PCWSTR::null(), Some(PWSTR(t.as_mut_ptr())), &mut n) };
    if r.is_ok() { de_ancho(&t) } else { "Ninguna".into() }
}

/// El cuadro "Abrir con" de Windows, donde se puede elegir "siempre".
fn elegir_programa(extension: &str) {
    let ejemplo: PathBuf = std::env::temp_dir().join(format!("ejemplo{extension}"));
    cambios::aplicar(&format!("abrir-con:{extension}"), 1, || {
        if !ejemplo.exists() && std::fs::write(&ejemplo, []).is_err() {
            return false;
        }
        let ruta = HSTRING::from(ejemplo.as_path());
        let info = OPENASINFO { pcszFile: PCWSTR(ruta.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_REGISTER_EXT };
        unsafe { SHOpenWithDialog(Some(crate::hwnd()), &info).is_ok() }
    });
}

fn predeterminadas() -> Vec<Fila> {
    const TIPOS: [(&str, &str, char); 10] = [
        (".pdf", "Documentos PDF", '\u{EA90}'),
        (".jpg", "Fotos JPG", '\u{EB9F}'),
        (".png", "Imágenes PNG", '\u{EB9F}'),
        (".mp4", "Videos MP4", '\u{E714}'),
        (".mkv", "Videos MKV", '\u{E714}'),
        (".mp3", "Música MP3", '\u{E8D6}'),
        (".txt", "Archivos de texto", '\u{E8A5}'),
        (".zip", "Archivos ZIP", '\u{E8B7}'),
        (".htm", "Páginas guardadas", '\u{E774}'),
        (".docx", "Documentos de Word", '\u{E8A5}'),
    ];
    let mut f = vec![
        original('\u{E7AC}', "Elegir por aplicación o por tipo", "Todas las opciones de Windows", "ms-settings:defaultapps"),
        original('\u{E774}', "Navegador web", format!("Ahora: {}", abre("http")), "ms-settings:defaultapps"),
        original('\u{E715}', "Correo", format!("Ahora: {}", abre("mailto")), "ms-settings:defaultapps"),
        grupo("Por tipo de archivo"),
    ];
    for (ext, nombre, glifo) in TIPOS {
        f.push(boton(glifo, format!("{nombre} ({ext})"), abre(ext), "Cambiar", move || elegir_programa(ext)));
    }
    f
}

// ---------- las que arrancan solas ----------

struct Arranque {
    nombre: String,
    comando: String,
    /// Dónde Windows anota si está habilitada.
    raiz: Raiz,
    lista: &'static str,
}

const APROBADAS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

fn arranques() -> Vec<Arranque> {
    let mut v = Vec::new();
    let claves: [(Raiz, &str, &str); 3] = [
        (Raiz::Usuario, r"Software\Microsoft\Windows\CurrentVersion\Run", "Run"),
        (Raiz::Equipo, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", "Run"),
        (Raiz::Equipo, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", "Run32"),
    ];
    for (raiz, ruta, lista) in claves {
        for nombre in cambios::nombres(raiz, ruta) {
            if nombre.is_empty() {
                continue;
            }
            let comando = cambios::leer_texto(raiz, ruta, &nombre).unwrap_or_default();
            v.push(Arranque { nombre, comando, raiz, lista });
        }
    }
    let carpetas = [(Raiz::Usuario, "APPDATA"), (Raiz::Equipo, "ProgramData")];
    for (raiz, variable) in carpetas {
        let Some(base) = std::env::var_os(variable) else { continue };
        let carpeta = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        for e in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
            let nombre = e.file_name().to_string_lossy().into_owned();
            if nombre.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            v.push(Arranque { nombre, comando: e.path().to_string_lossy().into_owned(), raiz, lista: "StartupFolder" });
        }
    }
    v
}

/// `GoogleChromeAutoLaunch_3C2E…` es "GoogleChrome"; los accesos directos van sin `.lnk`.
pub fn nombre_de_arranque(n: &str) -> &str {
    let n = n.strip_suffix(".lnk").unwrap_or(n);
    let n = match n.rsplit_once('_') {
        Some((antes, codigo)) if codigo.len() >= 16 && codigo.chars().all(|c| c.is_ascii_hexdigit()) => antes,
        _ => n,
    };
    n.strip_suffix("AutoLaunch").unwrap_or(n)
}

/// El primer byte par es habilitada; impar, deshabilitada. Sin dato, habilitada.
fn habilitada(a: &Arranque) -> bool {
    cambios::leer_bytes(a.raiz, &format!(r"{APROBADAS}\{}", a.lista), &a.nombre).is_none_or(|d| d.first().is_none_or(|b| b % 2 == 0))
}

fn de_inicio() -> Vec<Fila> {
    let mut v = arranques();
    v.sort_by_key(|a| a.nombre.to_lowercase());
    let mut f: Vec<Fila> = v
        .into_iter()
        .map(|a| {
            let si = habilitada(&a);
            let de_todos = if a.raiz == Raiz::Equipo { " (todos los usuarios: pide permiso)" } else { "" };
            let titulo = nombre_de_arranque(&a.nombre).to_string();
            let detalle = format!("{}{de_todos}", a.comando);
            interruptor('\u{E7E8}', titulo, detalle, si, move |si| {
                let mut d = [0u8; 12];
                d[0] = if si { 2 } else { 3 };
                cambios::poner_bytes(a.raiz, &format!(r"{APROBADAS}\{}", a.lista), &a.nombre, &d);
            })
        })
        .collect();
    if f.is_empty() {
        f.push(valor('\u{E7E8}', "Ninguna aplicación arranca sola", ""));
    }
    f.push(grupo("Más"));
    f.push(boton('\u{E9D9}', "Administrador de tareas", "Cuánto pesa cada una al arrancar", "Abrir", || {
        cambios::abrir_programa("taskmgr.exe", "/0 /startup");
    }));
    f.push(original('\u{E713}', "Aplicaciones de la tienda al iniciar", "", "ms-settings:startupapps"));
    f
}

// ---------- avanzadas ----------

const EXPLORADOR: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";

fn avanzadas() -> Vec<Fila> {
    const ORIGENES: [(&str, &str); 4] = [
        ("De cualquier lugar", "Anywhere"),
        ("De cualquier lugar, avisando si hay algo en la Store", "Recommendations"),
        ("De cualquier lugar, avisando antes", "PreferStore"),
        ("Solo de Microsoft Store", "StoreOnly"),
    ];
    let actual = cambios::leer_texto(Raiz::Equipo, EXPLORADOR, "AicEnabled").unwrap_or_else(|| "Anywhere".into());
    vec![
        lista('\u{E896}', "Elegí de dónde obtener las aplicaciones", "Pide permiso de administrador", ORIGENES.iter().map(|o| o.0.to_string()).collect(), ORIGENES.iter().position(|o| o.1 == actual), |i| {
            cambios::poner_texto(Raiz::Equipo, EXPLORADOR, "AicEnabled", ORIGENES[i].1);
        }),
        reg_lista('\u{E72D}', "Compartir entre dispositivos", "Seguir en otro equipo lo que hacías", r"Software\Microsoft\Windows\CurrentVersion\CDP", "RomeSdkChannelUserAuthzPolicy", 0, &[("Desactivado", 0), ("Solo mis dispositivos", 1), ("Todos los que estén cerca", 2)], "Policy"),
        original('\u{E756}', "Alias de ejecución de aplicaciones", "Qué se abre al escribir un comando", "ms-settings:advanced-apps"),
        original('\u{E896}', "Archivar aplicaciones", "Las que no usás liberan espacio solas", "ms-settings:appsfeatures"),
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn comandos_de_desinstalacion() {
        assert_eq!(partir(r#""C:\Program Files\A B\quitar.exe" /S"#), (r"C:\Program Files\A B\quitar.exe".into(), "/S".into()));
        assert_eq!(partir("MsiExec.exe /X{123}"), ("MsiExec.exe".into(), "/X{123}".into()));
        assert_eq!(partir(r"C:\Program Files\x\uninst.EXE --x"), (r"C:\Program Files\x\uninst.EXE".into(), "--x".into()));
        assert_eq!(nombre_de_arranque("GoogleChromeAutoLaunch_3C2E5C164190D9A692320734B1A7FEE1"), "GoogleChrome");
        assert_eq!(nombre_de_arranque("Ollama.lnk"), "Ollama");
        assert_eq!(nombre_de_arranque("mi_app"), "mi_app");
        assert_eq!(fecha("20261231"), "31/12/2026");
        assert_eq!(tamano(2048), "2 MB");
    }
}
