//! Dónde se puede estar (carpetas, Este equipo, Inicio...) y qué hay en cada sitio.
use std::collections::HashMap;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use windows::Win32::Foundation::{FILETIME, PROPERTYKEY, SYSTEMTIME};
use windows::Win32::Globalization::{DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::Storage::EnhancedStorage::{PKEY_DateModified, PKEY_ItemTypeText, PKEY_Size};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES, GetDiskFreeSpaceExW};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::System::SystemServices::{SFGAO_FOLDER, SFGAO_HIDDEN, SFGAO_STREAM};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface, PCWSTR, PWSTR};

pub const EQUIPO: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
pub const PAPELERA: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
pub const RED: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";
pub const ICONO_INICIO: &str = "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}";
pub const ICONO_GALERIA: &str = "::{e88865ea-0e1c-4e20-9aa6-edcd0212c87c}";

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Lugar {
    Inicio,
    Galeria,
    EsteEquipo,
    Carpeta(PathBuf),
    /// Papelera, red, teléfonos o el interior de un .zip: se listan con la carpeta de Windows.
    Shell(String),
    /// Resultados de buscar un texto dentro de una carpeta.
    Busqueda(PathBuf, String),
}

#[derive(Clone, Default, Debug)]
pub struct Entrada {
    /// Nombre real (con extensión).
    pub nombre: String,
    /// Nombre traducido de las carpetas especiales, si lo tiene.
    pub mostrado: Option<String>,
    pub ruta: PathBuf,
    pub carpeta: bool,
    pub tamano: Option<u64>,
    /// FILETIME (UTC).
    pub modificado: u64,
    pub tipo: String,
    pub oculto: bool,
    /// Tiene icono propio (no el genérico de su extensión).
    pub icono_propio: bool,
    /// Unidades: (total, libre).
    pub espacio: Option<(u64, u64)>,
    /// Papelera: la carpeta de donde se borró.
    pub origen: Option<String>,
}

/// De qué carpeta se borró algo de la papelera y cuándo.
pub const DE_DONDE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871), pid: 2 };
pub const CUANDO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871), pid: 3 };

pub fn fecha_de(e: &IShellItem2, clave: &PROPERTYKEY) -> u64 {
    unsafe { e.GetFileTime(clave) }.map(|f| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64).unwrap_or(0)
}

impl Entrada {
    /// Como lo muestra el Explorador: sin extensión si así está configurado; los accesos, siempre.
    pub fn visible(&self, extensiones: bool) -> &str {
        if let Some(m) = &self.mostrado {
            return m;
        }
        if !self.carpeta {
            let ext = extension(&self.ruta);
            if (!extensiones || ext == "lnk" || ext == "url")
                && let Some((base, _)) = self.nombre.rsplit_once('.')
                && !base.is_empty()
            {
                return base;
            }
        }
        &self.nombre
    }
}

pub fn extension(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn es_comprimido(p: &Path) -> bool {
    matches!(extension(p).as_str(), "zip" | "7z" | "rar" | "tar" | "gz" | "tgz")
}

/// Con doble clic se entra solo si el programa del comprimido es el de Windows (como en su Explorador).
pub fn se_entra(p: &Path) -> bool {
    if !es_comprimido(p) {
        return false;
    }
    let mut nombre = [0u16; 128];
    let mut largo = nombre.len() as u32;
    let tipo = HSTRING::from(format!(".{}", extension(p)));
    let r = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_PROGID, &tipo, PCWSTR::null(), Some(PWSTR(nombre.as_mut_ptr())), &mut largo) };
    r.is_err() || matches!(utf16(&nombre).as_str(), "CompressedFolder" | "ArchiveFolder")
}

pub fn es_imagen(p: &Path) -> bool {
    matches!(extension(p).as_str(), "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "jfif" | "avif" | "ico")
}

pub fn es_video(p: &Path) -> bool {
    matches!(extension(p).as_str(), "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp")
}

/// Texto y memoria de un PWSTR que devuelve Windows.
pub unsafe fn tomar(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

pub fn elemento_shell(nombre: &str) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(nombre), None::<&IBindCtx>).ok() }
}

pub fn nombre_shell(e: &IShellItem, forma: SIGDN) -> Option<String> {
    unsafe { e.GetDisplayName(forma).ok().map(|p| tomar(p)) }
}

