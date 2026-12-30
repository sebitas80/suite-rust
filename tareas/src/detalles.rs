//! Pestaña "Detalles": un proceso por fila, con las columnas que se elijan.
use crate::formato::Formato;
use crate::lista::{Aspecto, Columna, Datos, Lista};
use crate::modelo::{Categoria, Modelo};
use crate::sistema::{detalle, nt};
use crate::{Zona, Zonas, acciones, registro};
use kit::menu::{Elemento, Menu};
use kit::{Estilo, Imagen, Lienzo, Rect};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const CMD_FINALIZAR: u32 = 100;
pub const CMD_ARBOL: u32 = 101;
pub const CMD_EFICIENCIA: u32 = 102;
pub const CMD_AFINIDAD: u32 = 103;
pub const CMD_ESPERA: u32 = 104;
pub const CMD_VIRTUALIZACION: u32 = 105;
pub const CMD_VOLCADO: u32 = 106;
pub const CMD_UBICACION: u32 = 107;
pub const CMD_BUSCAR: u32 = 108;
pub const CMD_PROPIEDADES: u32 = 109;
pub const CMD_SERVICIOS: u32 = 110;
/// + posición en `acciones::PRIORIDADES`.
pub const CMD_PRIORIDAD: u32 = 120;
pub const CMD_AJUSTAR: u32 = 130;
pub const CMD_AJUSTAR_TODO: u32 = 131;
pub const CMD_COLUMNAS: u32 = 132;
pub const CMD_OCULTAR: u32 = 133;

/// Cómo se escribe y se ordena el dato de una columna.
#[derive(Clone, Copy, PartialEq)]
enum Clase {
    Texto,
    /// Número sin separador de miles (PID, sesión).
    Simple,
    Entero,
    /// Bytes mostrados en K.
    Memoria,
    /// Porcentaje entero de dos cifras.
    Porcentaje,
    Tiempo,
}

struct Def {
    titulo: &'static str,
    ancho: f32,
    clase: Clase,
}

const fn def(titulo: &'static str, ancho: f32, clase: Clase) -> Def {
    Def { titulo, ancho, clase }
}

use Clase::*;

/// Todas las columnas. El índice es el que se guarda: las nuevas van al final.
const DEFS: [Def; 40] = [
    def("Nombre", 145.0, Texto),
    def("Nombre del paquete", 180.0, Texto),
    def("PID", 50.0, Simple),
    def("Estado", 100.0, Texto),
    def("Nombre de usuario", 80.0, Texto),
    def("Id. de sesión", 80.0, Simple),
    def("CPU", 40.0, Porcentaje),
    def("Tiempo de CPU", 90.0, Tiempo),
    def("Ciclo", 45.0, Porcentaje),
    def("Espacio de trabajo (memoria)", 110.0, Memoria),
    def("Espacio de trabajo pico (memoria)", 120.0, Memoria),
    def("Delta de espacio de trabajo (memoria)", 120.0, Memoria),
    def("Memoria (espacio de trabajo privado activo)", 80.0, Memoria),
    def("Memoria (espacio de trabajo privado)", 80.0, Memoria),
    def("Memoria (espacio de trabajo compartido)", 80.0, Memoria),
    def("Tamaño de asignación", 100.0, Memoria),
    def("Bloque paginado", 90.0, Memoria),
    def("Bloque no paginado", 90.0, Memoria),
    def("Errores de página", 100.0, Entero),
    def("Delta de errores de página", 100.0, Entero),
    def("Prioridad base", 130.0, Texto),
    def("Identificadores", 90.0, Entero),
    def("Subprocesos", 70.0, Entero),
    def("Objetos USER", 80.0, Entero),
    def("Objetos GDI", 80.0, Entero),
    def("Lecturas de E/S", 100.0, Entero),
    def("Escrituras de E/S", 100.0, Entero),
    def("Otras E/S", 100.0, Entero),
    def("Bytes de lectura de E/S", 130.0, Entero),
    def("Bytes de escritura de E/S", 130.0, Entero),
    def("Otros bytes de E/S", 120.0, Entero),
    def("Ruta de acceso de la imagen", 300.0, Texto),
    def("Línea de comandos", 300.0, Texto),
    def("Plataforma", 70.0, Texto),
    def("Arquitectura", 60.0, Texto),
    def("Con privilegios elevados", 100.0, Texto),
    def("Virtualización de UAC", 110.0, Texto),
    // Ancho 0: ocupa lo que sobra.
    def("Descripción", 0.0, Texto),
    def("Prevención de ejecución de datos", 180.0, Texto),
    def("Reconocimiento de PPP", 120.0, Texto),
];
const PAQUETE: usize = 1;
const ESTADO: usize = 3;
const USUARIO: usize = 4;
const LINEA: usize = 32;
const INICIALES: [usize; 8] = [0, 2, 3, 4, 6, 12, 34, 37];
const AJUSTE: &str = "ColumnasDetalles";
/// Las interrupciones no son un proceso: fila aparte.
const INTERRUPCIONES: usize = usize::MAX;

