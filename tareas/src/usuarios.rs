//! Pestaña "Usuarios": una fila por sesión abierta y, dentro, sus programas.
use crate::formato::Formato;
use crate::modelo::{Estado, Modelo, Tipo, Valores};
use crate::sistema::sesiones::{self, Sesion};
use crate::tabla::{Celda, Columna, Fila, Icono, Marca, Tabla};
use crate::{Zona, Zonas};
use kit::{Imagen, Lienzo, Rect};
use std::cmp::Ordering;
use std::collections::HashMap;

/// Las filas de usuario se distinguen de las de programas por el primer bit.
const SESION: u64 = 1 << 63;

#[derive(Default)]
pub struct Usuarios {
    pub tabla: Tabla,
    sesiones: Vec<Sesion>,
    correos: HashMap<String, Option<String>>,
    orden: Option<(usize, bool)>,
    /// Filas de segundo nivel: su clave → (entrada, hijo), como en "Procesos".
    segundas: HashMap<u64, (u64, (u32, usize))>,
}

struct Grupo {
    sesion: usize,
    total: Valores,
    /// Posiciones en `Modelo::entradas`.
    hijos: Vec<usize>,
}

fn marca(e: Estado) -> Marca {
    match e {
        Estado::Eficiencia => Marca::Eficiencia,
        Estado::Suspendido => Marca::Suspendido,
        Estado::Normal => Marca::Ninguna,
    }
}

fn nivel(v: f64, medio: f64, alto: f64) -> usize {
    usize::from(v >= medio) + usize::from(v >= alto)
}

impl Usuarios {
    pub fn actualizar(&mut self) {
        self.sesiones = sesiones::listar(&mut self.correos);
    }

    fn orden(&self) -> (usize, bool) {
        self.orden.unwrap_or((0, true))
    }

    pub fn ordenar(&mut self, i: usize) {
        let (columna, asc) = self.orden();
        // Los nombres empiezan de la A; los consumos, de mayor a menor.
        self.orden = Some(if columna == i { (i, !asc) } else { (i, i < 2) });
    }

    /// La sesión de la fila elegida, si es un usuario.
    pub fn sesion_elegida(&self) -> Option<&Sesion> {
        let e = self.tabla.eleccion.filter(|e| e & SESION != 0)?;
        self.sesiones.iter().find(|s| SESION | u64::from(s.id) == e)
    }

    /// La entrada elegida y, si es una fila de adentro, cuál: (pid, 0) o (0, posición + 1).
    pub fn programa_elegido(&self) -> Option<(u64, Option<(u32, usize)>)> {
        let e = self.tabla.eleccion.filter(|e| e & SESION == 0)?;
        Some(self.segundas.get(&e).map_or((e, None), |&(clave, hijo)| (clave, Some(hijo))))
    }

    fn comparar(&self, a: (&str, Valores, &str), b: (&str, Valores, &str)) -> Ordering {
        let (columna, asc) = self.orden();
        let nombres = a.0.to_lowercase().cmp(&b.0.to_lowercase());
        let o = match columna {
            1 => a.2.cmp(b.2),
            2 => a.1.cpu.total_cmp(&b.1.cpu),
            3 => a.1.memoria.cmp(&b.1.memoria),
            4 => a.1.disco.total_cmp(&b.1.disco),
            5 => a.1.red.total_cmp(&b.1.red),
            _ => Ordering::Equal,
        };
        let o = if columna == 0 { nombres } else { o };
        if asc { o } else { o.reverse() }.then(nombres)
    }

    fn agrupar(&self, m: &Modelo, completo: bool, q: &str) -> Vec<Grupo> {
        let de_pid: HashMap<u32, u32> = m.muestras.iter().map(|p| (p.pid, p.sesion)).collect();
        let mut grupos = Vec::new();
        for (i, s) in self.sesiones.iter().enumerate() {
            let mut total = Valores::default();
            for p in m.muestras.iter().filter(|p| p.pid != 0 && p.sesion == s.id) {
                let v = m.por_proceso.get(&p.pid).copied().unwrap_or_default();
                total.cpu += v.cpu;
                total.memoria += v.memoria;
                total.disco += v.disco;
                total.red += v.red;
            }
            let nombre = s.nombre(completo).to_lowercase();
            let mut hijos: Vec<usize> = (0..m.entradas.len())
                .filter(|&j| {
                    let e = &m.entradas[j];
                    e.pid != 0 && de_pid.get(&e.pid) == Some(&s.id) && (q.is_empty() || nombre.contains(q) || e.nombre.to_lowercase().contains(q))
                })
                .collect();
            if !q.is_empty() && hijos.is_empty() && !nombre.contains(q) {
                continue;
            }
            hijos.sort_by(|&a, &b| {
                let (a, b) = (&m.entradas[a], &m.entradas[b]);
                self.comparar((&a.nombre, a.valores, ""), (&b.nombre, b.valores, "")).then(a.pid.cmp(&b.pid))
            });
            grupos.push(Grupo { sesion: i, total, hijos });
        }
        grupos.sort_by(|a, b| {
            let (x, y) = (&self.sesiones[a.sesion], &self.sesiones[b.sesion]);
            let estado = |s: &Sesion| if s.desconectada { "Desconectado" } else { "" };
            self.comparar((&x.nombre(completo), a.total, estado(x)), (&y.nombre(completo), b.total, estado(y)))
        });
        grupos
    }

