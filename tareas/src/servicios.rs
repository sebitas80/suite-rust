//! Pestaña "Servicios".
use crate::lista::{Aspecto, Columna, Datos, Lista};
use crate::sistema::{info, servicios};
use crate::{Zona, Zonas, acciones};
use kit::menu::{Elemento, Menu};
use kit::{Estilo, Imagen, Lienzo, Rect};
use std::collections::HashMap;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Services::*;

pub const CMD_INICIAR: u32 = 200;
pub const CMD_DETENER: u32 = 201;
pub const CMD_REINICIAR: u32 = 202;
pub const CMD_ABRIR: u32 = 203;
pub const CMD_BUSCAR: u32 = 204;
pub const CMD_DETALLES: u32 = 205;

const TITULOS: [&str; 5] = ["Nombre", "PID", "Descripción", "Estado", "Grupo"];
const ANCHOS: [f32; 5] = [180.0, 50.0, 0.0, 100.0, 100.0];

#[derive(Default)]
pub struct Servicios {
    pub lista: Lista,
    anchos: Option<[f32; 5]>,
    orden: Option<(usize, bool)>,
    todos: Vec<servicios::Servicio>,
    grupos: HashMap<String, String>,
    /// Posiciones en `todos`, ya filtradas y ordenadas.
    filas: Vec<usize>,
    icono: Option<Imagen>,
}

fn estado(e: SERVICE_STATUS_CURRENT_STATE) -> &'static str {
    match e {
        SERVICE_RUNNING => "En ejecución",
        SERVICE_STOPPED => "Detenido",
        SERVICE_START_PENDING => "Iniciando",
        SERVICE_STOP_PENDING => "Deteniendo",
        SERVICE_PAUSED => "En pausa",
        SERVICE_PAUSE_PENDING => "Pausando",
        SERVICE_CONTINUE_PENDING => "Reanudando",
        _ => "",
    }
}