fn info_archivo(nombre: &HSTRING, atributos: FILE_FLAGS_AND_ATTRIBUTES, banderas: SHGFI_FLAGS) -> SHFILEINFOW {
    let mut info = SHFILEINFOW::default();
    unsafe {
        SHGetFileInfoW(nombre, atributos, Some(&mut info), size_of::<SHFILEINFOW>() as u32, banderas);
    }
    info
}

fn utf16(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())])
}

/// "Archivo JPG", "Documento de texto"... (guardado por extensión).
pub fn tipo_de(ext: &str) -> String {
    static TIPOS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
    if let Ok(t) = TIPOS.lock()
        && let Some(v) = t.get(ext)
    {
        return v.clone();
    }
    let falso = if ext.is_empty() { "archivo".into() } else { format!("archivo.{ext}") };
    let v = utf16(&info_archivo(&HSTRING::from(falso), FILE_ATTRIBUTE_NORMAL, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES).szTypeName);
    if let Ok(mut t) = TIPOS.lock() {
        t.insert(ext.to_owned(), v.clone());
    }
    v
}

/// El nombre que Windows muestra para una ruta ("Descargas", "Windows (C:)").
pub fn nombre_visible(p: &Path) -> String {
    // Se pide una vez por ruta: se usa al pintar.
    static VISTOS: LazyLock<Mutex<HashMap<PathBuf, String>>> = LazyLock::new(Default::default);
    let visto = VISTOS.lock().ok().and_then(|v| v.get(p).cloned());
    visto.unwrap_or_else(|| {
        let n = nombre_de_windows(p);
        if let Ok(mut v) = VISTOS.lock() {
            v.insert(p.to_owned(), n.clone());
        }
        n
    })
}

/// Dónde está algo, como lo escribe Windows: "Descargas\x", "Nuevo vol (J:)\proyectos".
pub fn ubicacion(carpeta: &Path, conocidas: &[PathBuf]) -> String {
    let Some(base) = conocidas.iter().map(PathBuf::as_path).find(|c| carpeta.starts_with(c)).or_else(|| carpeta.ancestors().last()) else {
        return String::new();
    };
    let nombre = nombre_visible(base);
    match carpeta.strip_prefix(base) {
        Ok(resto) if !resto.as_os_str().is_empty() => format!("{}\\{}", nombre, resto.display()),
        _ => nombre,
    }
}

fn nombre_de_windows(p: &Path) -> String {
    // La carpeta de OneDrive lleva el nombre de la cuenta ("Nombre - Personal").
    static NUBE: LazyLock<Option<(PathBuf, String)>> = LazyLock::new(|| {
        let ruta = PathBuf::from(std::env::var_os("OneDrive")?);
        let item = elemento_shell("::{018D5C66-4533-4307-9B53-224DE2ED1FE6}")?;
        Some((ruta, nombre_shell(&item, SIGDN_NORMALDISPLAY)?))
    });
    if let Some((ruta, nombre)) = NUBE.as_ref()
        && ruta == p
    {
        return nombre.clone();
    }
    let n = utf16(&info_archivo(&HSTRING::from(p), FILE_ATTRIBUTE_DIRECTORY, SHGFI_DISPLAYNAME).szDisplayName);
    if n.is_empty() {
        p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
    } else {
        n
    }
}

pub fn nombre(l: &Lugar) -> String {
    match l {
        Lugar::Inicio => "Inicio".into(),
        Lugar::Galeria => "Galería".into(),
        Lugar::EsteEquipo => "Este equipo".into(),
        Lugar::Carpeta(p) => nombre_visible(p),
        Lugar::Shell(n) => elemento_shell(n).and_then(|e| nombre_shell(&e, SIGDN_NORMALDISPLAY)).unwrap_or_else(|| n.clone()),
        Lugar::Busqueda(_, q) => format!("{q} - Resultados de la búsqueda"),
    }
}

/// La ruta que se muestra al editar la barra de direcciones.
pub fn direccion(l: &Lugar) -> String {
    match l {
        Lugar::Carpeta(p) | Lugar::Busqueda(p, _) => p.to_string_lossy().into_owned(),
        Lugar::Shell(n) if !n.starts_with("::") => n.clone(),
        _ => nombre(l),
    }
}