    fn celdas(nombre: String, estado: &str, v: Valores, m: &Modelo, f: &Formato, usuario: bool) -> Vec<Celda> {
        let memoria = v.memoria as f64 / m.totales.memoria_total.max(1) as f64;
        // En la fila del usuario la original marca la CPU desde mucho antes.
        let cpu = nivel(f64::from(v.cpu), if usuario { 1.0 } else { 10.0 }, 50.0);
        vec![
            Celda::de(nombre),
            Celda::de(estado),
            Celda::con_calor(f.porcentaje(v.cpu), cpu),
            Celda::con_calor(f.memoria(v.memoria), nivel(memoria, 0.01, 0.25)),
            Celda::con_calor(f.disco(v.disco), nivel(f64::from(v.disco), 1.0, 20.0)),
            Celda::con_calor(if m.hay_red() { f.red(v.red) } else { "—".into() }, nivel(f64::from(v.red), 0.05, 10.0)),
        ]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pintar(
        &mut self,
        l: &Lienzo,
        area: Rect,
        m: &mut Modelo,
        f: &Formato,
        completo: bool,
        busqueda: &str,
        imagen: &mut dyn FnMut(&Lienzo, &Icono, &mut Modelo) -> Option<Imagen>,
        sobre: Option<Zona>,
        zonas: &mut Zonas,
    ) {
        let q = busqueda.trim().to_lowercase();
        let mut filas = Vec::new();
        self.segundas.clear();
        for g in self.agrupar(m, completo, &q) {
            let s = &self.sesiones[g.sesion];
            let clave = SESION | u64::from(s.id);
            let abierta = !q.is_empty() || self.tabla.abiertas.contains(&clave);
            let estado = if s.desconectada { "Desconectado" } else { "" };
            filas.push(Fila {
                clave,
                nivel: 0,
                abierta: Some(abierta),
                icono: Icono::Glifo('\u{E77B}'),
                celdas: Self::celdas(s.nombre(completo), estado, g.total, m, f, true),
                marca: Marca::Ninguna,
            });
            if !abierta {
                continue;
            }
            for j in g.hijos {
                let e = &m.entradas[j];
                let abierta = (!e.hijos.is_empty()).then(|| self.tabla.abiertas.contains(&e.clave));
                filas.push(Fila {
                    clave: e.clave,
                    nivel: 1,
                    abierta,
                    icono: Icono::Programa(e.icono.clone()),
                    celdas: Self::celdas(e.nombre.clone(), "", e.valores, m, f, false),
                    marca: marca(e.estado),
                });
                if abierta != Some(true) {
                    continue;
                }
                for (k, h) in e.hijos.iter().enumerate() {
                    let clave = (e.clave.rotate_left(17) ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) & !SESION;
                    self.segundas.insert(clave, (e.clave, if h.tipo == Tipo::Proceso { (h.pid, 0) } else { (0, k + 1) }));
                    let mut celdas = Self::celdas(h.nombre.clone(), "", h.valores, m, f, false);
                    // Ventanas y servicios no tienen consumo propio.
                    if h.tipo != Tipo::Proceso {
                        celdas.truncate(2);
                    }
                    filas.push(Fila { clave, nivel: 2, abierta: None, icono: Icono::Programa(h.icono.clone()), celdas, marca: marca(h.estado) });
                }
            }
        }
        let t = &m.totales;
        let consumo = |titulo, v: f32| Columna { total: Some(format!("{v:.0}%")), ..Columna::numero(titulo, 73.0) };
        let columnas = [
            Columna::texto("Usuario", 217.0),
            Columna::texto("Estado", 120.0),
            consumo("CPU", t.cpu),
            consumo("Memoria", t.memoria),
            consumo("Disco", t.disco),
            consumo("Red", t.red),
        ];
        let orden = self.orden();
        self.tabla.pintar(l, area, 48.0, &columnas, orden, &filas, &mut |l, i| imagen(l, i, m), sobre, zonas);
    }
}
