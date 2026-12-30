//! Lo que el reproductor guarda: ajustes, recientes y listas (como .m3u8).
//! Todo en `%LOCALAPPDATA%\SuiteRust\Reproductor`, o donde diga `SUITE_DATOS` (para las pruebas).
use std::path::{Path, PathBuf};

pub fn carpeta() -> PathBuf {
    let base = std::env::var_os("SUITE_DATOS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("SuiteRust"));
    base.join("Reproductor")
}

/// Escribe en un temporal y lo renombra: nunca queda un archivo a medias.
pub fn escribir(ruta: &Path, texto: &str) {
    if let Some(p) = ruta.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let temporal = ruta.with_extension("tmp");
    if std::fs::write(&temporal, texto).is_ok() {
        let _ = std::fs::rename(&temporal, ruta);
    }
}

fn lineas(ruta: &Path) -> Vec<String> {
    std::fs::read_to_string(ruta).unwrap_or_default().trim_start_matches('\u{feff}').lines().map(str::to_owned).collect()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Ajustes {
    /// Vacías = las carpetas Música y Videos del usuario.
    pub musica: Vec<PathBuf>,
    pub videos: Vec<PathBuf>,
    pub recordar: bool,
    pub volumen: f64,
    pub silencio: bool,
    pub aleatorio: bool,
    /// 0 no, 1 todo, 2 una.
    pub repetir: u8,
    pub enfasis: usize,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes { musica: Vec::new(), videos: Vec::new(), recordar: true, volumen: 1.0, silencio: false, aleatorio: false, repetir: 0, enfasis: 0 }
    }
}

impl Ajustes {
    pub fn leer() -> Ajustes {
        Self::de(&lineas(&carpeta().join("ajustes.txt")))
    }

    fn de(lineas: &[String]) -> Ajustes {
        let mut a = Ajustes::default();
        for (clave, v) in lineas.iter().filter_map(|l| l.split_once('=')) {
            match clave {
                "musica" => a.musica.push(v.into()),
                "videos" => a.videos.push(v.into()),
                "recordar" => a.recordar = v == "1",
                "volumen" => a.volumen = v.parse().unwrap_or(1.0f64).clamp(0.0, 1.0),
                "silencio" => a.silencio = v == "1",
                "aleatorio" => a.aleatorio = v == "1",
                "repetir" => a.repetir = v.parse().unwrap_or(0),
                "enfasis" => a.enfasis = v.parse().unwrap_or(0),
                _ => {}
            }
        }
        a
    }

    fn texto(&self) -> String {
        let mut t = format!(
            "recordar={}\nvolumen={}\nsilencio={}\naleatorio={}\nrepetir={}\nenfasis={}\n",
            self.recordar as u8, self.volumen, self.silencio as u8, self.aleatorio as u8, self.repetir, self.enfasis
        );
        for (clave, lista) in [("musica", &self.musica), ("videos", &self.videos)] {
            for p in lista {
                t.push_str(&format!("{clave}={}\n", p.display()));
            }
        }
        t
    }

    pub fn guardar(&self) {
        escribir(&carpeta().join("ajustes.txt"), &self.texto());
    }
}

const MAX_RECIENTES: usize = 40;

pub fn leer_recientes() -> Vec<PathBuf> {
    lineas(&carpeta().join("recientes.txt")).iter().filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}

pub fn guardar_recientes(r: &[PathBuf]) {
    let t: String = r.iter().map(|p| format!("{}\n", p.display())).collect();
    escribir(&carpeta().join("recientes.txt"), &t);
}

/// La pone primera, sin repetir.
pub fn recordar(recientes: &mut Vec<PathBuf>, ruta: &Path) {
    recientes.retain(|r| r != ruta);
    recientes.insert(0, ruta.to_owned());
    recientes.truncate(MAX_RECIENTES);
}

pub struct ListaDe {
    pub nombre: String,
    pub pistas: Vec<PathBuf>,
}

fn archivo_de(nombre: &str) -> PathBuf {
    carpeta().join("listas").join(format!("{nombre}.m3u8"))
}

/// Quita lo que no puede ir en un nombre de archivo.
pub fn nombre_valido(nombre: &str) -> String {
    let limpio: String = nombre.chars().filter(|c| !c.is_control() && !"\\/:*?\"<>|".contains(*c)).collect();
    limpio.trim().trim_end_matches('.').chars().take(100).collect()
}

pub fn leer_listas() -> Vec<ListaDe> {
    let mut v: Vec<ListaDe> = std::fs::read_dir(carpeta().join("listas"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("m3u8")))
        .map(|e| ListaDe {
            nombre: e.path().file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            pistas: lineas(&e.path()).iter().filter(|l| !l.is_empty() && !l.starts_with('#')).map(PathBuf::from).collect(),
        })
        .collect();
    v.sort_by_key(|l| l.nombre.to_lowercase());
    v
}

pub fn guardar_lista(l: &ListaDe) {
    let mut t = String::from("#EXTM3U\n");
    for p in &l.pistas {
        t.push_str(&format!("{}\n", p.display()));
    }
    escribir(&archivo_de(&l.nombre), &t);
}

pub fn borrar_lista(nombre: &str) {
    let _ = std::fs::remove_file(archivo_de(nombre));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_ajustes_vuelven_iguales() {
        let a = Ajustes { musica: vec!["C:\\Música=1".into()], volumen: 0.25, repetir: 2, recordar: false, ..Default::default() };
        assert_eq!(Ajustes::de(&a.texto().lines().map(str::to_owned).collect::<Vec<_>>()), a);
    }

    #[test]
    fn nombres_de_lista_y_recientes() {
        assert_eq!(nombre_valido("  a/b:c?. "), "abc");
        let mut r = vec![PathBuf::from("a"), PathBuf::from("b")];
        recordar(&mut r, Path::new("b"));
        assert_eq!(r, [PathBuf::from("b"), PathBuf::from("a")]);
    }
}
