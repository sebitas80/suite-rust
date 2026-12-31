//! Recortes: captura una zona, una ventana, toda la pantalla o una forma libre, y la deja anotar.
//! `recortes.exe [--nuevo] [imagen]`
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod captura;
mod dibujo;
mod marcas;

use captura::Caja;
use kit::controles::Zonas;
use kit::imagenes::{self, EnPantalla, Pixeles};
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Evento, Lienzo, Rect, Respuesta, Ventana, shell, tema};
use marcas::{Forma, Marca, Tipo, Zona};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::FOLDERID_Screenshots;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    Rectangulo,
    Ventana,
    Completa,
    Libre,
}

impl Modo {
    pub const TODOS: [Modo; 4] = [Modo::Rectangulo, Modo::Ventana, Modo::Completa, Modo::Libre];
    pub fn nombre(self) -> &'static str {
        match self {
            Modo::Rectangulo => "Modo rectangular",
            Modo::Ventana => "Modo de ventana",
            Modo::Completa => "Modo de pantalla completa",
            Modo::Libre => "Modo de forma libre",
        }
    }
    pub fn glifo(self) -> char {
        match self {
            Modo::Rectangulo => '\u{F407}',
            Modo::Ventana => '\u{E737}',
            Modo::Completa => '\u{E740}',
            Modo::Libre => '\u{F408}',
        }
    }
}

pub const RETRASOS: [u64; 4] = [0, 3, 5, 10];

pub const COLORES: [u32; 10] = [0x000000, 0xFFFFFF, 0xE81123, 0xF7630C, 0xFFF100, 0x16C60C, 0x00B7C3, 0x0078D4, 0x886CE4, 0xE3008C];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herramienta {
    Nada,
    Boli,
    Resaltador,
    Borrador,
    Formas,
    Recorte,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    Nuevo,
    ElegirModo,
    ElegirRetraso,
    Herramienta(Herramienta),
    Deshacer,
    Rehacer,
    Copiar,
    Guardar,
    Mas,
    Color(usize),
    Grosor,
    Forma(Forma),
    Imagen,
    AplicarRecorte,
    CancelarRecorte,
    /// Los botones de la capa de selección.
    Capa(Modo),
    Cerrar,
    Fondo,
}

/// La pantalla congelada mientras se elige qué recortar.
pub struct Seleccion {
    pub imagen: EnPantalla,
    pub x: i32,
    pub y: i32,
    pub ventanas: Vec<Caja>,
    pub principal: Caja,
    /// Dónde empezó el arrastre, en píxeles de la imagen.
    pub desde: Option<(i32, i32)>,
    pub hasta: (i32, i32),
    /// Contorno de la forma libre.
    pub camino: Vec<(f32, f32)>,
}

impl Seleccion {
    /// El rectángulo que se está marcando.
    pub fn marcado(&self) -> Option<Caja> {
        let (ax, ay) = self.desde?;
        let (bx, by) = self.hasta;
        Some((ax.min(bx), ay.min(by), (ax - bx).abs(), (ay - by).abs()))
    }
}

pub struct Documento {
    pub base: Pixeles,
    pub marcas: Vec<Marca>,
    pub recorte: Option<Zona>,
    pasado: Vec<(Vec<Marca>, Option<Zona>)>,
    futuro: Vec<(Vec<Marca>, Option<Zona>)>,
    /// La captura con todo lo anotado.
    pub vista: EnPantalla,
    pub archivo: Option<PathBuf>,
}

