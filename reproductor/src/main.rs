//! Reproductor multimedia de la suite.
#![windows_subsystem = "windows"]

mod barra;
mod biblioteca;
mod cola;
mod datos;
mod dialogo;
mod paginas;
mod smtc;

use biblioteca::Pista;
use cola::{Cola, Repetir};
use datos::{Ajustes, ListaDe};
use kit::campo::Campo;
use kit::cargador::Cargador;
use kit::controles::{Desplazamiento, Zonas, valor_en};
use kit::imagenes::{self, EnPantalla, Pixeles};
use kit::medios::{self, Motor};
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Opciones};
use kit::{App, Color, Evento, Imagen, Lienzo, Respuesta, Ventana, shell};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

/// Ancho del panel de navegación y alto de la barra de reproducción.
pub const NAV: f32 = 321.0;
pub const PIE: f32 = 117.0;
const AVISO_BIBLIOTECA: u32 = 1;
const AVISO_CARATULAS: u32 = 2;

pub const FONDO: Color = Color::rgb(0xF9F9F9);
pub const FONDO_NAV: Color = Color::rgb(0xF3F3F3);
pub const BORDE: Color = Color::rgb(0xE5E5E5);
pub const TINTA: Color = Color::rgb(0x1A1A1A);
pub const SUAVE: Color = Color::rgb(0x5D5D5D);
pub const APAGADA: Color = Color::rgb(0xA0A0A0);

pub const ENFASIS: &[(&str, u32)] = &[("Zest", 0xD03F0A), ("Azul", 0x005FB8), ("Morado", 0x744DA9), ("Verde", 0x0F7B0F), ("Rosa", 0xC30052)];
pub const VELOCIDADES: &[f64] = &[0.25, 0.5, 1.0, 1.5, 2.0];

#[derive(Clone, PartialEq, Debug)]
pub enum Pagina {
    Inicio,
    Musica,
    Videos,
    Cola,
    Listas,
    Lista(String),
    Configuracion,
    Buscar,
    Album(String),
    Artista(String),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Atras,
    Buscar,
    Nav(u8),
    AbrirArchivo,
    AbrirMas,
    Ficha(usize),
    Fila(usize),
    Tocar(usize),
    Pestana(u8),
    Orden,
    Aleatorizar,
    ReproducirTodo,
    Agregar(u8),
    Quitar(u8, usize),
    Desplegar(u8),
    Actualizar,
    Enfasis,
    Recordar,
    NuevaLista,
    BorrarCola,
    AgregarA,
    MasDeLista,
    Barra,
    Aleatorio,
    Anterior,
    Atras10,
    Reproducir,
    Adelante30,
    Siguiente,
    Repetir,
    Volumen,
    Completa,
    Mini,
    Mas,
    Titulo,
    VolSilencio,
    VolBarra,
    Panel,
    Escena,
    Restaurar,
    Dialogo(dialogo::Z),
}

pub mod cmd {
    pub const REPRODUCIR: u32 = 1;
    pub const A_CONTINUACION: u32 = 2;
    pub const A_LA_COLA: u32 = 3;
    pub const NUEVA_LISTA: u32 = 4;
    pub const ARTISTA: u32 = 5;
    pub const ALBUM: u32 = 6;
    pub const EDITAR: u32 = 7;
    pub const PROPIEDADES: u32 = 8;
    pub const UBICACION: u32 = 9;
    pub const QUITAR: u32 = 10;
    pub const ELIMINAR: u32 = 11;
    pub const SUBIR: u32 = 12;
    pub const BAJAR: u32 = 13;
    pub const ABRIR_ARCHIVO: u32 = 20;
    pub const ABRIR_CARPETA: u32 = 21;
    pub const ABRIR_URL: u32 = 22;
    pub const ATRAS10: u32 = 30;
    pub const ADELANTE30: u32 = 31;
    pub const RENOMBRAR_LISTA: u32 = 34;
    pub const BORRAR_LISTA: u32 = 35;
    pub const ORDEN: u32 = 100;
    pub const ENFASIS: u32 = 200;
    pub const VELOCIDAD: u32 = 3000;
    pub const A_LISTA: u32 = 4000;
}

/// Sobre qué actúa el menú abierto.
#[derive(Clone, PartialEq)]
pub enum DeQue {
    Elemento(usize),
    General,
    /// "Agregar a" de la cola o de una lista entera.
    Todo,
}

/// Lo que devuelven los cuadros de Windows, que corren con la app liberada.
pub enum Pendiente {
    Abrir(Vec<PathBuf>),
    Carpeta(PathBuf),
    Biblioteca(u8, PathBuf),
    Eliminado(PathBuf),
}

/// Donde se copia cada cuadro de video.
struct Destino {
    generacion: u64,
    textura: ID3D11Texture2D,
    imagen: Imagen,
    medida: (u32, u32),
}

pub struct Reproductor {
    hwnd: isize,
    dispositivo: Option<ID3D11Device>,
    motor: Option<Motor>,
    smtc: Option<smtc::Smtc>,
    ajustes: Ajustes,
    recientes: Vec<PathBuf>,
    listas: Vec<ListaDe>,
    biblioteca: biblioteca::Biblioteca,
    cola: Cola,
    sonando: Option<Pista>,
    pagina: Pagina,
    atras: Vec<Pagina>,
    /// La vista de lo que suena, a toda la ventana.
    viendo: bool,
    pestana: u8,
    orden: u8,
    /// Lo que muestra la página: pistas, o grupos (álbumes, artistas).
    vista: Vec<Pista>,
    grupos: Vec<(String, String, PathBuf)>,
    sucia: bool,
    elegido: Option<usize>,
    /// Columnas de la última cuadrícula pintada, para seguir la selección.
    columnas_vistas: usize,
    zonas: Zonas<Z>,
    /// Dónde cayó el último clic, para que un doble clic no actúe sobre otra pantalla.
    pulsada: Option<Z>,
    desp: Desplazamiento,
    menu: Option<(Menu, DeQue)>,
    dialogo: Option<dialogo::Dialogo>,
    buscar: Campo,
    cargador: Cargador<PathBuf, Option<Pixeles>>,
    caratulas: HashMap<PathBuf, Option<EnPantalla>>,
    video: Option<Destino>,
    arrastrando: Option<(Z, kit::Rect)>,
    completa: bool,
    mini: bool,
    volumen_abierto: bool,
    desplegado: [bool; 2],
    velocidad: f64,
    error: Option<String>,
    movido: Instant,
    cuarto: u64,
    pendiente: Rc<RefCell<Option<Pendiente>>>,
}

fn es_url(p: &Path) -> bool {
    let s = p.to_string_lossy();
    s.starts_with("http://") || s.starts_with("https://")
}

/// Las carpetas de la biblioteca: las elegidas o las del usuario.
pub fn carpetas(elegidas: &[PathBuf], videos: bool) -> Vec<PathBuf> {
    if !elegidas.is_empty() {
        return elegidas.to_vec();
    }
    let id = if videos { &windows::Win32::UI::Shell::FOLDERID_Videos } else { &windows::Win32::UI::Shell::FOLDERID_Music };
    shell::carpeta_conocida(id).into_iter().collect()
}