/// Lo que se le pasa a Windows para abrir operaciones en este lugar.
pub fn ruta_de_carpeta(l: &Lugar) -> Option<PathBuf> {
    match l {
        Lugar::Carpeta(p) | Lugar::Busqueda(p, _) => Some(p.clone()),
        _ => None,
    }
}

pub fn padre(l: &Lugar) -> Option<Lugar> {
    match l {
        Lugar::Carpeta(p) => Some(match p.parent() {
            Some(x) if !x.as_os_str().is_empty() => Lugar::Carpeta(x.to_owned()),
            _ => Lugar::EsteEquipo,
        }),
        Lugar::Shell(n) => {
            let padre = elemento_shell(n).and_then(|e| unsafe { e.GetParent().ok() });
            Some(match padre {
                Some(p) => match nombre_shell(&p, SIGDN_FILESYSPATH) {
                    Some(r) if Path::new(&r).is_dir() => Lugar::Carpeta(r.into()),
                    _ => match nombre_shell(&p, SIGDN_DESKTOPABSOLUTEPARSING) {
                        Some(x) if x != EQUIPO && x.len() > 2 => Lugar::Shell(x),
                        _ => Lugar::EsteEquipo,
                    },
                },
                None => Lugar::EsteEquipo,
            })
        }
        Lugar::Busqueda(p, _) => Some(Lugar::Carpeta(p.clone())),
        Lugar::EsteEquipo | Lugar::Inicio | Lugar::Galeria => None,
    }
}

/// Los tramos de la barra de direcciones.
pub fn migas(l: &Lugar, conocidas: &[PathBuf]) -> Vec<(String, Lugar)> {
    match l {
        Lugar::Carpeta(p) | Lugar::Busqueda(p, _) => {
            let mut v = Vec::new();
            let mut actual = Some(p.as_path());
            let mut desde_conocida = false;
            while let Some(a) = actual {
                if a.as_os_str().is_empty() {
                    break;
                }
                v.push((nombre_visible(a), Lugar::Carpeta(a.to_owned())));
                // Las carpetas del usuario empiezan la ruta, como en el original.
                if conocidas.iter().any(|c| c == a) {
                    desde_conocida = true;
                    break;
                }
                actual = a.parent();
            }
            if !desde_conocida {
                v.push(("Este equipo".into(), Lugar::EsteEquipo));
            }
            v.reverse();
            if let Lugar::Busqueda(..) = l {
                v.push((nombre(l), l.clone()));
            }
            v
        }
        Lugar::Shell(_) => {
            let mut v = vec![(nombre(l), l.clone())];
            let mut actual = l.clone();
            for _ in 0..16 {
                match padre(&actual) {
                    Some(Lugar::Carpeta(p)) => {
                        let mut base = migas(&Lugar::Carpeta(p), conocidas);
                        base.extend(v.into_iter().rev());
                        return base;
                    }
                    Some(x @ Lugar::Shell(_)) => {
                        v.push((nombre(&x), x.clone()));
                        actual = x;
                    }
                    _ => break,
                }
            }
            v.push(("Este equipo".into(), Lugar::EsteEquipo));
            v.reverse();
            v
        }
        _ => vec![(nombre(l), l.clone())],
    }
}

/// Una carpeta del disco. Solo llama a Windows para lo que no está en la propia entrada.
pub fn listar_carpeta(ruta: &Path) -> std::io::Result<Vec<Entrada>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(ruta)? {
        let Ok(e) = e else { continue };
        let Ok(m) = e.metadata() else { continue };
        let atributos = m.file_attributes();
        // Ocultos de sistema: nunca se muestran.
        if atributos & 0x6 == 0x6 {
            continue;
        }
        v.push(entrada_de(e.path(), e.file_name().to_string_lossy().into_owned(), &m));
    }
    Ok(v)
}

pub fn entrada_de(ruta: PathBuf, nombre: String, m: &std::fs::Metadata) -> Entrada {
    let atributos = m.file_attributes();
    let carpeta = atributos & 0x10 != 0;
    let ext = if carpeta { String::new() } else { extension(&ruta) };
    // Las carpetas personalizadas (icono o nombre propio) van marcadas como solo lectura o de sistema.
    let especial = carpeta && atributos & 0x5 != 0;
    let mostrado = especial.then(|| nombre_visible(&ruta)).filter(|n| *n != nombre);
    Entrada {
        tipo: if carpeta { "Carpeta de archivos".into() } else { tipo_de(&ext) },
        tamano: (!carpeta).then_some(m.len()),
        modificado: m.last_write_time(),
        oculto: atributos & 0x2 != 0,
        icono_propio: especial || matches!(ext.as_str(), "exe" | "lnk" | "ico" | "url" | "cur" | "scr" | "msi"),
        espacio: None,
        origen: None,
        mostrado,
        carpeta,
        nombre,
        ruta,
    }
}

