//! Leer y guardar respetando la codificación, y la sesión que se recupera al volver a abrir.
//! La sesión va en `%LOCALAPPDATA%\SuiteRust\Bloc` (o donde diga `SUITE_DATOS`, para las pruebas).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{FALSE, TRUE};
use windows::Win32::Globalization::{GetACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte};
use windows::Win32::Storage::FileSystem::{REPLACE_FILE_FLAGS, ReplaceFileW};
use windows::core::{BOOL, HSTRING, PCSTR};

/// Más grande que esto no se abre: entero en memoria dejaría la app sin responder.
const MAXIMO: u64 = 256 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Codificacion {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Ansi,
}

impl Codificacion {
    const TODAS: [Codificacion; 5] = [Codificacion::Utf8, Codificacion::Utf8Bom, Codificacion::Utf16Le, Codificacion::Utf16Be, Codificacion::Ansi];

    pub fn nombre(self) -> &'static str {
        match self {
            Codificacion::Utf8 => "UTF-8",
            Codificacion::Utf8Bom => "UTF-8 con BOM",
            Codificacion::Utf16Le => "UTF-16 LE",
            Codificacion::Utf16Be => "UTF-16 BE",
            Codificacion::Ansi => "ANSI",
        }
    }
    fn numero(self) -> usize {
        Self::TODAS.iter().position(|&c| c == self).unwrap_or(0)
    }
}

/// La página de códigos "ANSI" del sistema; si Windows usa UTF-8, la occidental de siempre.
fn pagina() -> u32 {
    match unsafe { GetACP() } {
        65001 => 1252,
        p => p,
    }
}

fn de_utf16(bytes: &[u8], orden: fn([u8; 2]) -> u16) -> String {
    let unidades: Vec<u16> = bytes.chunks(2).map(|c| orden([c[0], c.get(1).copied().unwrap_or(0)])).collect();
    String::from_utf16_lossy(&unidades)
}

pub fn decodificar(bytes: &[u8]) -> (String, Codificacion) {
    if let Some(r) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(r).into_owned(), Codificacion::Utf8Bom);
    }
    if let Some(r) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return (de_utf16(r, u16::from_le_bytes), Codificacion::Utf16Le);
    }
    if let Some(r) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return (de_utf16(r, u16::from_be_bytes), Codificacion::Utf16Be);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return (s.to_string(), Codificacion::Utf8);
    }
    let texto = unsafe {
        let n = MultiByteToWideChar(pagina(), MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        let mut w = vec![0u16; n.max(0) as usize];
        MultiByteToWideChar(pagina(), MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut w));
        String::from_utf16_lossy(&w)
    };
    (texto, Codificacion::Ansi)
}

/// `None` si es ANSI y hay letras que se perderían.
pub fn codificar(texto: &str, c: Codificacion) -> Option<Vec<u8>> {
    let utf16 = |orden: fn(u16) -> [u8; 2], marca: [u8; 2]| marca.into_iter().chain(texto.encode_utf16().flat_map(orden)).collect();
    Some(match c {
        Codificacion::Utf8 => texto.as_bytes().to_vec(),
        Codificacion::Utf8Bom => [0xEF, 0xBB, 0xBF].into_iter().chain(texto.bytes()).collect(),
        Codificacion::Utf16Le => utf16(u16::to_le_bytes, [0xFF, 0xFE]),
        Codificacion::Utf16Be => utf16(u16::to_be_bytes, [0xFE, 0xFF]),
        Codificacion::Ansi => {
            if texto.is_empty() {
                return Some(Vec::new());
            }
            let w: Vec<u16> = texto.encode_utf16().collect();
            let mut perdidas: BOOL = FALSE;
            unsafe {
                let n = WideCharToMultiByte(pagina(), WC_NO_BEST_FIT_CHARS, &w, None, PCSTR::null(), None);
                let mut salida = vec![0u8; n.max(0) as usize];
                WideCharToMultiByte(pagina(), WC_NO_BEST_FIT_CHARS, &w, Some(&mut salida), PCSTR::null(), Some(&mut perdidas));
                if perdidas == TRUE || salida.is_empty() {
                    return None;
                }
                salida
            }
        }
    })
}

pub fn leer(ruta: &Path) -> Result<(String, Codificacion), String> {
    let datos = std::fs::metadata(ruta).map_err(|e| e.to_string())?;
    if datos.len() > MAXIMO {
        return Err("El archivo es demasiado grande para el Bloc de notas (más de 256 MB).".into());
    }
    Ok(decodificar(&std::fs::read(ruta).map_err(|e| e.to_string())?))
}