/// Recorta al cuadrado del centro, para las portadas.
fn cuadrar(px: Pixeles) -> Pixeles {
    let lado = px.ancho.min(px.alto);
    if px.ancho == px.alto || lado == 0 {
        return px;
    }
    let (x0, y0) = ((px.ancho - lado) / 2, (px.alto - lado) / 2);
    let mut datos = Vec::with_capacity((lado * lado * 4) as usize);
    for y in y0..y0 + lado {
        let i = ((y * px.ancho + x0) * 4) as usize;
        datos.extend_from_slice(&px.datos[i..i + (lado * 4) as usize]);
    }
    Pixeles { ancho: lado, alto: lado, datos }
}

impl Reproductor {
    fn nuevo(hwnd: HWND, dispositivo: Option<ID3D11Device>, abrir: Vec<PathBuf>) -> Reproductor {
        let h = hwnd.0 as isize;
        let ajustes = Ajustes::leer();
        let semilla = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let mut cola = Cola::nueva(semilla);
        cola.aleatorio = ajustes.aleatorio;
        cola.repetir = match ajustes.repetir {
            1 => Repetir::Todo,
            2 => Repetir::Una,
            _ => Repetir::No,
        };
        let mut r = Reproductor {
            hwnd: h,
            dispositivo,
            motor: None,
            smtc: None,
            recientes: datos::leer_recientes(),
            listas: datos::leer_listas(),
            biblioteca: biblioteca::Biblioteca::abrir(),
            cola,
            sonando: None,
            pagina: Pagina::Inicio,
            atras: Vec::new(),
            viendo: false,
            pestana: 0,
            orden: 0,
            vista: Vec::new(),
            grupos: Vec::new(),
            sucia: true,
            elegido: None,
            columnas_vistas: 1,
            zonas: Zonas::default(),
            pulsada: None,
            desp: Desplazamiento::default(),
            menu: None,
            dialogo: None,
            buscar: Campo::default(),
            cargador: Cargador::nuevo(h, AVISO_CARATULAS, |ruta: &PathBuf| imagenes::miniatura(ruta, 320, imagenes::Vista::SoloContenido).map(cuadrar)),
            caratulas: HashMap::new(),
            video: None,
            arrastrando: None,
            completa: false,
            mini: false,
            volumen_abierto: false,
            desplegado: [false; 2],
            velocidad: 1.0,
            error: None,
            movido: Instant::now(),
            cuarto: u64::MAX,
            pendiente: Rc::default(),
            ajustes,
        };
        r.actualizar_biblioteca();
        if !abrir.is_empty() {
            r.abrir_rutas(abrir);
        }
        r
    }

    fn actualizar_biblioteca(&mut self) {
        let (m, v) = (carpetas(&self.ajustes.musica, false), carpetas(&self.ajustes.videos, true));
        self.biblioteca.actualizar(self.hwnd, AVISO_BIBLIOTECA, m, v);
    }

    pub fn acento(&self) -> Color {
        Color::rgb(ENFASIS.get(self.ajustes.enfasis).unwrap_or(&ENFASIS[0]).1)
    }

    fn pista_de(&self, ruta: &Path) -> Pista {
        self.biblioteca.buscar(ruta).cloned().unwrap_or_else(|| Pista::simple(ruta))
    }

    fn lista_de(&self, nombre: &str) -> Option<&ListaDe> {
        self.listas.iter().find(|l| l.nombre == nombre)
    }

    /// Rehace lo que muestra la página actual.
    fn armar_vista(&mut self) {
        self.sucia = false;
        self.vista.clear();
        self.grupos.clear();
        let de_rutas = |s: &Self, v: &[PathBuf]| v.iter().map(|p| s.pista_de(p)).collect::<Vec<_>>();
        let de_biblioteca = |s: &Self, video: bool| s.biblioteca.pistas.iter().filter(|p| p.video() == video).cloned().collect::<Vec<_>>();
        match self.pagina.clone() {
            Pagina::Inicio => self.vista = de_rutas(self, &self.recientes),
            Pagina::Videos => self.vista = de_biblioteca(self, true),
            Pagina::Cola => self.vista = de_rutas(self, &self.cola.pistas),
            Pagina::Lista(n) => {
                if let Some(l) = self.lista_de(&n) {
                    self.vista = de_rutas(self, &l.pistas);
                }
            }
            Pagina::Musica if self.pestana == 0 => self.vista = de_biblioteca(self, false),
            Pagina::Musica => {
                let por_album = self.pestana == 1;
                let mut v: Vec<(String, String, PathBuf)> = de_biblioteca(self, false)
                    .into_iter()
                    .map(|p| (grupo_de(&p, por_album), if por_album { p.artista.clone() } else { String::new() }, p.ruta))
                    .collect();
                v.sort_by_key(|g| g.0.to_lowercase());
                v.dedup_by(|a, b| a.0 == b.0);
                self.grupos = v;
            }
            Pagina::Album(a) => {
                self.vista = de_biblioteca(self, false).into_iter().filter(|p| grupo_de(p, true) == a).collect();
                self.vista.sort_by_key(|p| (p.numero, p.titulo.to_lowercase()));
            }
            Pagina::Artista(a) => {
                self.vista = de_biblioteca(self, false).into_iter().filter(|p| grupo_de(p, false) == a).collect();
                self.vista.sort_by_key(|p| (p.album.to_lowercase(), p.numero));
            }
            Pagina::Buscar => {
                let q = self.buscar.cadena().trim().to_lowercase();
                if !q.is_empty() {
                    self.vista = self.biblioteca.pistas.iter().filter(|p| [&p.titulo, &p.artista, &p.album].iter().any(|s| s.to_lowercase().contains(&q))).cloned().collect();
                }
            }
            Pagina::Listas | Pagina::Configuracion => {}
        }
        // Solo la biblioteca se ordena: recientes, cola y listas tienen su propio orden.
        if matches!(self.pagina, Pagina::Musica | Pagina::Videos | Pagina::Buscar) {
            match self.orden {
                1 => self.vista.sort_by_key(|p| (p.artista.to_lowercase(), p.album.to_lowercase(), p.numero)),
                2 => self.vista.sort_by_key(|p| (p.album.to_lowercase(), p.numero)),
                3 => self.vista.sort_by_key(|p| std::cmp::Reverse(p.modificado)),
                _ => self.vista.sort_by_key(|p| p.titulo.to_lowercase()),
            }
        }
    }

    fn ir(&mut self, p: Pagina) {
        self.viendo = false;
        self.menu = None;
        if p != self.pagina {
            self.atras.push(std::mem::replace(&mut self.pagina, p));
            if self.atras.len() > 30 {
                self.atras.remove(0);
            }
        }
        self.cambiar_vista();
    }

    fn cambiar_vista(&mut self) {
        self.sucia = true;
        self.elegido = None;
        self.desp.ir(0.0);
    }

    fn volver(&mut self) -> Respuesta {
        if self.viendo {
            self.viendo = false;
            self.video = None;
            if self.completa {
                return self.pantalla_completa(false);
            }
        } else if let Some(p) = self.atras.pop() {
            self.pagina = p;
            if self.pagina != Pagina::Buscar {
                self.buscar.vaciar();
            }
            self.cambiar_vista();
        }
        Respuesta::pintar()
    }

