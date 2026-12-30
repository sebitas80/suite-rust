//! Lo que el explorador recuerda (vista, paneles, favoritos) y lo que toma de Windows
//! (Acceso rápido, archivos ocultos y extensiones).
//! En `%LOCALAPPDATA%\SuiteRust\Explorador`, o donde diga `SUITE_DATOS` (para las pruebas).
use crate::vista::Ver;
use kit::shell::carpeta_conocida;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, w};

/// Una opción del Explorador de Windows del usuario.
fn de_windows(valor: &str) -> Option<u32> {
    let (mut dato, mut largo) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            &HSTRING::from(valor),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut dato as *mut u32 as *mut _),
            Some(&mut largo),
        )
    };
    r.is_ok().then_some(dato)
}

/// Las carpetas de Acceso rápido; sin ellas, las del usuario. Un `rapidos.txt` en la carpeta de datos
/// las reemplaza, para que las pruebas y las capturas no muestren las carpetas de este PC.
fn rapidos() -> Vec<(PathBuf, bool)> {
    let v = match std::fs::read_to_string(carpeta().join("rapidos.txt")) {
        Ok(t) => t.lines().filter(|l| !l.is_empty()).map(|l| (PathBuf::from(l), true)).collect(),
        Err(_) => crate::lugar::acceso_rapido(),
    };
    if v.is_empty() { conocidas().into_iter().map(|c| (c, true)).collect() } else { v }
}

pub fn carpeta() -> PathBuf {
    let base = std::env::var_os("SUITE_DATOS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("SuiteRust"));
    base.join("Explorador")
}

fn escribir(ruta: &Path, texto: &str) {
    if let Some(p) = ruta.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let temporal = ruta.with_extension("tmp");
    if std::fs::write(&temporal, texto).is_ok() {
        let _ = std::fs::rename(&temporal, ruta);
    }
}

/// Cómo se ve una carpeta: vista, columna de orden y sentido.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Forma {
    pub ver: Ver,
    pub orden: u8,
    pub ascendente: bool,
    pub grupo: u8,
}

impl Default for Forma {
    fn default() -> Self {
        Forma { ver: Ver::Detalles, orden: 0, ascendente: true, grupo: 0 }
    }
}

pub struct Ajustes {
    pub ocultos: bool,
    pub extensiones: bool,
    pub detalles: bool,
    pub vista_previa: bool,
    pub ancho_panel: f32,
    pub columnas: [f32; 4],
    /// El árbol se despliega solo hasta la carpeta abierta (opción de Windows).
    pub expandir: bool,
    /// Acceso rápido: carpeta y si está anclada.
    pub rapidos: Vec<(PathBuf, bool)>,
    pub favoritos: Vec<PathBuf>,
    formas: HashMap<String, Forma>,
    /// Ocultos y extensiones como están en Windows: solo se guarda lo que se cambie aquí.
    en_windows: [bool; 2],
}

/// Las carpetas del usuario, en el orden en que aparecen ancladas.
pub fn conocidas() -> Vec<PathBuf> {
    [FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos].iter().filter_map(carpeta_conocida).collect()
}

impl Ajustes {
    pub fn leer() -> Ajustes {
        let texto = std::fs::read_to_string(carpeta().join("ajustes.txt")).ok();
        let en_windows = [de_windows("Hidden") == Some(1), de_windows("HideFileExt") == Some(0)];
        let mut a = Ajustes {
            ocultos: en_windows[0],
            extensiones: en_windows[1],
            detalles: false,
            vista_previa: false,
            ancho_panel: 160.0,
            columnas: [272.0, 144.0, 120.0, 80.0],
            expandir: de_windows("NavPaneExpandToCurrentFolder") == Some(1),
            rapidos: rapidos(),
            favoritos: Vec::new(),
            formas: HashMap::new(),
            en_windows,
        };
        let Some(texto) = texto else { return a };
        for (clave, v) in texto.lines().filter_map(|l| l.split_once('=')) {
            match clave {
                "ocultos" => a.ocultos = v == "1",
                "extensiones" => a.extensiones = v == "1",
                "detalles" => a.detalles = v == "1",
                "previa" => a.vista_previa = v == "1",
                "panel" => a.ancho_panel = v.parse().unwrap_or(160.0f32).clamp(100.0, 500.0),
                "columnas" => {
                    for (c, n) in a.columnas.iter_mut().zip(v.split(',')) {
                        *c = n.parse().unwrap_or(*c).clamp(40.0, 900.0);
                    }
                }
                "favorito" => a.favoritos.push(v.into()),
                "forma" => {
                    if let Some((ruta, f)) = v.rsplit_once('|') {
                        let n: Vec<u8> = f.split(',').filter_map(|x| x.parse().ok()).collect();
                        if n.len() == 4 {
                            a.formas.insert(ruta.to_owned(), Forma { ver: Ver::de(n[0]), orden: n[1], ascendente: n[2] == 1, grupo: n[3] });
                        }
                    }
                }
                _ => {}
            }
        }
        a
    }

    pub fn guardar(&self) {
        let c = self.columnas;
        let mut t = format!(
            "detalles={}\nprevia={}\npanel={}\ncolumnas={},{},{},{}\n",
            self.detalles as u8, self.vista_previa as u8, self.ancho_panel, c[0], c[1], c[2], c[3]
        );
        for (clave, valor, de_windows) in [("ocultos", self.ocultos, self.en_windows[0]), ("extensiones", self.extensiones, self.en_windows[1])] {
            if valor != de_windows {
                t.push_str(&format!("{clave}={}\n", valor as u8));
            }
        }
        for p in &self.favoritos {
            t.push_str(&format!("favorito={}\n", p.display()));
        }
        for (ruta, f) in &self.formas {
            t.push_str(&format!("forma={ruta}|{},{},{},{}\n", f.ver as u8, f.orden, f.ascendente as u8, f.grupo));
        }
        escribir(&carpeta().join("ajustes.txt"), &t);
    }

    pub fn forma(&self, lugar: &str) -> Option<Forma> {
        self.formas.get(lugar).copied()
    }

    pub fn recordar_forma(&mut self, lugar: &str, f: Forma) {
        self.formas.insert(lugar.to_owned(), f);
    }

    pub fn anclado(&self, p: &Path) -> bool {
        self.rapidos.iter().any(|(r, anclada)| *anclada && r == p)
    }

    /// Vuelve a leer Acceso rápido (después de anclar o desanclar).
    pub fn leer_rapidos(&mut self) {
        self.rapidos = rapidos();
    }

    pub fn marcar_favorito(&mut self, p: &Path, si: bool) {
        self.favoritos.retain(|x| x != p);
        if si {
            self.favoritos.insert(0, p.to_owned());
        }
        self.guardar();
    }
}