/// Espacio total y libre de una unidad.
pub fn espacio(ruta: &Path) -> Option<(u64, u64)> {
    let (mut total, mut libre) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(ruta), Some(&mut libre), Some(&mut total), None).ok()? };
    Some((total, libre))
}

/// Las carpetas de Acceso rápido de Windows (ancladas y frecuentes).
pub const FRECUENTES: &str = "shell:::{3936E9E4-D92C-4EEE-A85A-BC16D5EA0819}";

/// Las de Acceso rápido, en el orden de Windows, y si cada una está anclada.
pub fn acceso_rapido() -> Vec<(PathBuf, bool)> {
    let mut clave = PROPERTYKEY::default();
    let hay_clave = unsafe { PSGetPropertyKeyFromName(windows::core::w!("System.Home.IsPinned"), &mut clave) }.is_ok();
    hijos_shell(FRECUENTES)
        .unwrap_or_default()
        .iter()
        .filter_map(|h| {
            let ruta = PathBuf::from(nombre_shell(h, SIGDN_FILESYSPATH)?);
            let anclada = hay_clave && h.cast::<IShellItem2>().is_ok_and(|h| unsafe { h.GetBool(&clave) }.is_ok_and(|b| b.as_bool()));
            ruta.is_dir().then_some((ruta, anclada))
        })
        .collect()
}

/// Los hijos de una carpeta de Windows (virtual o real).
pub fn hijos_shell(nombre: &str) -> windows::core::Result<Vec<IShellItem>> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(nombre), None::<&IBindCtx>)?;
        let enumerador: IEnumShellItems = item.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)?;
        let mut v = Vec::new();
        loop {
            let mut h = [None];
            let mut n = 0;
            if enumerador.Next(&mut h, Some(&mut n)).is_err() || n == 0 {
                return Ok(v);
            }
            v.extend(h[0].take());
        }
    }
}

fn entrada_shell(e: &IShellItem) -> Option<Entrada> {
    unsafe {
        let visible = nombre_shell(e, SIGDN_NORMALDISPLAY)?;
        let ruta = nombre_shell(e, SIGDN_DESKTOPABSOLUTEPARSING)?;
        let atributos = e.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM | SFGAO_HIDDEN).unwrap_or_default();
        let carpeta = atributos & SFGAO_FOLDER != Default::default() && atributos & SFGAO_STREAM == Default::default();
        let mut entrada = Entrada {
            nombre: visible,
            ruta: ruta.into(),
            carpeta,
            oculto: atributos & SFGAO_HIDDEN != Default::default(),
            icono_propio: true,
            ..Default::default()
        };
        if let Ok(e2) = e.cast::<IShellItem2>() {
            entrada.tamano = if carpeta { None } else { e2.GetUInt64(&PKEY_Size).ok() };
            entrada.modificado = fecha_de(&e2, &PKEY_DateModified);
            entrada.tipo = e2.GetString(&PKEY_ItemTypeText).map(|p| tomar(p)).unwrap_or_default();
        }
        Some(entrada)
    }
}

pub fn listar_shell(nombre: &str) -> windows::core::Result<Vec<Entrada>> {
    let hijos = hijos_shell(nombre)?;
    if nombre != PAPELERA {
        return Ok(hijos.iter().filter_map(entrada_shell).collect());
    }
    // La papelera: nombre suelto, de dónde salió y cuándo se borró.
    Ok(hijos
        .iter()
        .filter_map(|h| {
            let mut e = entrada_shell(h)?;
            let h2 = h.cast::<IShellItem2>().ok()?;
            e.origen = unsafe { h2.GetString(&DE_DONDE) }.ok().map(|p| unsafe { tomar(p) });
            e.modificado = fecha_de(&h2, &CUANDO);
            e.nombre = nombre_suelto(&e.nombre);
            Some(e)
        })
        .collect())
}

