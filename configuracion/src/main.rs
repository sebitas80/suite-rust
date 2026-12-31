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

    /// Vuelve a leer la página (después de cambiar algo), sin moverse.
    fn recargar(&mut self) {
        let pos = self.desp.pos;
        self.filas = paginas::cargar(&self.pagina);
        self.desp.pos = pos;
    }

    fn buscar(&mut self) {
        let q = simple(self.busqueda.cadena().trim());
        self.resultados.clear();
        if q.is_empty() {
            return;
        }
        // Se arma una sola vez: los títulos de las páginas y de sus filas.
        if self.indice.is_empty() {
            self.indice = paginas::indice_de_busqueda()
                .into_iter()
                .map(|(t, p)| {
                    // Las páginas también se encuentran por lo que dice su descripción.
                    let mas = indice::PAGINAS.iter().find(|x| x.0 == p && x.1 == t).map_or("", |x| x.3);
                    (simple(&format!("{t} {mas}")), t, p)
                })
                .collect();
        }
        let mut hallados: Vec<&(String, String, String)> = self.indice.iter().filter(|e| e.0.contains(&q)).collect();
        // Primero los títulos que empiezan así, después los que lo contienen.
        hallados.sort_by_key(|e| {
            let t = simple(&e.1);
            if t.starts_with(&q) { 0 } else if t.contains(&q) { 1 } else { 2 }
        });
        // Dos filas que se llaman igual en la misma página son un solo resultado.
        let mut vistos = std::collections::HashSet::new();
        hallados.retain(|e| vistos.insert((&e.1, &e.2)));
        self.resultados = hallados.into_iter().take(8).map(|e| (e.1.clone(), e.2.clone())).collect();
    }

    // ---------- cambios ----------

    /// Ejecuta lo que hace una fila, con la app libre (puede abrir cuadros de diálogo).
    fn hacer(&self, f: impl FnOnce() + 'static) -> Respuesta {
        Respuesta::luego(move |_| f())
    }

    fn pulsar_control(&mut self, i: usize, x: f32) -> Respuesta {
        let Some(fila) = self.filas.get(i) else { return Respuesta::nada() };
        match &fila.control {
            Control::Interruptor(si, f) => {
                let (si, f) = (!*si, f.clone());
                return self.hacer(move || f(si));
            }
            Control::Boton(_, f) => {
                let f = f.clone();
                return self.hacer(move || f());
            }
            Control::Lista(_, elegida, _) => {
                let marcada = elegida.unwrap_or(0);
                let mut desp = Desplazamiento::default();
                desp.pos = (marcada as f32 - 4.0).max(0.0) * dibujo::OPCION;
                self.emergente = Some(Emergente { fila: i, desp, marcada });
            }
            Control::Deslizador(..) => {
                self.arrastrando = Some(i);
                return self.deslizar(i, x);
            }
            Control::Texto(valor, _) => {
                let r = self.zonas.rect(Z::Control(i)).unwrap_or_default();
                if let Some((n, c)) = &mut self.editando
                    && *n == i
                {
                    c.clic(x - r.x - 8.0);
                } else {
                    let mut c = Campo::default();
                    c.poner(valor, valor.chars().count());
                    c.enfocado = true;
                    self.editando = Some((i, c));
                }
                self.busqueda.enfocado = false;
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    /// Mueve un deslizador y aplica el valor nuevo enseguida.
    fn deslizar(&mut self, i: usize, x: f32) -> Respuesta {
        let Some(r) = self.zonas.rect(Z::Control(i)) else { return Respuesta::nada() };
        let Some(Fila { control: Control::Deslizador(min, max, valor, _, f), .. }) = self.filas.get_mut(i) else { return Respuesta::nada() };
        let nuevo = *min + (valor_en(r, x) * (*max - *min) as f32).round() as i32;
        if nuevo != *valor {
            *valor = nuevo;
            f(nuevo);
        }
        Respuesta::pintar()
    }

    fn pulsar_fila(&mut self, i: usize) -> Respuesta {
        match self.filas.get(i).map(|f| &f.control) {
            Some(Control::Pagina(id)) => {
                let id = id.clone();
                self.ir(&id);
                Respuesta::pintar()
            }
            Some(Control::Original(uri)) => {
                let uri = uri.clone();
                self.hacer(move || {
                    cambios::abrir_programa(&uri, "");
                })
            }
            _ => Respuesta::pintar(),
        }
    }

    fn elegir(&mut self, opcion: usize) -> Respuesta {
        let Some(e) = self.emergente.take() else { return Respuesta::pintar() };
        let Some(Fila { control: Control::Lista(_, _, f), .. }) = self.filas.get(e.fila) else { return Respuesta::pintar() };
        let f = f.clone();
        self.hacer(move || f(opcion))
    }

    // ---------- eventos ----------

    fn pulsar(&mut self, x: f32, y: f32) -> Respuesta {
        let z = self.zonas.en(x, y);
        if self.emergente.is_some() {
            if let Some(e) = &mut self.emergente
                && e.desp.pulsar(x, y)
            {
                return Respuesta::pintar();
            }
            return match z {
                Some(Z::Opcion(i)) => self.elegir(i),
                _ => {
                    self.emergente = None;
                    Respuesta::pintar()
                }
            };
        }
        // Un campo sin aplicar se descarta al pulsar en otro lado.
        if self.editando.as_ref().is_some_and(|(i, _)| z != Some(Z::Control(*i))) {
            self.editando = None;
        }
        if !matches!(z, Some(Z::Buscar | Z::Lupa | Z::Resultado(_))) {
            self.busqueda.enfocado = false;
            self.resultados.clear();
        }
        if self.desp.pulsar(x, y) {
            return Respuesta::pintar();
        }
        match z {
            Some(Z::Atras) => self.atras(),
            Some(Z::Usuario) => self.ir("cuentas/informacion"),
            Some(Z::Lupa) => {
                self.busqueda.enfocado = true;
                self.buscar();
            }
            Some(Z::Buscar) => {
                self.busqueda.enfocado = true;
                let r = self.zonas.rect(Z::Buscar).unwrap_or_default();
                self.busqueda.clic(x - r.x - 12.0);
                self.buscar();
            }
            Some(Z::Resultado(i)) => {
                if let Some((_, p)) = self.resultados.get(i).cloned() {
                    self.ir(&p);
                }
            }
            Some(Z::Seccion(i)) => self.ir(indice::SECCIONES[i].0),
            Some(Z::Miga(n)) => {
                let partes: Vec<&str> = self.pagina.split('/').take(n + 1).collect();
                let id = partes.join("/");
                self.ir(&id);
            }
            Some(Z::Control(i)) => return self.pulsar_control(i, x),
            Some(Z::Fila(i)) => return self.pulsar_fila(i),
            _ => {}
        }
        Respuesta::pintar()
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Respuesta {
        if let Some(e) = &mut self.emergente {
            let n = match self.filas.get(e.fila).map(|f| &f.control) {
                Some(Control::Lista(o, _, _)) => o.len(),
                _ => 0,
            };
            match vk {
                0x1B => self.emergente = None,
                0x26 => e.marcada = e.marcada.saturating_sub(1),
                0x28 => e.marcada = (e.marcada + 1).min(n.saturating_sub(1)),
                0x0D => {
                    let m = e.marcada;
                    return self.elegir(m);
                }
                _ => return Respuesta::nada(),
            }
            if let Some(e) = &mut self.emergente {
                e.desp.mostrar(e.marcada as f32 * dibujo::OPCION, dibujo::OPCION);
            }
            return Respuesta::pintar();
        }
        if let Some((i, c)) = &mut self.editando {
            match vk {
                0x0D => {
                    let (i, t) = (*i, c.cadena());
                    self.editando = None;
                    let Some(Fila { control: Control::Texto(_, f), .. }) = self.filas.get(i) else { return Respuesta::pintar() };
                    let f = f.clone();
                    return self.hacer(move || f(t));
                }
                0x1B => self.editando = None,
                _ => {
                    c.tecla(vk, ctrl, mayus, hwnd());
                }
            }
            return Respuesta::pintar();
        }
        if self.busqueda.enfocado {
            match vk {
                0x1B => {
                    self.busqueda.enfocado = false;
                    self.busqueda.vaciar();
                    self.resultados.clear();
                }
                0x0D => {
                    if let Some((_, p)) = self.resultados.first().cloned() {
                        self.ir(&p);
                    }
                }
                _ => {
                    self.busqueda.tecla(vk, ctrl, mayus, hwnd());
                    self.buscar();
                }
            }
            return Respuesta::pintar();
        }
        match (vk, ctrl) {
            (0x46 | 0x45, true) => self.busqueda.enfocado = true,
            (0x08, false) => self.atras(),
            (0x26, false) => {
                self.desp.rueda(0.5);
            }
            (0x28, false) => {
                self.desp.rueda(-0.5);
            }
            (0x21, false) => {
                self.desp.rueda(4.0);
            }
            (0x22, false) => {
                self.desp.rueda(-4.0);
            }
            (0x74, false) => self.recargar(),
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }
}

impl App for Config {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.dibujar(l, v);
    }

    fn evento(&mut self, e: Evento, _: &Ventana) -> Respuesta {
        match e {
            Evento::Mover { x, y } => {
                if let Some(i) = self.arrastrando {
                    return self.deslizar(i, x);
                }
                let barra = match &mut self.emergente {
                    Some(em) => em.desp.mover(x, y),
                    None => self.desp.mover(x, y),
                };
                let cambio = self.zonas.mover(x, y);
                Respuesta::si(cambio || barra)
            }
            Evento::Salio => {
                self.zonas.sobre = None;
                Respuesta::pintar()
            }
            Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => self.pulsar(x, y),
            Evento::Soltar { .. } => {
                self.arrastrando = None;
                self.desp.soltar();
                if let Some(e) = &mut self.emergente {
                    e.desp.soltar();
                }
                Respuesta::pintar()
            }
            // Los botones laterales del mouse y Alt+Izquierda vuelven.
            Evento::TeclaAlt(0x25) => {
                self.atras();
                Respuesta::pintar()
            }
            Evento::Rueda { pasos, .. } => {
                match &mut self.emergente {
                    Some(e) => e.desp.rueda(pasos),
                    None => self.desp.rueda(pasos),
                };
                Respuesta::pintar()
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus),
            Evento::Caracter(c) => {
                if let Some((_, campo)) = &mut self.editando {
                    campo.caracter(c);
                } else if self.busqueda.enfocado {
                    self.busqueda.caracter(c);
                    self.buscar();
                } else {
                    return Respuesta::nada();
                }
                Respuesta::pintar()
            }
            Evento::Activada(si) => {
                if si {
                    // Se pudo cambiar algo desde otro lado.
                    self.aplicar_tema();
                    self.recargar();
                }
                Respuesta::pintar()
            }
            Evento::Desactivada => {
                self.emergente = None;
                Respuesta::pintar()
            }
            Evento::Refrescar => {
                self.recargar();
                self.aplicar_tema();
                Respuesta::pintar()
            }
            Evento::Temporizador => {
                let n = fondo::listas();
                if n == self.vistas {
                    return Respuesta::nada();
                }
                self.vistas = n;
                self.recargar();
                Respuesta::pintar()
            }
            _ => Respuesta::nada(),
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        y < dibujo::TITULO && self.zonas.en(x, y).is_none() && self.emergente.is_none()
    }

    fn intervalo(&self) -> u32 {
        if fondo::faltan() > 0 || fondo::listas() != self.vistas { 250 } else { 0 }
    }

    fn cursor(&self, x: f32, y: f32) -> Cursor {
        match self.zonas.en(x, y) {
            Some(Z::Buscar) => Cursor::Texto,
            Some(Z::Control(i)) if matches!(self.filas.get(i).map(|f| &f.control), Some(Control::Texto(..))) => Cursor::Texto,
            _ => Cursor::Flecha,
        }
    }
}

fn main() -> windows::core::Result<()> {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    // La copia con permisos hace su única tarea y se va.
    if let Some(codigo) = cambios::como_copia_elevada(&argumentos) {
        std::process::exit(codigo);
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let inicial = argumentos.iter().find(|a| !a.starts_with("--")).cloned().unwrap_or_else(|| "inicio".into());
    ventana::minimo(760.0, 560.0);
    let op = Opciones { titulo: "Configuración", ancho: 1100.0, alto: 760.0, alto_titulo: dibujo::TITULO, icono: ventana::icono_propio(), ..Default::default() };
    ventana::ejecutar(op, move |v| {
        VENTANA.set(v.0 as isize);
        Box::new(Config::nueva(&inicial))
    })
}
