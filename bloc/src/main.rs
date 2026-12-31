//! Bloc de notas: pestañas, menús, buscar y reemplazar, sesión que se recupera y configuración.
//! `bloc.exe [--max] [--nueva] archivos`
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod ajustes;
mod archivo;
mod editor;
mod imprimir;
mod pagina;
mod texto;
mod dibujo;

use ajustes::Ajustes;
use archivo::{Anotada, Codificacion, Sesion};
use editor::{Editor, Vista};
use kit::campo::{self, Campo};
use kit::controles::{Desplazamiento, Zonas};
use kit::menu::{Clic, Elemento, Menu};
use kit::parrafo::Tipografo;
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Color, Evento, Lienzo, Respuesta, Ventana, shell, tema};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use texto::{Pos, Salto, Texto, Tipo};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND};
use windows::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
use windows::core::{HSTRING, PCWSTR};

const PESTANAS: f32 = 40.0;
const MENU: f32 = 40.0;
const ESTADO: f32 = 32.0;
const CROMO: Color = Color::rgb(0xF9F9F9);
const PAPEL: Color = Color::rgb(0xFFFFFF);
const FILTROS: [(&str, &str); 2] = [("Documentos de texto", "*.txt"), ("Todos los archivos", "*.*")];

/// Lo que responde al puntero.
#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Pestana(usize),
    Cerrar(usize),
    Nueva,
    Archivo,
    Editar,
    Ver,
    Ajustes,
    Zoom,
    Expandir,
    Buscado,
    Anterior,
    Siguiente,
    Opciones,
    CerrarBusqueda,
    Reemplazo,
    Reemplazar,
    ReemplazarTodo,
    Linea,
    Ir,
    /// El fondo de los paneles flotantes, para que el clic no pase al texto.
    Panel,
    Pagina(pagina::P),
}

mod cmd {
    pub const NUEVA: u32 = 1;
    pub const VENTANA: u32 = 2;
    pub const ABRIR: u32 = 3;
    pub const GUARDAR: u32 = 4;
    pub const GUARDAR_COMO: u32 = 5;
    pub const GUARDAR_TODO: u32 = 6;
    pub const PAGINA: u32 = 7;
    pub const IMPRIMIR: u32 = 8;
    pub const CERRAR: u32 = 9;
    pub const CERRAR_VENTANA: u32 = 10;
    pub const DESHACER: u32 = 11;
    pub const REHACER: u32 = 12;
    pub const CORTAR: u32 = 13;
    pub const COPIAR: u32 = 14;
    pub const PEGAR: u32 = 15;
    pub const ELIMINAR: u32 = 16;
    pub const BING: u32 = 17;
    pub const BUSCAR: u32 = 18;
    pub const SIGUIENTE: u32 = 19;
    pub const ANTERIOR: u32 = 20;
    pub const REEMPLAZAR: u32 = 21;
    pub const IR_A: u32 = 22;
    pub const TODO: u32 = 23;
    pub const HORA: u32 = 24;
    pub const FUENTE: u32 = 25;
    pub const ACERCAR: u32 = 26;
    pub const ALEJAR: u32 = 27;
    pub const ZOOM_NORMAL: u32 = 28;
    pub const BARRA: u32 = 29;
    pub const AJUSTE: u32 = 30;
    pub const MAYUSCULAS: u32 = 31;
    pub const ENVOLVER: u32 = 32;
    pub const CERRAR_OTRAS: u32 = 33;
    pub const COPIAR_RUTA: u32 = 34;
    pub const MOSTRAR: u32 = 35;
    pub const OLVIDAR: u32 = 36;
    /// Desde aquí, los archivos recientes.
    pub const RECIENTE: u32 = 100;
    /// Desde aquí, lo que se elige en la página de configuración.
    pub const DE_PAGINA: u32 = 1000;
}

pub struct Pestana {
    id: u64,
    texto: Texto,
    vista: Vista,
    ruta: Option<PathBuf>,
    codificacion: Codificacion,
}

impl Pestana {
    fn nueva(id: u64) -> Pestana {
        Pestana { id, texto: Texto::de(""), vista: Vista::default(), ruta: None, codificacion: Codificacion::Utf8 }
    }
    /// El nombre del archivo; sin él, el primer renglón, como hace el original.
    fn nombre(&self) -> String {
        match &self.ruta {
            Some(r) => r.file_name().map_or_else(|| r.display().to_string(), |n| n.to_string_lossy().into_owned()),
            None => match self.texto.linea(0).trim() {
                "" => "Sin título".into(),
                primera => primera.chars().take(40).collect(),
            },
        }
    }
    /// ¿Se perdería algo al cerrarla?
    fn sin_guardar(&self) -> bool {
        match self.ruta {
            Some(_) => self.texto.modificado(),
            None => self.texto.letras() > 0,
        }
    }
    /// ¿Su texto tiene que ir en la sesión? (lo demás se vuelve a leer del archivo).
    fn propia(&self) -> bool {
        self.ruta.is_none() || self.texto.modificado()
    }
}

/// Qué hacer con la pestaña después de resolver sus cambios.
#[derive(Clone, Copy, PartialEq)]
enum Seguir {
    Nada,
    Quitar,
    CerrarVentana,
}

/// Lo que dejan los cuadros de diálogo para hacer al volver.
enum Pendiente {
    Abrir(Vec<PathBuf>),
    Guardar { id: u64, ruta: PathBuf, seguir: Seguir },
    Descartar { id: u64, seguir: Seguir },
    Margenes(imprimir::Margenes),
}

struct Busqueda {
    buscado: Campo,
    reemplazo: Campo,
    con_reemplazo: bool,
}

#[derive(Clone, Copy)]
enum Arrastre {
    Texto,
    Barra,
}

pub struct Bloc {
    hwnd: HWND,
    pestanas: Vec<Pestana>,
    activa: usize,
    siguiente_id: u64,
    editor: Editor,
    ajustes: Ajustes,
    zonas: Zonas<Z>,
    menu: Option<Menu>,
    busqueda: Option<Busqueda>,
    ir_a: Option<Campo>,
    /// Lo último que se buscó, para F3 con el panel cerrado.
    buscado: String,
    mayusculas: bool,
    envolver: bool,
    en_pagina: bool,
    pagina: pagina::Pagina,
    barra: Desplazamiento,
    pendiente: Rc<RefCell<Vec<Pendiente>>>,
    /// Fue la primera en abrirse: la única que puede llevar la sesión.
    primera: bool,
    /// Lo está haciendo (según la configuración).
    persistir: bool,
    sesion: Sesion,
    /// Desde cuándo hay cambios sin anotar en la sesión.
    sucio: Option<Instant>,
    anotado: Instant,
    arrastre: Option<Arrastre>,
    doble: Option<(Instant, f32, f32)>,
    parpadeo: bool,
    con_foco: bool,
    aviso: Option<(String, Instant)>,
    raton: (f32, f32),
    titulo: String,
}

fn mismo(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn fecha_y_hora() -> String {
    let (mut hora, mut fecha) = ([0u16; 64], [0u16; 64]);
    let (h, f) = unsafe {
        (
            GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut hora)),
            GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, None, PCWSTR::null(), Some(&mut fecha), PCWSTR::null()),
        )
    };
    let texto = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    format!("{} {}", texto(&hora, h), texto(&fecha, f))
}