/// El último tramo de un nombre que Windows da con la ruta entera.
pub fn nombre_suelto(n: &str) -> String {
    Path::new(n).file_name().map_or_else(|| n.to_owned(), |f| f.to_string_lossy().into_owned())
}

/// Las unidades y los dispositivos (teléfonos incluidos) de "Este equipo".
pub fn listar_equipo() -> Vec<Entrada> {
    let Ok(hijos) = hijos_shell(EQUIPO) else { return Vec::new() };
    let mut v = Vec::new();
    for h in hijos {
        let Some(mut e) = entrada_shell(&h) else { continue };
        match nombre_shell(&h, SIGDN_FILESYSPATH) {
            Some(r) if r.len() == 3 && r.ends_with(":\\") => {
                e.ruta = r.into();
                e.espacio = espacio(&e.ruta);
                e.tamano = e.espacio.map(|x| x.0);
                e.carpeta = true;
                v.push(e);
            }
            // Las carpetas del usuario no se repiten aquí.
            Some(r) if !r.starts_with("\\\\?\\") && Path::new(&r).is_dir() => {}
            _ => {
                e.carpeta = true;
                v.push(e);
            }
        }
    }
    v
}

/// Fecha y hora locales como las del Explorador ("29/12/2026 22:51").
pub fn fecha_texto(filetime: u64) -> String {
    if filetime == 0 {
        return String::new();
    }
    let ft = FILETIME { dwLowDateTime: filetime as u32, dwHighDateTime: (filetime >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let (mut f, mut h) = ([0u16; 40], [0u16; 40]);
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
        GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&local), PCWSTR::null(), Some(&mut f), PCWSTR::null());
        GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&local), PCWSTR::null(), Some(&mut h));
    }
    format!("{} {}", utf16(&f), utf16(&h))
}

/// "diciembre de 2026", para agrupar las fotos.
pub fn mes_texto(filetime: u64) -> String {
    let ft = FILETIME { dwLowDateTime: filetime as u32, dwHighDateTime: (filetime >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let mut f = [0u16; 60];
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
        GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&local), windows::core::w!("MMMM 'de' yyyy"), Some(&mut f), PCWSTR::null());
    }
    utf16(&f)
}

/// "12 bytes", "479 KB", "1,52 MB".
pub fn tamano_texto(n: u64) -> String {
    if n < 1024 {
        return format!("{n} bytes");
    }
    let mut v = n as f64 / 1024.0;
    let mut i = 0;
    while v >= 1000.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    let unidad = ["KB", "MB", "GB", "TB", "PB"][i];
    // Tres cifras significativas, cortadas (no redondeadas), como Windows.
    let texto = if v >= 100.0 {
        format!("{}", v.floor())
    } else if v >= 10.0 {
        format!("{:.1}", (v * 10.0).floor() / 10.0)
    } else {
        format!("{:.2}", (v * 100.0).floor() / 100.0)
    };
    format!("{} {unidad}", texto.replace('.', ","))
}

/// Comparación "natural": los números cuentan como números ("foto2" antes que "foto10").
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b) = (HSTRING::from(a), HSTRING::from(b));
    let r = unsafe { StrCmpLogicalW(&a, &b) };
    r.cmp(&0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tamanos_como_el_explorador() {
        assert_eq!(tamano_texto(12), "12 bytes");
        assert_eq!(tamano_texto(490_496), "479 KB");
        assert_eq!(tamano_texto(1_594_000), "1,52 MB");
        assert_eq!(tamano_texto(10 * 1024 * 1024), "10,0 MB");
    }

    #[test]
    fn nombres_visibles_y_orden_natural() {
        let e = Entrada { nombre: "a.tar.gz".into(), ruta: "C:\\a.tar.gz".into(), ..Default::default() };
        assert_eq!(e.visible(false), "a.tar");
        assert_eq!(e.visible(true), "a.tar.gz");
        assert_eq!(natural("foto2", "foto10"), std::cmp::Ordering::Less);
    }

    #[test]
    fn subir_desde_la_raiz_lleva_al_equipo() {
        assert_eq!(padre(&Lugar::Carpeta("C:\\".into())), Some(Lugar::EsteEquipo));
        assert_eq!(padre(&Lugar::Carpeta("C:\\a\\b".into())), Some(Lugar::Carpeta("C:\\a".into())));
    }
}
