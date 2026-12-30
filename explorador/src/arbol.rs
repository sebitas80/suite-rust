//! Panel de navegación: Inicio, Galería, carpetas ancladas y el árbol de Este equipo.
use crate::lugar::{self, Lugar};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Fila {
    pub lugar: Lugar,
    pub nombre: String,
    /// Ruta o nombre de Windows del que sale el icono.
    pub icono: String,
    pub nivel: u8,
    /// `None`: no se puede desplegar.
    pub abierta: Option<bool>,
    pub fijada: bool,
    /// Separador antes de esta fila.
    pub separada: bool,
}

#[derive(Default)]
pub struct Arbol {
    abiertas: HashSet<Lugar>,
    hijos: HashMap<Lugar, Vec<(String, PathBuf)>>,
    pub filas: Vec<Fila>,
}

fn subcarpetas(ruta: &std::path::Path, ocultos: bool) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = lugar::listar_carpeta(ruta)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.carpeta && (ocultos || !e.oculto))
        .map(|e| (e.mostrado.clone().unwrap_or(e.nombre), e.ruta))
        .collect();
    v.sort_by(|a, b| lugar::natural(&a.0, &b.0));
    v
}

impl Arbol {
    pub fn nuevo() -> Arbol {
        Arbol { abiertas: HashSet::from([Lugar::EsteEquipo]), ..Default::default() }
    }

    pub fn alternar(&mut self, l: &Lugar) {
        if !self.abiertas.remove(l) {
            self.abiertas.insert(l.clone());
            self.hijos.remove(l);
        }
    }

    /// Despliega las carpetas que llevan hasta una.
    pub fn abrir_hasta(&mut self, ruta: &std::path::Path) {
        for a in ruta.ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()) {
            self.abiertas.insert(Lugar::Carpeta(a.to_owned()));
        }
        self.abiertas.insert(Lugar::EsteEquipo);
    }

    /// Vuelve a leer las carpetas desplegadas.
    pub fn olvidar(&mut self) {
        self.hijos.clear();
    }

    fn hijos_de(&mut self, l: &Lugar, unidades: &[(String, PathBuf)], ocultos: bool) -> Vec<(String, PathBuf)> {
        match l {
            Lugar::EsteEquipo => unidades.to_vec(),
            Lugar::Carpeta(p) => self.hijos.entry(l.clone()).or_insert_with(|| subcarpetas(p, ocultos)).clone(),
            _ => Vec::new(),
        }
    }

    fn agregar(&mut self, nombre: String, ruta: PathBuf, nivel: u8, unidades: &[(String, PathBuf)], ocultos: bool, filas: &mut Vec<Fila>) {
        let icono = ruta.to_string_lossy().into_owned();
        let lugar = Lugar::Carpeta(ruta);
        let abierta = self.abiertas.contains(&lugar);
        filas.push(Fila { lugar: lugar.clone(), nombre, icono, nivel, abierta: Some(abierta), fijada: false, separada: false });
        if abierta && nivel < 12 {
            for (n, r) in self.hijos_de(&lugar, unidades, ocultos) {
                self.agregar(n, r, nivel + 1, unidades, ocultos, filas);
            }
        }
    }

    /// `unidades` son las de Este equipo; `nube` la carpeta de OneDrive si existe.
    pub fn armar(&mut self, rapidos: &[(PathBuf, bool)], unidades: &[(String, PathBuf)], nube: Option<&PathBuf>, ocultos: bool) {
        let mut filas = Vec::new();
        let fija = |lugar: Lugar, nombre: &str, icono: &str| Fila { lugar, nombre: nombre.into(), icono: icono.into(), nivel: 0, abierta: None, fijada: false, separada: false };
        filas.push(fija(Lugar::Inicio, "Inicio", lugar::ICONO_INICIO));
        filas.push(fija(Lugar::Galeria, "Galería", lugar::ICONO_GALERIA));
        if let Some(n) = nube {
            self.agregar(lugar::nombre_visible(n), n.clone(), 0, unidades, ocultos, &mut filas);
        }
        let primera = filas.len();
        for (a, anclada) in rapidos {
            let mut f = fija(Lugar::Carpeta(a.clone()), &lugar::nombre_visible(a), &a.to_string_lossy());
            f.fijada = *anclada;
            filas.push(f);
        }
        if let Some(f) = filas.get_mut(primera) {
            f.separada = true;
        }
        let abierta = self.abiertas.contains(&Lugar::EsteEquipo);
        filas.push(Fila { lugar: Lugar::EsteEquipo, nombre: "Este equipo".into(), icono: lugar::EQUIPO.into(), nivel: 0, abierta: Some(abierta), fijada: false, separada: true });
        if abierta {
            for (n, r) in unidades.to_vec() {
                self.agregar(n, r, 1, unidades, ocultos, &mut filas);
            }
        }
        filas.push(Fila { lugar: Lugar::Shell(lugar::RED.into()), nombre: "Red".into(), icono: lugar::RED.into(), nivel: 0, abierta: None, fijada: false, separada: false });
        filas.push(Fila { lugar: Lugar::Shell(lugar::PAPELERA.into()), nombre: "Papelera de reciclaje".into(), icono: lugar::PAPELERA.into(), nivel: 0, abierta: None, fijada: false, separada: false });
        self.filas = filas;
    }
}