impl Documento {
    pub fn nuevo(base: Pixeles, archivo: Option<PathBuf>) -> Documento {
        Documento { vista: EnPantalla::nueva(base.clone()), base, marcas: Vec::new(), recorte: None, pasado: Vec::new(), futuro: Vec::new(), archivo }
    }
    pub fn recomponer(&mut self) {
        self.vista = EnPantalla::nueva(marcas::componer(&self.base, &self.marcas, self.recorte));
    }
    /// Antes de un cambio: para poder deshacerlo.
    pub fn anotar(&mut self) {
        self.pasado.push((self.marcas.clone(), self.recorte));
        if self.pasado.len() > 200 {
            self.pasado.remove(0);
        }
        self.futuro.clear();
    }
    pub fn deshacer(&mut self) -> bool {
        let Some(antes) = self.pasado.pop() else { return false };
        self.futuro.push((std::mem::replace(&mut self.marcas, antes.0), std::mem::replace(&mut self.recorte, antes.1)));
        self.recomponer();
        true
    }
    pub fn rehacer(&mut self) -> bool {
        let Some(luego) = self.futuro.pop() else { return false };
        self.pasado.push((std::mem::replace(&mut self.marcas, luego.0), std::mem::replace(&mut self.recorte, luego.1)));
        self.recomponer();
        true
    }
    pub fn puede_deshacer(&self) -> bool {
        !self.pasado.is_empty()
    }
    pub fn puede_rehacer(&self) -> bool {
        !self.futuro.is_empty()
    }
    /// La esquina de lo que se ve dentro de la captura.
    pub fn origen(&self) -> (f32, f32) {
        self.recorte.map_or((0.0, 0.0), |z| (z.0 as f32, z.1 as f32))
    }
}

pub enum Fase {
    Inicio,
    /// Escondida, esperando para capturar.
    Esperando(Instant),
    Eligiendo(Box<Seleccion>),
    Editando,
}

pub struct Recortes {
    pub hwnd: HWND,
    pub zonas: Zonas<Z>,
    pub menu: Option<Menu>,
    pub modo: Modo,
    pub retraso: u64,
    /// Guardar cada captura en la carpeta de capturas, como la de Windows.
    pub guardar_solo: bool,
    pub fase: Fase,
    pub doc: Option<Documento>,
    pub herramienta: Herramienta,
    /// (color, grosor en píxeles) del bolígrafo, el resaltador y las formas.
    pub boli: (usize, f32),
    pub resaltador: (usize, f32),
    pub formas: (usize, f32),
    pub forma: Forma,
    pub paleta: bool,
    /// Lo que se está dibujando.
    pub trazo: Option<Marca>,
    /// El rectángulo de recorte que se está marcando, en píxeles de la captura.
    pub marco: Option<((f32, f32), (f32, f32))>,
    arrastrando: bool,
    moviendo_grosor: bool,
    /// Dónde se ve la imagen.
    pub destino: Rect,
    pub aviso: Option<(String, Instant)>,
    pub escala: f32,
    pub activa: bool,
    /// En las pruebas no se toca el portapapeles.
    discreto: bool,
    /// Se abrió con `--nuevo`: capturar apenas esté la ventana.
    al_arrancar: bool,
    /// Se anotan las respuestas de los diálogos para procesarlas al volver.
    elegido: Rc<RefCell<Option<Elegido>>>,
}

enum Elegido {
    Abrir(PathBuf),
    Guardar(PathBuf),
}

fn carpeta() -> PathBuf {
    std::env::var_os("SUITE_DATOS")
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("SuiteRust").into()))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Recortes")
}

/// Donde Windows guarda las capturas (en las pruebas, dentro de la carpeta de datos).
pub fn carpeta_de_capturas() -> PathBuf {
    if std::env::var_os("SUITE_DATOS").is_some() {
        return carpeta().join("Capturas");
    }
    shell::carpeta_conocida(&FOLDERID_Screenshots).unwrap_or_else(|| carpeta().join("Capturas"))
}