    fn pantalla_completa(&mut self, si: bool) -> Respuesta {
        self.completa = si;
        self.movido = Instant::now();
        Respuesta::luego(move |h| ventana::pantalla_completa(h, si))
    }

    fn mini_ventana(&mut self, si: bool) -> Respuesta {
        self.mini = si;
        self.completa = false;
        self.volumen_abierto = false;
        Respuesta::luego(move |h| {
            ventana::pantalla_completa(h, false);
            ventana::ventanita(h, si, 496.0, 280.0);
        })
    }

    pub fn sonando_video(&self) -> bool {
        self.sonando.is_some() && self.motor.as_ref().is_some_and(|m| m.tamano_de_video().is_some())
    }

    pub fn pausado(&self) -> bool {
        self.sonando.is_none() || self.motor.as_ref().is_none_or(Motor::pausado)
    }

    /// Carga y reproduce la pista actual de la cola.
    fn tocar(&mut self) {
        let Some(ruta) = self.cola.ruta().cloned() else { return };
        self.error = None;
        if self.motor.is_none() {
            self.motor = Motor::nuevo(self.hwnd, self.dispositivo.as_ref()).ok();
        }
        let pista = self.pista_de(&ruta);
        let Some(m) = &mut self.motor else {
            self.error = Some("No se pudo iniciar la reproducción de Windows.".into());
            return;
        };
        let abierto = if es_url(&ruta) { m.abrir_url(&ruta.to_string_lossy()) } else { m.abrir(&ruta) };
        if abierto.is_err() {
            self.error = Some(format!("No se puede abrir \"{}\".", pista.titulo));
            self.sonando = None;
            return;
        }
        m.poner_volumen(self.ajustes.volumen);
        m.silenciar(self.ajustes.silencio);
        m.poner_velocidad(self.velocidad);
        m.reproducir();
        self.video = None;
        if self.ajustes.recordar {
            datos::recordar(&mut self.recientes, &ruta);
            datos::guardar_recientes(&self.recientes);
            self.sucia |= self.pagina == Pagina::Inicio;
        }
        if self.smtc.is_none() {
            self.smtc = smtc::Smtc::nuevo(self.hwnd).ok();
        }
        if let Some(s) = &self.smtc {
            s.pista(&pista.titulo, &pista.artista, pista.video());
            s.estado(true);
        }
        self.sonando = Some(pista);
    }

    /// Cambia la cola por estas rutas y empieza.
    fn reproducir(&mut self, rutas: Vec<PathBuf>, desde: usize) {
        self.cola.poner(rutas, desde);
        self.sucia |= self.pagina == Pagina::Cola;
        self.tocar();
    }

    /// Lo abierto desde fuera (argumentos, arrastrar, cuadro de abrir) se muestra enseguida.
    fn abrir_rutas(&mut self, rutas: Vec<PathBuf>) {
        let mut pistas = Vec::new();
        for r in rutas {
            if r.is_dir() {
                pistas.extend(recorrer(&r));
            } else {
                pistas.push(r);
            }
        }
        if pistas.is_empty() {
            return;
        }
        self.reproducir(pistas, 0);
        self.viendo = true;
    }

    fn alternar(&mut self) {
        if self.sonando.is_some()
            && let Some(m) = &self.motor
        {
            m.alternar();
            let sonando = !m.pausado();
            if let Some(s) = &self.smtc {
                s.estado(sonando);
            }
        } else if self.cola.ruta().is_some() {
            self.tocar();
        } else if !self.vista.is_empty() {
            let rutas = self.vista.iter().map(|p| p.ruta.clone()).collect();
            self.reproducir(rutas, 0);
        }
    }

    fn siguiente(&mut self, sola: bool) {
        if self.cola.siguiente(sola).is_some() {
            self.tocar();
        } else if let Some(m) = &self.motor {
            m.pausar();
            m.ir_a(0.0);
            if let Some(s) = &self.smtc {
                s.estado(false);
            }
        }
    }

    fn anterior(&mut self) {
        // Como el original: pasados unos segundos, vuelve al principio de la misma.
        if let Some(m) = &self.motor
            && self.sonando.is_some()
            && m.posicion() > 3.0
        {
            m.ir_a(0.0);
        } else if self.cola.anterior().is_some() {
            self.tocar();
        } else if let Some(m) = &self.motor {
            m.ir_a(0.0);
        }
    }

    fn saltar(&mut self, segundos: f64) {
        if let Some(m) = &self.motor
            && self.sonando.is_some()
        {
            m.ir_a(m.posicion() + segundos);
        }
    }

    fn poner_volumen(&mut self, v: f64) {
        self.ajustes.volumen = v.clamp(0.0, 1.0);
        self.ajustes.silencio = false;
        if let Some(m) = &self.motor {
            m.poner_volumen(self.ajustes.volumen);
            m.silenciar(false);
        }
    }

    fn silenciar(&mut self) {
        self.ajustes.silencio = !self.ajustes.silencio;
        if let Some(m) = &self.motor {
            m.silenciar(self.ajustes.silencio);
        }
        self.ajustes.guardar();
    }

    /// Sube o baja el volumen con el teclado o la rueda.
    fn volumen_paso(&mut self, d: f64) {
        self.poner_volumen(self.ajustes.volumen + d);
        self.ajustes.guardar();
    }

    fn alternar_aleatorio(&mut self) {
        self.cola.alternar_aleatorio();
        self.ajustes.aleatorio = self.cola.aleatorio;
        self.ajustes.guardar();
    }

    fn ciclar_repetir(&mut self) {
        self.cola.ciclar_repetir();
        self.ajustes.repetir = self.cola.repetir as u8;
        self.ajustes.guardar();
    }

    /// Las rutas a las que apunta un elemento de la página (una pista, un grupo o una lista).
    fn rutas_de(&self, i: usize) -> Vec<PathBuf> {
        if let Some((nombre, _, _)) = self.grupos.get(i) {
            let por_album = self.pestana == 1;
            return self.biblioteca.pistas.iter().filter(|p| !p.video() && grupo_de(p, por_album) == *nombre).map(|p| p.ruta.clone()).collect();
        }
        if self.pagina == Pagina::Listas {
            return self.listas.get(i).map(|l| l.pistas.clone()).unwrap_or_default();
        }
        self.vista.get(i).map(|p| p.ruta.clone()).into_iter().collect()
    }

    /// Doble clic o Intro sobre un elemento.
    fn activar_elemento(&mut self, i: usize) {
        if let Some((nombre, _, _)) = self.grupos.get(i) {
            let p = if self.pestana == 1 { Pagina::Album(nombre.clone()) } else { Pagina::Artista(nombre.clone()) };
            self.ir(p);
            return;
        }
        if self.pagina == Pagina::Listas {
            if let Some(l) = self.listas.get(i) {
                self.ir(Pagina::Lista(l.nombre.clone()));
            }
            return;
        }
        if i >= self.vista.len() {
            return;
        }
        if self.pagina == Pagina::Cola {
            self.cola.saltar(i);
            self.tocar();
        } else if matches!(self.pagina, Pagina::Inicio | Pagina::Videos) {
            // En las cuadrículas se reproduce solo lo elegido.
            let r = vec![self.vista[i].ruta.clone()];
            self.reproducir(r, 0);
        } else {
            let rutas = self.vista.iter().map(|p| p.ruta.clone()).collect();
            self.reproducir(rutas, i);
        }
        if self.sonando.as_ref().is_some_and(Pista::video) {
            self.viendo = true;
        }
    }

