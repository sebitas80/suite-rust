//! Explorador de archivos: una réplica del de Windows 11.
#![windows_subsystem = "windows"]

mod arbol;
mod barras;
mod datos;
mod iconos;
mod lugar;
mod menus;
mod ordenes;
mod paginas;
mod sistema;
mod vista;

use arbol::Arbol;
use datos::{Ajustes, Forma};
use iconos::Iconos;
use kit::campo::Campo;
use kit::controles::{Desplazamiento, Zonas};
use kit::menu::{Clic, Menu};
use kit::ventana::{self, App, Cursor, Evento, Opciones, Respuesta, Ventana, ctrl_pulsado, mayus_pulsado};
use kit::{Lienzo, Rect, shell};
use lugar::{Entrada, Lugar};
use menus::{Objetivo, cmd};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;
use vista::{Disposicion, Seleccion, Ver};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Ole::OleInitialize;

pub const AV_ICONOS: u32 = 1;
pub const AV_CAMBIO: u32 = 2;
pub const AV_BUSQUEDA: u32 = 3;
pub const AV_SOLTAR: u32 = 4;
pub const AV_TAREA: u32 = 5;

pub const ALTO_PESTANAS: f32 = 32.0;
/// Donde empiezan el panel y el contenido (pestañas, navegación y comandos).
pub const ARRIBA: f32 = 128.0;
pub const ALTO_ESTADO: f32 = 24.0;
pub const ANCHO_DETALLES: f32 = 300.0;

/// Las zonas que responden al puntero.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    Pestana(usize),
    Cerrar(usize),
    Nueva,
    Atras,
    Adelante,
    Subir,
    Actualizar,
    Sitio,
    Miga(usize),
    Chevron(usize),
    Direccion,
    Buscar,
    Limpiar,
    /// Botón de la barra de comandos.
    Cmd(u32),
    Arbol(usize),
    Desplegar(usize),
    Divisor,
    Columna(usize),
    Borde(usize),
    /// El área de la lista (vacía o no).
    Contenido,
    /// Fichas de Inicio, Galería y Este equipo, y filas de Inicio.
    Ficha(usize),
    Pildora(u8),
    Grupo(u8),
    VistaDetalles,
    VistaIconos,
    Panel,
}

pub struct Pestana {
    pub lugar: Lugar,
    pub atras: Vec<Lugar>,
    pub adelante: Vec<Lugar>,
    pub nombre: String,
    pub entradas: Vec<Entrada>,
    pub forma: Forma,
    pub sel: Seleccion,
    pub barra: Desplazamiento,
    pub dx: f32,
    pub error: Option<String>,
}

impl Pestana {
    fn nueva(lugar: Lugar) -> Pestana {
        Pestana {
            lugar,
            atras: Vec::new(),
            adelante: Vec::new(),
            nombre: String::new(),
            entradas: Vec::new(),
            forma: Forma::default(),
            sel: Seleccion::default(),
            barra: Desplazamiento::default(),
            dx: 0.0,
            error: None,
        }
    }
}

/// Qué cuadro de texto tiene el teclado.
#[derive(Clone, Copy, PartialEq)]
pub enum Edicion {
    Direccion,
    Buscar,
    Nombre(usize),
}

/// Lo que dejan las acciones diferidas para la app.
pub enum Pendiente {
    Renombrar,
}

pub struct Explorador {
    pub hwnd: HWND,
    pub pestanas: Vec<Pestana>,
    pub actual: usize,
    pub ajustes: Ajustes,
    pub iconos: Iconos,
    pub zonas: Zonas<Z>,
    pub menu: Option<(Menu, Objetivo)>,
    pub arbol: Arbol,
    pub barra_arbol: Desplazamiento,
    pub disp: Option<Disposicion>,
    /// Área de la lista (para convertir coordenadas).
    pub zona: Rect,
    pub direccion: Campo,
    pub busqueda: Campo,
    pub nombre: Campo,
    pub edicion: Option<Edicion>,
    /// Escritorio, Descargas, Documentos, Imágenes, Música y Videos.
    pub conocidas: Vec<PathBuf>,
    pub nube: Option<PathBuf>,
    pub unidades: Vec<Entrada>,
    pub sitios: Rc<RefCell<sistema::Sitios>>,
    vigia: Option<sistema::Vigia>,
    pendiente: Rc<RefCell<Option<Pendiente>>>,
    pub deshacer: Vec<ordenes::Deshacer>,
    /// Al recargar se marcan estas entradas.
    pub elegir: Vec<PathBuf>,
    /// Al recargar se marcan las que no estaban (pegar, crear).
    pub nuevas: Option<ordenes::Nuevas>,
    /// Archivos cortados (se ven atenuados).
    pub cortadas: HashSet<PathBuf>,
    pulsado: Option<(f32, f32)>,
    /// Clic en algo ya marcado: al soltar sin arrastrar queda solo eso.
    solo_al_soltar: Option<usize>,
    /// Selección con rectángulo: origen (en el contenido), actual y lo que ya estaba.
    pub goma: Option<((f32, f32), (f32, f32), HashSet<usize>)>,
    /// Arrastrando una columna o el divisor: (cuál, x inicial, ancho inicial).
    ajustando: Option<(Z, f32, f32)>,
    /// Entrada de la lista bajo el puntero.
    pub encima: Option<usize>,
    escrito: (String, Instant),
    pub busquedas: ordenes::Busquedas,
    /// Las fichas de Inicio y Galería.
    pub fichas: Vec<Entrada>,
    /// Cuántas de las fichas de Inicio son de acceso rápido.
    pub rapidas: usize,
    pub pildora: u8,
    pub plegados: [bool; 2],
    /// Hay que llevar el árbol hasta la carpeta abierta.
    pub ver_en_arbol: bool,
    /// Zona y columnas con las que se hizo `disp`.
    pub disp_para: (Rect, [f32; 4]),
    /// Dónde se abrió el último menú (para "Mostrar más opciones").
    pub punto_menu: (f32, f32),
    /// Principio del texto que muestra la vista previa.
    pub texto_previo: Option<(PathBuf, String)>,
    /// Dimensiones y duración del archivo del panel de detalles.
    pub extra: Option<(PathBuf, Vec<(String, String)>)>,
}

