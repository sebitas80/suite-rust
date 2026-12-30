//! Pestaña "Aplicaciones de arranque".
use crate::modelo::Modelo;
use crate::sistema::arranque::{self, Consumo, Entrada, Lugares, Origen};
use crate::tabla::{Celda, Columna, Fila, Icono, Marca, Tabla};
use crate::{Zona, Zonas};
use kit::{Estilo, Imagen, Lienzo, Rect, tema};
use std::collections::HashMap;

#[derive(Default)]
pub struct Arranque {
    pub tabla: Tabla,
    entradas: Vec<Entrada>,
    consumos: Option<HashMap<String, Consumo>>,
    bios: Option<u32>,
    orden: Option<(usize, bool)>,
}

/// La clave sale del origen: la lista se vuelve a leer y las posiciones cambian.
fn clave(o: &Origen) -> u64 {
    // El primer bit queda libre para no chocar con las claves de los procesos.
    format!("{o:?}").bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)) | (1 << 63)
}

impl Arranque {
    pub fn actualizar(&mut self) {
        self.entradas = arranque::listar(&Lugares::del_sistema());
        self.consumos.get_or_insert_with(arranque::consumos);
        self.bios = arranque::tiempo_de_bios();
    }

    fn orden(&self) -> (usize, bool) {
        self.orden.unwrap_or((0, true))
    }

    pub fn ordenar(&mut self, i: usize) {
        let (columna, asc) = self.orden();
        self.orden = Some(if columna == i { (i, !asc) } else { (i, true) });
    }

    /// La entrada de la fila elegida (no sus procesos).
    pub fn elegida(&self) -> Option<&Entrada> {
        let e = self.tabla.eleccion?;
        self.entradas.iter().find(|x| clave(&x.origen) == e)
    }

    /// El proceso elegido dentro de una entrada abierta: (pid, creación).
    pub fn proceso_elegido(&self, m: &Modelo) -> Option<u32> {
        let e = self.tabla.eleccion.filter(|e| e & (1 << 63) == 0)?;
        m.muestras.iter().find(|p| clave_de_proceso(p.pid, p.creado) == e).map(|p| p.pid)
    }

    fn impacto(&self, e: &Entrada) -> &'static str {
        let consumo = e.ruta.as_ref().and_then(|r| self.consumos.as_ref()?.get(&r.to_lowercase()).copied());
        arranque::impacto(consumo, e.habilitada)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pintar(
        &mut self,
        l: &Lienzo,
        area: Rect,
        m: &mut Modelo,
        busqueda: &str,
        imagen: &mut dyn FnMut(&Lienzo, &Icono, &mut Modelo) -> Option<Imagen>,
        sobre: Option<Zona>,
        zonas: &mut Zonas,
    ) {
        if let Some(ms) = self.bios {
            let derecha = area.derecha() - 16.0;
            let valor = format!("{:.1} segundos", f64::from(ms) / 1000.0);
            l.texto(&valor, Rect::new(derecha - 200.0, area.y + 16.0, 200.0, 15.0), Estilo::new(12.0).der(), tema::TINTA);
            let ancho = l.ancho_texto(&valor, Estilo::new(12.0));
            l.texto("Último tiempo de BIOS: ", Rect::new(derecha - ancho - 204.0, area.y + 16.0, 200.0, 15.0), Estilo::new(12.0).der(), tema::TINTA);
        }

        // Procesos abiertos de cada programa.
        let mut abiertos: HashMap<String, Vec<(u32, i64)>> = HashMap::new();
        for p in &m.muestras {
            if let Some(ruta) = m.datos_de(p.pid, p.creado).0 {
                abiertos.entry(ruta.to_lowercase()).or_default().push((p.pid, p.creado));
            }
        }
        let q = busqueda.trim().to_lowercase();
        let mut vistas: Vec<usize> = (0..self.entradas.len())
            .filter(|&i| q.is_empty() || [&self.entradas[i].nombre, &self.entradas[i].editor].iter().any(|t| t.to_lowercase().contains(&q)))
            .collect();
        let (columna, asc) = self.orden();
        vistas.sort_by_cached_key(|&i| {
            let e = &self.entradas[i];
            let dato = match columna {
                1 => e.editor.to_lowercase(),
                2 => format!("{}", !e.habilitada),
                3 => ["Alto", "Medio", "Bajo", "No medido", "Ninguno"].iter().position(|&x| x == self.impacto(e)).unwrap_or(9).to_string(),
                _ => String::new(),
            };
            (dato, e.nombre.to_lowercase())
        });
        if !asc {
            vistas.reverse();
        }

        let mut filas = Vec::new();
        for i in vistas {
            let e = &self.entradas[i];
            let procesos = e.ruta.as_ref().and_then(|r| abiertos.get(&r.to_lowercase())).map_or(&[][..], Vec::as_slice);
            let icono = match (&e.aumid, &e.ruta) {
                (Some(a), _) => Icono::Aplicacion(a.as_str().into()),
                (None, Some(r)) => Icono::Archivo(r.as_str().into()),
                _ => Icono::Programa(Modelo::icono_generico()),
            };
            let clave = clave(&e.origen);
            let abierta = (procesos.len() > 1).then(|| self.tabla.abiertas.contains(&clave));
            let nombre = if procesos.len() > 1 { format!("{} ({})", e.nombre, procesos.len()) } else { e.nombre.clone() };
            let estado = if e.habilitada { "Habilitado" } else { "Deshabilitado" };
            filas.push(Fila {
                clave,
                nivel: 0,
                abierta,
                icono: icono.clone(),
                celdas: vec![Celda::de(nombre), Celda::de(e.editor.clone()), Celda::de(estado), Celda::de(self.impacto(e))],
                marca: Marca::Ninguna,
            });
            if abierta != Some(true) {
                continue;
            }
            for &(pid, creado) in procesos {
                let Some(p) = m.muestras.iter().find(|p| p.pid == pid) else { continue };
                filas.push(Fila {
                    clave: clave_de_proceso(pid, creado),
                    nivel: 1,
                    abierta: None,
                    icono: icono.clone(),
                    celdas: vec![Celda::de(p.exe.clone()), Celda::default(), Celda::default(), Celda::default()],
                    marca: Marca::Ninguna,
                });
            }
        }
        let columnas = [Columna::texto("Nombre", 215.0), Columna::texto("Editor", 150.0), Columna::texto("Estado", 100.0), Columna::texto("Impacto de inicio", 100.0)];
        let orden = self.orden();
        let tabla = Rect::new(area.x, area.y + 47.0, area.w, area.h - 47.0);
        self.tabla.pintar(l, tabla, 34.0, &columnas, orden, &filas, &mut |l, i| imagen(l, i, m), sobre, zonas);
    }
}

fn clave_de_proceso(pid: u32, creado: i64) -> u64 {
    ((u64::from(pid) << 32) | (creado as u64 & 0xffff_ffff)) & !(1 << 63)
}