/// La clave de la fila sale del nombre: la posición cambia al instalar o quitar servicios.
fn clave(nombre: &str) -> u64 {
    nombre.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn texto(s: &servicios::Servicio, columna: usize) -> String {
    match columna {
        0 => s.nombre.clone(),
        1 if s.pid != 0 => s.pid.to_string(),
        2 => s.descripcion.clone(),
        3 => estado(s.estado).to_string(),
        4 => s.grupo.clone(),
        _ => String::new(),
    }
}

impl Servicios {
    pub fn actualizar(&mut self) {
        self.todos = servicios::todos(&mut self.grupos);
    }

    fn orden(&self) -> (usize, bool) {
        self.orden.unwrap_or((0, true))
    }

    pub fn ordenar(&mut self, i: usize) {
        let (columna, asc) = self.orden();
        self.orden = Some(if columna == i { (i, !asc) } else { (i, true) });
    }

    pub fn ensanchar(&mut self, i: usize, ancho: f32) {
        self.anchos.get_or_insert(ANCHOS)[i] = ancho.clamp(30.0, 2000.0).round();
    }

    fn preparar(&mut self, busqueda: &str) {
        let q = busqueda.trim().to_lowercase();
        let todos = &self.todos;
        self.filas = (0..todos.len()).filter(|&i| q.is_empty() || [0, 1, 2].iter().any(|&c| texto(&todos[i], c).to_lowercase().contains(&q))).collect();
        let (columna, asc) = self.orden();
        self.filas.sort_by_cached_key(|&i| {
            let s = &todos[i];
            (if columna == 1 { s.pid } else { 0 }, texto(s, columna).to_lowercase(), s.nombre.to_lowercase())
        });
        if !asc {
            self.filas.reverse();
        }
    }

    pub fn pintar(&mut self, l: &Lienzo, area: Rect, escala: f32, busqueda: &str, sobre: Option<Zona>, zonas: &mut Zonas) {
        self.preparar(busqueda);
        if self.icono.is_none() {
            // El engranaje de la consola de Servicios del propio PC.
            let lado = (16.0 * escala).round() as u32;
            self.icono = info::icono_de_biblioteca("filemgmt.dll", 0, lado).and_then(|p| l.crear_imagen(p.lado, p.lado, &p.datos));
        }
        let anchos = self.anchos.unwrap_or(ANCHOS);
        let mut columnas: Vec<Columna> = TITULOS.iter().zip(anchos).map(|(&titulo, ancho)| Columna { titulo, ancho, derecha: false, margen: 6.0 }).collect();
        let orden = self.orden();
        let mut lista = std::mem::take(&mut self.lista);
        // La original empieza un píxel más arriba que la de Detalles y usa letra un punto más grande.
        let area = Rect::new(area.x, area.y - 1.0, area.w, area.h + 1.0);
        lista.pintar(l, area, &mut columnas, orden, Aspecto { letra: Estilo::new(13.0).lista(), sangria: 6.0, recorte: 33.0 }, &mut Vista(self), sobre, zonas);
        self.lista = lista;
        // "Ajustar al contenido" cambia los anchos al pintar.
        if anchos.iter().zip(&columnas).any(|(&a, c)| a != c.ancho) {
            self.anchos = Some(std::array::from_fn(|i| columnas[i].ancho));
        }
    }

    pub fn elegido(&self) -> Option<&servicios::Servicio> {
        let e = self.lista.elegida?;
        self.todos.iter().find(|s| clave(&s.nombre) == e)
    }

    /// Elige el primer servicio que aloja ese proceso (al venir de "Detalles").
    pub fn ir_a(&mut self, pid: u32) {
        if let Some(s) = self.todos.iter().find(|s| s.pid == pid) {
            self.lista.elegir(clave(&s.nombre));
        }
    }

    pub fn escribir_letra(&mut self, c: char) {
        let (todos, filas) = (&self.todos, &self.filas);
        self.lista.saltar(c, |n| filas.get(n).map_or(String::new(), |&i| todos[i].nombre.clone()));
    }

    /// (iniciar, detener y reiniciar) según el estado del elegido.
    pub fn se_puede(&self) -> (bool, bool) {
        self.elegido().map_or((false, false), |s| (s.estado == SERVICE_STOPPED, s.estado == SERVICE_RUNNING && s.detenible))
    }

    pub fn menu(&self, x: f32, y: f32) -> Menu {
        let (iniciar, detener) = self.se_puede();
        let con_proceso = self.elegido().is_some_and(|s| s.pid != 0);
        Menu::nuevo(
            x,
            y,
            vec![
                Elemento::item(CMD_INICIAR, "Iniciar").si(iniciar),
                Elemento::item(CMD_DETENER, "Detener").si(detener),
                Elemento::item(CMD_REINICIAR, "Reiniciar").si(detener),
                Elemento::Separador,
                Elemento::item(CMD_ABRIR, "Abrir servicios"),
                Elemento::item(CMD_BUSCAR, "Buscar en línea"),
                Elemento::item(CMD_DETALLES, "Ir a detalles").si(con_proceso),
            ],
        )
    }

    /// El menú de los tres puntos.
    pub fn menu_de_barra(&self, x: f32, y: f32) -> Menu {
        let elegido = self.elegido();
        Menu::de_barra(
            x,
            y,
            vec![
                Elemento::item(CMD_DETALLES, "Ir a detalles").con_icono('\u{E8FD}').si(elegido.is_some_and(|s| s.pid != 0)),
                Elemento::item(CMD_BUSCAR, "Buscar en línea").con_icono('\u{E721}').si(elegido.is_some()),
            ],
        )
    }
}

/// Inicia, detiene o reinicia en segundo plano: detener puede tardar varios segundos.
pub fn controlar(ventana: HWND, nombre: String, cmd: u32) {
    let mut antes = Vec::new();
    if cmd != CMD_INICIAR {
        antes = servicios::dependientes(&nombre);
        if !antes.is_empty() {
            let pregunta = format!("¿Quiere detener también los servicios que dependen de \"{nombre}\"?");
            if !acciones::preguntar(ventana, &pregunta, &antes.join("\n"), "Detener") {
                return;
            }
        }
    }
    let ventana = ventana.0 as isize;
    std::thread::spawn(move || {
        let r = (|| {
            if cmd != CMD_INICIAR {
                for s in &antes {
                    servicios::detener(s)?;
                }
                servicios::detener(&nombre)?;
            }
            if cmd != CMD_DETENER {
                servicios::iniciar(&nombre)?;
            }
            windows::core::Result::Ok(())
        })();
        if let Err(e) = r {
            acciones::aviso(HWND(ventana as *mut _), "Servicios", &format!("No se pudo completar la operación en \"{nombre}\".\n\n{}", e.message()));
        }
    });
}

struct Vista<'a>(&'a Servicios);

impl Datos for Vista<'_> {
    fn filas(&self) -> usize {
        self.0.filas.len()
    }

    fn clave(&self, n: usize) -> u64 {
        clave(&self.0.todos[self.0.filas[n]].nombre)
    }

    fn texto(&self, n: usize, columna: usize) -> String {
        texto(&self.0.todos[self.0.filas[n]], columna)
    }

    fn icono(&mut self, _l: &Lienzo, _n: usize) -> Option<Imagen> {
        self.0.icono.clone()
    }
}