impl Explorador {
    fn nuevo(hwnd: HWND, inicial: Lugar, elegir: Option<PathBuf>) -> Explorador {
        let ventana = hwnd.0 as isize;
        let sitios: Rc<RefCell<sistema::Sitios>> = Default::default();
        sistema::registrar_destino(hwnd, AV_SOLTAR, sitios.clone());
        let nube = std::env::var_os("OneDrive").map(PathBuf::from).filter(|p| p.is_dir());
        let mut e = Explorador {
            hwnd,
            pestanas: vec![Pestana::nueva(inicial)],
            actual: 0,
            ajustes: Ajustes::leer(),
            iconos: Iconos::nuevo(ventana, AV_ICONOS),
            zonas: Zonas::default(),
            menu: None,
            arbol: Arbol::nuevo(),
            barra_arbol: Desplazamiento::default(),
            disp: None,
            zona: Rect::default(),
            direccion: Campo::default(),
            busqueda: Campo::default(),
            nombre: Campo::default(),
            edicion: None,
            conocidas: datos::conocidas(),
            nube,
            unidades: lugar::listar_equipo(),
            sitios,
            vigia: None,
            pendiente: Default::default(),
            deshacer: Vec::new(),
            elegir: elegir.into_iter().collect(),
            nuevas: None,
            cortadas: HashSet::new(),
            pulsado: None,
            solo_al_soltar: None,
            goma: None,
            ajustando: None,
            encima: None,
            escrito: (String::new(), Instant::now()),
            busquedas: ordenes::Busquedas::nuevo(ventana),
            fichas: Vec::new(),
            rapidas: 0,
            pildora: 0,
            plegados: [false; 2],
            ver_en_arbol: false,
            disp_para: Default::default(),
            punto_menu: (0.0, 0.0),
            texto_previo: None,
            extra: None,
        };
        e.cargar();
        e
    }

    pub fn p(&self) -> &Pestana {
        &self.pestanas[self.actual]
    }

    pub fn p_mut(&mut self) -> &mut Pestana {
        &mut self.pestanas[self.actual]
    }

    /// La carpeta real donde crear y pegar.
    pub fn carpeta_actual(&self) -> Option<PathBuf> {
        lugar::ruta_de_carpeta(&self.p().lugar)
    }

    pub fn es_papelera(&self) -> bool {
        matches!(&self.p().lugar, Lugar::Shell(n) if n.eq_ignore_ascii_case(lugar::PAPELERA))
    }

    /// El nombre virtual de la carpeta, si no es una del disco.
    pub fn dentro_shell(&self) -> Option<String> {
        match &self.p().lugar {
            Lugar::Shell(n) => Some(n.clone()),
            _ => None,
        }
    }

    /// Carpetas que muestran una lista de archivos (no las páginas especiales).
    pub fn es_lista(&self) -> bool {
        matches!(self.p().lugar, Lugar::Carpeta(_) | Lugar::Shell(_) | Lugar::Busqueda(..))
    }

    /// Lee lo que hay en el lugar actual.
    pub fn cargar(&mut self) {
        let lugar = self.p().lugar.clone();
        let ocultos = self.ajustes.ocultos;
        let mut error = None;
        let mut entradas = match &lugar {
            Lugar::Carpeta(p) => lugar::listar_carpeta(p).unwrap_or_else(|e| {
                error = Some(if e.kind() == std::io::ErrorKind::PermissionDenied { "No tienes permiso para abrir esta carpeta.".into() } else { format!("No se puede abrir esta carpeta: {e}") });
                Vec::new()
            }),
            Lugar::Shell(n) => lugar::listar_shell(n).unwrap_or_else(|e| {
                error = Some(e.message());
                Vec::new()
            }),
            Lugar::EsteEquipo => {
                self.unidades = lugar::listar_equipo();
                self.unidades.clone()
            }
            Lugar::Inicio => {
                self.cargar_inicio();
                Vec::new()
            }
            Lugar::Galeria => {
                self.cargar_galeria();
                Vec::new()
            }
            Lugar::Busqueda(carpeta, texto) => {
                self.busquedas.buscar(carpeta, texto, ocultos);
                Vec::new()
            }
        };
        entradas.retain(|e| ocultos || !e.oculto);
        let clave = lugar::direccion(&lugar);
        let forma = self.ajustes.forma(&clave).unwrap_or_else(|| self.forma_por_defecto(&lugar, &entradas));
        if !matches!(lugar, Lugar::EsteEquipo) {
            vista::ordenar(&mut entradas, forma.orden, forma.ascendente, forma.grupo, ordenes::ahora());
        }
        self.texto_previo = None;
        self.extra = None;
        let nombre = lugar::nombre(&lugar);
        let p = self.p_mut();
        p.entradas = entradas;
        p.forma = forma;
        p.error = error;
        p.nombre = nombre;
        p.sel.vaciar();
        self.disp = None;
        self.encima = None;
        self.vigilar();
        if self.ajustes.expandir && let Lugar::Carpeta(p) = &lugar {
            self.arbol.abrir_hasta(p);
        }
        self.armar_arbol();
        self.marcar_pedidas();
    }

    fn forma_por_defecto(&self, lugar: &Lugar, entradas: &[Entrada]) -> Forma {
        let imagenes = self.conocidas.get(3);
        let videos = self.conocidas.get(5);
        let de_fotos = matches!(lugar, Lugar::Carpeta(p) if imagenes.is_some_and(|i| p.starts_with(i)) || videos.is_some_and(|v| p.starts_with(v)));
        let medios = entradas.iter().filter(|e| !e.carpeta && (lugar::es_imagen(&e.ruta) || lugar::es_video(&e.ruta))).count();
        let mayoria = medios > 0 && medios * 10 >= entradas.len() * 8;
        Forma { ver: if de_fotos || mayoria { Ver::Grandes } else { Ver::Detalles }, ..Forma::default() }
    }

    fn marcar_pedidas(&mut self) {
        let nuevas = self.nuevas.take();
        let elegir = std::mem::take(&mut self.elegir);
        let p = &self.pestanas[self.actual];
        let mut marcar: Vec<usize> = p.entradas.iter().enumerate().filter(|(_, e)| elegir.contains(&e.ruta)).map(|(i, _)| i).collect();
        let mut renombrar = false;
        if let Some(n) = nuevas {
            let sin: Vec<usize> = p.entradas.iter().enumerate().filter(|(_, e)| !n.antes.contains(&e.ruta)).map(|(i, _)| i).collect();
            if sin.is_empty() {
                // Todavía no terminó: se vuelve a mirar con el próximo cambio.
                self.nuevas = Some(n);
            } else {
                let rutas: Vec<PathBuf> = sin.iter().map(|&i| p.entradas[i].ruta.clone()).collect();
                renombrar = n.renombrar && sin.len() == 1;
                if let Some(d) = n.deshacer(rutas) {
                    self.deshacer.push(d);
                }
                marcar = sin;
            }
        }
        let p = &mut self.pestanas[self.actual];
        if let Some(&primera) = marcar.first() {
            p.sel.una(primera);
            p.sel.marcados.extend(marcar);
            if renombrar {
                self.empezar_nombre(primera);
            }
        }
    }