enum Valor {
    Texto(String),
    Numero(i64),
    Nada,
}

struct Visto {
    detalle: detalle::Detalle,
    usuario: String,
    descripcion: String,
    ruta: String,
    icono: Rc<str>,
    linea: Option<String>,
}

/// Sobre qué proceso actúan los botones y el menú.
pub struct Elegido {
    pub pid: u32,
    pub exe: String,
    pub nombre: String,
    pub ruta: Option<String>,
    pub de_windows: bool,
    pub eficiencia: bool,
}

pub struct Detalles {
    pub lista: Lista,
    /// (columna, ancho) en el orden en que se ven.
    visibles: Vec<(usize, f32)>,
    orden: (usize, bool),
    vistos: HashMap<(u32, i64), Visto>,
    cuentas: HashMap<Vec<u8>, String>,
    /// Posiciones en `Modelo::muestras`, ya filtradas y ordenadas.
    filas: Vec<usize>,
    ciclos: u64,
    /// Columna sobre cuya cabecera se abrió el menú.
    pub columna_del_menu: usize,
    /// Lo que se marcó en el cuadro "Seleccionar columnas".
    pub elegidas: Rc<RefCell<Option<Vec<bool>>>>,
}

fn clave(p: &nt::Muestra) -> u64 {
    ((p.pid as u64) << 32) | (p.creado as u64 & 0xffff_ffff)
}

fn nombre(p: &nt::Muestra) -> &str {
    if p.pid == 0 { "Proceso inactivo del sistema" } else { &p.exe }
}

fn prioridad_base(p: i32) -> &'static str {
    match p {
        0 => "N/D",
        1..=4 => "Baja",
        5..=6 => "Por debajo de lo normal",
        7..=8 => "Normal",
        9..=10 => "Por encima de lo normal",
        11..=15 => "Alta",
        _ => "Tiempo real",
    }
}

fn comparar(a: &Valor, b: &Valor) -> Ordering {
    match (a, b) {
        (Valor::Numero(a), Valor::Numero(b)) => a.cmp(b),
        (Valor::Texto(a), Valor::Texto(b)) => a.chars().flat_map(char::to_lowercase).cmp(b.chars().flat_map(char::to_lowercase)),
        (Valor::Nada, Valor::Nada) => Ordering::Equal,
        (Valor::Nada, _) => Ordering::Less,
        (_, Valor::Nada) => Ordering::Greater,
        (Valor::Numero(_), _) => Ordering::Less,
        _ => Ordering::Greater,
    }
}

impl Detalles {
    pub fn nuevo() -> Detalles {
        // "columna:ancho;columna:ancho"
        let guardadas: Vec<(usize, f32)> = registro::leer(AJUSTE)
            .unwrap_or_default()
            .split(';')
            .filter_map(|p| {
                let (c, a) = p.split_once(':')?;
                Some((c.parse().ok()?, a.parse().ok()?))
            })
            .filter(|&(c, a): &(usize, f32)| c < DEFS.len() && (0.0..4000.0).contains(&a))
            .collect();
        let visibles = if guardadas.first().is_some_and(|c| c.0 == 0) { guardadas } else { INICIALES.iter().map(|&c| (c, DEFS[c].ancho)).collect() };
        Detalles {
            lista: Lista::default(),
            visibles,
            orden: (0, true),
            vistos: HashMap::new(),
            cuentas: HashMap::new(),
            filas: Vec::new(),
            ciclos: 0,
            columna_del_menu: 0,
            elegidas: Default::default(),
        }
    }

