//! Pestaña "Historial de aplicaciones". La red es la que registra Windows; el tiempo de CPU, el de
//! los procesos abiertos (y los que se cerraron con la app abierta), que es lo que se puede leer.
use crate::formato::Formato;
use crate::modelo::Modelo;
use crate::sistema::historial::{DIA, ahora, fecha, red_por_programa};
use crate::sistema::{nt, paquetes};
use crate::tabla::{Celda, Columna, Fila, Icono, Marca, Tabla};
use crate::{Zona, Zonas, registro};
use kit::{Color, Estilo, Imagen, Lienzo, Rect, tema, ventana};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::Win32::Foundation::HWND;

/// Aviso que manda el hilo que consulta la red.
pub const AVISO: u32 = 1;
const AJUSTE: &str = "HistorialBorrado";
const ENLACE: Color = Color::rgb(0x003E92);

#[derive(Clone)]
struct Programa {
    nombre: String,
    /// El ejecutable, si el archivo existe.
    ruta: Option<String>,
    aumid: Option<String>,
    tienda: bool,
}

pub struct Historial {
    pub tabla: Tabla,
    pendiente: Arc<Mutex<Option<HashMap<String, u64>>>>,
    pedido: Option<Instant>,
    consultando: bool,
    /// Ruta en minúsculas → bytes de red.
    red: HashMap<String, u64>,
    /// (pid, creación) → (ruta o nombre, tiempo de CPU).
    cpu: HashMap<(u32, i64), (Rc<str>, u64)>,
    /// Lo que cada proceso llevaba cuando se borró el historial.
    base: HashMap<(u32, i64), u64>,
    borrado: u64,
    orden: Option<(usize, bool)>,
    programas: HashMap<String, Programa>,
    /// Ruta de la fila elegida.
    claves: HashMap<u64, String>,
}

struct Uso {
    programa: String,
    cpu: u64,
    red: u64,
}