impl Bloc {
    fn nueva_app(hwnd: HWND, persistir: bool, archivos: Vec<PathBuf>) -> Bloc {
        let ajustes = Ajustes::leer();
        let tipo = Tipografo::nuevo().expect("sin DirectWrite");
        let editor = Editor::nuevo(tipo, ajustes.fuente(), ajustes.ajuste);
        let mut app = Bloc {
            hwnd,
            pestanas: Vec::new(),
            activa: 0,
            siguiente_id: 1,
            editor,
            ajustes,
            zonas: Zonas::default(),
            menu: None,
            busqueda: None,
            ir_a: None,
            buscado: String::new(),
            mayusculas: false,
            envolver: true,
            en_pagina: false,
            pagina: pagina::Pagina::default(),
            barra: Desplazamiento::default(),
            pendiente: Rc::default(),
            primera: persistir,
            persistir,
            sesion: Sesion::nueva(archivo::carpeta()),
            sucio: None,
            anotado: Instant::now(),
            arrastre: None,
            doble: None,
            parpadeo: true,
            con_foco: true,
            aviso: None,
            raton: (0.0, 0.0),
            titulo: String::new(),
        };
        app.persistir &= app.ajustes.continuar;
        if app.persistir {
            app.recuperar();
        }
        let mut errores = Vec::new();
        for a in archivos {
            if let Err(e) = app.abrir(&a) {
                errores.push(e);
            }
        }
        if app.pestanas.is_empty() {
            app.nueva();
        }
        app.aplicar_tema();
        if let Some(e) = errores.pop() {
            app.aviso = Some((e, Instant::now()));
        }
        if persistir {
            ventana::marcar(hwnd, &marca());
        }
        app
    }

    fn recuperar(&mut self) {
        let (anotadas, activa) = self.sesion.leer();
        for (i, (a, texto)) in anotadas.into_iter().enumerate() {
            let en_disco = a.ruta.as_deref().filter(|r| r.exists());
            let (contenido, codificacion, modificada) = match texto {
                Some(t) => (t, a.codificacion, true),
                None => match en_disco.map(archivo::leer) {
                    Some(Ok((t, c))) => (t, c, false),
                    _ => continue,
                },
            };
            let mut t = Texto::de(&contenido);
            if modificada && a.ruta.is_some() {
                t.marcar_modificado();
            }
            let ((l1, c1), (l2, c2)) = a.seleccion;
            let mut vista = Vista::default();
            vista.seleccionar(t.valida(Pos { linea: l1, col: c1 }), t.valida(Pos { linea: l2, col: c2 }));
            vista.arriba = a.arriba;
            self.siguiente_id = self.siguiente_id.max(a.id + 1);
            if i == activa {
                self.activa = self.pestanas.len();
            }
            self.pestanas.push(Pestana { id: a.id, texto: t, vista, ruta: a.ruta, codificacion });
        }
    }

    /// Anota las pestañas en la sesión.
    fn anotar(&mut self) {
        self.sucio = None;
        self.anotado = Instant::now();
        if !self.persistir {
            return;
        }
        let pestanas: Vec<Anotada> = self
            .pestanas
            .iter()
            .map(|p| Anotada {
                id: p.id,
                ruta: p.ruta.clone(),
                codificacion: p.codificacion,
                propia: p.propia(),
                seleccion: ((p.vista.ancla.linea, p.vista.ancla.col), (p.vista.cursor.linea, p.vista.cursor.col)),
                arriba: p.vista.arriba,
            })
            .collect();
        let cierres: Vec<_> = self.pestanas.iter().filter(|p| p.propia()).map(|p| (p.id, p.texto.version, move || p.texto.todo())).collect();
        let textos: Vec<(u64, u64, &dyn Fn() -> String)> = cierres.iter().map(|(i, v, f)| (*i, *v, f as &dyn Fn() -> String)).collect();
        if let Err(e) = self.sesion.guardar(&pestanas, self.activa, &textos) {
            self.aviso = Some((format!("No se pudo guardar la sesión: {e}"), Instant::now()));
        }
    }

    fn ensuciar(&mut self) {
        self.sucio = Some(Instant::now());
    }

    fn p(&self) -> &Pestana {
        &self.pestanas[self.activa]
    }

    fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some((texto.into(), Instant::now()));
    }

    fn nueva(&mut self) {
        let id = self.siguiente_id;
        self.siguiente_id += 1;
        self.pestanas.push(Pestana::nueva(id));
        self.ir_pestana(self.pestanas.len() - 1);
        self.ensuciar();
    }

    fn ir_pestana(&mut self, i: usize) {
        self.activa = i.min(self.pestanas.len() - 1);
        self.editor.olvidar();
        self.en_pagina = false;
        self.parpadeo = true;
        self.ensuciar();
    }

    /// Abre en una pestaña (o pasa a la que ya lo tiene). Un nombre que no existe queda listo para guardar.
    fn abrir(&mut self, ruta: &Path) -> Result<(), String> {
        let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
        if let Some(i) = self.pestanas.iter().position(|p| p.ruta.as_deref().is_some_and(|r| mismo(r, &ruta))) {
            self.ir_pestana(i);
            return Ok(());
        }
        let (contenido, codificacion) = if ruta.exists() {
            archivo::leer(&ruta).map_err(|e| format!("No se pudo abrir {}: {e}", ruta.display()))?
        } else {
            (String::new(), Codificacion::Utf8)
        };
        self.ajustes.recordar(&ruta);
        self.ajustes.guardar();
        let id = self.siguiente_id;
        self.siguiente_id += 1;
        let pestana = Pestana { id, texto: Texto::de(&contenido), vista: Vista::default(), ruta: Some(ruta), codificacion };
        // La pestaña vacía sin nombre se aprovecha.
        match self.pestanas.get(self.activa) {
            Some(p) if p.ruta.is_none() && p.texto.letras() == 0 => {
                self.pestanas[self.activa] = pestana;
                self.ir_pestana(self.activa);
            }
            _ => {
                self.pestanas.push(pestana);
                self.ir_pestana(self.pestanas.len() - 1);
            }
        }
        Ok(())
    }

    fn abrir_varios(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        let errores: Vec<String> = rutas.iter().filter(|r| !r.is_dir()).filter_map(|r| self.abrir(r).err()).collect();
        match errores.into_iter().next() {
            Some(e) => error(e),
            None => Respuesta::pintar(),
        }
    }

    fn elegir(&mut self) -> Respuesta {
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            let rutas = shell::elegir_archivos(h, &FILTROS, true);
            if !rutas.is_empty() {
                pendiente.borrow_mut().push(Pendiente::Abrir(rutas));
            }
        })
    }

    fn guardar(&mut self, i: usize, seguir: Seguir) -> Respuesta {
        match self.pestanas[i].ruta.clone() {
            Some(r) => self.guardar_en(i, r, seguir),
            None => self.guardar_como(i, seguir),
        }
    }

    fn guardar_como(&mut self, i: usize, seguir: Seguir) -> Respuesta {
        let p = &self.pestanas[i];
        let (id, nombre, carpeta) = (p.id, nombre_para_guardar(p), p.ruta.as_ref().and_then(|r| r.parent()).map(Path::to_path_buf));
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            if let Some(ruta) = shell::guardar_como(h, carpeta.as_deref(), &nombre, &FILTROS) {
                pendiente.borrow_mut().push(Pendiente::Guardar { id, ruta, seguir });
            }
        })
    }

    fn guardar_en(&mut self, i: usize, ruta: PathBuf, seguir: Seguir) -> Respuesta {
        let p = &mut self.pestanas[i];
        let contenido = p.texto.todo();
        let datos = archivo::codificar(&contenido, p.codificacion).unwrap_or_else(|| {
            // En ANSI se perderían letras: se guarda en UTF-8 y se avisa.
            p.codificacion = Codificacion::Utf8;
            self.aviso = Some(("Guardado en UTF-8: había letras que ANSI no tiene".into(), Instant::now()));
            contenido.clone().into_bytes()
        });
        if let Err(e) = archivo::escribir(&ruta, &datos) {
            return error(format!("No se pudo guardar {}: {e}", ruta.display()));
        }
        p.ruta = Some(ruta.clone());
        p.texto.marcar_guardado();
        self.ajustes.recordar(&ruta);
        self.ajustes.guardar();
        self.ensuciar();
        match seguir {
            Seguir::Nada => Respuesta::pintar(),
            Seguir::Quitar => self.quitar(i),
            Seguir::CerrarVentana => self.cerrar_ventana(),
        }
    }

    /// Cierra una pestaña, preguntando antes si tiene cambios.
    fn pedir_cierre(&mut self, i: usize, seguir: Seguir) -> Respuesta {
        if !self.pestanas[i].sin_guardar() {
            return self.quitar(i);
        }
        self.ir_pestana(i);
        let p = &self.pestanas[i];
        let (id, ruta, nombre, propuesto) = (p.id, p.ruta.clone(), p.nombre(), nombre_para_guardar(p));
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            let que = match shell::preguntar_guardar(h, "Bloc de notas", &format!("¿Quieres guardar los cambios de {nombre}?")) {
                Some(true) => ruta.or_else(|| shell::guardar_como(h, None, &propuesto, &FILTROS)).map(|ruta| Pendiente::Guardar { id, ruta, seguir }),
                Some(false) => Some(Pendiente::Descartar { id, seguir }),
                None => None,
            };
            pendiente.borrow_mut().extend(que);
        })
    }

    fn quitar(&mut self, i: usize) -> Respuesta {
        self.pestanas.remove(i);
        self.editor.olvidar();
        self.ensuciar();
        if self.pestanas.is_empty() {
            self.anotar();
            return Respuesta::luego(ventana::destruir);
        }
        if i < self.activa {
            self.activa -= 1;
        }
        self.activa = self.activa.min(self.pestanas.len() - 1);
        Respuesta::pintar()
    }

    /// Sin sesión: pregunta por cada pestaña sin guardar y recién después cierra.
    fn cerrar_ventana(&mut self) -> Respuesta {
        if !self.persistir
            && let Some(i) = self.pestanas.iter().position(Pestana::sin_guardar)
        {
            return self.pedir_cierre(i, Seguir::CerrarVentana);
        }
        self.anotar();
        Respuesta::luego(ventana::destruir)
    }

    fn al_volver(&mut self) -> Respuesta {
        let Some(p) = self.pendiente.borrow_mut().pop() else { return Respuesta::pintar() };
        let indice = |app: &Bloc, id: u64| app.pestanas.iter().position(|p| p.id == id);
        match p {
            Pendiente::Abrir(rutas) => self.abrir_varios(rutas),
            Pendiente::Guardar { id, ruta, seguir } => match indice(self, id) {
                Some(i) => self.guardar_en(i, ruta, seguir),
                None => Respuesta::pintar(),
            },
            Pendiente::Descartar { id, seguir } => match indice(self, id) {
                Some(i) => {
                    let r = self.quitar(i);
                    if seguir == Seguir::CerrarVentana && !self.pestanas.is_empty() { self.cerrar_ventana() } else { r }
                }
                None => Respuesta::pintar(),
            },
            Pendiente::Margenes(m) => {
                self.ajustes.margenes = m;
                self.ajustes.guardar();
                Respuesta::pintar()
            }
        }
    }

    /// Cambia si se sigue con lo de la última vez. Al apagarlo se vacía la sesión guardada.
    fn poner_continuar(&mut self, si: bool) {
        self.ajustes.continuar = si;
        self.ajustes.guardar();
        if !si && self.persistir {
            let _ = self.sesion.guardar(&[], 0, &[]);
        }
        self.persistir = si && self.primera;
        self.anotar();
    }

    fn aplicar_tema(&mut self) {
        let oscuro = match self.ajustes.tema {
            1 => false,
            2 => true,
            _ => ventana::sistema_usa_oscuro(),
        };
        if oscuro != tema::oscuro() {
            tema::poner_oscuro(oscuro);
            ventana::modo_oscuro(self.hwnd, oscuro);
        }
    }

    /// Tras cambiar un ajuste: guardarlo y rearmar lo que dependa de él.
    fn ajustes_cambiados(&mut self) {
        self.ajustes.guardar();
        self.editor.configurar(self.ajustes.fuente(), self.ajustes.ajuste);
        self.aplicar_tema();
        self.mostrar_cursor();
    }

    fn zoom(&mut self, z: u32) {
        self.ajustes.zoom = z.clamp(10, 500);
        self.ajustes_cambiados();
    }

    fn mostrar_cursor(&mut self) {
        let p = &mut self.pestanas[self.activa];
        self.editor.mostrar_cursor(&p.texto, &mut p.vista);
    }

    /// Después de cualquier cambio en el texto o de mover el cursor.
    fn cambiado(&mut self) {
        self.parpadeo = true;
        self.ensuciar();
        self.mostrar_cursor();
    }

    fn insertar(&mut self, s: &str, tipo: Tipo) {
        let p = &mut self.pestanas[self.activa];
        let (a, b) = p.vista.seleccion();
        let antes = (p.vista.ancla, p.vista.cursor);
        let trozo = texto::con_salto(texto::partir(s), p.texto.salto);
        let tipo = if a != b { Tipo::Otro } else { tipo };
        let fin = p.texto.reemplazar(a, b, trozo, tipo, antes);
        p.vista.ir(fin, false);
        self.cambiado();
    }

    fn borrar(&mut self, adelante: bool, palabra: bool) {
        let p = &mut self.pestanas[self.activa];
        if p.vista.hay_seleccion() {
            return self.insertar("", Tipo::Otro);
        }
        let c = p.vista.cursor;
        let (a, b) = match (adelante, palabra) {
            (true, false) => (c, p.texto.siguiente(c)),
            (true, true) => (c, p.texto.palabra_siguiente(c)),
            (false, false) => (p.texto.anterior(c), c),
            (false, true) => (p.texto.palabra_anterior(c), c),
        };
        if a == b {
            return;
        }
        let tipo = if palabra { Tipo::Otro } else { Tipo::Borrar };
        p.texto.reemplazar(a, b, texto::partir(""), tipo, (c, c));
        p.vista.ir(a, false);
        self.cambiado();
    }

    fn seleccionado(&self) -> String {
        let p = self.p();
        let (a, b) = p.vista.seleccion();
        p.texto.rango(a, b)
    }

    fn copiar(&mut self) {
        if self.p().vista.hay_seleccion() {
            // El portapapeles de Windows usa CRLF.
            campo::copiar(&texto::unir(&texto::con_salto(texto::partir(&self.seleccionado()), Salto::CrLf)), self.hwnd);
        }
    }

    fn cortar(&mut self) {
        if self.p().vista.hay_seleccion() {
            self.copiar();
            self.insertar("", Tipo::Otro);
        }
    }

    fn pegar(&mut self) {
        if let Some(s) = campo::pegar(self.hwnd) {
            self.insertar(&s, Tipo::Otro);
        }
    }

    fn deshacer(&mut self, rehacer: bool) {
        let p = &mut self.pestanas[self.activa];
        let hecho = if rehacer {
            p.texto.rehacer().map(|fin| (fin, fin))
        } else {
            p.texto.deshacer()
        };
        if let Some((a, c)) = hecho {
            p.vista.seleccionar(a, c);
            self.cambiado();
        }
    }

    fn seleccionar_todo(&mut self) {
        let p = &mut self.pestanas[self.activa];
        let fin = p.texto.fin();
        p.vista.seleccionar(Pos::default(), fin);
    }

    /// Selecciona la siguiente aparición (o la anterior). `aqui`: puede ser la que empieza en la selección.
    fn buscar(&mut self, atras: bool, aqui: bool) {
        if self.buscado.is_empty() {
            return;
        }
        let p = &mut self.pestanas[self.activa];
        let (a, b) = p.vista.seleccion();
        let desde = if atras || aqui { a } else { b };
        match p.texto.buscar(desde, &self.buscado, self.mayusculas, atras, self.envolver) {
            Some((x, y)) => {
                p.vista.seleccionar(x, y);
                self.cambiado();
            }
            None => {
                let aviso = format!("No se encontró «{}»", self.buscado);
                self.avisar(aviso);
            }
        }
    }

    fn reemplazar(&mut self) {
        let Some(por) = self.busqueda.as_ref().map(|b| b.reemplazo.cadena()) else { return };
        let seleccion = self.seleccionado();
        let igual = seleccion == self.buscado || (!self.mayusculas && seleccion.to_lowercase() == self.buscado.to_lowercase());
        if igual && !seleccion.is_empty() {
            self.insertar(&por, Tipo::Otro);
        }
        self.buscar(false, false);
    }

    fn reemplazar_todo(&mut self) {
        let Some(por) = self.busqueda.as_ref().map(|b| b.reemplazo.cadena()) else { return };
        let p = &mut self.pestanas[self.activa];
        let antes = (p.vista.ancla, p.vista.cursor);
        let n = p.texto.reemplazar_todo(&self.buscado, &por, self.mayusculas, antes);
        let cursor = p.texto.valida(p.vista.cursor);
        p.vista.ir(cursor, false);
        self.avisar(match n {
            0 => "No se encontró nada para reemplazar".into(),
            1 => "1 reemplazo".into(),
            n => format!("{n} reemplazos"),
        });
        self.cambiado();
    }

    fn abrir_busqueda(&mut self, con_reemplazo: bool) {
        self.en_pagina = false;
        self.ir_a = None;
        let seleccion = self.seleccionado();
        let inicial = if seleccion.is_empty() || seleccion.contains(['\r', '\n']) { self.buscado.clone() } else { seleccion };
        let b = self.busqueda.get_or_insert_with(|| Busqueda { buscado: Campo::default(), reemplazo: Campo::default(), con_reemplazo });
        b.con_reemplazo |= con_reemplazo;
        let n = inicial.chars().count();
        b.buscado.poner(&inicial, n);
        b.buscado.enfocado = true;
        b.reemplazo.enfocado = false;
        self.buscado = inicial;
    }

    fn abrir_ir_a(&mut self) {
        self.en_pagina = false;
        self.busqueda = None;
        let mut c = Campo::default();
        let linea = (self.p().vista.cursor.linea + 1).to_string();
        c.poner(&linea, linea.len());
        c.enfocado = true;
        self.ir_a = Some(c);
    }

    fn ir_a_linea(&mut self) {
        let Some(c) = self.ir_a.take() else { return };
        if let Ok(n) = c.cadena().trim().parse::<usize>() {
            let p = &mut self.pestanas[self.activa];
            let pos = Pos { linea: n.saturating_sub(1).min(p.texto.lineas().len() - 1), col: 0 };
            p.vista.ir(pos, false);
            self.cambiado();
        }
    }

    fn en_campo(&self) -> bool {
        self.ir_a.is_some() || self.busqueda.as_ref().is_some_and(|b| b.buscado.enfocado || b.reemplazo.enfocado)
    }

    fn quitar_foco(&mut self) {
        if let Some(b) = &mut self.busqueda {
            b.buscado.enfocado = false;
            b.reemplazo.enfocado = false;
        }
        self.ir_a = None;
    }

    fn imprimir(&mut self) -> Respuesta {
        let p = self.p();
        let (nombre, contenido) = (p.nombre(), p.texto.todo());
        let (mut fuente, puntos, margenes) = (self.ajustes.fuente(), self.ajustes.puntos, self.ajustes.margenes);
        fuente.tam = puntos;
        Respuesta::luego(move |h| {
            if let Err(e) = imprimir::imprimir(h, &nombre, &contenido, &fuente, puntos, margenes) {
                shell::avisar_error(h, "Bloc de notas", "No se pudo imprimir", e);
            }
        })
    }

    fn comando(&mut self, c: u32) -> Respuesta {
        let i = self.activa;
        match c {
            cmd::NUEVA => self.nueva(),
            cmd::VENTANA => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--nueva").spawn();
                }
            }
            cmd::ABRIR => return self.elegir(),
            cmd::GUARDAR => return self.guardar(i, Seguir::Nada),
            cmd::GUARDAR_COMO => return self.guardar_como(i, Seguir::Nada),
            cmd::GUARDAR_TODO => {
                // Primero las que tienen archivo; las demás preguntan de a una.
                for j in 0..self.pestanas.len() {
                    if self.pestanas[j].sin_guardar()
                        && let Some(r) = self.pestanas[j].ruta.clone()
                    {
                        let resultado = self.guardar_en(j, r, Seguir::Nada);
                        if resultado.despues.is_some() {
                            return resultado;
                        }
                    }
                }
                if let Some(j) = self.pestanas.iter().position(Pestana::sin_guardar) {
                    self.ir_pestana(j);
                    return self.guardar_como(j, Seguir::Nada);
                }
            }
            cmd::PAGINA => {
                let (pendiente, m) = (self.pendiente.clone(), self.ajustes.margenes);
                return Respuesta::luego(move |h| {
                    if let Some(nuevos) = imprimir::configurar_pagina(h, m) {
                        pendiente.borrow_mut().push(Pendiente::Margenes(nuevos));
                    }
                });
            }
            cmd::IMPRIMIR => return self.imprimir(),
            cmd::CERRAR => return self.pedir_cierre(i, Seguir::Quitar),
            cmd::CERRAR_VENTANA => return self.cerrar_ventana(),
            cmd::DESHACER => self.deshacer(false),
            cmd::REHACER => self.deshacer(true),
            cmd::CORTAR => self.cortar(),
            cmd::COPIAR => self.copiar(),
            cmd::PEGAR => self.pegar(),
            cmd::ELIMINAR => {
                if self.p().vista.hay_seleccion() {
                    self.insertar("", Tipo::Otro);
                } else {
                    self.borrar(true, false);
                }
            }
            cmd::BING => {
                let buscado: String = self.seleccionado().chars().take(500).collect();
                if !buscado.trim().is_empty() {
                    let url = format!("https://www.bing.com/search?q={}", codificar_url(&buscado));
                    return Respuesta::luego(move |h| shell::abrir(h, Path::new(&url)));
                }
            }
            cmd::BUSCAR => self.abrir_busqueda(false),
            cmd::REEMPLAZAR => self.abrir_busqueda(true),
            cmd::SIGUIENTE | cmd::ANTERIOR => {
                if self.buscado.is_empty() {
                    self.abrir_busqueda(false);
                } else {
                    self.buscar(c == cmd::ANTERIOR, false);
                }
            }
            cmd::IR_A => self.abrir_ir_a(),
            cmd::TODO => self.seleccionar_todo(),
            cmd::HORA => self.insertar(&fecha_y_hora(), Tipo::Otro),
            cmd::FUENTE => {
                self.en_pagina = true;
                self.quitar_foco();
            }
            cmd::ACERCAR => self.zoom(self.ajustes.zoom + 10),
            cmd::ALEJAR => self.zoom(self.ajustes.zoom.saturating_sub(10)),
            cmd::ZOOM_NORMAL => self.zoom(100),
            cmd::BARRA => {
                self.ajustes.barra_estado = !self.ajustes.barra_estado;
                self.ajustes.guardar();
            }
            cmd::AJUSTE => {
                self.ajustes.ajuste = !self.ajustes.ajuste;
                self.ajustes_cambiados();
            }
            cmd::MAYUSCULAS => self.mayusculas = !self.mayusculas,
            cmd::ENVOLVER => self.envolver = !self.envolver,
            cmd::CERRAR_OTRAS => {
                // Solo las que no tienen nada que perder.
                let actual = self.p().id;
                self.pestanas.retain(|p| p.id == actual || p.sin_guardar());
                let i = self.pestanas.iter().position(|p| p.id == actual).unwrap_or(0);
                self.ir_pestana(i);
            }
            cmd::COPIAR_RUTA => {
                if let Some(r) = &self.p().ruta {
                    campo::copiar(&r.display().to_string(), self.hwnd);
                }
            }
            cmd::MOSTRAR => {
                if let Some(r) = self.p().ruta.clone() {
                    return Respuesta::luego(move |_| shell::mostrar_en_carpeta(&r));
                }
            }
            cmd::OLVIDAR => {
                self.ajustes.recientes.clear();
                self.ajustes.guardar();
            }
            c if c >= cmd::DE_PAGINA => self.elegido_en_pagina(c - cmd::DE_PAGINA),
            c if c >= cmd::RECIENTE => {
                if let Some(r) = self.ajustes.recientes.get((c - cmd::RECIENTE) as usize).cloned() {
                    return self.abrir_varios(vec![r]);
                }
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    fn tecla_de_texto(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Respuesta {
        let p = &mut self.pestanas[self.activa];
        let (t, v, e) = (&mut p.texto, &mut p.vista, &mut self.editor);
        let (a, b) = v.seleccion();
        let elegida = v.hay_seleccion();
        match vk {
            0x25 if elegida && !mayus && !ctrl => v.ir(a, false),
            0x27 if elegida && !mayus && !ctrl => v.ir(b, false),
            0x25 => v.ir(if ctrl { t.palabra_anterior(v.cursor) } else { t.anterior(v.cursor) }, mayus),
            0x27 => v.ir(if ctrl { t.palabra_siguiente(v.cursor) } else { t.siguiente(v.cursor) }, mayus),
            0x26 | 0x28 if ctrl && !mayus => {
                let dy = if vk == 0x26 { -e.alto_fila } else { e.alto_fila };
                e.desplazar(t, v, dy);
                return Respuesta::pintar();
            }
            0x26 => e.vertical(t, v, -1, mayus),
            0x28 => e.vertical(t, v, 1, mayus),
            0x21 | 0x22 => {
                let filas = e.filas_visibles() * if vk == 0x21 { -1 } else { 1 };
                e.vertical(t, v, filas, mayus);
            }
            0x24 if ctrl => v.ir(Pos::default(), mayus),
            0x23 if ctrl => v.ir(t.fin(), mayus),
            0x24 => e.punta_de_fila(t, v, false, mayus),
            0x23 => e.punta_de_fila(t, v, true, mayus),
            _ => {
                match vk {
                    0x08 => self.borrar(false, ctrl),
                    0x2E if mayus => self.cortar(),
                    0x2E => self.borrar(true, ctrl),
                    0x2D if ctrl => self.copiar(),
                    0x2D if mayus => self.pegar(),
                    0x0D => {
                        let salto = self.p().texto.salto.texto();
                        self.insertar(salto, Tipo::Otro);
                    }
                    0x09 if !ctrl => self.insertar("\t", Tipo::Escribir),
                    _ => return Respuesta::nada(),
                }
                return Respuesta::pintar();
            }
        }
        p.texto.cortar_union();
        self.cambiado();
        Respuesta::pintar()
    }

    /// Atajos con Ctrl y teclas de función.
    fn atajo(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Option<Respuesta> {
        let letra = char::from_u32(vk as u32).filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        let c = match (ctrl, mayus, vk, letra) {
            (true, false, _, Some('N' | 'T')) => cmd::NUEVA,
            (true, true, _, Some('N')) => cmd::VENTANA,
            (true, false, _, Some('O')) => cmd::ABRIR,
            (true, false, _, Some('S')) => {
                if alt_pulsada() {
                    cmd::GUARDAR_TODO
                } else {
                    cmd::GUARDAR
                }
            }
            (true, true, _, Some('S')) => cmd::GUARDAR_COMO,
            (true, false, _, Some('W')) | (true, false, 0x73, _) => cmd::CERRAR,
            (true, true, _, Some('W')) => cmd::CERRAR_VENTANA,
            (true, false, _, Some('P')) => cmd::IMPRIMIR,
            (true, false, _, Some('F')) => cmd::BUSCAR,
            (true, false, _, Some('H')) => cmd::REEMPLAZAR,
            (true, false, _, Some('G')) => cmd::IR_A,
            (true, false, _, Some('E')) => cmd::BING,
            (false, false, 0x72, _) => cmd::SIGUIENTE,
            (false, true, 0x72, _) => cmd::ANTERIOR,
            (false, false, 0x74, _) => cmd::HORA,
            (true, _, 0xBB | 0x6B, _) => cmd::ACERCAR,
            (true, _, 0xBD | 0x6D, _) => cmd::ALEJAR,
            (true, false, 0x30 | 0x60, _) => cmd::ZOOM_NORMAL,
            (true, _, 0x09, _) => {
                let n = self.pestanas.len();
                self.ir_pestana((self.activa + if mayus { n - 1 } else { 1 }) % n);
                return Some(Respuesta::pintar());
            }
            (true, false, 0x31..=0x39, _) => {
                let n = self.pestanas.len();
                let i = if vk == 0x39 { n - 1 } else { (vk - 0x31) as usize };
                if i < n {
                    self.ir_pestana(i);
                }
                return Some(Respuesta::pintar());
            }
            _ => return None,
        };
        Some(self.comando(c))
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Respuesta {
        if let Some(menu) = &mut self.menu {
            if vk == 0x1B {
                self.menu = None;
            } else if let Some(c) = menu.tecla(vk) {
                self.menu = None;
                return self.comando(c);
            }
            return Respuesta::pintar();
        }
        if self.en_campo() {
            if let Some(r) = self.tecla_en_campo(vk, ctrl, mayus) {
                return r;
            }
        }
        if let Some(r) = self.atajo(vk, ctrl, mayus) {
            return r;
        }
        if vk == 0x1B {
            self.busqueda = None;
            self.ir_a = None;
            self.en_pagina = false;
            return Respuesta::pintar();
        }
        if self.en_campo() || self.en_pagina {
            return Respuesta::nada();
        }
        if ctrl {
            match vk {
                0x41 => self.seleccionar_todo(),
                0x43 => self.copiar(),
                0x58 => self.cortar(),
                0x56 => self.pegar(),
                0x5A if mayus => self.deshacer(true),
                0x5A => self.deshacer(false),
                0x59 => self.deshacer(true),
                _ => return self.tecla_de_texto(vk, ctrl, mayus),
            }
            return Respuesta::pintar();
        }
        self.tecla_de_texto(vk, ctrl, mayus)
    }

    /// Teclas cuando se escribe en buscar, reemplazar o ir a la línea. `None`: que sigan de largo.
    fn tecla_en_campo(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Option<Respuesta> {
        let hwnd = self.hwnd;
        if let Some(c) = &mut self.ir_a {
            match vk {
                0x0D => self.ir_a_linea(),
                0x1B => self.ir_a = None,
                0x08 | 0x2E | 0x25 | 0x27 | 0x24 | 0x23 => c.tecla(vk, ctrl, mayus, hwnd),
                0x41 | 0x43 | 0x56 | 0x58 if ctrl => c.tecla(vk, ctrl, mayus, hwnd),
                _ => return None,
            }
            return Some(Respuesta::pintar());
        }
        let b = self.busqueda.as_mut()?;
        match vk {
            0x0D if b.reemplazo.enfocado => self.reemplazar(),
            0x0D => self.buscar(mayus, false),
            0x09 if b.con_reemplazo => {
                b.buscado.enfocado = !b.buscado.enfocado;
                b.reemplazo.enfocado = !b.buscado.enfocado;
            }
            0x1B => self.busqueda = None,
            0x08 | 0x2E | 0x25 | 0x27 | 0x24 | 0x23 => self.escribir_en_busqueda(|c| c.tecla(vk, ctrl, mayus, hwnd)),
            0x41 | 0x43 | 0x56 | 0x58 if ctrl => self.escribir_en_busqueda(|c| c.tecla(vk, ctrl, mayus, hwnd)),
            _ => return None,
        }
        Some(Respuesta::pintar())
    }

    /// Cambia el campo que tiene el foco; si es el de buscar, busca mientras se escribe.
    fn escribir_en_busqueda(&mut self, cambio: impl FnOnce(&mut Campo)) {
        let Some(b) = &mut self.busqueda else { return };
        if b.reemplazo.enfocado {
            return cambio(&mut b.reemplazo);
        }
        cambio(&mut b.buscado);
        let nuevo = b.buscado.cadena();
        if nuevo != self.buscado {
            self.buscado = nuevo;
            self.buscar(false, true);
        }
    }

    fn en_texto(&self, x: f32, y: f32) -> bool {
        !self.en_pagina && self.editor.area.contiene(x, y) && self.zonas.en(x, y).is_none()
    }

    fn pulsar(&mut self, x: f32, y: f32, v: &Ventana) -> Respuesta {
        self.parpadeo = true;
        if let Some(menu) = &mut self.menu {
            return match menu.clic(x, y) {
                Clic::Elegido(c) => {
                    self.menu = None;
                    self.comando(c)
                }
                Clic::Dentro => Respuesta::pintar(),
                Clic::Fuera => {
                    self.menu = None;
                    Respuesta::pintar()
                }
            };
        }
        let Some(z) = self.zonas.en(x, y) else {
            if !self.en_texto(x, y) {
                return Respuesta::nada();
            }
            self.quitar_foco();
            if self.barra.pulsar(x, y) {
                self.arrastre = Some(Arrastre::Barra);
                self.arrastrar_barra();
                return Respuesta::pintar();
            }
            let triple = self.doble.take().is_some_and(|(t, a, b)| t.elapsed() < Duration::from_millis(500) && (a - x).abs() < 4.0 && (b - y).abs() < 4.0);
            let p = &mut self.pestanas[self.activa];
            self.editor.apuntar(&p.texto, &mut p.vista, x, y, ventana::mayus_pulsado());
            if triple {
                // Tres clics: el renglón entero.
                let linea = p.vista.cursor.linea;
                let hasta = if linea + 1 < p.texto.lineas().len() { Pos { linea: linea + 1, col: 0 } } else { Pos { linea, col: p.texto.linea(linea).len() } };
                p.vista.seleccionar(Pos { linea, col: 0 }, hasta);
            } else {
                self.arrastre = Some(Arrastre::Texto);
            }
            p.texto.cortar_union();
            self.ensuciar();
            return Respuesta::pintar();
        };
        let bajo = self.zonas.rect(z).unwrap_or_default();
        match z {
            Z::Pestana(i) => self.ir_pestana(i),
            Z::Cerrar(i) => return self.pedir_cierre(i, Seguir::Quitar),
            Z::Nueva => self.nueva(),
            Z::Archivo | Z::Editar | Z::Ver => {
                self.quitar_foco();
                let elementos = match z {
                    Z::Archivo => self.menu_archivo(),
                    Z::Editar => self.menu_editar(),
                    _ => self.menu_ver(),
                };
                self.menu = Some(Menu::nuevo(bajo.x, bajo.abajo() + 2.0, elementos).con_alto(32.0).con_ancho(220.0));
            }
            Z::Ajustes => {
                self.en_pagina = true;
                self.quitar_foco();
            }
            Z::Zoom => {
                let mut e: Vec<Elemento> = [50, 75, 100, 125, 150, 200].iter().map(|&z| Elemento::item(cmd::DE_PAGINA + pagina::ZOOM + z, format!("{z} %")).opcion(z == self.ajustes.zoom)).collect();
                e.push(Elemento::Separador);
                e.push(Elemento::item(cmd::ZOOM_NORMAL, "Restaurar zoom predeterminado"));
                self.menu = Some(Menu::nuevo(bajo.x, v.alto - ESTADO, e));
            }
            Z::Expandir => {
                if let Some(b) = &mut self.busqueda {
                    b.con_reemplazo = !b.con_reemplazo;
                    if !b.con_reemplazo {
                        b.reemplazo.enfocado = false;
                        b.buscado.enfocado = true;
                    }
                }
            }
            Z::Buscado | Z::Reemplazo => {
                if let Some(b) = &mut self.busqueda {
                    b.buscado.enfocado = z == Z::Buscado;
                    b.reemplazo.enfocado = z == Z::Reemplazo;
                    let campo = if z == Z::Buscado { &mut b.buscado } else { &mut b.reemplazo };
                    campo.clic(x - bajo.x - 10.0);
                }
            }
            Z::Anterior => self.buscar(true, false),
            Z::Siguiente => self.buscar(false, false),
            Z::Opciones => {
                let e = vec![
                    Elemento::item(cmd::MAYUSCULAS, "Coincidir mayúsculas y minúsculas").marca(self.mayusculas),
                    Elemento::item(cmd::ENVOLVER, "Ajustar (dar la vuelta)").marca(self.envolver),
                ];
                self.menu = Some(Menu::nuevo(bajo.x, bajo.abajo() + 2.0, e).con_alto(32.0));
            }
            Z::CerrarBusqueda => {
                self.busqueda = None;
                self.ir_a = None;
            }
            Z::Reemplazar => self.reemplazar(),
            Z::ReemplazarTodo => self.reemplazar_todo(),
            Z::Linea => {
                if let Some(c) = &mut self.ir_a {
                    c.clic(x - bajo.x - 10.0);
                }
            }
            Z::Ir => self.ir_a_linea(),
            Z::Panel => {}
            Z::Pagina(p) => self.pulsar_en_pagina(p, bajo),
        }
        Respuesta::pintar()
    }

    fn arrastrar_barra(&mut self) {
        let p = &mut self.pestanas[self.activa];
        self.editor.ir_a(&p.texto, &mut p.vista, self.barra.pos);
    }

    fn mover(&mut self, x: f32, y: f32) -> Respuesta {
        self.raton = (x, y);
        if let Some(menu) = &mut self.menu {
            return Respuesta::si(menu.mover(x, y));
        }
        match self.arrastre {
            Some(Arrastre::Texto) => {
                let area = self.editor.area;
                let p = &mut self.pestanas[self.activa];
                // Arrastrando fuera, el texto corre.
                if y < area.y {
                    let fila = self.editor.alto_fila;
                    self.editor.desplazar(&p.texto, &mut p.vista, -fila);
                } else if y > area.abajo() {
                    let fila = self.editor.alto_fila;
                    self.editor.desplazar(&p.texto, &mut p.vista, fila);
                }
                self.editor.apuntar(&p.texto, &mut p.vista, x, y.clamp(area.y, area.abajo() - 1.0), true);
                Respuesta::pintar()
            }
            Some(Arrastre::Barra) => {
                self.barra.mover(x, y);
                self.arrastrar_barra();
                Respuesta::pintar()
            }
            None => {
                let zona = self.zonas.mover(x, y);
                Respuesta::si(self.barra.mover(x, y) | zona)
            }
        }
    }

    fn derecho(&mut self, x: f32, y: f32) -> Respuesta {
        if self.menu.take().is_some() {
            return Respuesta::pintar();
        }
        if let Some(Z::Pestana(i) | Z::Cerrar(i)) = self.zonas.en(x, y) {
            self.ir_pestana(i);
            let con_ruta = self.p().ruta.is_some();
            let e = vec![
                Elemento::item(cmd::CERRAR, "Cerrar pestaña").atajo("Ctrl+W"),
                Elemento::item(cmd::CERRAR_OTRAS, "Cerrar otras pestañas").si(self.pestanas.len() > 1),
                Elemento::Separador,
                Elemento::item(cmd::COPIAR_RUTA, "Copiar como ruta de acceso").si(con_ruta),
                Elemento::item(cmd::MOSTRAR, "Abrir ubicación del archivo").si(con_ruta),
            ];
            self.menu = Some(Menu::nuevo(x, y, e).con_alto(32.0));
            return Respuesta::pintar();
        }
        if !self.en_texto(x, y) {
            return Respuesta::nada();
        }
        self.quitar_foco();
        let p = &mut self.pestanas[self.activa];
        let (a, b) = p.vista.seleccion();
        let mut ahi = p.vista;
        self.editor.apuntar(&p.texto, &mut ahi, x, y, false);
        // Clic fuera de lo seleccionado: el cursor va ahí.
        if !(a != b && a <= ahi.cursor && ahi.cursor <= b) {
            p.vista = ahi;
        }
        let elegida = p.vista.hay_seleccion();
        let boton = |id, glifo, texto, habilitado| kit::menu::BotonIcono { id, glifo, texto, habilitado };
        let e = vec![
            Elemento::Fila(vec![
                boton(cmd::CORTAR, '\u{E8C6}', "Cortar", elegida),
                boton(cmd::COPIAR, '\u{E8C8}', "Copiar", elegida),
                boton(cmd::PEGAR, '\u{E77F}', "Pegar", true),
                boton(cmd::ELIMINAR, '\u{E74D}', "Eliminar", elegida),
            ]),
            Elemento::item(cmd::DESHACER, "Deshacer").con_icono('\u{E7A7}').si(p.texto.puede_deshacer()).atajo("Ctrl+Z"),
            Elemento::item(cmd::TODO, "Seleccionar todo").con_icono('\u{E8B3}').atajo("Ctrl+A"),
            Elemento::Separador,
            Elemento::item(cmd::BING, "Buscar con Bing").con_icono('\u{E721}').si(elegida).atajo("Ctrl+E"),
        ];
        self.menu = Some(Menu::contextual(x, y, e));
        Respuesta::pintar()
    }

    fn menu_archivo(&self) -> Vec<Elemento> {
        let item = |c, t: &str, a| Elemento::item(c, t).atajo(a);
        let mut recientes: Vec<Elemento> = self.ajustes.recientes.iter().enumerate().map(|(i, r)| Elemento::item(cmd::RECIENTE + i as u32, r.display().to_string())).collect();
        if !recientes.is_empty() {
            recientes.push(Elemento::Separador);
            recientes.push(Elemento::item(cmd::OLVIDAR, "Borrar la lista"));
        }
        let hay = !recientes.is_empty();
        vec![
            item(cmd::NUEVA, "Nueva pestaña", "Ctrl+N"),
            item(cmd::VENTANA, "Nueva ventana", "Ctrl+Mayús+N"),
            item(cmd::ABRIR, "Abrir", "Ctrl+O"),
            Elemento::submenu("Reciente", recientes).si(hay),
            item(cmd::GUARDAR, "Guardar", "Ctrl+S"),
            item(cmd::GUARDAR_COMO, "Guardar como", "Ctrl+Mayús+S"),
            item(cmd::GUARDAR_TODO, "Guardar todo", "Ctrl+Alt+S"),
            Elemento::Separador,
            Elemento::item(cmd::PAGINA, "Configurar página"),
            item(cmd::IMPRIMIR, "Imprimir", "Ctrl+P"),
            Elemento::Separador,
            item(cmd::CERRAR, "Cerrar pestaña", "Ctrl+W"),
            item(cmd::CERRAR_VENTANA, "Cerrar ventana", "Ctrl+Mayús+W"),
        ]
    }

    fn menu_editar(&self) -> Vec<Elemento> {
        let p = self.p();
        let elegida = p.vista.hay_seleccion();
        let item = |c, t: &str, a| Elemento::item(c, t).atajo(a);
        vec![
            item(cmd::DESHACER, "Deshacer", "Ctrl+Z").si(p.texto.puede_deshacer()),
            item(cmd::REHACER, "Rehacer", "Ctrl+Y").si(p.texto.puede_rehacer()),
            Elemento::Separador,
            item(cmd::CORTAR, "Cortar", "Ctrl+X").si(elegida),
            item(cmd::COPIAR, "Copiar", "Ctrl+C").si(elegida),
            item(cmd::PEGAR, "Pegar", "Ctrl+V"),
            item(cmd::ELIMINAR, "Eliminar", "Supr"),
            Elemento::Separador,
            item(cmd::BING, "Buscar con Bing", "Ctrl+E").si(elegida),
            item(cmd::BUSCAR, "Buscar", "Ctrl+F"),
            item(cmd::SIGUIENTE, "Buscar siguiente", "F3"),
            item(cmd::ANTERIOR, "Buscar anterior", "Mayús+F3"),
            item(cmd::REEMPLAZAR, "Reemplazar", "Ctrl+H"),
            item(cmd::IR_A, "Ir a", "Ctrl+G"),
            Elemento::Separador,
            item(cmd::TODO, "Seleccionar todo", "Ctrl+A"),
            item(cmd::HORA, "Hora y fecha", "F5"),
            Elemento::item(cmd::FUENTE, "Fuente"),
        ]
    }

    fn menu_ver(&self) -> Vec<Elemento> {
        let zoom = vec![
            Elemento::item(cmd::ACERCAR, "Acercar").atajo("Ctrl+Más"),
            Elemento::item(cmd::ALEJAR, "Alejar").atajo("Ctrl+Menos"),
            Elemento::item(cmd::ZOOM_NORMAL, "Restaurar zoom predeterminado").atajo("Ctrl+0"),
        ];
        vec![
            Elemento::submenu("Zoom", zoom),
            Elemento::item(cmd::BARRA, "Barra de estado").marca(self.ajustes.barra_estado),
            Elemento::item(cmd::AJUSTE, "Ajuste de línea").marca(self.ajustes.ajuste),
        ]
    }

    fn poner_titulo(&mut self) {
        let p = self.p();
        let titulo = format!("{}{} - Bloc de notas", if p.sin_guardar() { "*" } else { "" }, p.nombre());
        if titulo != self.titulo {
            unsafe {
                let _ = SetWindowTextW(self.hwnd, &HSTRING::from(&titulo));
            }
            self.titulo = titulo;
        }
    }
}

fn alt_pulsada() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_MENU};
    unsafe { GetKeyState(VK_MENU.0 as i32) < 0 }
}

/// Nombre que se propone al guardar.
fn nombre_para_guardar(p: &Pestana) -> String {
    if p.ruta.is_some() {
        return p.nombre();
    }
    let limpio: String = p.nombre().chars().filter(|c| !"\\/:*?\"<>|\t".contains(*c)).collect();
    let limpio = limpio.trim().trim_end_matches('.').trim();
    format!("{}.txt", if limpio.is_empty() { "Sin título" } else { limpio })
}

fn error(texto: String) -> Respuesta {
    Respuesta::luego(move |h| shell::avisar_error(h, "Bloc de notas", "Bloc de notas", &texto))
}

fn codificar_url(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

impl App for Bloc {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.pintar_todo(l, v);
        self.poner_titulo();
    }

    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta {
        match e {
            Evento::Mover { x, y } => self.mover(x, y),
            Evento::Salio => Respuesta::si(self.zonas.mover(-1.0, -1.0)),
            Evento::Pulsar { x, y } => self.pulsar(x, y, v),
            Evento::DobleClic { x, y } => {
                if self.menu.is_none() && self.en_texto(x, y) {
                    let p = &mut self.pestanas[self.activa];
                    self.editor.apuntar(&p.texto, &mut p.vista, x, y, false);
                    let (a, b) = p.texto.palabra_en(p.vista.cursor);
                    p.vista.seleccionar(a, b);
                    self.doble = Some((Instant::now(), x, y));
                    return Respuesta::pintar();
                }
                self.pulsar(x, y, v)
            }
            Evento::Soltar { .. } => {
                self.arrastre = None;
                self.barra.soltar();
                Respuesta::pintar()
            }
            Evento::Derecho { x, y } => self.derecho(x, y),
            Evento::Central { x, y } => match self.zonas.en(x, y) {
                Some(Z::Pestana(i) | Z::Cerrar(i)) => self.pedir_cierre(i, Seguir::Quitar),
                _ => Respuesta::nada(),
            },
            Evento::Rueda { pasos, .. } => {
                if self.menu.is_some() {
                    return Respuesta::nada();
                }
                if self.en_pagina {
                    return Respuesta::si(self.pagina.desplazamiento.rueda(pasos));
                }
                if ventana::ctrl_pulsado() {
                    let z = if pasos > 0.0 { self.ajustes.zoom + 10 } else { self.ajustes.zoom.saturating_sub(10) };
                    self.zoom(z);
                } else if !self.ajustes.ajuste && ventana::mayus_pulsado() {
                    let maximo = (self.editor.ancho_max - self.editor.area.w + 60.0).max(0.0);
                    let p = &mut self.pestanas[self.activa];
                    p.vista.izquierda = (p.vista.izquierda - pasos * 80.0).clamp(0.0, maximo);
                } else {
                    let dy = -pasos * 3.0 * self.editor.alto_fila;
                    let p = &mut self.pestanas[self.activa];
                    self.editor.desplazar(&p.texto, &mut p.vista, dy);
                    self.ensuciar();
                }
                Respuesta::pintar()
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus),
            Evento::TeclaAlt(vk) => {
                let z = match vk {
                    0x41 => Z::Archivo,
                    0x45 => Z::Editar,
                    0x56 => Z::Ver,
                    _ => return Respuesta::nada(),
                };
                match self.zonas.rect(z) {
                    Some(r) => {
                        self.menu = None;
                        self.pulsar(r.x + 1.0, r.y + 1.0, v)
                    }
                    None => Respuesta::nada(),
                }
            }
            Evento::Caracter(c) => {
                if self.menu.is_some() {
                    return Respuesta::nada();
                }
                if let Some(campo) = &mut self.ir_a {
                    if c.is_ascii_digit() {
                        campo.caracter(c);
                    }
                    return Respuesta::pintar();
                }
                if self.en_campo() {
                    self.escribir_en_busqueda(|campo| campo.caracter(c));
                } else if !self.en_pagina {
                    let mut letra = [0u8; 4];
                    self.insertar(c.encode_utf8(&mut letra), Tipo::Escribir);
                }
                Respuesta::pintar()
            }
            Evento::Temporizador => {
                self.parpadeo = !self.parpadeo;
                if let Some(desde) = self.sucio
                    && (desde.elapsed() > Duration::from_millis(700) || self.anotado.elapsed() > Duration::from_secs(5))
                {
                    self.anotar();
                }
                if self.aviso.as_ref().is_some_and(|a| a.1.elapsed() > Duration::from_secs(4)) {
                    self.aviso = None;
                }
                Respuesta::pintar()
            }
            Evento::Activada(activa) => {
                self.con_foco = activa;
                self.parpadeo = true;
                if activa {
                    self.aplicar_tema();
                }
                Respuesta::pintar()
            }
            Evento::Desactivada => {
                self.menu = None;
                self.arrastre = None;
                self.anotar();
                Respuesta::pintar()
            }
            Evento::Refrescar => self.al_volver(),
            Evento::Aviso(_) | Evento::PulsarDerecho { .. } => Respuesta::nada(),
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        y < PESTANAS && self.menu.is_none() && self.zonas.en(x, y).is_none()
    }

    fn intervalo(&self) -> u32 {
        if self.con_foco {
            530
        } else if self.sucio.is_some() || self.aviso.is_some() {
            1000
        } else {
            0
        }
    }

    fn cursor(&self, x: f32, y: f32) -> Cursor {
        let en_campo = matches!(self.zonas.en(x, y), Some(Z::Buscado | Z::Reemplazo | Z::Linea));
        let en_texto = self.menu.is_none() && self.en_texto(x, y) && x < self.editor.area.derecha() - 14.0;
        if en_campo || en_texto { Cursor::Texto } else { Cursor::Flecha }
    }

    fn soltar_archivos(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        self.abrir_varios(rutas)
    }

    fn al_cerrar(&mut self) -> Option<Respuesta> {
        self.anotar();
        if self.persistir || !self.pestanas.iter().any(Pestana::sin_guardar) {
            return None;
        }
        Some(self.cerrar_ventana())
    }

    fn recibir(&mut self, ruta: String) -> Respuesta {
        self.abrir_varios(vec![PathBuf::from(ruta)])
    }
}

/// El nombre que comparten las instancias que usan la misma sesión.
fn marca() -> String {
    let mut h = 0xcbf29ce484222325u64;
    for b in archivo::carpeta().display().to_string().to_lowercase().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    format!("SuiteRust.Bloc.{h:016x}")
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let argumentos: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let archivos: Vec<PathBuf> = std::env::args_os().skip(1).filter(|a| !a.to_string_lossy().starts_with("--")).map(PathBuf::from).collect();
    // La primera instancia lleva la sesión; el candado dura lo que el proceso.
    let _candado = unsafe { CreateMutexW(None, false, &HSTRING::from(format!("Local\\{}", marca()))) };
    let primera = unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
    let nueva_ventana = argumentos.iter().any(|a| a == "--nueva");
    if !primera && !nueva_ventana && !archivos.is_empty() {
        // Ya está abierto: los archivos van como pestañas a esa ventana.
        let enviados = archivos.iter().all(|a| {
            let ruta = std::path::absolute(a).unwrap_or_else(|_| a.clone());
            ventana::enviar(&marca(), &ruta.display().to_string())
        });
        if enviados {
            return Ok(());
        }
    }
    let op = Opciones { titulo: "Bloc de notas", ancho: 900.0, alto: 640.0, alto_titulo: PESTANAS, maximizada: argumentos.iter().any(|a| a == "--max"), icono: ventana::icono_propio(), ..Default::default() };
    ventana::ejecutar(op, |v| Box::new(Bloc::nueva_app(v, primera, archivos)))
}