    fn guardar(&self) {
        let texto: Vec<String> = self.visibles.iter().map(|(c, a)| format!("{c}:{a}")).collect();
        registro::escribir(AJUSTE, &texto.join(";"));
    }

    fn visible(&self, columna: usize) -> bool {
        self.visibles.iter().any(|v| v.0 == columna)
    }

    fn valor(&self, m: &Modelo, fila: usize, columna: usize) -> Valor {
        let t = |s: &str| Valor::Texto(s.to_string());
        let n = |v: u64| Valor::Numero(v.min(i64::MAX as u64) as i64);
        if fila == INTERRUPCIONES {
            return match columna {
                0 => t("Interrupciones del sistema"),
                2 => t("-"),
                ESTADO => t("En ejecución"),
                USUARIO => t("SYSTEM"),
                6 => n(m.cpu_interrupciones.round() as u64),
                12 | 13 => n(0),
                37 => t("Llamadas a procedimiento diferidas y rutinas de servicio de interrupción"),
                _ => Valor::Nada,
            };
        }
        let p = &m.muestras[fila];
        let visto = self.vistos.get(&(p.pid, p.creado));
        let dato = |f: fn(&Visto) -> &str| visto.map_or(Valor::Nada, |v| t(f(v)));
        let consumo = m.por_proceso.get(&p.pid).copied().unwrap_or_default();
        match columna {
            0 => t(nombre(p)),
            PAQUETE => visto.map_or(Valor::Nada, |v| t(&v.detalle.paquete)),
            2 => n(p.pid as u64),
            ESTADO => t(if p.suspendido { "Suspendido" } else { "En ejecución" }),
            USUARIO => dato(|v| &v.usuario),
            5 => n(p.sesion as u64),
            6 => n(consumo.cpu.round() as u64),
            7 => n(p.cpu),
            8 => n(if self.ciclos == 0 { 0 } else { (p.cambio_ciclos as f64 / self.ciclos as f64 * 100.0).round() as u64 }),
            9 => n(p.conjunto),
            10 => n(p.conjunto_maximo),
            11 => Valor::Numero(p.cambio_conjunto),
            // El consumo ya deja en cero las aplicaciones suspendidas.
            12 => n(if p.pid == 0 { p.memoria } else { consumo.memoria }),
            13 => n(p.memoria),
            14 => n(p.conjunto.saturating_sub(p.memoria)),
            15 => n(p.asignado),
            16 => n(p.paginado),
            17 => n(p.no_paginado),
            18 => n(p.fallos as u64),
            19 => n(p.cambio_fallos as u64),
            20 => t(prioridad_base(p.prioridad_base)),
            21 => n(p.manejadores as u64),
            22 => n(p.hilos as u64),
            23 => n(detalle::objetos(p.pid, false) as u64),
            24 => n(detalle::objetos(p.pid, true) as u64),
            25..=30 => n(p.es[columna - 25]),
            31 => dato(|v| &v.ruta),
            LINEA => visto.and_then(|v| v.linea.as_deref()).map_or(Valor::Nada, t),
            33 => dato(|v| v.detalle.plataforma),
            34 => dato(|v| v.detalle.arquitectura),
            35 => dato(|v| v.detalle.elevado),
            36 => dato(|v| v.detalle.virtualizacion),
            37 => match p.pid {
                0 => t("Porcentaje de tiempo que el procesador está inactivo"),
                4 => t("NT Kernel & System"),
                _ => dato(|v| &v.descripcion),
            },
            38 => dato(|v| v.detalle.dep),
            39 => dato(|v| v.detalle.ppp),
            _ => Valor::Nada,
        }
    }