/// Guarda sin dejar nunca el archivo a medias: escribe al lado y lo cambia de una vez, conservando
/// permisos y atributos. Si la carpeta no deja crear el de al lado, escribe encima.
pub fn escribir(ruta: &Path, datos: &[u8]) -> std::io::Result<()> {
    let mut nombre = ruta.file_name().unwrap_or_default().to_os_string();
    nombre.push(format!(".{}.tmp", std::process::id()));
    let temporal = ruta.with_file_name(nombre);
    if std::fs::write(&temporal, datos).is_err() {
        return std::fs::write(ruta, datos);
    }
    let hecho = if ruta.exists() {
        if std::fs::metadata(ruta)?.permissions().readonly() {
            let _ = std::fs::remove_file(&temporal);
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "el archivo es de solo lectura"));
        }
        let (a, b) = (HSTRING::from(ruta), HSTRING::from(temporal.as_path()));
        unsafe { ReplaceFileW(&a, &b, None, REPLACE_FILE_FLAGS(0), None, None) }.is_ok()
    } else {
        std::fs::rename(&temporal, ruta).is_ok()
    };
    if hecho {
        return Ok(());
    }
    let r = std::fs::write(ruta, datos);
    let _ = std::fs::remove_file(&temporal);
    r
}

pub fn carpeta() -> PathBuf {
    let base = std::env::var_os("SUITE_DATOS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("SuiteRust"));
    base.join("Bloc")
}

/// Una pestaña tal como queda anotada en la sesión.
#[derive(Default, PartialEq, Debug)]
pub struct Anotada {
    pub id: u64,
    pub ruta: Option<PathBuf>,
    pub codificacion: Codificacion,
    /// Tiene cambios sin guardar (o no tiene archivo): el texto está en la sesión.
    pub propia: bool,
    /// (renglón, byte) del ancla y del cursor.
    pub seleccion: ((usize, usize), (usize, usize)),
    pub arriba: usize,
}

fn texto_de(carpeta: &Path, id: u64) -> PathBuf {
    carpeta.join(format!("texto-{id}.txt"))
}

/// La sesión en disco; recuerda qué textos escribió o leyó, que son los únicos que puede borrar.
#[derive(Default)]
pub struct Sesion {
    carpeta: PathBuf,
    /// id → versión del texto ya escrito.
    escritos: HashMap<u64, u64>,
}

impl Sesion {
    pub fn nueva(carpeta: PathBuf) -> Sesion {
        Sesion { carpeta, escritos: HashMap::new() }
    }

    /// `textos`: los que hay que tener guardados, con su versión (solo se reescriben si cambió).
    pub fn guardar(&mut self, pestanas: &[Anotada], activa: usize, textos: &[(u64, u64, &dyn Fn() -> String)]) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.carpeta)?;
        for (id, version, texto) in textos {
            if self.escritos.get(id) != Some(version) {
                escribir(&texto_de(&self.carpeta, *id), texto().as_bytes())?;
                self.escritos.insert(*id, *version);
            }
        }
        let mut s = format!("activa={activa}\n");
        for p in pestanas {
            let ((a, b), (c, d)) = p.seleccion;
            s += &format!("[pestana]\nid={}\ncodificacion={}\npropia={}\nseleccion={a},{b},{c},{d}\narriba={}\n", p.id, p.codificacion.numero(), p.propia as u8, p.arriba);
            if let Some(r) = &p.ruta {
                s += &format!("ruta={}\n", r.display());
            }
        }
        escribir(&self.carpeta.join("sesion.txt"), s.as_bytes())?;
        // Recién con la lista nueva a salvo se borran los textos que ya no hacen falta.
        let sobran: Vec<u64> = self.escritos.keys().copied().filter(|id| !textos.iter().any(|t| t.0 == *id)).collect();
        for id in sobran {
            let _ = std::fs::remove_file(texto_de(&self.carpeta, id));
            self.escritos.remove(&id);
        }
        Ok(())
    }

    /// Las pestañas anotadas (con su texto, si era propio) y la que estaba a la vista.
    pub fn leer(&mut self) -> (Vec<(Anotada, Option<String>)>, usize) {
        let Ok(lista) = std::fs::read_to_string(self.carpeta.join("sesion.txt")) else { return (self.rescatar(), 0) };
        let (pestanas, activa) = entender(&lista);
        let pestanas = pestanas
            .into_iter()
            .map(|p| {
                let texto = p.propia.then(|| std::fs::read(texto_de(&self.carpeta, p.id)).ok()).flatten();
                let texto = texto.map(|t| {
                    self.escritos.insert(p.id, u64::MAX);
                    String::from_utf8_lossy(&t).into_owned()
                });
                (p, texto)
            })
            .collect();
        (pestanas, activa)
    }

    /// Sin la lista (se dañó o se borró), los textos sueltos vuelven como pestañas sin nombre.
    fn rescatar(&mut self) -> Vec<(Anotada, Option<String>)> {
        let Ok(dir) = std::fs::read_dir(&self.carpeta) else { return Vec::new() };
        let mut salida: Vec<(Anotada, Option<String>)> = dir
            .flatten()
            .filter_map(|e| {
                let id: u64 = e.file_name().to_str()?.strip_prefix("texto-")?.strip_suffix(".txt")?.parse().ok()?;
                let texto = std::fs::read_to_string(e.path()).ok()?;
                self.escritos.insert(id, u64::MAX);
                Some((Anotada { id, propia: true, ..Default::default() }, Some(texto)))
            })
            .collect();
        salida.sort_by_key(|p| p.0.id);
        salida
    }
}

