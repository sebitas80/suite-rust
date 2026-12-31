//! Configuración de Windows 11, con todas sus páginas: lo que una app puede cambiar se cambia acá,
//! y lo que Windows se reserva abre la página original.
//! `configuracion.exe [página]`, por ejemplo `configuracion.exe sistema/pantalla`.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod apps;
mod audio;
mod cambios;
mod cuentas;
mod dibujo;
mod dispositivos;
mod energia;
mod filas;
mod fondo;
mod indice;
mod juegos;
mod paginas;
mod pantalla;
mod personalizacion;
mod privacidad;
mod radios;
mod red;
mod sistema;
mod tiempo;
mod update;

use filas::{Control, Fila};
use kit::campo::Campo;
use kit::controles::{Desplazamiento, Zonas, valor_en};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Evento, Lienzo, Respuesta, Ventana, tema};
use std::cell::Cell;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

thread_local! {
    static VENTANA: Cell<isize> = const { Cell::new(0) };
}

/// La ventana de la app, para los cuadros de diálogo que abren las filas.
pub fn hwnd() -> HWND {
    HWND(VENTANA.get() as *mut _)
}

/// Lo que se puede pulsar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    Atras,
    Usuario,
    Buscar,
    /// La lupa de la barra lateral compacta.
    Lupa,
    Resultado(usize),
    Seccion(usize),
    /// Una miga del título que lleva a una página de más arriba.
    Miga(usize),
    Fila(usize),
    Control(usize),
    Opcion(usize),
    /// Lo de atrás de una lista abierta.
    Fondo,
}

/// Una lista abierta sobre la página.
pub struct Emergente {
    pub fila: usize,
    pub desp: Desplazamiento,
    pub marcada: usize,
}

pub struct Config {
    pub zonas: Zonas<Z>,
    pub pagina: String,
    pub historial: Vec<String>,
    pub filas: Vec<Fila>,
    /// Dónde quedó cada fila al pintarla (sin el desplazamiento).
    pub alturas: Vec<f32>,
    pub desp: Desplazamiento,
    pub emergente: Option<Emergente>,
    pub busqueda: Campo,
    pub resultados: Vec<(String, String)>,
    indice: Vec<(String, String, String)>,
    pub editando: Option<(usize, Campo)>,
    arrastrando: Option<usize>,
    /// Cuántas lecturas en otro hilo ya se mostraron.
    vistas: usize,
    pub usuario: (String, String),
}

/// Para buscar sin importar mayúsculas ni tildes.
fn simple(t: &str) -> String {
    t.to_lowercase().chars().map(|c| match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        _ => c,
    }).collect()
}

impl Config {
    fn nueva(inicial: &str) -> Config {
        let mut c = Config {
            zonas: Zonas::default(),
            pagina: String::new(),
            historial: Vec::new(),
            filas: Vec::new(),
            alturas: Vec::new(),
            desp: Desplazamiento::default(),
            emergente: None,
            busqueda: Campo::default(),
            resultados: Vec::new(),
            indice: Vec::new(),
            editando: None,
            arrastrando: None,
            vistas: 0,
            usuario: cuentas::resumen(),
        };
        c.mostrar(inicial);
        c.aplicar_tema();
        c
    }

    fn aplicar_tema(&self) {
        let oscuro = ventana::sistema_usa_oscuro();
        tema::poner_oscuro(oscuro);
        ventana::modo_oscuro(hwnd(), oscuro);
    }

    fn mostrar(&mut self, id: &str) {
        let id = if paginas::existe(id) { id } else { "inicio" };
        self.pagina = id.to_string();
        self.filas = paginas::cargar(id);
        self.desp.pos = 0.0;
        self.emergente = None;
        self.editando = None;
        self.busqueda.enfocado = false;
        self.busqueda.vaciar();
        self.resultados.clear();
    }

    pub fn ir(&mut self, id: &str) {
        if id != self.pagina {
            self.historial.push(self.pagina.clone());
        }
        self.mostrar(id);
    }

    fn atras(&mut self) {
        if let Some(p) = self.historial.pop() {
            self.mostrar(&p);
        }
    }

}