    /// Vuelve a leer conservando la selección y la posición.
    pub fn refrescar(&mut self) {
        if matches!(self.p().lugar, Lugar::Busqueda(..)) {
            return;
        }
        let ruta_de = |e: &Explorador, i: usize| e.visibles().get(i).map(|x| x.ruta.clone());
        let marcadas = self.marcadas();
        let foco = self.p().sel.foco.and_then(|i| ruta_de(self, i));
        let renombrando = match self.edicion {
            Some(Edicion::Nombre(i)) => ruta_de(self, i),
            _ => None,
        };
        if self.elegir.is_empty() {
            self.elegir = marcadas;
        }
        self.arbol.olvidar();
        self.cargar();
        if let Some(f) = foco
            && let Some(i) = self.visibles().iter().position(|e| e.ruta == f)
            && self.p().sel.marcados.contains(&i)
        {
            self.p_mut().sel.foco = Some(i);
        }
        if let Some(r) = renombrando {
            match self.visibles().iter().position(|e| e.ruta == r) {
                Some(i) => self.edicion = Some(Edicion::Nombre(i)),
                None => self.cancelar_edicion(),
            }
        }
    }

    fn vigilar(&mut self) {
        self.vigia = match &self.p().lugar {
            Lugar::Carpeta(p) => sistema::Vigia::nuevo(p, self.hwnd.0 as isize, AV_CAMBIO),
            _ => None,
        };
    }

    fn al_cambiar_de_lugar(&mut self) {
        self.cancelar_edicion();
        self.menu = None;
        self.busqueda.vaciar();
        self.busquedas.cancelar();
        self.iconos.olvidar_miniaturas();
        self.nuevas = None;
        let p = self.p_mut();
        p.barra = Desplazamiento::default();
        p.dx = 0.0;
        self.cargar();
        self.ver_en_arbol = self.ajustes.expandir;
    }

    pub fn ir(&mut self, lugar: Lugar) {
        if lugar == self.p().lugar {
            self.refrescar();
            return;
        }
        let p = self.p_mut();
        let antes = std::mem::replace(&mut p.lugar, lugar);
        if !matches!(antes, Lugar::Busqueda(..)) {
            p.atras.push(antes);
        }
        p.adelante.clear();
        self.al_cambiar_de_lugar();
    }

    pub fn atras(&mut self) {
        let p = self.p_mut();
        if let Some(l) = p.atras.pop() {
            let salida = std::mem::replace(&mut p.lugar, l);
            p.adelante.push(salida.clone());
            self.recordar_de_donde(&salida);
            self.al_cambiar_de_lugar();
        }
    }

    pub fn adelante(&mut self) {
        let p = self.p_mut();
        if let Some(l) = p.adelante.pop() {
            let salida = std::mem::replace(&mut p.lugar, l);
            p.atras.push(salida);
            self.al_cambiar_de_lugar();
        }
    }

    /// Al volver a la carpeta de arriba queda marcada la que se dejó.
    fn recordar_de_donde(&mut self, salida: &Lugar) {
        if let Lugar::Carpeta(p) = salida {
            self.elegir = vec![p.clone()];
        }
    }

    pub fn subir(&mut self) {
        if let Some(padre) = lugar::padre(&self.p().lugar) {
            let salida = self.p().lugar.clone();
            self.recordar_de_donde(&salida);
            self.ir(padre);
        }
    }

    pub fn nueva_pestana(&mut self, lugar: Lugar, activar: bool) {
        let mut p = Pestana::nueva(lugar);
        p.nombre = lugar::nombre(&p.lugar);
        self.pestanas.insert(self.actual + 1, p);
        if activar {
            self.cambiar_pestana(self.actual + 1);
        }
    }

    pub fn cambiar_pestana(&mut self, i: usize) {
        if i == self.actual || i >= self.pestanas.len() {
            return;
        }
        self.actual = i;
        let barra = self.p().barra;
        self.cancelar_edicion();
        self.menu = None;
        self.busqueda.vaciar();
        self.busquedas.cancelar();
        self.iconos.olvidar_miniaturas();
        self.nuevas = None;
        self.refrescar();
        self.p_mut().barra = barra;
    }

    /// Cierra una pestaña; si es la última, la ventana.
    pub fn cerrar_pestana(&mut self, i: usize) -> Respuesta {
        if self.pestanas.len() == 1 {
            return Respuesta::luego(shell::cerrar);
        }
        self.pestanas.remove(i);
        if i < self.actual {
            self.actual -= 1;
        } else if i == self.actual {
            self.actual = i.min(self.pestanas.len() - 1);
            self.al_cambiar_de_lugar();
        }
        Respuesta::pintar()
    }

    /// Las rutas marcadas, en el orden en que se ven.
    pub fn marcadas(&self) -> Vec<PathBuf> {
        let mut v: Vec<usize> = self.p().sel.marcados.iter().copied().collect();
        v.sort_unstable();
        let entradas = self.visibles();
        v.iter().filter_map(|&i| entradas.get(i).map(|e| e.ruta.clone())).collect()
    }

    /// Las entradas que se ven (en Inicio y Galería son las fichas).
    pub fn visibles(&self) -> &[Entrada] {
        match self.p().lugar {
            Lugar::Inicio | Lugar::Galeria => &self.fichas,
            _ => &self.p().entradas,
        }
    }

    /// Lo que hace el doble clic o Intro.
    pub fn abrir_entrada(&mut self, e: Entrada) -> Respuesta {
        if self.es_papelera() {
            let rutas = vec![e.ruta.clone()];
            let dentro = self.dentro_shell();
            return Respuesta::luego(move |v| {
                sistema::invocar(v, None, &sistema::Objetos::nuevos(dentro.as_deref(), &rutas), "properties");
            });
        }
        if e.carpeta {
            let lugar = self.lugar_de(&e);
            self.ir(lugar);
            return Respuesta::pintar();
        }
        if lugar::se_entra(&e.ruta) {
            self.ir(Lugar::Shell(e.ruta.to_string_lossy().into_owned()));
            return Respuesta::pintar();
        }
        if lugar::extension(&e.ruta) == "lnk"
            && let Some(destino) = ordenes::destino_de_acceso(&e.ruta)
            && destino.is_dir()
        {
            self.ir(Lugar::Carpeta(destino));
            return Respuesta::pintar();
        }
        let ruta = e.ruta.clone();
        ordenes::anotar_reciente(&ruta);
        Respuesta::luego(move |v| shell::abrir(v, &ruta))
    }

    /// El lugar al que lleva una carpeta de la lista.
    pub fn lugar_de(&self, e: &Entrada) -> Lugar {
        let texto = e.ruta.to_string_lossy();
        if texto.starts_with("::") || matches!(self.p().lugar, Lugar::Shell(_)) || lugar::es_comprimido(&e.ruta) {
            Lugar::Shell(texto.into_owned())
        } else {
            Lugar::Carpeta(e.ruta.clone())
        }
    }

    pub fn empezar_nombre(&mut self, i: usize) {
        let Some(e) = self.visibles().get(i) else { return };
        if matches!(self.p().lugar, Lugar::Inicio | Lugar::Galeria | Lugar::EsteEquipo) || self.es_papelera() {
            return;
        }
        let texto = e.visible(self.ajustes.extensiones).to_owned();
        let largo = texto.chars().count();
        let hasta = if e.carpeta { largo } else { texto.rsplit_once('.').map_or(largo, |(base, _)| base.chars().count()) };
        self.cancelar_edicion();
        self.nombre.poner(&texto, hasta);
        self.nombre.enfocado = true;
        self.edicion = Some(Edicion::Nombre(i));
        self.a_la_vista(i);
    }