fn entender(lista: &str) -> (Vec<Anotada>, usize) {
    let mut pestanas: Vec<Anotada> = Vec::new();
    let mut activa = 0;
    for linea in lista.lines() {
        if linea == "[pestana]" {
            pestanas.push(Anotada::default());
            continue;
        }
        let Some((clave, v)) = linea.split_once('=') else { continue };
        let Some(p) = pestanas.last_mut() else {
            if clave == "activa" {
                activa = v.parse().unwrap_or(0);
            }
            continue;
        };
        match clave {
            "id" => p.id = v.parse().unwrap_or(0),
            "codificacion" => p.codificacion = v.parse().ok().and_then(|i: usize| Codificacion::TODAS.get(i).copied()).unwrap_or_default(),
            "propia" => p.propia = v == "1",
            "arriba" => p.arriba = v.parse().unwrap_or(0),
            "ruta" => p.ruta = Some(v.into()),
            "seleccion" => {
                let n: Vec<usize> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                if let [a, b, c, d] = n[..] {
                    p.seleccion = ((a, b), (c, d));
                }
            }
            _ => {}
        }
    }
    (pestanas, activa)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn codificaciones_de_ida_y_vuelta() {
        for c in [Codificacion::Utf8, Codificacion::Utf8Bom, Codificacion::Utf16Le, Codificacion::Utf16Be, Codificacion::Ansi] {
            let datos = codificar("año\r\nÑandú", c).unwrap();
            assert_eq!(decodificar(&datos), ("año\r\nÑandú".to_string(), c), "{c:?}");
        }
        assert_eq!(codificar("日本", Codificacion::Ansi), None);
        assert_eq!(decodificar(b"solo ascii").1, Codificacion::Utf8);
        // Un archivo ANSI vuelve a quedar byte por byte igual.
        let ansi: Vec<u8> = (1..=255u8).collect();
        let (texto, c) = decodificar(&ansi);
        assert_eq!((c, codificar(&texto, c)), (Codificacion::Ansi, Some(ansi)));
    }

    #[test]
    fn guardar_reemplaza_sin_dejar_temporales() {
        let dir = std::env::temp_dir().join(format!("suite-bloc-escribir-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("a.txt");
        escribir(&ruta, b"uno").unwrap();
        escribir(&ruta, b"dos").unwrap();
        assert_eq!(std::fs::read(&ruta).unwrap(), b"dos");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn la_sesion_vuelve_igual_y_no_borra_lo_ajeno() {
        let dir = std::env::temp_dir().join(format!("suite-bloc-sesion-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("texto-99.txt"), "de otra sesión").unwrap();
        let pestanas = [
            Anotada { id: 1, propia: true, seleccion: ((0, 1), (2, 3)), arriba: 4, ..Default::default() },
            Anotada { id: 2, ruta: Some("C:\\a b\\c.txt".into()), codificacion: Codificacion::Utf16Le, ..Default::default() },
        ];
        let uno = || "línea\r\notra".to_string();
        let mut s = Sesion::nueva(dir.clone());
        s.guardar(&pestanas, 1, &[(1, 7, &uno)]).unwrap();
        let mut otra = Sesion::nueva(dir.clone());
        let (leidas, activa) = otra.leer();
        assert_eq!(activa, 1);
        assert_eq!(leidas.len(), 2);
        assert_eq!(leidas[0].0, pestanas[0]);
        assert_eq!(leidas[0].1.as_deref(), Some("línea\r\notra"));
        assert_eq!(leidas[1], (Anotada { id: 2, ruta: Some("C:\\a b\\c.txt".into()), codificacion: Codificacion::Utf16Le, ..Default::default() }, None));
        // Al cerrar la primera se borra su texto, pero no el que no es de esta sesión.
        otra.guardar(&pestanas[1..], 0, &[]).unwrap();
        assert!(!dir.join("texto-1.txt").exists());
        assert!(dir.join("texto-99.txt").exists());
        // Sin lista, los textos sueltos se rescatan.
        std::fs::remove_file(dir.join("sesion.txt")).unwrap();
        let (rescatadas, _) = Sesion::nueva(dir.clone()).leer();
        assert_eq!(rescatadas.len(), 1);
        assert_eq!(rescatadas[0].1.as_deref(), Some("de otra sesión"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