fn clave(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

fn identificar(ruta: &str) -> Programa {
    // Los identificadores de red llegan en minúsculas: del disco se recupera la escritura original.
    let real = std::fs::canonicalize(ruta).ok().map(|r| r.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    let ruta_real = real.clone().unwrap_or_else(|| ruta.to_string());
    if ruta_real.to_ascii_lowercase().contains(r"\windowsapps\")
        && let Some(p) = paquetes::de_ruta(&ruta_real)
    {
        let aumid = p.aplicacion(Some(&ruta_real)).map(|a| format!("{}!{a}", p.familia));
        return Programa { nombre: p.nombre(), ruta: real, aumid, tienda: true };
    }
    let nombre = std::path::Path::new(&ruta_real).file_stem().map_or_else(|| ruta.to_string(), |n| n.to_string_lossy().into_owned());
    Programa { nombre, ruta: real, aumid: None, tienda: false }
}

impl Historial {
    pub fn nuevo() -> Historial {
        Historial {
            tabla: Tabla::default(),
            pendiente: Arc::default(),
            pedido: None,
            consultando: false,
            red: HashMap::new(),
            cpu: HashMap::new(),
            base: HashMap::new(),
            borrado: registro::leer(AJUSTE).and_then(|t| t.parse().ok()).unwrap_or(0),
            orden: None,
            programas: HashMap::new(),
            claves: HashMap::new(),
        }
    }

    /// Desde cuándo se cuenta: Windows guarda un mes, salvo que se haya borrado después.
    fn desde(&self) -> u64 {
        self.borrado.max(ahora().saturating_sub(30 * DIA))
    }

    /// En cada vuelta, para no perder lo que consumió un programa que se cierra.
    pub fn registrar(&mut self, m: &Modelo) {
        for p in &m.muestras {
            if p.pid == 0 {
                continue;
            }
            match self.cpu.get_mut(&(p.pid, p.creado)) {
                Some(u) => u.1 = p.cpu,
                None => {
                    let ruta = m.datos_de(p.pid, p.creado).0.unwrap_or(&p.exe);
                    self.cpu.insert((p.pid, p.creado), (Rc::from(ruta), p.cpu));
                }
            }
        }
    }

    /// Pide la red a Windows en otro hilo, como mucho una vez por minuto.
    pub fn refrescar(&mut self, v: HWND) {
        if self.consultando || self.pedido.is_some_and(|t| t.elapsed().as_secs() < 60) {
            return;
        }
        self.consultando = true;
        self.pedido = Some(Instant::now());
        let (destino, desde, v) = (self.pendiente.clone(), self.desde(), v.0 as isize);
        std::thread::spawn(move || {
            let r = red_por_programa(desde).unwrap_or_default();
            if let Ok(mut d) = destino.lock() {
                *d = Some(r);
            }
            ventana::avisar(v, AVISO);
        });
    }

    pub fn recibir(&mut self) {
        let Some(red) = self.pendiente.lock().ok().and_then(|mut d| d.take()) else { return };
        self.consultando = false;
        let unidades = nt::unidades();
        self.red.clear();
        for (id, bytes) in red {
            let ruta = nt::sin_dispositivo(&id, &unidades).unwrap_or(id).to_lowercase();
            *self.red.entry(ruta).or_default() += bytes;
        }
    }

    /// "Eliminar historial de uso": se cuenta desde ahora. Los datos de Windows no se tocan.
    pub fn borrar(&mut self, v: HWND) {
        self.borrado = ahora();
        registro::escribir(AJUSTE, &self.borrado.to_string());
        self.base = self.cpu.iter().map(|(&k, u)| (k, u.1)).collect();
        self.red.clear();
        self.pedido = None;
        self.refrescar(v);
    }

    fn orden(&self) -> (usize, bool) {
        self.orden.unwrap_or((0, true))
    }

    pub fn ordenar(&mut self, i: usize) {
        let (columna, asc) = self.orden();
        self.orden = Some(if columna == i { (i, !asc) } else { (i, i == 0) });
    }

    /// (nombre, ruta del ejecutable, identificador de la app) de la fila elegida.
    pub fn elegido(&self) -> Option<(String, Option<String>, Option<String>)> {
        let ruta = self.claves.get(&self.tabla.eleccion?)?;
        let p = self.programas.get(ruta)?;
        Some((p.nombre.clone(), p.ruta.clone(), p.aumid.clone()))
    }

    fn usos(&self) -> Vec<Uso> {
        let mut mapa: HashMap<String, (u64, u64)> = HashMap::new();
        for (k, (ruta, cpu)) in &self.cpu {
            let previo = self.base.get(k).copied().unwrap_or(0);
            mapa.entry(ruta.to_lowercase()).or_default().0 += cpu.saturating_sub(previo);
        }
        for (ruta, bytes) in &self.red {
            mapa.entry(ruta.clone()).or_default().1 += bytes;
        }
        mapa.into_iter().map(|(programa, (cpu, red))| Uso { programa, cpu, red }).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pintar(
        &mut self,
        l: &Lienzo,
        area: Rect,
        m: &mut Modelo,
        f: &Formato,
        todos: bool,
        busqueda: &str,
        imagen: &mut dyn FnMut(&Lienzo, &Icono, &mut Modelo) -> Option<Imagen>,
        sobre: Option<Zona>,
        zonas: &mut Zonas,
    ) {
        let letra = Estilo::new(12.0);
        let texto = format!(
            "Uso de recursos desde el {}. Red: la que registra Windows. Tiempo de CPU: el de los procesos abiertos.",
            fecha(self.desde())
        );
        l.texto(&texto, Rect::new(area.x + 15.0, area.y + 12.0, area.w - 30.0, 15.0), letra, tema::TINTA);
        let enlace = "Eliminar historial de uso";
        let caja = Rect::new(area.x + 15.0, area.y + 29.0, l.ancho_texto(enlace, letra), 15.0);
        l.texto(enlace, Rect::new(caja.x, caja.y, caja.w + 4.0, caja.h), letra, ENLACE);
        if sobre == Some(Zona::Enlace) {
            l.rellenar(Rect::new(caja.x, caja.abajo() - 1.0, caja.w, 1.0), ENLACE);
        }
        zonas.push((caja, Zona::Enlace));

        let q = busqueda.trim().to_lowercase();
        let mut filas_de = Vec::new();
        for u in self.usos() {
            let p = self.programas.entry(u.programa.clone()).or_insert_with(|| identificar(&u.programa)).clone();
            if (!todos && !p.tienda) || (!q.is_empty() && !p.nombre.to_lowercase().contains(&q)) {
                continue;
            }
            filas_de.push((u, p));
        }
        let (columna, asc) = self.orden();
        filas_de.sort_by(|(a, x), (b, y)| {
            let nombres = x.nombre.to_lowercase().cmp(&y.nombre.to_lowercase()).then_with(|| a.programa.cmp(&b.programa));
            let o = match columna {
                1 => a.cpu.cmp(&b.cpu),
                2 => a.red.cmp(&b.red),
                _ => std::cmp::Ordering::Equal,
            };
            let o = if columna == 0 { nombres } else { o };
            (if asc { o } else { o.reverse() }).then(nombres)
        });

        self.claves.clear();
        let mut filas = Vec::with_capacity(filas_de.len());
        for (u, p) in filas_de {
            let segundos = u.cpu / 10_000_000;
            let mb = u.red as f64 / 1048576.0;
            let icono = match (&p.aumid, &p.ruta) {
                (Some(a), _) => Icono::Aplicacion(a.as_str().into()),
                (None, Some(r)) => Icono::Archivo(r.as_str().into()),
                _ => Icono::Programa(Modelo::icono_generico()),
            };
            let clave = clave(&u.programa);
            self.claves.insert(clave, u.programa);
            filas.push(Fila {
                clave,
                nivel: 0,
                abierta: None,
                icono,
                celdas: vec![
                    Celda::de(p.nombre),
                    Celda::con_calor(format!("{}:{:02}:{:02}", segundos / 3600, segundos / 60 % 60, segundos % 60), usize::from(segundos > 0)),
                    Celda::con_calor(if mb < 0.05 { "0 MB".into() } else { format!("{} MB", f.un_decimal(mb)) }, usize::from(mb >= 0.05)),
                    // Windows no dice cuánto gastan las notificaciones.
                    Celda::con_calor("—", 0),
                ],
                marca: Marca::Ninguna,
            });
        }
        let columnas = [Columna::texto("Nombre", 198.0), Columna::numero("Tiempo de CPU", 107.0), Columna::numero("Red", 107.0), Columna::numero("Notificaciones", 107.0)];
        let orden = self.orden();
        let tabla = Rect::new(area.x, area.y + 56.0, area.w, area.h - 56.0);
        self.tabla.pintar(l, tabla, 34.0, &columnas, orden, &filas, &mut |l, i| imagen(l, i, m), sobre, zonas);
    }
}