    /// Confirma el nombre escrito.
    pub fn terminar_nombre(&mut self) -> Respuesta {
        let Some(Edicion::Nombre(i)) = self.edicion.take() else { return Respuesta::pintar() };
        self.nombre.enfocado = false;
        let Some(e) = self.p().entradas.get(i).cloned() else { return Respuesta::pintar() };
        let mut nuevo = self.nombre.cadena().trim().to_owned();
        if nuevo.is_empty() || nuevo == e.visible(self.ajustes.extensiones) {
            return Respuesta::pintar();
        }
        // Con las extensiones ocultas se conserva la que tenía.
        if e.visible(self.ajustes.extensiones) != e.nombre
            && let Some((_, ext)) = e.nombre.rsplit_once('.')
        {
            nuevo = format!("{nuevo}.{ext}");
        }
        if nuevo.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
            return Respuesta::luego(|v| {
                shell::preguntar(v, "Cambiar nombre", "Ese nombre no es válido", "Un nombre no puede contener ninguno de estos caracteres: \\ / : * ? \" < > |", "Aceptar");
            });
        }
        let destino = e.ruta.with_file_name(&nuevo);
        self.elegir = vec![destino.clone()];
        self.deshacer.push(ordenes::Deshacer::Renombrar { ahora: destino, antes: e.nombre.clone() });
        let ruta = e.ruta;
        Respuesta::luego(move |v| {
            shell::renombrar(&ruta, &nuevo, v);
        })
    }

    pub fn cancelar_edicion(&mut self) {
        self.edicion = None;
        self.direccion.enfocado = false;
        self.busqueda.enfocado = false;
        self.nombre.enfocado = false;
    }

    pub fn editar_direccion(&mut self) {
        self.cancelar_edicion();
        let texto = lugar::direccion(&self.p().lugar);
        self.direccion.poner(&texto, texto.chars().count());
        self.direccion.enfocado = true;
        self.edicion = Some(Edicion::Direccion);
    }

    pub fn editar_busqueda(&mut self) {
        self.cancelar_edicion();
        self.busqueda.enfocado = true;
        self.edicion = Some(Edicion::Buscar);
    }

    fn entrar_direccion(&mut self) -> Respuesta {
        let texto = self.direccion.cadena();
        self.cancelar_edicion();
        match ordenes::resolver(&texto, &self.p().lugar) {
            Some(ordenes::Destino::Lugar(l)) => {
                self.ir(l);
                Respuesta::pintar()
            }
            Some(ordenes::Destino::Archivo(ruta)) => Respuesta::luego(move |v| shell::abrir(v, &ruta)),
            None => {
                let mensaje = format!("Windows no encuentra \"{texto}\". Comprueba la ortografía e inténtalo de nuevo.");
                Respuesta::luego(move |v| {
                    shell::preguntar(v, "Explorador de archivos", "No se encontró", &mensaje, "Aceptar");
                })
            }
        }
    }

    fn entrar_busqueda(&mut self) {
        let texto = self.busqueda.cadena().trim().to_owned();
        self.cancelar_edicion();
        if texto.is_empty() {
            return;
        }
        let carpeta = self.carpeta_actual().or_else(|| shell::carpeta_conocida(&windows::Win32::UI::Shell::FOLDERID_Profile));
        if let Some(c) = carpeta {
            let lugar = Lugar::Busqueda(c, texto.clone());
            let p = self.p_mut();
            if !matches!(p.lugar, Lugar::Busqueda(..)) {
                p.atras.push(p.lugar.clone());
            }
            p.adelante.clear();
            p.lugar = lugar;
            self.al_cambiar_de_lugar();
            self.busqueda.poner(&texto, texto.chars().count());
        }
    }

    pub fn abrir_menu(&mut self, menu: Menu, objetivo: Objetivo) {
        self.menu = Some((menu, objetivo));
    }

    /// El menú de Windows con todo lo que agregan otros programas.
    pub fn menu_de_windows(&self, x: f32, y: f32, objetivo: &Objetivo, escala: f32) -> Respuesta {
        let (rutas, carpeta) = match objetivo {
            Objetivo::Elementos(r) => (r.clone(), self.carpeta_actual()),
            Objetivo::Fondo => (Vec::new(), self.carpeta_actual()),
            Objetivo::Ruta(r) => (vec![r.clone()], r.parent().map(Path::to_path_buf)),
            _ => return Respuesta::pintar(),
        };
        let dentro = self.dentro_shell();
        let ampliado = mayus_pulsado();
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |v| {
            let mut p = POINT { x: (x * escala) as i32, y: (y * escala) as i32 };
            unsafe {
                let _ = ClientToScreen(v, &mut p);
            }
            let objetos = sistema::Objetos::nuevos(dentro.as_deref(), &rutas);
            if sistema::menu_clasico(v, carpeta.as_deref(), &objetos, p.x, p.y, ampliado).as_deref() == Some("rename") {
                *pendiente.borrow_mut() = Some(Pendiente::Renombrar);
            }
        })
    }

    /// Arrastra lo marcado fuera (o a otra carpeta de la ventana).
    fn arrastrar(&mut self) -> Respuesta {
        self.pulsado = None;
        self.solo_al_soltar = None;
        let rutas = self.marcadas();
        if rutas.is_empty() || matches!(self.p().lugar, Lugar::EsteEquipo) {
            return Respuesta::nada();
        }
        let dentro = self.dentro_shell();
        Respuesta::luego(move |v| sistema::arrastrar(v, &sistema::Objetos::nuevos(dentro.as_deref(), &rutas)))
    }

    fn entrada_en(&self, x: f32, y: f32) -> Option<usize> {
        if !self.zona.contiene(x, y) {
            return None;
        }
        let d = self.disp.as_ref()?;
        let p = self.p();
        d.en(x - self.zona.x + p.dx, y - self.zona.y + p.barra.pos)
    }

    /// La entrada bajo el puntero, sea de la lista o una ficha.
    fn entrada_o_ficha(&self, x: f32, y: f32) -> Option<usize> {
        match self.zonas.en(x, y) {
            Some(Z::Ficha(i)) => Some(i),
            Some(Z::Contenido) => self.entrada_en(x, y),
            _ => None,
        }
    }

    fn mover(&mut self, x: f32, y: f32) -> Respuesta {
        if let Some((m, _)) = &mut self.menu {
            return Respuesta::si(m.mover(x, y));
        }
        if let Some((z, x0, ancho)) = self.ajustando {
            match z {
                Z::Borde(i) => self.ajustes.columnas[i] = (ancho + x - x0).clamp(40.0, 900.0).round(),
                _ => self.ajustes.ancho_panel = (ancho + x - x0).clamp(100.0, 500.0).round(),
            }
            return Respuesta::pintar();
        }
        if self.p().barra.arrastrando() {
            return Respuesta::si(self.p_mut().barra.mover(x, y));
        }
        if self.barra_arbol.arrastrando() {
            return Respuesta::si(self.barra_arbol.mover(x, y));
        }
        if let Some((origen, _, antes)) = self.goma.take() {
            // Al llegar al borde la lista se desplaza.
            if y < self.zona.y {
                self.p_mut().barra.rueda(0.4);
            } else if y > self.zona.abajo() {
                self.p_mut().barra.rueda(-0.4);
            }
            let fin = (x - self.zona.x + self.p().dx, y - self.zona.y + self.p().barra.pos);
            let r = Rect::new(origen.0.min(fin.0), origen.1.min(fin.1), (fin.0 - origen.0).abs(), (fin.1 - origen.1).abs());
            if let Some(d) = &self.disp {
                let dentro: HashSet<usize> = d.dentro(r).collect();
                let marcados = if ctrl_pulsado() { antes.symmetric_difference(&dentro).copied().collect() } else { dentro };
                self.p_mut().sel.marcados = marcados;
            }
            self.goma = Some((origen, fin, antes));
            return Respuesta::pintar();
        }
        if let Some((ox, oy)) = self.pulsado
            && (x - ox).abs().max((y - oy).abs()) > 5.0
        {
            return self.arrastrar();
        }
        let cambio = self.zonas.mover(x, y);
        let a = self.p_mut().barra.mover(x, y);
        let b = self.barra_arbol.mover(x, y);
        let encima = self.entrada_en(x, y);
        let c = self.encima != encima;
        self.encima = encima;
        Respuesta::si(cambio || a || b || c)
    }

    fn soltar(&mut self) -> Respuesta {
        self.p_mut().barra.soltar();
        self.barra_arbol.soltar();
        if self.ajustando.take().is_some() {
            self.ajustes.guardar();
        }
        if let Some(i) = self.solo_al_soltar.take() {
            self.p_mut().sel.una(i);
        }
        self.pulsado = None;
        self.goma = None;
        Respuesta::pintar()
    }

    /// Marca con el clic y deja preparado el arrastre.
    fn marcar(&mut self, i: usize, x: f32, y: f32) {
        let (ctrl, mayus) = (ctrl_pulsado(), mayus_pulsado());
        let p = self.p_mut();
        if p.sel.marcados.contains(&i) && !ctrl && !mayus {
            self.solo_al_soltar = Some(i);
        } else {
            p.sel.pulsar(i, ctrl, mayus);
        }
        self.pulsado = Some((x, y));
    }

    fn elegir_del_menu(&mut self, id: u32, v: &Ventana) -> Respuesta {
        match self.menu.take() {
            Some((_, objetivo)) => self.orden(id, objetivo, v),
            None => Respuesta::pintar(),
        }
    }

    fn pulsar(&mut self, x: f32, y: f32, v: &Ventana) -> Respuesta {
        if let Some((m, _)) = &mut self.menu {
            return match m.clic(x, y) {
                Clic::Elegido(id) => self.elegir_del_menu(id, v),
                Clic::Dentro => Respuesta::pintar(),
                Clic::Fuera => {
                    self.menu = None;
                    Respuesta::pintar()
                }
            };
        }
        let z = self.zonas.en(x, y);
        // Pulsar fuera del cuadro que se está escribiendo lo confirma.
        match self.edicion {
            Some(Edicion::Direccion) if z != Some(Z::Direccion) => self.cancelar_edicion(),
            Some(Edicion::Buscar) if z != Some(Z::Buscar) && z != Some(Z::Limpiar) => self.cancelar_edicion(),
            Some(Edicion::Nombre(i)) => {
                if let Some(c) = self.caja_del_nombre(i).filter(|c| c.contiene(x, y)) {
                    self.nombre.clic(x - c.x - 3.0);
                    return Respuesta::pintar();
                }
                let r = self.terminar_nombre();
                if r.despues.is_some() {
                    return r;
                }
            }
            _ => {}
        }
        if self.p_mut().barra.pulsar(x, y) || self.barra_arbol.pulsar(x, y) {
            return Respuesta::pintar();
        }
        let Some(z) = z else { return Respuesta::pintar() };
        match z {
            Z::Pestana(i) => self.cambiar_pestana(i),
            Z::Cerrar(i) => return self.cerrar_pestana(i),
            Z::Nueva => self.nueva_pestana(Lugar::Inicio, true),
            Z::Atras => self.atras(),
            Z::Adelante => self.adelante(),
            Z::Subir => self.subir(),
            Z::Actualizar => self.refrescar(),
            Z::Sitio => self.menu_de_sitios(x),
            Z::Miga(i) => {
                if let Some((_, l)) = self.migas().get(i) {
                    self.ir(l.clone());
                }
            }
            Z::Chevron(i) => self.menu_de_chevron(i),
            Z::Direccion => {
                if self.edicion == Some(Edicion::Direccion) {
                    let r = self.zonas.rect(Z::Direccion).unwrap_or_default();
                    self.direccion.clic(x - r.x - 44.0);
                } else {
                    self.editar_direccion();
                }
            }
            Z::Buscar => {
                if self.edicion == Some(Edicion::Buscar) {
                    let r = self.zonas.rect(Z::Buscar).unwrap_or_default();
                    self.busqueda.clic(x - r.x - 11.0);
                } else {
                    self.editar_busqueda();
                }
            }
            Z::Limpiar => {
                self.cancelar_edicion();
                self.busqueda.vaciar();
                if matches!(self.p().lugar, Lugar::Busqueda(..)) {
                    self.atras();
                }
            }
            Z::Cmd(id) => return self.boton_de_comando(id, v),
            Z::Arbol(i) => {
                if let Some(f) = self.arbol.filas.get(i) {
                    let l = f.lugar.clone();
                    if ctrl_pulsado() {
                        self.nueva_pestana(l, false);
                    } else {
                        self.ir(l);
                    }
                }
            }
            Z::Desplegar(i) => {
                if let Some(f) = self.arbol.filas.get(i) {
                    let l = f.lugar.clone();
                    self.arbol.alternar(&l);
                    self.armar_arbol();
                }
            }
            Z::Divisor => self.ajustando = Some((z, x, self.ajustes.ancho_panel)),
            Z::Borde(i) => self.ajustando = Some((z, x, self.ajustes.columnas[i])),
            Z::Columna(i) => {
                let p = self.p();
                let ascendente = p.forma.orden as usize != i || !p.forma.ascendente;
                self.poner_orden(i as u8, ascendente);
            }
            Z::VistaDetalles => self.poner_vista(Ver::Detalles),
            Z::VistaIconos => self.poner_vista(Ver::Grandes),
            Z::Pildora(n) => {
                self.pildora = n;
                self.p_mut().sel.vaciar();
                self.cargar_inicio();
            }
            Z::Grupo(n) => self.plegados[n as usize % 2] = !self.plegados[n as usize % 2],
            Z::Ficha(i) => self.marcar(i, x, y),
            Z::Contenido => {
                self.cancelar_edicion();
                match self.entrada_en(x, y) {
                    Some(i) => self.marcar(i, x, y),
                    None => {
                        let origen = (x - self.zona.x + self.p().dx, y - self.zona.y + self.p().barra.pos);
                        let p = self.p_mut();
                        if !ctrl_pulsado() {
                            p.sel.vaciar();
                        }
                        let antes = p.sel.marcados.clone();
                        self.goma = Some((origen, origen, antes));
                    }
                }
            }
            Z::Panel => {}
        }
        Respuesta::pintar()
    }

    fn doble_clic(&mut self, x: f32, y: f32, v: &Ventana) -> Respuesta {
        if self.menu.is_some() {
            return self.pulsar(x, y, v);
        }
        match self.zonas.en(x, y) {
            Some(Z::Contenido | Z::Ficha(_)) => {
                self.pulsado = None;
                self.solo_al_soltar = None;
                match self.entrada_o_ficha(x, y).and_then(|i| self.visibles().get(i).cloned()) {
                    Some(e) => self.abrir_entrada(e),
                    None => Respuesta::nada(),
                }
            }
            // El árbol se despliega con doble clic.
            Some(Z::Arbol(i)) => {
                if let Some(f) = self.arbol.filas.get(i)
                    && f.abierta.is_some()
                {
                    let l = f.lugar.clone();
                    self.arbol.alternar(&l);
                    self.armar_arbol();
                }
                Respuesta::pintar()
            }
            _ => self.pulsar(x, y, v),
        }
    }

    fn derecho(&mut self, x: f32, y: f32, v: &Ventana) -> Respuesta {
        if self.menu.take().is_some() {
            return Respuesta::pintar();
        }
        self.cancelar_edicion();
        self.punto_menu = (x, y);
        match self.zonas.en(x, y) {
            Some(Z::Contenido | Z::Ficha(_)) => match self.entrada_o_ficha(x, y) {
                Some(i) => {
                    let p = self.p_mut();
                    if !p.sel.marcados.contains(&i) {
                        p.sel.una(i);
                    }
                    let rutas = self.marcadas();
                    if mayus_pulsado() {
                        return self.menu_de_windows(x, y, &Objetivo::Elementos(rutas), v.escala);
                    }
                    self.menu_de_elementos(x, y, rutas);
                }
                None => {
                    self.p_mut().sel.vaciar();
                    if mayus_pulsado() {
                        return self.menu_de_windows(x, y, &Objetivo::Fondo, v.escala);
                    }
                    self.menu_de_fondo(x, y);
                }
            },
            Some(Z::Arbol(i)) => self.menu_de_arbol(x, y, i),
            Some(Z::Pestana(i)) => self.menu_de_pestana(x, y, i),
            _ => {}
        }
        Respuesta::pintar()
    }

    fn central(&mut self, x: f32, y: f32) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Z::Pestana(i) | Z::Cerrar(i)) => return self.cerrar_pestana(i),
            Some(Z::Arbol(i)) => {
                if let Some(f) = self.arbol.filas.get(i) {
                    let l = f.lugar.clone();
                    self.nueva_pestana(l, false);
                }
            }
            _ => {
                if let Some(e) = self.entrada_o_ficha(x, y).and_then(|i| self.visibles().get(i).cloned())
                    && e.carpeta
                {
                    let l = self.lugar_de(&e);
                    self.nueva_pestana(l, false);
                }
            }
        }
        Respuesta::pintar()
    }

    fn rueda(&mut self, x: f32, y: f32, pasos: f32) -> Respuesta {
        if self.menu.is_some() {
            return Respuesta::nada();
        }
        if ctrl_pulsado() && self.es_lista() && self.zona.contiene(x, y) {
            // Ctrl + rueda cambia el tamaño de los iconos.
            let orden = [Ver::Contenido, Ver::Mosaicos, Ver::Detalles, Ver::Lista, Ver::Pequenos, Ver::Medianos, Ver::Grandes, Ver::MuyGrandes];
            let actual = orden.iter().position(|&v| v == self.p().forma.ver).unwrap_or(2);
            let nuevo = if pasos > 0.0 { (actual + 1).min(orden.len() - 1) } else { actual.saturating_sub(1) };
            self.poner_vista(orden[nuevo]);
            return Respuesta::pintar();
        }
        if x < self.ajustes.ancho_panel && y > ARRIBA {
            return Respuesta::si(self.barra_arbol.rueda(pasos));
        }
        if self.es_lista() && self.p().forma.ver == Ver::Lista && self.p().forma.grupo == 0 {
            let max = self.disp.as_ref().map_or(0.0, |d| (d.ancho - self.zona.w).max(0.0));
            let p = self.p_mut();
            p.dx = (p.dx - pasos * 120.0).clamp(0.0, max).round();
            return Respuesta::pintar();
        }
        let cambio = self.p_mut().barra.rueda(pasos);
        Respuesta::si(cambio)
    }

    fn mover_foco(&mut self, vk: u16, ctrl: bool, mayus: bool) {
        let n = self.visibles().len();
        if n == 0 {
            return;
        }
        let ver = self.p().forma.ver;
        let (columnas, filas) = self.disp.as_ref().map_or((1, 1), |d| (d.columnas, d.filas));
        let pagina = (self.zona.h / 28.0).max(1.0) as isize;
        let (horizontal, vertical) = match ver {
            _ if !self.es_lista() => (1, 1),
            Ver::Lista => (filas as isize, 1),
            Ver::Detalles | Ver::Contenido => (0, 1),
            _ => (1, columnas as isize),
        };
        let paso = match vk {
            0x25 => -horizontal,
            0x27 => horizontal,
            0x26 => -vertical,
            0x28 => vertical,
            0x21 => -pagina,
            0x22 => pagina,
            _ => 0,
        };
        let ultimo = n as isize - 1;
        let destino = match (vk, self.p().sel.foco) {
            (0x24, _) => 0,
            (0x23, _) => ultimo,
            (_, None) => 0,
            (_, Some(a)) => {
                let d = a as isize + paso;
                // Una fila que no existe no mueve; los extremos se respetan.
                if (d < 0 || d > ultimo) && paso.abs() > 1 { a as isize } else { d.clamp(0, ultimo) }
            }
        } as usize;
        self.p_mut().sel.mover_a(destino, ctrl, mayus);
        self.a_la_vista(destino);
    }

    pub fn a_la_vista(&mut self, i: usize) {
        let zona = self.zona;
        if let Some(d) = &self.disp {
            let p = &mut self.pestanas[self.actual];
            vista::mostrar(d, i, zona, &mut p.barra, &mut p.dx);
        }
    }

    /// Escribir unas letras marca el primer archivo que empieza así.
    fn saltar_a(&mut self, c: char) {
        let ahora = Instant::now();
        if ahora.duration_since(self.escrito.1).as_millis() > 1000 {
            self.escrito.0.clear();
        }
        self.escrito.1 = ahora;
        self.escrito.0.extend(c.to_lowercase());
        // Repetir la misma letra recorre los que empiezan con ella.
        let primera = self.escrito.0.chars().next();
        let repetida = self.escrito.0.chars().all(|x| Some(x) == primera);
        let buscado = if repetida { self.escrito.0.chars().take(1).collect::<String>() } else { self.escrito.0.clone() };
        let desde = self.p().sel.foco.map_or(0, |f| f + usize::from(repetida));
        let extensiones = self.ajustes.extensiones;
        let v = self.visibles();
        let n = v.len();
        let hallado = (0..n).map(|k| (desde + k) % n).find(|&i| v[i].visible(extensiones).to_lowercase().starts_with(&buscado));
        if let Some(i) = hallado {
            self.p_mut().sel.una(i);
            self.a_la_vista(i);
        }
    }

    fn tecla_en_campo(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Respuesta {
        match (vk, self.edicion) {
            (0x1B, _) => {
                if self.edicion == Some(Edicion::Buscar) {
                    self.busqueda.vaciar();
                }
                self.cancelar_edicion();
            }
            (0x0D, Some(Edicion::Direccion)) => return self.entrar_direccion(),
            (0x0D, Some(Edicion::Buscar)) => self.entrar_busqueda(),
            (0x0D, Some(Edicion::Nombre(_))) => return self.terminar_nombre(),
            (0x09, Some(Edicion::Nombre(i))) => {
                // Tabulador: confirma y sigue con el siguiente.
                let siguiente = if mayus { i.checked_sub(1) } else { Some(i + 1) };
                let siguiente = siguiente.and_then(|i| self.p().entradas.get(i).map(|e| e.ruta.clone()));
                let r = self.terminar_nombre();
                if let Some(j) = siguiente.and_then(|s| self.p().entradas.iter().position(|e| e.ruta == s)) {
                    self.elegir.clear();
                    self.p_mut().sel.una(j);
                    self.empezar_nombre(j);
                }
                return r;
            }
            (_, Some(Edicion::Direccion)) => self.direccion.tecla(vk, ctrl, mayus, self.hwnd),
            (_, Some(Edicion::Buscar)) => self.busqueda.tecla(vk, ctrl, mayus, self.hwnd),
            (_, Some(Edicion::Nombre(_))) => self.nombre.tecla(vk, ctrl, mayus, self.hwnd),
            _ => {}
        }
        Respuesta::pintar()
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, v: &Ventana) -> Respuesta {
        if let Some((m, _)) = &mut self.menu {
            if vk == 0x1B {
                self.menu = None;
                return Respuesta::pintar();
            }
            return match m.tecla(vk) {
                Some(id) => self.elegir_del_menu(id, v),
                None => Respuesta::pintar(),
            };
        }
        if self.edicion.is_some() {
            return self.tecla_en_campo(vk, ctrl, mayus);
        }
        let marcados = Objetivo::Elementos(self.marcadas());
        match (vk, ctrl, mayus) {
            // Retroceso y botones del ratón.
            (0x08, false, _) | (0xA6, ..) => self.atras(),
            (0xA7, ..) => self.adelante(),
            (0x74, ..) => self.refrescar(),
            (0x72, ..) | (0x46, true, _) | (0x45, true, false) => self.editar_busqueda(),
            (0x73, false, _) | (0x4C, true, _) => self.editar_direccion(),
            (0x0D, ..) => {
                let p = self.p();
                if let Some(e) = p.sel.foco.filter(|i| p.sel.marcados.contains(i)).and_then(|i| self.visibles().get(i).cloned()) {
                    if ctrl && e.carpeta {
                        let l = self.lugar_de(&e);
                        self.nueva_pestana(l, false);
                    } else {
                        return self.abrir_entrada(e);
                    }
                }
            }
            (0x1B, ..) => {
                self.cortadas.clear();
                if matches!(self.p().lugar, Lugar::Busqueda(..)) {
                    self.busqueda.vaciar();
                    self.atras();
                }
            }
            (0x71, ..) => {
                if let Some(i) = self.p().sel.foco {
                    self.empezar_nombre(i);
                }
            }
            (0x2E, _, true) => return self.orden(cmd::BORRAR, marcados, v),
            (0x2E, false, false) => return self.orden(cmd::ELIMINAR, marcados, v),
            (0x43, true, false) => return self.orden(cmd::COPIAR, marcados, v),
            (0x43, true, true) => return self.orden(cmd::RUTA, marcados, v),
            (0x58, true, _) => return self.orden(cmd::CORTAR, marcados, v),
            (0x56, true, _) => return self.orden(cmd::PEGAR, Objetivo::Fondo, v),
            (0x5A, true, _) => return self.orden(cmd::DESHACER, Objetivo::Fondo, v),
            (0x41, true, _) => {
                let n = self.visibles().len();
                self.p_mut().sel.todo(n);
            }
            (0x4E, true, true) => return self.orden(cmd::NUEVA_CARPETA, Objetivo::Fondo, v),
            (0x4E, true, false) => return self.orden(cmd::NUEVA_VENTANA, Objetivo::Fondo, v),
            (0x54, true, _) => self.nueva_pestana(Lugar::Inicio, true),
            (0x57, true, _) => return self.cerrar_pestana(self.actual),
            (0x09, true, _) => {
                let n = self.pestanas.len();
                self.cambiar_pestana(if mayus { (self.actual + n - 1) % n } else { (self.actual + 1) % n });
            }
            (0x31..=0x38, true, true) => self.poner_vista(Ver::TODAS[(vk - 0x31) as usize].0),
            // La tecla de menú abre el menú nuevo; Mayús+F10, el clásico (como en Windows 11).
            (0x5D, ..) | (0x79, _, true) => {
                let rutas = self.marcadas();
                let r = self.p().sel.foco.and_then(|i| self.disp.as_ref().and_then(|d| d.rect(i)));
                let (x, y) = r.map_or((self.zona.x + 40.0, self.zona.y + 40.0), |r| (self.zona.x + r.x + 40.0, self.zona.y + r.y - self.p().barra.pos + r.h));
                self.punto_menu = (x, y);
                if vk == 0x79 {
                    let objetivo = if rutas.is_empty() { Objetivo::Fondo } else { Objetivo::Elementos(rutas) };
                    return self.menu_de_windows(x, y, &objetivo, v.escala);
                }
                if rutas.is_empty() {
                    self.menu_de_fondo(x, y);
                } else {
                    self.menu_de_elementos(x, y, rutas);
                }
            }
            (0x21..=0x28, ..) => self.mover_foco(vk, ctrl, mayus),
            (0x20, true, _) => {
                if let Some(i) = self.p().sel.foco {
                    self.p_mut().sel.pulsar(i, true, false);
                }
            }
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn tecla_alt(&mut self, vk: u16, v: &Ventana) -> Respuesta {
        self.menu = None;
        match vk {
            0x25 => self.atras(),
            0x27 => self.adelante(),
            0x26 => self.subir(),
            0x44 => self.editar_direccion(),
            0x0D => {
                let rutas = self.marcadas();
                let objetivo = if rutas.is_empty() { Objetivo::Fondo } else { Objetivo::Elementos(rutas) };
                return self.orden(cmd::PROPIEDADES, objetivo, v);
            }
            0x50 => {
                let cual = if mayus_pulsado() { cmd::DETALLES } else { cmd::PREVIA };
                return self.orden(cual, Objetivo::Nada, v);
            }
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn caracter(&mut self, c: char) -> Respuesta {
        match self.edicion {
            Some(Edicion::Direccion) => self.direccion.caracter(c),
            Some(Edicion::Buscar) => self.busqueda.caracter(c),
            Some(Edicion::Nombre(_)) => self.nombre.caracter(c),
            None if self.menu.is_none() && (c != ' ' || !self.escrito.0.is_empty()) => self.saltar_a(c),
            None => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    /// El rectángulo (en la ventana) donde se escribe el nombre.
    pub fn caja_del_nombre(&self, i: usize) -> Option<Rect> {
        let r = self.disp.as_ref()?.rect(i)?;
        let p = self.p();
        let caja = vista::caja_nombre(r, p.forma.ver, &self.ajustes.columnas);
        Some(Rect::new(caja.x + self.zona.x - p.dx, caja.y + self.zona.y - p.barra.pos, caja.w, caja.h))
    }

    fn aviso(&mut self, n: u32) -> Respuesta {
        match n {
            AV_ICONOS => self.iconos.recibir(),
            AV_CAMBIO | AV_TAREA => self.refrescar(),
            AV_BUSQUEDA => {
                let nuevos = self.busquedas.recibir();
                if matches!(self.p().lugar, Lugar::Busqueda(..)) && !nuevos.is_empty() {
                    let forma = self.p().forma;
                    let marcadas = self.marcadas();
                    let p = self.p_mut();
                    p.entradas.extend(nuevos);
                    vista::ordenar(&mut p.entradas, forma.orden, forma.ascendente, forma.grupo, ordenes::ahora());
                    p.sel.marcados = p.entradas.iter().enumerate().filter(|(_, e)| marcadas.contains(&e.ruta)).map(|(i, _)| i).collect();
                    self.disp = None;
                }
            }
            _ => {}
        }
        Respuesta::pintar()
    }
}

impl App for Explorador {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.dibujar(l, v);
    }

    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta {
        match e {
            Evento::Mover { x, y } => self.mover(x, y),
            Evento::Salio => {
                self.encima = None;
                self.zonas.mover(-1.0, -1.0);
                Respuesta::pintar()
            }
            Evento::Pulsar { x, y } => self.pulsar(x, y, v),
            Evento::Soltar { .. } => self.soltar(),
            Evento::DobleClic { x, y } => self.doble_clic(x, y, v),
            Evento::Derecho { x, y } => self.derecho(x, y, v),
            Evento::Central { x, y } => self.central(x, y),
            Evento::Rueda { x, y, pasos } => self.rueda(x, y, pasos),
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus, v),
            Evento::TeclaAlt(vk) => self.tecla_alt(vk, v),
            Evento::Caracter(c) => self.caracter(c),
            Evento::Aviso(n) => self.aviso(n),
            Evento::Activada(true) => {
                let (rutas, cortar) = shell::archivos_del_portapapeles(self.hwnd);
                self.cortadas = if cortar { rutas.into_iter().collect() } else { HashSet::new() };
                Respuesta::pintar()
            }
            Evento::Activada(false) => Respuesta::pintar(),
            Evento::Desactivada => {
                self.menu = None;
                Respuesta::pintar()
            }
            Evento::Refrescar => {
                match self.pendiente.take() {
                    Some(Pendiente::Renombrar) => {
                        if let Some(i) = self.p().sel.foco {
                            self.empezar_nombre(i);
                        }
                    }
                    None if self.edicion.is_none() => {
                        self.ajustes.leer_rapidos();
                        self.refrescar();
                    }
                    None => {}
                }
                Respuesta::pintar()
            }
            Evento::Temporizador | Evento::PulsarDerecho { .. } => Respuesta::nada(),
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        y < ALTO_PESTANAS && self.zonas.en(x, y).is_none() && self.menu.is_none()
    }

    /// No hace falta temporizador: todo llega por avisos.
    fn intervalo(&self) -> u32 {
        0
    }

    fn cursor(&self, x: f32, y: f32) -> Cursor {
        match self.zonas.en(x, y) {
            _ if self.menu.is_some() => Cursor::Flecha,
            Some(Z::Divisor | Z::Borde(_)) => Cursor::Ancho,
            Some(Z::Direccion) if self.edicion == Some(Edicion::Direccion) => Cursor::Texto,
            Some(Z::Buscar) => Cursor::Texto,
            _ if matches!(self.edicion, Some(Edicion::Nombre(i)) if self.caja_del_nombre(i).is_some_and(|c| c.contiene(x, y))) => Cursor::Texto,
            _ => Cursor::Flecha,
        }
    }
}

/// Qué abrir según los argumentos: una carpeta, `/select,archivo` o `shell:...`.
fn interpretar(argumentos: &[String]) -> (Lugar, Option<PathBuf>) {
    for a in argumentos.iter().filter(|a| !a.starts_with("--")) {
        let a = a.trim_matches('"');
        if a.len() > 8 && a[..8].eq_ignore_ascii_case("/select,") {
            let ruta = PathBuf::from(a[8..].trim_matches('"'));
            if let Some(p) = ruta.parent() {
                return (Lugar::Carpeta(p.to_owned()), Some(ruta));
            }
        }
        if let Some(ordenes::Destino::Lugar(l)) = ordenes::resolver(a, &Lugar::Inicio) {
            return (l, None);
        }
    }
    (Lugar::Inicio, None)
}

fn main() -> windows::core::Result<()> {
    unsafe {
        // Arrastrar y soltar y el portapapeles de Windows necesitan OLE.
        let _ = OleInitialize(None);
    }
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let maximizada = argumentos.iter().any(|a| a == "--max");
    let (inicial, elegir) = interpretar(&argumentos);
    let op = Opciones {
        titulo: "Explorador de archivos",
        ancho: 1100.0,
        alto: 720.0,
        alto_titulo: ALTO_PESTANAS,
        maximizada,
        gpu: false,
        icono: ventana::icono_propio(),
        oscura: false,
        dispositivo: None,
    };
    ventana::ejecutar(op, |v| Box::new(Explorador::nuevo(v, inicial, elegir)))
}