    fn agregar_a_lista(&mut self, nombre: &str, rutas: Vec<PathBuf>) {
        if let Some(l) = self.listas.iter_mut().find(|l| l.nombre == nombre) {
            l.pistas.extend(rutas);
            datos::guardar_lista(l);
            self.sucia = true;
        }
    }

    fn crear_lista(&mut self, nombre: &str, rutas: Vec<PathBuf>) {
        let base = datos::nombre_valido(nombre);
        if base.is_empty() {
            return;
        }
        let mut nombre = base.clone();
        let mut n = 2;
        while self.listas.iter().any(|l| l.nombre.eq_ignore_ascii_case(&nombre)) {
            nombre = format!("{base} ({n})");
            n += 1;
        }
        datos::guardar_lista(&ListaDe { nombre, pistas: rutas });
        self.listas = datos::leer_listas();
        self.sucia = true;
    }

    fn menu_agregar(&self) -> Vec<Elemento> {
        let mut v = vec![Elemento::item(cmd::A_LA_COLA, "Cola de reproducción"), Elemento::Separador, Elemento::item(cmd::NUEVA_LISTA, "Nueva lista de reproducción").con_icono('\u{E710}')];
        v.extend(self.listas.iter().take(30).enumerate().map(|(i, l)| Elemento::item(cmd::A_LISTA + i as u32, l.nombre.clone())));
        v
    }

    fn menu_de_elemento(&self, i: usize) -> Vec<Elemento> {
        let mut v = vec![
            Elemento::item(cmd::REPRODUCIR, "Reproducir").con_icono('\u{E768}'),
            Elemento::item(cmd::A_CONTINUACION, "Reproducir a continuación").con_icono('\u{E893}'),
            Elemento::submenu("Agregar a", self.menu_agregar()).con_icono('\u{E710}'),
        ];
        if self.pagina == Pagina::Listas {
            v.push(Elemento::Separador);
            v.push(Elemento::item(cmd::RENOMBRAR_LISTA, "Cambiar nombre").con_icono('\u{E8AC}'));
            v.push(Elemento::item(cmd::BORRAR_LISTA, "Eliminar lista").con_icono('\u{E74D}'));
            return v;
        }
        let Some(p) = self.vista.get(i) else { return v };
        let local = !es_url(&p.ruta);
        v.push(Elemento::Separador);
        if !p.video() {
            v.push(Elemento::item(cmd::ARTISTA, "Mostrar artista").con_icono('\u{E716}').si(!p.artista.is_empty()));
            v.push(Elemento::item(cmd::ALBUM, "Mostrar álbum").con_icono('\u{E93C}').si(!p.album.is_empty()));
            v.push(Elemento::item(cmd::EDITAR, "Editar información").con_icono('\u{E70F}').si(local));
        }
        v.push(Elemento::item(cmd::PROPIEDADES, "Propiedades").con_icono('\u{E946}').si(local));
        v.push(Elemento::item(cmd::UBICACION, "Abrir ubicación del archivo").con_icono('\u{E838}').si(local));
        v.push(Elemento::Separador);
        match self.pagina {
            Pagina::Cola | Pagina::Lista(_) => {
                v.push(Elemento::item(cmd::SUBIR, "Subir").con_icono('\u{E74A}').si(i > 0));
                v.push(Elemento::item(cmd::BAJAR, "Bajar").con_icono('\u{E74B}').si(i + 1 < self.vista.len()));
                v.push(Elemento::item(cmd::QUITAR, "Quitar").con_icono('\u{E738}'));
            }
            Pagina::Inicio => v.push(Elemento::item(cmd::QUITAR, "Quitar de recientes").con_icono('\u{E738}')),
            _ => v.push(Elemento::item(cmd::ELIMINAR, "Eliminar").con_icono('\u{E74D}').si(local)),
        }
        v
    }

    fn menu_mas(&self) -> Vec<Elemento> {
        let hay = self.sonando.is_some();
        let local = self.sonando.as_ref().is_some_and(|p| !es_url(&p.ruta));
        let velocidades = VELOCIDADES.iter().map(|&v| Elemento::item(cmd::VELOCIDAD + (v * 4.0) as u32, format!("{v}x")).opcion(v == self.velocidad)).collect();
        vec![
            Elemento::item(cmd::PROPIEDADES, "Propiedades").con_icono('\u{E946}').atajo("Ctrl+I").si(local),
            Elemento::Separador,
            Elemento::submenu("Velocidad", velocidades).con_icono('\u{EC57}').si(hay),
            Elemento::item(cmd::ATRAS10, "Retroceder 10 segundos").con_icono('\u{ED3C}').atajo("Ctrl+Izquierda").si(hay),
            Elemento::item(cmd::ADELANTE30, "Avanzar 30 segundos").con_icono('\u{ED3D}').atajo("Ctrl+Derecha").si(hay),
        ]
    }

