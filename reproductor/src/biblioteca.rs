//! La biblioteca: recorre las carpetas en otro hilo y lee las etiquetas con el sistema de
//! propiedades de Windows. Se guarda en disco para no releer lo que no cambió.
use crate::datos;
use kit::ventana::avisar;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::UNIX_EPOCH;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToStringAlloc, PropVariantToUInt64};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::PropertiesSystem::{GPS_DEFAULT, GPS_READWRITE, IPropertyStore, PSCoerceToCanonicalValue, SHGetPropertyStoreFromParsingName};
use windows::core::{HSTRING, Result};

pub const AUDIO: &[&str] = &["mp3", "m4a", "aac", "wav", "flac", "wma", "ogg", "opus", "mka", "m4b", "aiff", "aif"];
pub const VIDEO: &[&str] = &["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "mpg", "mpeg", "3gp", "ts", "m2ts"];

fn extension(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

pub fn es_video(p: &Path) -> bool {
    VIDEO.contains(&extension(p).as_str())
}

pub fn es_multimedia(p: &Path) -> bool {
    AUDIO.contains(&extension(p).as_str()) || es_video(p)
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pista {
    pub ruta: PathBuf,
    pub titulo: String,
    pub artista: String,
    pub album: String,
    pub genero: String,
    pub anio: u32,
    pub numero: u32,
    pub segundos: u32,
    pub tamano: u64,
    pub modificado: u64,
}

impl Pista {
    /// Sin leer nada: el nombre del archivo como título.
    pub fn simple(ruta: &Path) -> Pista {
        Pista { ruta: ruta.to_owned(), titulo: nombre_de(ruta), ..Default::default() }
    }

    pub fn video(&self) -> bool {
        es_video(&self.ruta)
    }

    fn linea(&self) -> String {
        let limpio = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            self.ruta.display(), self.tamano, self.modificado, self.segundos, self.anio, self.numero,
            limpio(&self.titulo), limpio(&self.artista), limpio(&self.album), limpio(&self.genero)
        )
    }

    fn de_linea(l: &str) -> Option<Pista> {
        let c: Vec<&str> = l.split('\t').collect();
        (c.len() == 10).then(|| Pista {
            ruta: c[0].into(),
            tamano: c[1].parse().unwrap_or(0),
            modificado: c[2].parse().unwrap_or(0),
            segundos: c[3].parse().unwrap_or(0),
            anio: c[4].parse().unwrap_or(0),
            numero: c[5].parse().unwrap_or(0),
            titulo: c[6].into(),
            artista: c[7].into(),
            album: c[8].into(),
            genero: c[9].into(),
        })
    }
}

pub fn nombre_de(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn texto(almacen: &IPropertyStore, clave: &PROPERTYKEY) -> String {
    unsafe {
        let Ok(v) = almacen.GetValue(clave) else { return String::new() };
        let Ok(p) = PropVariantToStringAlloc(&v) else { return String::new() };
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn numero(almacen: &IPropertyStore, clave: &PROPERTYKEY) -> u64 {
    unsafe { almacen.GetValue(clave).ok().and_then(|v| PropVariantToUInt64(&v).ok()).unwrap_or(0) }
}

/// Las etiquetas de un archivo.
pub fn leer(ruta: &Path) -> Pista {
    let mut p = Pista::simple(ruta);
    if let Ok(m) = std::fs::metadata(ruta) {
        p.tamano = m.len();
        p.modificado = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    }
    let almacen: Result<IPropertyStore> = unsafe { SHGetPropertyStoreFromParsingName(&HSTRING::from(ruta), None, GPS_DEFAULT) };
    let Ok(a) = almacen else { return p };
    let titulo = texto(&a, &PKEY_Title);
    if !titulo.is_empty() {
        p.titulo = titulo;
    }
    p.artista = texto(&a, &PKEY_Music_Artist);
    p.album = texto(&a, &PKEY_Music_AlbumTitle);
    p.genero = texto(&a, &PKEY_Music_Genre);
    p.anio = numero(&a, &PKEY_Media_Year) as u32;
    p.numero = numero(&a, &PKEY_Music_TrackNumber) as u32;
    // La duración viene en unidades de 100 ns.
    p.segundos = (numero(&a, &PKEY_Media_Duration) / 10_000_000) as u32;
    p
}

/// Guarda las etiquetas en el archivo. Falla si el formato no las admite o el archivo está en uso.
pub fn escribir_etiquetas(p: &Pista) -> Result<()> {
    unsafe {
        let a: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(p.ruta.as_path()), None, GPS_READWRITE)?;
        let numero = |n: u32| if n == 0 { PROPVARIANT::default() } else { PROPVARIANT::from(n) };
        let valores = [
            (PKEY_Title, PROPVARIANT::from(p.titulo.as_str())),
            (PKEY_Music_Artist, PROPVARIANT::from(p.artista.as_str())),
            (PKEY_Music_AlbumTitle, PROPVARIANT::from(p.album.as_str())),
            (PKEY_Music_Genre, PROPVARIANT::from(p.genero.as_str())),
            (PKEY_Media_Year, numero(p.anio)),
            (PKEY_Music_TrackNumber, numero(p.numero)),
        ];
        for (clave, mut v) in valores {
            // Artista y género son listas: Windows convierte el texto a la forma que espera.
            let _ = PSCoerceToCanonicalValue(&clave, &mut v);
            a.SetValue(&clave, &v)?;
        }
        a.Commit()
    }
}

fn recorrer(carpeta: &Path, videos: bool, salida: &mut Vec<PathBuf>, hondo: u32) {
    let Ok(entradas) = std::fs::read_dir(carpeta) else { return };
    for e in entradas.flatten() {
        let Ok(tipo) = e.file_type() else { continue };
        let ruta = e.path();
        if tipo.is_dir() {
            if hondo < 12 {
                recorrer(&ruta, videos, salida, hondo + 1);
            }
        } else if es_multimedia(&ruta) && es_video(&ruta) == videos {
            salida.push(ruta);
        }
    }
}

enum Mensaje {
    Lote(Vec<Pista>),
    Fin,
}

pub struct Biblioteca {
    /// Música y video juntos.
    pub pistas: Vec<Pista>,
    pub buscando: bool,
    recibe: Receiver<Mensaje>,
    manda: Sender<Mensaje>,
    /// Lo que va llegando de un recorrido nuevo.
    nuevas: Vec<Pista>,
}

fn archivo() -> PathBuf {
    datos::carpeta().join("biblioteca.tsv")
}

impl Biblioteca {
    /// Empieza con lo guardado la última vez.
    pub fn abrir() -> Biblioteca {
        let (manda, recibe) = channel();
        let pistas = std::fs::read_to_string(archivo()).unwrap_or_default().lines().filter_map(Pista::de_linea).collect();
        Biblioteca { pistas, buscando: false, recibe, manda, nuevas: Vec::new() }
    }

    /// Recorre las carpetas; avisa a la ventana con `aviso` a medida que hay novedades.
    pub fn actualizar(&mut self, ventana: isize, aviso: u32, musica: Vec<PathBuf>, videos: Vec<PathBuf>) {
        if self.buscando {
            return;
        }
        self.buscando = true;
        self.nuevas.clear();
        let manda = self.manda.clone();
        let conocidas: HashMap<PathBuf, Pista> = self.pistas.iter().map(|p| (p.ruta.clone(), p.clone())).collect();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut rutas = Vec::new();
            for c in &musica {
                recorrer(c, false, &mut rutas, 0);
            }
            for c in &videos {
                recorrer(c, true, &mut rutas, 0);
            }
            rutas.sort();
            rutas.dedup();
            let mut lote = Vec::new();
            let mut desde = std::time::Instant::now();
            for ruta in rutas {
                let m = std::fs::metadata(&ruta).ok();
                let tamano = m.as_ref().map_or(0, |m| m.len());
                let fecha = m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                lote.push(match conocidas.get(&ruta) {
                    Some(p) if p.tamano == tamano && p.modificado == fecha => p.clone(),
                    _ => leer(&ruta),
                });
                if desde.elapsed().as_millis() > 300 {
                    let _ = manda.send(Mensaje::Lote(std::mem::take(&mut lote)));
                    avisar(ventana, aviso);
                    desde = std::time::Instant::now();
                }
            }
            let _ = manda.send(Mensaje::Lote(lote));
            let _ = manda.send(Mensaje::Fin);
            avisar(ventana, aviso);
        });
    }

    /// Recoge lo que mandó el hilo; devuelve si cambió la lista.
    pub fn recibir(&mut self) -> bool {
        let mut cambio = false;
        while let Ok(m) = self.recibe.try_recv() {
            match m {
                Mensaje::Lote(l) => {
                    self.nuevas.extend(l);
                    // La primera vez se va mostrando lo que llega.
                    if self.pistas.len() < self.nuevas.len() {
                        self.pistas.clone_from(&self.nuevas);
                        cambio = true;
                    }
                }
                Mensaje::Fin => {
                    self.pistas = std::mem::take(&mut self.nuevas);
                    self.buscando = false;
                    cambio = true;
                    self.guardar();
                }
            }
        }
        cambio
    }

    pub fn guardar(&self) {
        let t: String = self.pistas.iter().map(Pista::linea).collect();
        datos::escribir(&archivo(), &t);
    }

    pub fn buscar(&self, ruta: &Path) -> Option<&Pista> {
        self.pistas.iter().find(|p| p.ruta == ruta)
    }

    pub fn quitar(&mut self, ruta: &Path) {
        self.pistas.retain(|p| p.ruta != ruta);
        self.guardar();
    }

    pub fn poner(&mut self, p: Pista) {
        if let Some(v) = self.pistas.iter_mut().find(|v| v.ruta == p.ruta) {
            *v = p;
            self.guardar();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_linea_guardada_vuelve_igual() {
        let p = Pista { ruta: "C:\\a\\b.mp3".into(), titulo: "t\tu".into(), artista: "a".into(), album: String::new(), genero: "g".into(), anio: 2024, numero: 3, segundos: 61, tamano: 10, modificado: 20 };
        let v = Pista::de_linea(p.linea().trim_end_matches('\n')).unwrap();
        assert_eq!(v, Pista { titulo: "t u".into(), ..p });
    }

    #[test]
    fn distingue_audio_de_video() {
        assert!(es_multimedia(Path::new("a.MP3")) && !es_video(Path::new("a.mp3")));
        assert!(es_video(Path::new("a.Mkv")));
        assert!(!es_multimedia(Path::new("a.txt")));
    }
}