fn nombre_nuevo() -> String {
    let t = unsafe { GetLocalTime() };
    format!("Captura de pantalla {:04}-{:02}-{:02} {:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Un nombre que no pise nada de lo que ya hay.
fn sin_pisar(dir: &Path, nombre: &str) -> PathBuf {
    let mut ruta = dir.join(format!("{nombre}.png"));
    let mut n = 2;
    while ruta.exists() {
        ruta = dir.join(format!("{nombre} ({n}).png"));
        n += 1;
    }
    ruta
}

impl Recortes {
    fn nuevo_en(hwnd: HWND) -> Recortes {
        let mut r = Recortes {
            hwnd,
            zonas: Zonas::default(),
            menu: None,
            modo: Modo::Rectangulo,
            retraso: 0,
            guardar_solo: true,
            fase: Fase::Inicio,
            doc: None,
            herramienta: Herramienta::Nada,
            boli: (2, 4.0),
            resaltador: (4, 24.0),
            formas: (2, 4.0),
            forma: Forma::Rectangulo,
            paleta: false,
            trazo: None,
            marco: None,
            arrastrando: false,
            moviendo_grosor: false,
            destino: Rect::default(),
            aviso: None,
            escala: 1.0,
            activa: true,
            discreto: std::env::var_os("SUITE_DISCRETO").is_some(),
            al_arrancar: false,
            elegido: Rc::default(),
        };
        r.leer_ajustes();
        r.aplicar_tema();
        r
    }

    fn leer_ajustes(&mut self) {
        let Ok(s) = std::fs::read_to_string(carpeta().join("ajustes.txt")) else { return };
        for linea in s.lines() {
            let Some((clave, valor)) = linea.split_once('=') else { continue };
            let n: usize = valor.parse().unwrap_or(0);
            match clave {
                "modo" => self.modo = Modo::TODOS[n.min(3)],
                "retraso" => self.retraso = RETRASOS.into_iter().find(|&r| r == n as u64).unwrap_or(0),
                "guardar" => self.guardar_solo = n == 1,
                _ => {}
            }
        }
    }

    fn guardar_ajustes(&self) {
        let d = carpeta();
        let _ = std::fs::create_dir_all(&d);
        let modo = Modo::TODOS.iter().position(|&m| m == self.modo).unwrap_or(0);
        let _ = std::fs::write(d.join("ajustes.txt"), format!("modo={modo}\nretraso={}\nguardar={}\n", self.retraso, u8::from(self.guardar_solo)));
    }

    fn aplicar_tema(&mut self) {
        let oscuro = ventana::sistema_usa_oscuro();
        tema::poner_oscuro(oscuro);
        ventana::modo_oscuro(self.hwnd, oscuro);
    }

    fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some((texto.into(), Instant::now()));
    }

    /// Empieza una captura: se esconde y espera a que Windows termine de sacarla de la pantalla.
    pub fn capturar(&mut self) -> Respuesta {
        self.menu = None;
        self.paleta = false;
        self.marco = None;
        self.trazo = None;
        self.fase = Fase::Esperando(Instant::now() + Duration::from_millis(300) + Duration::from_secs(self.retraso));
        Respuesta::luego(ventana::ocultar)
    }

    fn descubrir(&self) -> Respuesta {
        Respuesta::luego(ventana::descubrir)
    }

    /// Pasó la espera: se toma la pantalla y se elige qué recortar.
    fn tomar(&mut self) -> Respuesta {
        let Some(p) = captura::capturar(self.hwnd) else {
            self.fase = if self.doc.is_some() { Fase::Editando } else { Fase::Inicio };
            self.avisar("No se pudo capturar la pantalla");
            return self.descubrir();
        };
        if self.modo == Modo::Completa {
            return self.terminar(p.px);
        }
        let (x, y, w, h) = (p.x, p.y, p.px.ancho as i32, p.px.alto as i32);
        self.fase = Fase::Eligiendo(Box::new(Seleccion { imagen: EnPantalla::nueva(p.px), x, y, ventanas: p.ventanas, principal: p.principal, desde: None, hasta: (0, 0), camino: Vec::new() }));
        Respuesta::luego(move |v| ventana::cubrir(v, x, y, w, h))
    }

    fn cancelar_seleccion(&mut self) -> Respuesta {
        self.fase = if self.doc.is_some() { Fase::Editando } else { Fase::Inicio };
        self.descubrir()
    }

    /// Ya está la captura: se copia, se guarda y se muestra.
    fn terminar(&mut self, px: Pixeles) -> Respuesta {
        if !self.discreto {
            shell::copiar_imagen(&px, self.hwnd);
        }
        let mut archivo = None;
        if self.guardar_solo {
            let dir = carpeta_de_capturas();
            let _ = std::fs::create_dir_all(&dir);
            let ruta = sin_pisar(&dir, &nombre_nuevo());
            if imagenes::guardar(&px, &ruta).is_ok() {
                archivo = Some(ruta);
            }
        }
        self.avisar(match (&archivo, self.discreto) {
            (Some(_), false) => "Copiada en el portapapeles y guardada en Capturas de pantalla",
            (Some(_), true) => "Guardada en la carpeta de capturas",
            (None, false) => "Copiada en el portapapeles",
            (None, true) => "Captura lista",
        });
        let (w, h) = (px.ancho as f32 / self.escala, px.alto as f32 / self.escala);
        self.doc = Some(Documento::nuevo(px, archivo));
        self.fase = Fase::Editando;
        self.herramienta = Herramienta::Nada;
        Respuesta::luego(move |v| {
            ventana::descubrir(v);
            // La ventana se agranda para mostrar la captura a tamaño real, si entra.
            ventana::tamano(v, (w + 48.0).max(760.0), (h + dibujo::BARRAS + 48.0).max(520.0));
        })
    }

    /// Recorta lo elegido de la pantalla congelada.
    fn recortar_seleccion(&mut self) -> Respuesta {
        if !matches!(self.fase, Fase::Eligiendo(_)) {
            return Respuesta::pintar();
        }
        let Fase::Eligiendo(s) = std::mem::replace(&mut self.fase, Fase::Inicio) else { return Respuesta::pintar() };
        let px = &s.imagen.px;
        let zona = |c: Caja| {
            let (x0, y0) = (c.0.clamp(0, px.ancho as i32), c.1.clamp(0, px.alto as i32));
            let (x1, y1) = ((c.0 + c.2).clamp(0, px.ancho as i32), (c.1 + c.3).clamp(0, px.alto as i32));
            (x1 - x0 >= 2 && y1 - y0 >= 2).then(|| (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
        };
        let recorte = match self.modo {
            Modo::Rectangulo => s.marcado().and_then(zona).map(|z| marcas::recortar(px, z)),
            Modo::Ventana => captura::ventana_en(&s.ventanas, s.hasta.0, s.hasta.1).and_then(zona).map(|z| marcas::recortar(px, z)),
            Modo::Completa => Some(px.clone()),
            Modo::Libre => {
                let menor = s.camino.iter().fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
                let mayor = s.camino.iter().fold((f32::MIN, f32::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
                let caja = (menor.0.floor() as i32, menor.1.floor() as i32, (mayor.0 - menor.0).ceil() as i32, (mayor.1 - menor.1).ceil() as i32);
                (s.camino.len() > 2).then(|| zona(caja)).flatten().map(|z| {
                    let mut r = marcas::recortar(px, z);
                    let contorno: Vec<(f32, f32)> = s.camino.iter().map(|p| (p.0 - z.0 as f32, p.1 - z.1 as f32)).collect();
                    marcas::enmascarar(&mut r, &contorno);
                    r
                })
            }
        };
        match recorte {
            Some(px) => self.terminar(px),
            // Un clic sin arrastrar: se sigue eligiendo.
            None => {
                let mut s = s;
                s.desde = None;
                s.camino.clear();
                self.fase = Fase::Eligiendo(s);
                Respuesta::pintar()
            }
        }
    }

    /// Después de anotar o recortar: la imagen nueva va al portapapeles, como en Windows.
    fn cambiada(&mut self) {
        if let Some(d) = &mut self.doc {
            d.recomponer();
            if !self.discreto {
                shell::copiar_imagen(&d.vista.px, self.hwnd);
            }
        }
    }

    fn copiar(&mut self) {
        if let Some(d) = &self.doc {
            shell::copiar_imagen(&d.vista.px, self.hwnd);
            self.avisar("Copiada en el portapapeles");
        }
    }

    fn pedir_guardar(&mut self) -> Respuesta {
        let Some(d) = &self.doc else { return Respuesta::nada() };
        let nombre = d.archivo.as_ref().and_then(|a| a.file_name()).map_or_else(|| format!("{}.png", nombre_nuevo()), |n| n.to_string_lossy().into_owned());
        let dir = d.archivo.as_ref().and_then(|a| a.parent().map(Path::to_path_buf)).unwrap_or_else(carpeta_de_capturas);
        let salida = self.elegido.clone();
        Respuesta::luego(move |v| {
            if let Some(ruta) = shell::guardar_como(v, Some(&dir), &nombre, &[("PNG", "*.png"), ("JPEG", "*.jpg"), ("BMP", "*.bmp"), ("GIF", "*.gif")]) {
                *salida.borrow_mut() = Some(Elegido::Guardar(ruta));
            }
        })
    }

    fn pedir_abrir(&mut self) -> Respuesta {
        let salida = self.elegido.clone();
        Respuesta::luego(move |v| {
            if let Some(ruta) = shell::elegir_archivos(v, &[("Imágenes", "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp")], false).into_iter().next() {
                *salida.borrow_mut() = Some(Elegido::Abrir(ruta));
            }
        })
    }

    fn abrir(&mut self, ruta: &Path) {
        match imagenes::cargar(ruta, 16384) {
            Ok(mut f) => {
                self.doc = Some(Documento::nuevo(f.cuadros.swap_remove(0).0, Some(ruta.to_path_buf())));
                self.fase = Fase::Editando;
                self.herramienta = Herramienta::Nada;
            }
            Err(_) => self.avisar("No se pudo abrir esa imagen"),
        }
    }

    fn al_volver(&mut self) -> Respuesta {
        let elegido = self.elegido.borrow_mut().take();
        match elegido {
            Some(Elegido::Abrir(r)) => self.abrir(&r),
            Some(Elegido::Guardar(r)) => {
                if let Some(d) = &mut self.doc {
                    if imagenes::guardar(&d.vista.px, &r).is_ok() {
                        d.archivo = Some(r);
                        self.avisar("Guardada");
                    } else {
                        self.avisar("No se pudo guardar ahí");
                    }
                }
            }
            None => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn menu_en(&self, z: Z, elementos: Vec<Elemento>) -> Menu {
        // En el tema oscuro ya cambian los colores de todo lo que se dibuja, menús incluidos.
        let r = self.zonas.rect(z).unwrap_or_default();
        Menu::de_barra(r.x, r.abajo() + 4.0, elementos).con_ancho(200.0)
    }

    fn accion_del_menu(&mut self, id: u32) -> Respuesta {
        self.menu = None;
        match id {
            1..=4 => {
                self.modo = Modo::TODOS[id as usize - 1];
                self.guardar_ajustes();
            }
            10..=13 => {
                self.retraso = RETRASOS[id as usize - 10];
                self.guardar_ajustes();
            }
            20 => return self.pedir_abrir(),
            21 => {
                self.guardar_solo = !self.guardar_solo;
                self.guardar_ajustes();
            }
            22 => {
                let d = carpeta_de_capturas();
                let _ = std::fs::create_dir_all(&d);
                let hwnd = self.hwnd;
                return Respuesta::luego(move |_| shell::abrir(hwnd, &d));
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    fn pulsar_boton(&mut self, z: Z) -> Respuesta {
        match z {
            Z::Nuevo => return self.capturar(),
            Z::ElegirModo => {
                let elementos = Modo::TODOS.iter().enumerate().map(|(i, &m)| Elemento::item(i as u32 + 1, m.nombre()).con_icono(m.glifo()).marca(self.modo == m)).collect();
                self.menu = Some(self.menu_en(z, elementos));
            }
            Z::ElegirRetraso => {
                let elementos = RETRASOS
                    .iter()
                    .enumerate()
                    .map(|(i, &s)| {
                        let texto = if s == 0 { "Sin retraso".to_string() } else { format!("Retraso de {s} segundos") };
                        Elemento::item(10 + i as u32, texto).opcion(self.retraso == s)
                    })
                    .collect();
                self.menu = Some(self.menu_en(z, elementos));
            }
            Z::Mas => {
                let elementos = vec![
                    Elemento::item(20, "Abrir archivo").con_icono('\u{E8E5}').atajo("Ctrl+O"),
                    Elemento::item(22, "Abrir la carpeta de capturas").con_icono('\u{E8B7}'),
                    Elemento::Separador,
                    Elemento::item(21, "Guardar capturas automáticamente").marca(self.guardar_solo),
                ];
                self.menu = Some(self.menu_en(z, elementos));
            }
            Z::Herramienta(h) => {
                self.marco = None;
                self.trazo = None;
                // Volver a pulsar la elegida abre o cierra sus opciones.
                if self.herramienta == h {
                    match h {
                        Herramienta::Boli | Herramienta::Resaltador | Herramienta::Formas => self.paleta = !self.paleta,
                        _ => self.herramienta = Herramienta::Nada,
                    }
                } else {
                    self.herramienta = h;
                    self.paleta = h == Herramienta::Formas;
                }
            }
            Z::Deshacer => {
                if self.doc.as_mut().is_some_and(Documento::deshacer) {
                    self.cambiada();
                }
            }
            Z::Rehacer => {
                if self.doc.as_mut().is_some_and(Documento::rehacer) {
                    self.cambiada();
                }
            }
            Z::Copiar => self.copiar(),
            Z::Guardar => return self.pedir_guardar(),
            Z::Color(i) => match self.herramienta {
                Herramienta::Boli => self.boli.0 = i,
                Herramienta::Resaltador => self.resaltador.0 = i,
                Herramienta::Formas => self.formas.0 = i,
                _ => {}
            },
            Z::Forma(f) => self.forma = f,
            Z::AplicarRecorte => self.aplicar_recorte(),
            Z::CancelarRecorte => self.marco = None,
            Z::Capa(m) => {
                self.modo = m;
                self.guardar_ajustes();
                if m == Modo::Completa {
                    return self.recortar_seleccion();
                }
                if let Fase::Eligiendo(s) = &mut self.fase {
                    s.desde = None;
                    s.camino.clear();
                }
            }
            Z::Cerrar => return self.cancelar_seleccion(),
            Z::Grosor | Z::Imagen | Z::Fondo => {}
        }
        Respuesta::pintar()
    }

    /// El deslizador de grosor de la herramienta elegida.
    fn poner_grosor(&mut self, x: f32) {
        let Some(r) = self.zonas.rect(Z::Grosor) else { return };
        let (menor, mayor) = dibujo::limites(self.herramienta);
        let grosor = (menor + kit::controles::valor_en(r, x) * (mayor - menor)).round();
        match self.herramienta {
            Herramienta::Boli => self.boli.1 = grosor,
            Herramienta::Resaltador => self.resaltador.1 = grosor,
            Herramienta::Formas => self.formas.1 = grosor,
            _ => {}
        }
    }

    fn aplicar_recorte(&mut self) {
        let (Some((a, b)), Some(d)) = (self.marco.take(), &mut self.doc) else { return };
        let x = a.0.min(b.0).max(0.0).round() as u32;
        let y = a.1.min(b.1).max(0.0).round() as u32;
        let (w, h) = ((a.0 - b.0).abs().round() as u32, (a.1 - b.1).abs().round() as u32);
        if w < 2 || h < 2 {
            return;
        }
        d.anotar();
        d.recorte = Some((x, y, w.min(d.base.ancho - x), h.min(d.base.alto - y)));
        self.herramienta = Herramienta::Nada;
        self.cambiada();
    }

    /// Un punto de la ventana, en píxeles de la captura sin recortar.
    fn en_imagen(&self, x: f32, y: f32) -> (f32, f32) {
        let Some(d) = &self.doc else { return (0.0, 0.0) };
        let k = d.vista.px.ancho as f32 / self.destino.w.max(1.0);
        let o = d.origen();
        let (x, y) = (x.clamp(self.destino.x, self.destino.derecha()), y.clamp(self.destino.y, self.destino.abajo()));
        ((x - self.destino.x) * k + o.0, (y - self.destino.y) * k + o.1)
    }

    /// Cuántos píxeles de la captura mide un DIP en pantalla.
    pub fn px_por_dip(&self) -> f32 {
        self.doc.as_ref().map_or(1.0, |d| d.vista.px.ancho as f32 / self.destino.w.max(1.0))
    }

    fn empezar_en_imagen(&mut self, x: f32, y: f32) {
        let p = self.en_imagen(x, y);
        let k = self.px_por_dip();
        let tipo = match self.herramienta {
            Herramienta::Boli => Some((Tipo::Boli, self.boli)),
            Herramienta::Resaltador => Some((Tipo::Resaltador, self.resaltador)),
            Herramienta::Formas => Some((Tipo::Forma(self.forma), self.formas)),
            _ => None,
        };
        if let Some((tipo, (color, grosor))) = tipo {
            // El grosor es el que se ve en pantalla.
            self.trazo = Some(Marca { tipo, color: COLORES[color], grosor: grosor * k.max(1.0), puntos: vec![p] });
        } else if self.herramienta == Herramienta::Recorte {
            self.marco = Some((p, p));
        } else if self.herramienta == Herramienta::Borrador {
            self.borrar(p);
        }
        self.arrastrando = true;
    }

    fn seguir_en_imagen(&mut self, x: f32, y: f32) {
        let p = self.en_imagen(x, y);
        if let Some(t) = &mut self.trazo {
            match t.tipo {
                Tipo::Forma(_) => {
                    t.puntos.truncate(1);
                    t.puntos.push(p);
                }
                _ => {
                    if t.puntos.last().is_none_or(|&u| (u.0 - p.0).hypot(u.1 - p.1) >= 1.0) {
                        t.puntos.push(p);
                    }
                }
            }
        } else if let Some(m) = &mut self.marco {
            m.1 = p;
        } else if self.herramienta == Herramienta::Borrador {
            self.borrar(p);
        }
    }

    fn borrar(&mut self, p: (f32, f32)) {
        let radio = 6.0 * self.px_por_dip();
        let Some(d) = &mut self.doc else { return };
        if let Some(i) = d.marcas.iter().rposition(|m| m.tocada(p.0, p.1, radio)) {
            d.anotar();
            d.marcas.remove(i);
            self.cambiada();
        }
    }

    fn soltar_en_imagen(&mut self) {
        self.arrastrando = false;
        if let (Some(t), Some(d)) = (self.trazo.take(), &mut self.doc) {
            // Una forma sin arrastrar no es nada.
            if matches!(t.tipo, Tipo::Forma(_)) && t.puntos.len() < 2 {
                return;
            }
            d.anotar();
            d.marcas.push(t);
            self.cambiada();
        }
    }

    /// Un punto de la ventana, en píxeles de la pantalla congelada.
    fn en_pantalla(&self, x: f32, y: f32) -> (i32, i32) {
        ((x * self.escala).round() as i32, (y * self.escala).round() as i32)
    }

    fn capa(&mut self, e: Evento) -> Respuesta {
        let libre = self.modo == Modo::Libre;
        match e {
            Evento::Mover { x, y } => {
                self.zonas.mover(x, y);
                let p = self.en_pantalla(x, y);
                if let Fase::Eligiendo(s) = &mut self.fase {
                    s.hasta = p;
                    if libre && s.desde.is_some() {
                        s.camino.push((p.0 as f32, p.1 as f32));
                    }
                }
            }
            Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => {
                if let Some(z) = self.zonas.en(x, y) {
                    return self.pulsar_boton(z);
                }
                let p = self.en_pantalla(x, y);
                if let Fase::Eligiendo(s) = &mut self.fase {
                    s.desde = Some(p);
                    s.hasta = p;
                    s.camino = vec![(p.0 as f32, p.1 as f32)];
                }
            }
            Evento::Soltar { x, y } => {
                let p = self.en_pantalla(x, y);
                let listo = if let Fase::Eligiendo(s) = &mut self.fase {
                    s.hasta = p;
                    s.desde.is_some()
                } else {
                    false
                };
                if listo {
                    return self.recortar_seleccion();
                }
            }
            Evento::Tecla { vk: 0x1B, .. } | Evento::Derecho { .. } => return self.cancelar_seleccion(),
            _ => {}
        }
        Respuesta::pintar()
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Respuesta {
        match vk {
            0x4E if ctrl => return self.capturar(),
            0x4F if ctrl => return self.pedir_abrir(),
            0x53 if ctrl => return self.pedir_guardar(),
            0x43 if ctrl => self.copiar(),
            0x5A if ctrl && !mayus => {
                if self.doc.as_mut().is_some_and(Documento::deshacer) {
                    self.cambiada();
                }
            }
            0x59 | 0x5A if ctrl => {
                if self.doc.as_mut().is_some_and(Documento::rehacer) {
                    self.cambiada();
                }
            }
            0x0D if self.marco.is_some() => self.aplicar_recorte(),
            0x1B => {
                self.marco = None;
                self.paleta = false;
                self.herramienta = Herramienta::Nada;
            }
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }
}

impl App for Recortes {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.escala = v.escala;
        self.dibujar(l, v);
    }

    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta {
        self.escala = v.escala;
        if let Some(m) = &mut self.menu {
            match e {
                Evento::Mover { x, y } => return Respuesta::si(m.mover(x, y)),
                Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => {
                    return match m.clic(x, y) {
                        Clic::Elegido(id) => self.accion_del_menu(id),
                        Clic::Dentro => Respuesta::pintar(),
                        Clic::Fuera => {
                            self.menu = None;
                            Respuesta::pintar()
                        }
                    };
                }
                Evento::Tecla { vk, .. } => {
                    if vk == 0x1B {
                        self.menu = None;
                    } else if let Some(id) = m.tecla(vk) {
                        return self.accion_del_menu(id);
                    }
                    return Respuesta::pintar();
                }
                Evento::Soltar { .. } => return Respuesta::nada(),
                _ => {}
            }
        }
        if matches!(e, Evento::Temporizador) {
            if std::mem::take(&mut self.al_arrancar) {
                return self.capturar();
            }
            if let Fase::Esperando(t) = self.fase
                && Instant::now() >= t
            {
                return self.tomar();
            }
            if self.aviso.as_ref().is_some_and(|a| a.1.elapsed() > Duration::from_secs(4)) {
                self.aviso = None;
                return Respuesta::pintar();
            }
            return Respuesta::nada();
        }
        if matches!(self.fase, Fase::Eligiendo(_)) {
            return self.capa(e);
        }
        match e {
            Evento::Mover { x, y } => {
                let cambio = self.zonas.mover(x, y);
                if self.moviendo_grosor {
                    self.poner_grosor(x);
                    return Respuesta::pintar();
                }
                if self.arrastrando {
                    self.seguir_en_imagen(x, y);
                    return Respuesta::pintar();
                }
                Respuesta::si(cambio)
            }
            Evento::Salio => {
                self.zonas.sobre = None;
                Respuesta::pintar()
            }
            Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => {
                let z = self.zonas.en(x, y);
                if self.paleta && !matches!(z, Some(Z::Color(_) | Z::Grosor | Z::Forma(_) | Z::Fondo | Z::Herramienta(_))) {
                    self.paleta = false;
                }
                match z {
                    Some(Z::Grosor) => {
                        self.moviendo_grosor = true;
                        self.poner_grosor(x);
                        Respuesta::pintar()
                    }
                    Some(Z::Imagen) => {
                        self.empezar_en_imagen(x, y);
                        Respuesta::pintar()
                    }
                    Some(z) => self.pulsar_boton(z),
                    None => Respuesta::pintar(),
                }
            }
            Evento::Soltar { .. } => {
                self.moviendo_grosor = false;
                if self.arrastrando {
                    self.soltar_en_imagen();
                }
                Respuesta::pintar()
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus),
            Evento::Activada(activa) => {
                self.activa = activa;
                if activa {
                    self.aplicar_tema();
                }
                Respuesta::pintar()
            }
            Evento::Desactivada => {
                self.menu = None;
                Respuesta::pintar()
            }
            Evento::Refrescar => self.al_volver(),
            _ => Respuesta::nada(),
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        !matches!(self.fase, Fase::Eligiendo(_)) && y < dibujo::BARRAS && self.menu.is_none() && self.zonas.en(x, y).is_none()
    }

    fn intervalo(&self) -> u32 {
        if self.al_arrancar || matches!(self.fase, Fase::Esperando(_)) {
            40
        } else if self.aviso.is_some() {
            1000
        } else {
            0
        }
    }

    fn cursor(&self, x: f32, y: f32) -> Cursor {
        match self.fase {
            Fase::Eligiendo(_) if self.zonas.en(x, y).is_none() => Cursor::Cruz,
            _ if matches!(self.zonas.en(x, y), Some(Z::Imagen)) && self.herramienta != Herramienta::Nada => Cursor::Cruz,
            _ => Cursor::Flecha,
        }
    }

    fn soltar_archivos(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        if let Some(r) = rutas.first() {
            self.abrir(r);
        }
        Respuesta::pintar()
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let argumentos: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let capturar = argumentos.iter().any(|a| a == "--nuevo" || a == "/clip");
    let imagen = argumentos.iter().find(|a| !a.to_string_lossy().starts_with("--") && *a != "/clip").map(PathBuf::from);
    ventana::minimo(680.0, 420.0);
    let op = Opciones { titulo: "Recortes", ancho: 760.0, alto: 520.0, alto_titulo: dibujo::BARRAS, icono: ventana::icono_propio(), ..Default::default() };
    ventana::ejecutar(op, move |v| {
        let mut r = Recortes::nuevo_en(v);
        if let Some(ruta) = &imagen {
            r.abrir(ruta);
        }
        r.al_arrancar = capturar;
        Box::new(r)
    })
}