    fn pedir_archivos(&self) -> Respuesta {
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            let todo: Vec<String> = biblioteca::AUDIO.iter().chain(biblioteca::VIDEO).map(|e| format!("*.{e}")).collect();
            let filtro = todo.join(";");
            let v = shell::elegir_archivos(h, &[("Archivos multimedia", &filtro), ("Todos los archivos", "*.*")], true);
            if !v.is_empty() {
                *pendiente.borrow_mut() = Some(Pendiente::Abrir(v));
            }
        })
    }

    fn pedir_carpeta(&self, para: Option<u8>) -> Respuesta {
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            if let Some(c) = shell::elegir_carpeta(h, "Seleccionar carpeta") {
                *pendiente.borrow_mut() = Some(match para {
                    Some(k) => Pendiente::Biblioteca(k, c),
                    None => Pendiente::Carpeta(c),
                });
            }
        })
    }

    fn atender_pendiente(&mut self) {
        let p = self.pendiente.borrow_mut().take();
        match p {
            Some(Pendiente::Abrir(v)) => self.abrir_rutas(v),
            Some(Pendiente::Carpeta(c)) => self.abrir_rutas(vec![c]),
            Some(Pendiente::Biblioteca(k, c)) => {
                let videos = k == 1;
                let mut lista = carpetas(if videos { &self.ajustes.videos } else { &self.ajustes.musica }, videos);
                if !lista.contains(&c) {
                    lista.push(c);
                }
                if videos {
                    self.ajustes.videos = lista;
                } else {
                    self.ajustes.musica = lista;
                }
                self.desplegado[k as usize] = true;
                self.ajustes.guardar();
                self.actualizar_biblioteca();
            }
            Some(Pendiente::Eliminado(r)) => {
                self.biblioteca.quitar(&r);
                self.recientes.retain(|x| *x != r);
                datos::guardar_recientes(&self.recientes);
                if let Some(i) = self.cola.pistas.iter().position(|x| *x == r) {
                    self.cola.quitar(i);
                }
                self.sucia = true;
            }
            None => {}
        }
    }

    fn hacer(&mut self, c: u32, de: DeQue) -> Respuesta {
        if c >= cmd::A_LISTA {
            let rutas = self.rutas_del_menu(&de);
            if let Some(nombre) = self.listas.get((c - cmd::A_LISTA) as usize).map(|l| l.nombre.clone()) {
                self.agregar_a_lista(&nombre, rutas);
            }
            return Respuesta::pintar();
        }
        if c >= cmd::VELOCIDAD {
            self.velocidad = (c - cmd::VELOCIDAD) as f64 / 4.0;
            if let Some(m) = &self.motor {
                m.poner_velocidad(self.velocidad);
            }
            return Respuesta::pintar();
        }
        if c >= cmd::ENFASIS {
            self.ajustes.enfasis = (c - cmd::ENFASIS) as usize;
            self.ajustes.guardar();
            return Respuesta::pintar();
        }
        if c >= cmd::ORDEN {
            self.orden = (c - cmd::ORDEN) as u8;
            self.cambiar_vista();
            return Respuesta::pintar();
        }
        let elemento = if let DeQue::Elemento(i) = de { Some(i) } else { None };
        let pista = match elemento {
            Some(i) => self.vista.get(i).cloned(),
            None => self.sonando.clone(),
        };
        match c {
            cmd::ABRIR_ARCHIVO => return self.pedir_archivos(),
            cmd::ABRIR_CARPETA => return self.pedir_carpeta(None),
            cmd::ABRIR_URL => self.dialogo = Some(dialogo::Dialogo::url()),
            cmd::ATRAS10 => self.saltar(-10.0),
            cmd::ADELANTE30 => self.saltar(30.0),
            cmd::REPRODUCIR => {
                if let Some(i) = elemento {
                    if self.grupos.is_empty() && self.pagina != Pagina::Listas {
                        self.activar_elemento(i);
                    } else {
                        let r = self.rutas_del_menu(&de);
                        self.reproducir(r, 0);
                    }
                }
            }
            cmd::A_CONTINUACION => {
                let r = self.rutas_del_menu(&de);
                self.cola.a_continuacion(r);
                self.sucia = true;
            }
            cmd::A_LA_COLA => {
                let r = self.rutas_del_menu(&de);
                self.cola.agregar(r);
                self.sucia = true;
            }
            cmd::NUEVA_LISTA => self.dialogo = Some(dialogo::Dialogo::nueva_lista(self.rutas_del_menu(&de))),
            cmd::ARTISTA => {
                if let Some(p) = pista {
                    self.ir(Pagina::Artista(grupo_de(&p, false)));
                }
            }
            cmd::ALBUM => {
                if let Some(p) = pista {
                    self.ir(Pagina::Album(grupo_de(&p, true)));
                }
            }
            cmd::EDITAR => {
                if let Some(p) = pista {
                    self.dialogo = Some(dialogo::Dialogo::editar(p));
                }
            }
            cmd::PROPIEDADES => {
                if let Some(p) = pista {
                    return Respuesta::luego(move |h| shell::propiedades(h, &p.ruta));
                }
            }
            cmd::UBICACION => {
                if let Some(p) = pista {
                    return Respuesta::luego(move |_| shell::mostrar_en_carpeta(&p.ruta));
                }
            }
            cmd::SUBIR | cmd::BAJAR | cmd::QUITAR => {
                if let Some(i) = elemento {
                    self.editar_orden(i, c);
                }
            }
            cmd::ELIMINAR => {
                if let Some(p) = pista {
                    let pendiente = self.pendiente.clone();
                    // Se suelta el archivo para poder moverlo.
                    if self.sonando.as_ref().is_some_and(|s| s.ruta == p.ruta) {
                        if let Some(m) = &mut self.motor {
                            m.soltar();
                        }
                        self.sonando = None;
                    }
                    return Respuesta::luego(move |h| {
                        let nombre = p.ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let texto = format!("{nombre} se moverá a la Papelera de reciclaje.");
                        if shell::preguntar(h, "Reproductor multimedia", "¿Quieres eliminar este archivo?", &texto, "Eliminar") && shell::a_la_papelera(std::slice::from_ref(&p.ruta), h) {
                            *pendiente.borrow_mut() = Some(Pendiente::Eliminado(p.ruta));
                        }
                    });
                }
            }
            cmd::RENOMBRAR_LISTA => {
                if let Some(l) = elemento.and_then(|i| self.listas.get(i)) {
                    self.dialogo = Some(dialogo::Dialogo::renombrar(l.nombre.clone()));
                }
            }
            cmd::BORRAR_LISTA => {
                if let Some(nombre) = elemento.and_then(|i| self.listas.get(i)).map(|l| l.nombre.clone()) {
                    datos::borrar_lista(&nombre);
                    self.listas = datos::leer_listas();
                    if self.pagina == Pagina::Lista(nombre) {
                        self.ir(Pagina::Listas);
                    }
                    self.sucia = true;
                }
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    fn rutas_del_menu(&self, de: &DeQue) -> Vec<PathBuf> {
        match de {
            DeQue::Elemento(i) => self.rutas_de(*i),
            DeQue::Todo => self.vista.iter().map(|p| p.ruta.clone()).collect(),
            DeQue::General => self.sonando.iter().map(|p| p.ruta.clone()).collect(),
        }
    }

    /// Subir, bajar o quitar en la cola, una lista o los recientes.
    fn editar_orden(&mut self, i: usize, c: u32) {
        match self.pagina.clone() {
            Pagina::Cola => match c {
                cmd::QUITAR => self.cola.quitar(i),
                _ => self.cola.mover(i, c == cmd::SUBIR),
            },
            Pagina::Lista(n) => {
                if let Some(l) = self.listas.iter_mut().find(|l| l.nombre == n)
                    && i < l.pistas.len()
                {
                    match c {
                        cmd::QUITAR => {
                            l.pistas.remove(i);
                        }
                        cmd::SUBIR if i > 0 => l.pistas.swap(i, i - 1),
                        cmd::BAJAR if i + 1 < l.pistas.len() => l.pistas.swap(i, i + 1),
                        _ => {}
                    }
                    datos::guardar_lista(l);
                }
            }
            Pagina::Inicio if i < self.recientes.len() => {
                self.recientes.remove(i);
                datos::guardar_recientes(&self.recientes);
            }
            _ => {}
        }
        self.elegido = None;
        self.sucia = true;
    }

    fn abrir_menu(&mut self, x: f32, y: f32, e: Vec<Elemento>, de: DeQue) {
        self.menu = Some((Menu::de_barra(x, y, e), de));
    }

    fn pulsar(&mut self, x: f32, y: f32, v: &Ventana) -> Respuesta {
        if let Some((m, de)) = &mut self.menu {
            let de = de.clone();
            self.pulsada = None;
            return match m.clic(x, y) {
                Clic::Elegido(c) => {
                    self.menu = None;
                    self.hacer(c, de)
                }
                Clic::Dentro => Respuesta::pintar(),
                Clic::Fuera => {
                    self.menu = None;
                    Respuesta::pintar()
                }
            };
        }
        let z = self.zonas.en(x, y);
        self.pulsada = z;
        let r = z.and_then(|z| self.zonas.rect(z)).unwrap_or_default();
        if let Some(d) = &mut self.dialogo {
            if let Some(Z::Dialogo(z)) = z {
                match z {
                    dialogo::Z::Campo(i) => d.clic(i, x - r.x - 10.0),
                    dialogo::Z::Aceptar => return self.aceptar_dialogo(),
                    dialogo::Z::Cancelar => self.dialogo = None,
                }
            }
            return Respuesta::pintar();
        }
        self.buscar.enfocado = z == Some(Z::Buscar);
        if self.volumen_abierto && !matches!(z, Some(Z::VolSilencio | Z::VolBarra | Z::Panel | Z::Volumen)) {
            self.volumen_abierto = false;
        }
        if self.desp.pulsar(x, y) {
            return Respuesta::pintar();
        }
        let Some(z) = z else { return Respuesta::pintar() };
        match z {
            Z::Atras => return self.volver(),
            Z::Buscar => {
                self.buscar.clic(x - r.x - 12.0);
                if !self.buscar.cadena().is_empty() {
                    self.ir(Pagina::Buscar);
                }
            }
            Z::Nav(i) => {
                let p = [Pagina::Inicio, Pagina::Musica, Pagina::Videos, Pagina::Cola, Pagina::Listas, Pagina::Configuracion][i as usize].clone();
                self.buscar.vaciar();
                self.ir(p);
            }
            Z::AbrirArchivo if self.pagina == Pagina::Cola => {
                let pendiente = self.pendiente.clone();
                let cola: Vec<PathBuf> = self.cola.pistas.clone();
                return Respuesta::luego(move |h| {
                    let v = shell::elegir_archivos(h, &[("Todos los archivos", "*.*")], true);
                    if !v.is_empty() {
                        let mut todas = cola;
                        todas.extend(v);
                        *pendiente.borrow_mut() = Some(Pendiente::Abrir(todas));
                    }
                });
            }
            Z::AbrirArchivo => return self.pedir_archivos(),
            Z::AbrirMas => {
                let e = vec![
                    Elemento::item(cmd::ABRIR_ARCHIVO, "Abrir archivo(s)").con_icono('\u{E8E5}'),
                    Elemento::item(cmd::ABRIR_CARPETA, "Abrir carpeta").con_icono('\u{E838}'),
                    Elemento::item(cmd::ABRIR_URL, "Abrir dirección URL").con_icono('\u{E774}'),
                ];
                self.abrir_menu(r.derecha() - 220.0, r.abajo() + 4.0, e, DeQue::General);
            }
            Z::Ficha(i) => {
                self.elegido = Some(i);
                self.activar_elemento(i);
            }
            Z::Fila(i) => self.elegido = Some(i),
            Z::Tocar(i) => self.activar_elemento(i),
            Z::Pestana(i) => {
                self.pestana = i;
                self.cambiar_vista();
            }
            Z::Orden => {
                let e = ["A - Z", "Artista", "Álbum", "Fecha de modificación"].iter().enumerate().map(|(i, t)| Elemento::item(cmd::ORDEN + i as u32, *t).opcion(self.orden == i as u8)).collect();
                self.abrir_menu(r.x, r.abajo() + 4.0, e, DeQue::General);
            }
            Z::Aleatorizar => {
                if !self.vista.is_empty() {
                    let rutas: Vec<PathBuf> = self.vista.iter().map(|p| p.ruta.clone()).collect();
                    if !self.cola.aleatorio {
                        self.alternar_aleatorio();
                    }
                    let desde = (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()) as usize) % rutas.len();
                    self.reproducir(rutas, desde);
                }
            }
            Z::ReproducirTodo => {
                let rutas: Vec<PathBuf> = self.vista.iter().map(|p| p.ruta.clone()).collect();
                if !rutas.is_empty() {
                    self.reproducir(rutas, 0);
                }
            }
            Z::Agregar(k) => return self.pedir_carpeta(Some(k)),
            Z::Quitar(k, i) => {
                let videos = k == 1;
                let mut lista = carpetas(if videos { &self.ajustes.videos } else { &self.ajustes.musica }, videos);
                if i < lista.len() {
                    lista.remove(i);
                }
                if videos {
                    self.ajustes.videos = lista;
                } else {
                    self.ajustes.musica = lista;
                }
                self.ajustes.guardar();
                self.actualizar_biblioteca();
            }
            Z::Desplegar(k) => self.desplegado[k as usize] = !self.desplegado[k as usize],
            Z::Actualizar => self.actualizar_biblioteca(),
            Z::Enfasis => {
                let e = ENFASIS.iter().enumerate().map(|(i, c)| Elemento::item(cmd::ENFASIS + i as u32, c.0).opcion(i == self.ajustes.enfasis)).collect();
                self.abrir_menu(r.derecha() - 180.0, r.abajo(), e, DeQue::General);
            }
            Z::Recordar => {
                self.ajustes.recordar = !self.ajustes.recordar;
                if !self.ajustes.recordar {
                    self.recientes.clear();
                    datos::guardar_recientes(&self.recientes);
                }
                self.ajustes.guardar();
            }
            Z::NuevaLista => self.dialogo = Some(dialogo::Dialogo::nueva_lista(Vec::new())),
            Z::BorrarCola => {
                self.cola.vaciar();
                if let Some(m) = &mut self.motor {
                    m.soltar();
                }
                self.sonando = None;
                self.sucia = true;
            }
            Z::AgregarA => {
                let e = self.menu_agregar();
                self.abrir_menu(r.x, r.abajo() + 4.0, e, DeQue::Todo);
            }
            Z::MasDeLista => {
                if let Pagina::Lista(n) = &self.pagina
                    && let Some(i) = self.listas.iter().position(|l| l.nombre == *n)
                {
                    let e = vec![
                        Elemento::item(cmd::RENOMBRAR_LISTA, "Cambiar nombre").con_icono('\u{E8AC}'),
                        Elemento::item(cmd::BORRAR_LISTA, "Eliminar lista").con_icono('\u{E74D}'),
                    ];
                    self.abrir_menu(r.x, r.abajo() + 4.0, e, DeQue::Elemento(i));
                }
            }
            Z::Barra | Z::VolBarra => {
                self.arrastrando = Some((z, r));
                self.arrastrar(x);
            }
            Z::Aleatorio => self.alternar_aleatorio(),
            Z::Anterior => self.anterior(),
            Z::Atras10 => self.saltar(-10.0),
            Z::Reproducir => self.alternar(),
            Z::Adelante30 => self.saltar(30.0),
            Z::Siguiente => self.siguiente(false),
            Z::Repetir => self.ciclar_repetir(),
            Z::Volumen => self.volumen_abierto = !self.volumen_abierto,
            Z::VolSilencio => self.silenciar(),
            Z::Completa => {
                self.viendo = true;
                return self.pantalla_completa(!self.completa);
            }
            Z::Mini => return self.mini_ventana(true),
            Z::Restaurar => return self.mini_ventana(false),
            Z::Mas => {
                let e = self.menu_mas();
                self.abrir_menu(v.ancho - 320.0, r.y, e, DeQue::General);
            }
            Z::Titulo => self.viendo = self.sonando.is_some(),
            Z::Escena => {
                if self.sonando_video() {
                    self.alternar();
                }
            }
            Z::Panel | Z::Dialogo(_) => {}
        }
        Respuesta::pintar()
    }

    fn aceptar_dialogo(&mut self) -> Respuesta {
        let Some(d) = self.dialogo.take() else { return Respuesta::nada() };
        let campo = |i: usize| d.campos.get(i).map(|c| c.1.cadena().trim().to_string()).unwrap_or_default();
        match &d.tipo {
            dialogo::Tipo::NuevaLista(rutas) => self.crear_lista(&campo(0), rutas.clone()),
            dialogo::Tipo::Renombrar(vieja) => {
                let nombre = datos::nombre_valido(&campo(0));
                let libre = !self.listas.iter().any(|l| l.nombre.eq_ignore_ascii_case(&nombre) && l.nombre != *vieja);
                if !nombre.is_empty() && libre && nombre != *vieja {
                    if let Some(l) = self.listas.iter_mut().find(|l| l.nombre == *vieja) {
                        datos::borrar_lista(vieja);
                        l.nombre = nombre.clone();
                        datos::guardar_lista(l);
                    }
                    self.listas = datos::leer_listas();
                    if self.pagina == Pagina::Lista(vieja.clone()) {
                        self.pagina = Pagina::Lista(nombre);
                    }
                    self.sucia = true;
                }
            }
            dialogo::Tipo::Url => {
                let url = campo(0);
                if es_url(Path::new(&url)) {
                    self.reproducir(vec![url.into()], 0);
                    self.viendo = true;
                }
            }
            dialogo::Tipo::Editar(p) => {
                let mut p = p.clone();
                (p.titulo, p.artista, p.album, p.genero) = (campo(0), campo(1), campo(2), campo(3));
                p.anio = campo(4).parse().unwrap_or(0);
                p.numero = campo(5).parse().unwrap_or(0);
                if self.sonando.as_ref().is_some_and(|s| s.ruta == p.ruta) {
                    self.error = Some("No se puede cambiar la información de lo que está sonando.".into());
                    return Respuesta::pintar();
                }
                match biblioteca::escribir_etiquetas(&p) {
                    Ok(()) => {
                        self.biblioteca.poner(biblioteca::leer(&p.ruta));
                        self.sucia = true;
                    }
                    Err(e) => {
                        let texto = e.message();
                        return Respuesta::luego(move |h| {
                            shell::preguntar(h, "Reproductor multimedia", "No se pudo guardar la información", &texto, "Cerrar");
                        });
                    }
                }
            }
        }
        Respuesta::pintar()
    }

    fn arrastrar(&mut self, x: f32) {
        let Some((z, r)) = self.arrastrando else { return };
        let t = valor_en(r, x) as f64;
        match z {
            Z::Barra => {
                if let Some(m) = &self.motor
                    && self.sonando.is_some()
                {
                    m.ir_a(t * m.duracion());
                }
            }
            Z::VolBarra => self.poner_volumen(t),
            _ => {}
        }
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, v: &Ventana) -> Respuesta {
        if let Some((m, de)) = &mut self.menu {
            let de = de.clone();
            if vk == 0x1B {
                self.menu = None;
            } else if let Some(c) = m.tecla(vk) {
                self.menu = None;
                return self.hacer(c, de);
            }
            return Respuesta::pintar();
        }
        if let Some(d) = &mut self.dialogo {
            match vk {
                0x1B => self.dialogo = None,
                0x0D => return self.aceptar_dialogo(),
                _ => d.tecla(vk, ctrl, mayus, v.hwnd),
            }
            return Respuesta::pintar();
        }
        if self.buscar.enfocado {
            match vk {
                0x1B => {
                    self.buscar.vaciar();
                    self.buscar.enfocado = false;
                    return self.volver();
                }
                0x0D => self.ir(Pagina::Buscar),
                _ => {
                    self.buscar.tecla(vk, ctrl, mayus, v.hwnd);
                    self.sucia = true;
                }
            }
            return Respuesta::pintar();
        }
        match vk {
            0x20 => self.alternar(),
            0x50 if ctrl => self.alternar(),
            0x46 if ctrl => self.siguiente(false),
            0x42 if ctrl => self.anterior(),
            0x48 if ctrl => self.alternar_aleatorio(),
            0x54 if ctrl => self.ciclar_repetir(),
            0x25 if ctrl || self.viendo => self.saltar(-10.0),
            0x27 if ctrl || self.viendo => self.saltar(30.0),
            0x76 => self.silenciar(),
            0x77 => self.volumen_paso(-0.05),
            0x78 => self.volumen_paso(0.05),
            0x26 if self.viendo => self.volumen_paso(0.05),
            0x28 if self.viendo => self.volumen_paso(-0.05),
            0x7A => {
                if self.sonando.is_some() {
                    self.viendo = true;
                    return self.pantalla_completa(!self.completa);
                }
            }
            0x1B => {
                if self.completa {
                    return self.pantalla_completa(false);
                }
                if self.mini {
                    return self.mini_ventana(false);
                }
                return self.volver();
            }
            0x4F if ctrl => return self.pedir_archivos(),
            0x49 if ctrl => return self.hacer(cmd::PROPIEDADES, DeQue::General),
            0x26 | 0x28 => {
                let n = if self.grupos.is_empty() { self.vista.len() } else { self.grupos.len() };
                if n > 0 {
                    let i = self.elegido.map_or(0, |i| if vk == 0x26 { i.saturating_sub(1) } else { (i + 1).min(n - 1) });
                    self.elegido = Some(i);
                    self.mostrar(i);
                }
            }
            0x0D => {
                if let Some(i) = self.elegido {
                    self.activar_elemento(i);
                }
            }
            0x2E => {
                if let Some(i) = self.elegido
                    && i < self.vista.len()
                {
                    match self.pagina {
                        Pagina::Cola | Pagina::Lista(_) | Pagina::Inicio => self.editar_orden(i, cmd::QUITAR),
                        _ => return self.hacer(cmd::ELIMINAR, DeQue::Elemento(i)),
                    }
                }
            }
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn al_latir(&mut self) -> Respuesta {
        let Some(m) = &self.motor else { return Respuesta::nada() };
        let cuarto = (m.posicion() * 4.0) as u64;
        let video = self.viendo && m.tamano_de_video().is_some() && m.hay_cuadro();
        // En pantalla completa los controles se esconden a los 3 segundos.
        let esconder = self.completa && !m.pausado() && (2900..3300).contains(&self.movido.elapsed().as_millis());
        let cambio = cuarto != self.cuarto || video || esconder;
        self.cuarto = cuarto;
        Respuesta::si(cambio)
    }

    fn aviso(&mut self, n: u32) -> Respuesta {
        match n {
            AVISO_BIBLIOTECA => {
                if self.biblioteca.recibir() {
                    self.sucia = true;
                }
            }
            AVISO_CARATULAS => {
                for (ruta, px) in self.cargador.recibir() {
                    self.caratulas.insert(ruta, px.map(EnPantalla::nueva));
                }
            }
            medios::FIN => self.siguiente(true),
            medios::ERROR => {
                if let Some(p) = &self.sonando {
                    self.error = Some(format!("No se puede reproducir \"{}\": falta un códec o el archivo está dañado.", p.titulo));
                }
            }
            medios::CARGADO => {
                // Recién ahora se sabe si trae imagen.
                if self.sonando_video() && self.sonando.as_ref().is_some_and(|p| es_url(&p.ruta) || p.video()) {
                    self.viendo = true;
                }
            }
            smtc::TOCAR => {
                if self.pausado() {
                    self.alternar();
                }
            }
            smtc::PAUSAR => {
                if !self.pausado() {
                    self.alternar();
                }
            }
            smtc::SIGUIENTE => self.siguiente(false),
            smtc::ANTERIOR => self.anterior(),
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }
}

/// El álbum o artista con el que se agrupa una pista.
pub fn grupo_de(p: &Pista, por_album: bool) -> String {
    let (nombre, vacio) = if por_album { (&p.album, "Álbum desconocido") } else { (&p.artista, "Artista desconocido") };
    if nombre.is_empty() { vacio.into() } else { nombre.clone() }
}

/// Todo lo reproducible de una carpeta y sus subcarpetas, en orden.
fn recorrer(c: &Path) -> Vec<PathBuf> {
    let mut salida = Vec::new();
    let mut pendientes = vec![c.to_owned()];
    while let Some(d) = pendientes.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let ruta = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                pendientes.push(ruta);
            } else if biblioteca::es_multimedia(&ruta) {
                salida.push(ruta);
            }
        }
    }
    salida.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    salida
}

impl App for Reproductor {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        if self.sucia {
            self.armar_vista();
        }
        self.zonas.limpiar();
        if self.mini {
            self.pintar_mini(l, v);
        } else if self.viendo {
            self.pintar_escena(l, v);
        } else {
            self.pintar_nav(l, v);
            self.pintar_pagina(l, v);
            self.pintar_barra(l, v);
        }
        if self.volumen_abierto {
            self.pintar_volumen(l, v);
        }
        let acento = self.acento();
        if let Some(d) = &mut self.dialogo {
            d.pintar(l, v, &mut self.zonas, acento);
        }
        if let Some((m, _)) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta {
        match e {
            Evento::Mover { x, y } => {
                let quieto = self.movido.elapsed().as_secs() >= 3;
                self.movido = Instant::now();
                if let Some((m, _)) = &mut self.menu {
                    return Respuesta::si(m.mover(x, y));
                }
                if self.arrastrando.is_some() {
                    self.arrastrar(x);
                    return Respuesta::pintar();
                }
                let desp = self.desp.mover(x, y);
                let zona = self.zonas.mover(x, y);
                Respuesta::si(desp || zona || (self.completa && quieto))
            }
            Evento::Salio => {
                self.zonas.sobre = None;
                Respuesta::pintar()
            }
            Evento::Pulsar { x, y } => self.pulsar(x, y, v),
            Evento::Soltar { .. } => {
                self.desp.soltar();
                if self.arrastrando.take().is_some() {
                    self.ajustes.guardar();
                }
                Respuesta::pintar()
            }
            Evento::DobleClic { x, y } => {
                if self.menu.is_some() || self.dialogo.is_some() {
                    return self.pulsar(x, y, v);
                }
                let z = self.zonas.en(x, y);
                // Si el primer clic cambió de pantalla, el segundo no vale.
                if z != self.pulsada {
                    return Respuesta::nada();
                }
                match z {
                    // Las fichas actúan con un solo clic.
                    Some(Z::Ficha(_)) => Respuesta::nada(),
                    Some(Z::Fila(i)) => {
                        self.activar_elemento(i);
                        Respuesta::pintar()
                    }
                    Some(Z::Escena) => {
                        // El primer clic del doble ya pausó: se deshace.
                        if self.sonando_video() {
                            self.alternar();
                        }
                        self.pantalla_completa(!self.completa)
                    }
                    _ => self.pulsar(x, y, v),
                }
            }
            Evento::Derecho { x, y } => {
                self.menu = None;
                if self.dialogo.is_none()
                    && let Some(Z::Ficha(i) | Z::Fila(i) | Z::Tocar(i)) = self.zonas.en(x, y)
                {
                    self.elegido = Some(i);
                    let e = self.menu_de_elemento(i);
                    self.menu = Some((Menu::nuevo(x, y, e).con_alto(32.0), DeQue::Elemento(i)));
                }
                Respuesta::pintar()
            }
            Evento::Rueda { pasos, .. } => {
                if self.viendo || self.mini {
                    self.volumen_paso(pasos as f64 * 0.05);
                    return Respuesta::pintar();
                }
                self.menu = None;
                Respuesta::si(self.desp.rueda(pasos))
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus, v),
            Evento::Caracter(c) => {
                if let Some(d) = &mut self.dialogo {
                    d.caracter(c);
                } else if self.buscar.enfocado && !c.is_control() {
                    self.buscar.caracter(c);
                    self.ir(Pagina::Buscar);
                } else {
                    return Respuesta::nada();
                }
                Respuesta::pintar()
            }
            Evento::Temporizador => self.al_latir(),
            Evento::TeclaAlt(_) | Evento::Central { .. } | Evento::PulsarDerecho { .. } => Respuesta::nada(),
            Evento::Aviso(n) => self.aviso(n),
            Evento::Refrescar => {
                self.atender_pendiente();
                Respuesta::pintar()
            }
            Evento::Activada(_) => Respuesta::pintar(),
            Evento::Desactivada => {
                self.menu = None;
                Respuesta::pintar()
            }
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        let franja = self.mini || y < if self.viendo { 32.0 } else { 48.0 };
        franja && self.zonas.en(x, y).is_none_or(|z| z == Z::Escena) && self.dialogo.is_none() && self.menu.is_none()
    }

    fn intervalo(&self) -> u32 {
        match &self.motor {
            Some(m) if self.sonando.is_some() && !m.pausado() => {
                if self.viendo && m.tamano_de_video().is_some() { 10 } else { 250 }
            }
            _ => 0,
        }
    }

    fn soltar_archivos(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        self.abrir_rutas(rutas);
        Respuesta::pintar()
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let archivos: Vec<PathBuf> = argumentos.iter().filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
    let dispositivo = medios::dispositivo_de_video();
    let op = Opciones {
        titulo: "Reproductor multimedia",
        ancho: 1100.0,
        alto: 720.0,
        alto_titulo: 48.0,
        maximizada: argumentos.iter().any(|a| a == "--max"),
        gpu: true,
        icono: ventana::icono_propio(),
        oscura: false,
        dispositivo: dispositivo.clone(),
    };
    ventana::ejecutar(op, |v| Box::new(Reproductor::nuevo(v, dispositivo, archivos)))
}