    fn escribir(&self, m: &Modelo, f: &Formato, fila: usize, columna: usize) -> String {
        match (self.valor(m, fila, columna), DEFS[columna].clase) {
            (Valor::Texto(s), _) => s,
            (Valor::Nada, _) => String::new(),
            (Valor::Numero(v), Memoria) => format!("{}{} K", if v < 0 { "-" } else { "" }, f.entero(v.unsigned_abs() / 1024)),
            (Valor::Numero(v), Porcentaje) => format!("{v:02}"),
            (Valor::Numero(v), Tiempo) => {
                let s = v / 10_000_000;
                format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            }
            (Valor::Numero(v), Entero) => f.entero(v as u64),
            (Valor::Numero(v), _) => v.to_string(),
        }
    }

    /// Completa lo que falte de los procesos nuevos y arma las filas.
    fn preparar(&mut self, m: &mut Modelo, busqueda: &str) {
        let nuevos: Vec<(u32, i64)> = m.muestras.iter().map(|p| (p.pid, p.creado)).filter(|k| !self.vistos.contains_key(k)).collect();
        if !nuevos.is_empty() {
            let usuarios = detalle::usuarios(&mut self.cuentas);
            for (pid, creado) in nuevos {
                let ruta = m.datos_de(pid, creado).0.map(str::to_string).unwrap_or_default();
                let (descripcion, icono) = if ruta.is_empty() { (String::new(), Modelo::icono_generico()) } else { m.archivo(&ruta) };
                let usuario = match pid {
                    0 | 4 => "SYSTEM".to_string(),
                    _ => usuarios.get(&pid).cloned().unwrap_or_default(),
                };
                let detalle = detalle::de_proceso(pid);
                self.vistos.insert((pid, creado), Visto { detalle, usuario, descripcion, ruta, icono, linea: None });
            }
        }
        let vivos: HashSet<(u32, i64)> = m.muestras.iter().map(|p| (p.pid, p.creado)).collect();
        self.vistos.retain(|k, _| vivos.contains(k));
        // La línea de comandos pesa: solo se lee si la columna está a la vista.
        if self.visible(LINEA) {
            for ((pid, _), v) in &mut self.vistos {
                v.linea.get_or_insert_with(|| detalle::linea_de_comandos(*pid));
            }
        }
        self.ciclos = m.muestras.iter().map(|p| p.cambio_ciclos).sum();

        let q = busqueda.trim().to_lowercase();
        let mut filas: Vec<usize> = (0..m.muestras.len()).collect();
        filas.push(INTERRUPCIONES);
        if !q.is_empty() {
            filas.retain(|&i| {
                [0, 2, 37].iter().any(|&c| match self.valor(m, i, c) {
                    Valor::Texto(s) => s.to_lowercase().contains(&q),
                    Valor::Numero(v) => v.to_string().contains(&q),
                    Valor::Nada => false,
                })
            });
        }
        let (columna, asc) = self.orden;
        let mut claves: Vec<(Valor, usize)> = filas.into_iter().map(|i| (self.valor(m, i, columna), i)).collect();
        // Orden estable: con el mismo dato queda el orden de Windows (por antigüedad).
        claves.sort_by(|a, b| {
            let o = comparar(&a.0, &b.0);
            if asc { o } else { o.reverse() }
        });
        self.filas = claves.into_iter().map(|c| c.1).collect();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pintar(&mut self, l: &Lienzo, area: Rect, m: &mut Modelo, f: &Formato, imagenes: &mut HashMap<Rc<str>, Option<Imagen>>, busqueda: &str, sobre: Option<Zona>, zonas: &mut Zonas) {
        self.preparar(m, busqueda);
        let mut columnas: Vec<Columna> = self
            .visibles
            .iter()
            .map(|&(c, ancho)| {
                let d = &DEFS[c];
                let derecha = matches!(d.clase, Porcentaje | Memoria | Entero);
                Columna { titulo: d.titulo, ancho, derecha, margen: if d.clase == Porcentaje { 10.0 } else { 7.0 } }
            })
            .collect();
        let orden = self.visibles.iter().position(|v| v.0 == self.orden.0).map_or((usize::MAX, true), |i| (i, self.orden.1));
        let mut lista = std::mem::take(&mut self.lista);
        lista.pintar(l, area, &mut columnas, orden, Aspecto { letra: Estilo::new(12.0).lista(), sangria: 10.0, recorte: 36.0 }, &mut Vista { d: self, m, f, imagenes }, sobre, zonas);
        self.lista = lista;
        // "Ajustar al contenido" cambia los anchos al pintar.
        if self.visibles.iter().zip(&columnas).any(|(v, c)| v.1 != c.ancho) {
            for (v, c) in self.visibles.iter_mut().zip(&columnas) {
                v.1 = c.ancho;
            }
            self.guardar();
        }
    }

    pub fn ordenar(&mut self, i: usize) {
        let Some(&(c, _)) = self.visibles.get(i) else { return };
        self.orden = if self.orden.0 == c { (c, !self.orden.1) } else { (c, DEFS[c].clase == Texto || c == 2) };
    }

    pub fn ensanchar(&mut self, i: usize, ancho: f32) {
        if let Some(v) = self.visibles.get_mut(i) {
            v.1 = ancho.clamp(30.0, 2000.0).round();
        }
    }

    /// Al soltar el borde de una columna.
    pub fn fin_de_arrastre(&self) {
        self.guardar();
    }

    pub fn escribir_letra(&mut self, c: char, m: &Modelo) {
        let filas = &self.filas;
        self.lista.saltar(c, |n| match filas.get(n) {
            Some(&INTERRUPCIONES) => "Interrupciones del sistema".into(),
            Some(&i) => m.muestras.get(i).map_or(String::new(), |p| nombre(p).to_string()),
            None => String::new(),
        });
    }

    pub fn elegido(&self, m: &Modelo) -> Option<Elegido> {
        let e = self.lista.elegida?;
        let p = m.muestras.iter().find(|p| clave(p) == e)?;
        // El proceso inactivo no admite ninguna acción.
        if p.pid == 0 {
            return None;
        }
        let (ruta, eficiencia) = m.datos_de(p.pid, p.creado);
        Some(Elegido {
            pid: p.pid,
            exe: p.exe.clone(),
            nombre: p.exe.clone(),
            ruta: ruta.map(str::to_string),
            de_windows: m.entradas.iter().any(|x| x.categoria == Categoria::Windows && x.pids.contains(&p.pid)),
            eficiencia,
        })
    }

    /// Elige el proceso con ese pid (al venir de otra pestaña).
    pub fn ir_a(&mut self, pid: u32, m: &Modelo) {
        if let Some(p) = m.muestras.iter().find(|p| p.pid == pid) {
            self.lista.elegir(clave(p));
        }
    }

    pub fn menu(&self, m: &Modelo, x: f32, y: f32, tiene_servicios: bool) -> Option<Menu> {
        let o = self.elegido(m)?;
        let actual = acciones::prioridad(o.pid);
        let prioridades = acciones::PRIORIDADES
            .iter()
            .enumerate()
            .map(|(i, &(texto, clase))| Elemento::item(CMD_PRIORIDAD + i as u32, texto).opcion(actual == Some(clase)))
            .collect();
        let virtualizacion = acciones::virtualizacion(o.pid);
        Some(Menu::nuevo(
            x,
            y,
            vec![
                Elemento::item(CMD_FINALIZAR, "Finalizar tarea"),
                Elemento::item(CMD_ARBOL, "Finalizar el árbol de procesos"),
                Elemento::item(crate::CMD_NADA, "Proporcionar comentarios").si(false),
                Elemento::Separador,
                Elemento::item(CMD_EFICIENCIA, "Modo de eficiencia").si(!o.de_windows).marca(o.eficiencia),
                Elemento::submenu("Establecer prioridad", prioridades).si(actual.is_some()),
                Elemento::item(CMD_AFINIDAD, "Establecer afinidad").si(acciones::afinidad(o.pid).is_some()),
                Elemento::Separador,
                Elemento::item(CMD_ESPERA, "Analizar cadena de espera"),
                Elemento::item(CMD_VIRTUALIZACION, "Virtualización de UAC").si(virtualizacion.is_some()).marca(virtualizacion == Some(true)),
                Elemento::item(CMD_VOLCADO, "Crear archivo de volcado de memoria"),
                Elemento::Separador,
                Elemento::item(CMD_UBICACION, "Abrir ubicación del archivo").si(o.ruta.is_some()),
                Elemento::item(CMD_BUSCAR, "Buscar en línea"),
                Elemento::item(CMD_PROPIEDADES, "Propiedades").si(o.ruta.is_some()),
                Elemento::item(CMD_SERVICIOS, "Ir a servicio o servicios").si(tiene_servicios),
            ],
        ))
    }

    /// Clic derecho en la cabecera.
    pub fn menu_de_columna(&mut self, i: usize, x: f32, y: f32) -> Menu {
        self.columna_del_menu = i;
        let ocultable = self.visibles.get(i).is_some_and(|v| v.0 != 0);
        Menu::nuevo(
            x,
            y,
            vec![
                Elemento::item(CMD_AJUSTAR, "Ajustar esta columna al contenido"),
                Elemento::item(CMD_AJUSTAR_TODO, "Ajustar todas las columnas al contenido"),
                Elemento::Separador,
                Elemento::item(CMD_COLUMNAS, "Seleccionar columnas"),
                Elemento::item(CMD_OCULTAR, "Ocultar columna").si(ocultable),
            ],
        )
    }

    pub fn ocultar(&mut self, i: usize) {
        if self.visibles.get(i).is_some_and(|v| v.0 != 0) {
            self.visibles.remove(i);
            self.guardar();
        }
    }

    /// Lo que ofrece el cuadro "Seleccionar columnas": título y si está a la vista. "Nombre" siempre está.
    pub fn para_elegir(&self) -> Vec<(String, bool)> {
        DEFS.iter().enumerate().skip(1).map(|(c, d)| (d.titulo.to_string(), self.visible(c))).collect()
    }

    /// Aplica lo marcado en el cuadro, si se aceptó.
    pub fn aplicar_columnas(&mut self) {
        let Some(marcas) = self.elegidas.borrow_mut().take() else { return };
        for (c, marcada) in marcas.into_iter().enumerate().map(|(i, m)| (i + 1, m)) {
            if marcada && !self.visible(c) {
                // Cada columna nueva entra en su lugar habitual.
                let donde = self.visibles.iter().position(|v| v.0 > c).unwrap_or(self.visibles.len());
                self.visibles.insert(donde, (c, DEFS[c].ancho));
            } else if !marcada {
                self.visibles.retain(|v| v.0 != c);
            }
        }
        self.guardar();
    }
}

struct Vista<'a> {
    d: &'a Detalles,
    m: &'a Modelo,
    f: &'a Formato,
    imagenes: &'a mut HashMap<Rc<str>, Option<Imagen>>,
}

impl Datos for Vista<'_> {
    fn filas(&self) -> usize {
        self.d.filas.len()
    }

    fn clave(&self, n: usize) -> u64 {
        match self.d.filas[n] {
            INTERRUPCIONES => u64::MAX,
            i => clave(&self.m.muestras[i]),
        }
    }

    fn texto(&self, n: usize, columna: usize) -> String {
        self.d.escribir(self.m, self.f, self.d.filas[n], self.d.visibles[columna].0)
    }

    fn icono(&mut self, l: &Lienzo, n: usize) -> Option<Imagen> {
        let icono = match self.d.filas[n] {
            INTERRUPCIONES => Modelo::icono_generico(),
            i => {
                let p = &self.m.muestras[i];
                self.d.vistos.get(&(p.pid, p.creado))?.icono.clone()
            }
        };
        let m = self.m;
        self.imagenes
            .entry(icono.clone())
            .or_insert_with(|| m.iconos.get(&icono).and_then(Option::as_ref).and_then(|p| l.crear_imagen(p.lado, p.lado, &p.datos)))
            .clone()
    }
}
