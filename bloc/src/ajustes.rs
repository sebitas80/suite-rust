//! Lo que se recuerda entre usos (junto a la sesión).
use crate::archivo;
use crate::imprimir::{MARGENES, Margenes};
use kit::parrafo::Fuente;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub struct Ajustes {
    /// 0 el del sistema, 1 claro, 2 oscuro.
    pub tema: u8,
    pub familia: String,
    pub negrita: bool,
    pub cursiva: bool,
    pub puntos: f32,
    pub ajuste: bool,
    pub barra_estado: bool,
    /// Al abrir: seguir con lo de la última vez.
    pub continuar: bool,
    pub zoom: u32,
    pub margenes: Margenes,
    pub recientes: Vec<PathBuf>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes { tema: 0, familia: "Consolas".into(), negrita: false, cursiva: false, puntos: 11.0, ajuste: true, barra_estado: true, continuar: true, zoom: 100, margenes: MARGENES, recientes: Vec::new() }
    }
}

impl Ajustes {
    /// La letra del editor, con el zoom puesto.
    pub fn fuente(&self) -> Fuente {
        Fuente { familia: self.familia.clone(), tam: self.puntos * 96.0 / 72.0 * self.zoom as f32 / 100.0, negrita: self.negrita, cursiva: self.cursiva }
    }

    pub fn recordar(&mut self, ruta: &Path) {
        self.recientes.retain(|r| !r.as_os_str().eq_ignore_ascii_case(ruta.as_os_str()));
        self.recientes.insert(0, ruta.to_path_buf());
        self.recientes.truncate(10);
    }

    pub fn leer() -> Ajustes {
        Self::de(&std::fs::read_to_string(archivo::carpeta().join("ajustes.txt")).unwrap_or_default())
    }

    fn de(texto: &str) -> Ajustes {
        let mut a = Ajustes::default();
        for (clave, v) in texto.lines().filter_map(|l| l.split_once('=')) {
            match clave {
                "tema" => a.tema = v.parse().unwrap_or(0).min(2),
                "familia" if !v.is_empty() => a.familia = v.into(),
                "negrita" => a.negrita = v == "1",
                "cursiva" => a.cursiva = v == "1",
                "puntos" => a.puntos = v.parse().unwrap_or(11.0f32).clamp(6.0, 96.0),
                "ajuste" => a.ajuste = v == "1",
                "barra_estado" => a.barra_estado = v == "1",
                "continuar" => a.continuar = v == "1",
                "zoom" => a.zoom = v.parse().unwrap_or(100u32).clamp(10, 500),
                "margenes" => {
                    let n: Vec<i32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if let Ok(m) = n.try_into() {
                        a.margenes = m;
                    }
                }
                "reciente" => a.recientes.push(v.into()),
                _ => {}
            }
        }
        a
    }

    fn texto(&self) -> String {
        let m = self.margenes;
        let mut t = format!(
            "tema={}\nfamilia={}\nnegrita={}\ncursiva={}\npuntos={}\najuste={}\nbarra_estado={}\ncontinuar={}\nzoom={}\nmargenes={},{},{},{}\n",
            self.tema, self.familia, self.negrita as u8, self.cursiva as u8, self.puntos, self.ajuste as u8, self.barra_estado as u8, self.continuar as u8, self.zoom, m[0], m[1], m[2], m[3]
        );
        for r in &self.recientes {
            t += &format!("reciente={}\n", r.display());
        }
        t
    }

    pub fn guardar(&self) {
        let carpeta = archivo::carpeta();
        if std::fs::create_dir_all(&carpeta).is_ok() {
            let _ = archivo::escribir(&carpeta.join("ajustes.txt"), self.texto().as_bytes());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let mut a = Ajustes { tema: 2, familia: "Cascadia Mono".into(), negrita: true, puntos: 14.0, ajuste: false, zoom: 130, margenes: [1, 2, 3, 4], ..Default::default() };
        a.recordar(Path::new("C:\\a.txt"));
        a.recordar(Path::new("C:\\b.txt"));
        a.recordar(Path::new("c:\\A.TXT"));
        assert_eq!(a.recientes.len(), 2);
        assert_eq!(Ajustes::de(&a.texto()), a);
        assert_eq!(Ajustes::de("basura\npuntos=abc"), Ajustes::default());
    }
}
