//! Paint: lápiz, pinceles y formas, selección, texto, capas y deshacer, como el de Windows 11.
//! `paint.exe [imagen]`
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod archivo;
mod colores;
mod dialogos;
mod dibujo;
mod documento;
mod formas;
mod mapa;
mod mascara;
mod menus;
mod panel;
mod pinceles;
mod seleccion;
mod texto;
mod trazos;
mod vista;

use documento::Documento;
use formas::Forma;
use kit::controles::{Zonas, valor_en};
use kit::imagenes::EnPantalla;
use kit::menu::{Clic, Menu};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Evento, Lienzo, Rect, Respuesta, Ventana, tema};
use mapa::{BLANCO, Mapa};
use pinceles::Pincel;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

/// El tamaño de una imagen nueva, como en Paint.
pub const NUEVA: (i32, i32) = (1152, 648);
pub const ZOOMS: [f32; 11] = [0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herramienta {
    Rectangular,
    Libre,
    Lapiz,
    Relleno,
    Texto,
    Borrador,
    Selector,
    Lupa,
    Pincel,
    Forma,
}

impl Herramienta {
    pub fn selecciona(self) -> bool {
        matches!(self, Herramienta::Rectangular | Herramienta::Libre)
    }

    /// Cuál de los grosores usa.
    pub fn grosor(self) -> usize {
        match self {
            Herramienta::Pincel => 1,
            Herramienta::Borrador => 2,
            Herramienta::Forma => 3,
            _ => 0,
        }
    }
}

/// Lo que se puede pulsar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    MenuArchivo,
    MenuEditar,
    MenuVer,
    Guardar,
    Deshacer,
    Rehacer,
    Usar(Herramienta),
    MenuSeleccion,
    Recortar,
    Tamano,
    MenuGirar,
    Voltear,
    MenuPinceles,
    Figura(Forma),
    MenuFiguras,
    MenuContorno,
    MenuRelleno,
    Color1,
    Color2,
    Paleta(usize),
    Propio(usize),
    EditarColores,
    Capas,
    Grosor,
    Opacidad,
    Lienzo,
    /// Las asas para cambiar el tamaño del lienzo: derecha, abajo y esquina.
    Asa(u8),
    BarraV,
    BarraH,
    AgregarCapa,
    Capa(usize),
    VerCapa(usize),
    DuplicarCapa,
    CombinarCapa,
    SubirCapa,
    BajarCapa,
    EliminarCapa,
    MenuZoom,
    Menos,
    Mas,
    BarraZoom,
    Ajustar,
    MenuFamilia,
    MenuTamano,
    Negrita,
    Cursiva,
    Subrayado,
    Tachado,
    FondoTexto,
    // Cuadros de diálogo.
    Aceptar,
    Cancelar,
    Campo(usize),
    Unidad(bool),
    Proporcion,
    Matiz,
    Saturacion,
    Fondo,
}

/// Lo que se está haciendo con el ratón apretado.
pub enum Accion {
    Nada,
    Trazo(Box<trazos::Trazo>),
    /// Marcando una selección desde un punto (la libre guarda el camino).
    Marcando { desde: (f32, f32), camino: Vec<(f32, f32)> },
    /// Moviendo la selección, agarrada a esta distancia de su esquina.
    Moviendo { agarre: (f32, f32) },
    /// Estirando la selección desde una esquina (0 a 3); la opuesta queda quieta.
    Estirando { fija: (f32, f32) },
    /// Ajustando la forma que todavía no se asentó.
    Forma,
    /// Cambiando el tamaño del lienzo.
    Lienzo { asa: u8, tamano: (i32, i32) },
    Control(Z),
    Barra { vertical: bool, agarre: f32 },
    MoviendoTexto { agarre: (f32, f32) },
    CreandoTexto { desde: (f32, f32) },
}

pub struct Paint {
    pub hwnd: HWND,
    pub zonas: Zonas<Z>,
    pub menu: Option<Menu>,
    pub doc: Documento,
    pub archivo: Option<PathBuf>,
    pub herramienta: Herramienta,
    /// La que se usaba antes del selector de color.
    pub anterior: Herramienta,
    pub pincel: Pincel,
    pub figura: Forma,
    /// En píxeles: lápiz, pincel, borrador y formas.
    pub grosores: [f32; 4],
    pub opacidad: f32,
    pub color1: u32,
    pub color2: u32,
    /// La paleta cambia el color 2 en vez del 1.
    pub segundo: bool,
    pub propios: Vec<u32>,
    pub contorno: bool,
    pub relleno: bool,
    /// El color 2 de una selección no tapa lo de abajo.
    pub transparente: bool,
    pub zoom: f32,
    pub desp: (f32, f32),
    pub reglas: bool,
    pub cuadricula: bool,
    pub barra_estado: bool,
    pub capas_abiertas: bool,
    pub accion: Accion,
    pub forma_viva: Option<trazos::FormaViva>,
    pub seleccion: Option<seleccion::Seleccion>,
    pub cuadro: Option<seleccion::Cuadro>,
    pub fuente: texto::Fuente,
    /// El texto tapa lo de abajo con el color 2.
    pub fondo_texto: bool,
    pub dialogo: Option<dialogos::Dialogo>,
    /// Donde se ve el lienzo.
    pub area: Rect,
    /// El puntero sobre la imagen, para la barra de estado.
    pub raton: Option<(i32, i32)>,
    pub escala: f32,
    pub activa: bool,
    pub completa: bool,
    pub oscuro: bool,
    /// Las vistas chicas de las capas; se rehacen cuando cambian.
    pub miniaturas: Vec<EnPantalla>,
    pub elegido: Rc<RefCell<Option<archivo::Elegido>>>,
    pub semilla: u32,
}

fn carpeta() -> PathBuf {
    std::env::var_os("SUITE_DATOS")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("SuiteRust")))
        .unwrap_or_else(std::env::temp_dir)
        .join("Paint")
}

impl Paint {
    fn nuevo_en(hwnd: HWND) -> Paint {
        let mut p = Paint {
            hwnd,
            zonas: Zonas::default(),
            menu: None,
            doc: Documento::nuevo(Mapa::nuevo(NUEVA.0, NUEVA.1, BLANCO)),
            archivo: None,
            herramienta: Herramienta::Pincel,
            anterior: Herramienta::Pincel,
            pincel: Pincel::Redondo,
            figura: Forma::Rectangulo,
            grosores: [1.0, 8.0, 24.0, 3.0],
            opacidad: 1.0,
            color1: 0x000000,
            color2: 0xFFFFFF,
            segundo: false,
            propios: Vec::new(),
            contorno: true,
            relleno: false,
            transparente: false,
            zoom: 1.0,
            desp: (0.0, 0.0),
            reglas: false,
            cuadricula: false,
            barra_estado: true,
            capas_abiertas: false,
            accion: Accion::Nada,
            forma_viva: None,
            seleccion: None,
            cuadro: None,
            fuente: texto::Fuente::default(),
            fondo_texto: false,
            dialogo: None,
            area: Rect::default(),
            raton: None,
            escala: 1.0,
            activa: true,
            completa: false,
            oscuro: false,
            miniaturas: Vec::new(),
            elegido: Rc::default(),
            semilla: 1,
        };
        p.leer_ajustes();
        p.aplicar_tema();
        p.poner_titulo();
        p
    }

    fn leer_ajustes(&mut self) {
        let Ok(s) = std::fs::read_to_string(carpeta().join("ajustes.txt")) else { return };
        for linea in s.lines() {
            let Some((clave, valor)) = linea.split_once('=') else { continue };
            match clave {
                "reglas" => self.reglas = valor == "1",
                "cuadricula" => self.cuadricula = valor == "1",
                "estado" => self.barra_estado = valor == "1",
                "propios" => self.propios = valor.split(',').filter_map(colores::de_hex).take(10).collect(),
                _ => {}
            }
        }
    }

    pub fn guardar_ajustes(&self) {
        let d = carpeta();
        let _ = std::fs::create_dir_all(&d);
        let propios: Vec<String> = self.propios.iter().map(|c| format!("{c:06X}")).collect();
        let _ = std::fs::write(
            d.join("ajustes.txt"),
            format!("reglas={}\ncuadricula={}\nestado={}\npropios={}\n", u8::from(self.reglas), u8::from(self.cuadricula), u8::from(self.barra_estado), propios.join(",")),
        );
    }

    fn aplicar_tema(&mut self) {
        self.oscuro = ventana::sistema_usa_oscuro();
        tema::poner_oscuro(self.oscuro);
        ventana::modo_oscuro(self.hwnd, self.oscuro);
    }

    /// El grosor de la herramienta elegida.
    pub fn grosor(&self) -> f32 {
        self.grosores[self.herramienta.grosor()]
    }

    /// Cambia de herramienta, asentando lo que estaba suelto.
    pub fn usar(&mut self, h: Herramienta) {
        self.asentar();
        if h == Herramienta::Selector && self.herramienta != h {
            self.anterior = self.herramienta;
        }
        self.herramienta = h;
    }

    /// Deja fija en la imagen la forma, la selección o el texto que estaba suelto.
    pub fn asentar(&mut self) {
        self.asentar_forma();
        self.asentar_texto();
        self.asentar_seleccion();
    }

    pub fn deshacer(&mut self) {
        // Con algo suelto, primero se descarta eso.
        if self.forma_viva.is_some() {
            self.descartar_forma();
            return;
        }
        self.asentar();
        if self.doc.deshacer() {
            self.miniaturas.clear();
        }
    }

    pub fn rehacer(&mut self) {
        self.asentar();
        if self.doc.rehacer() {
            self.miniaturas.clear();
        }
    }

    // ---------- coordenadas ----------

    /// DIP que mide un píxel de la imagen.
    pub fn k(&self) -> f32 {
        self.zoom / self.escala
    }

    pub fn a_imagen(&self, x: f32, y: f32) -> (f32, f32) {
        let (ox, oy) = self.origen();
        ((x - ox) / self.k(), (y - oy) / self.k())
    }

    pub fn a_pantalla(&self, p: (f32, f32)) -> (f32, f32) {
        let (ox, oy) = self.origen();
        (ox + p.0 * self.k(), oy + p.1 * self.k())
    }

    /// Cambia el zoom dejando quieto el punto de la ventana que está en (x, y).
    pub fn poner_zoom(&mut self, zoom: f32, x: f32, y: f32) {
        let antes = self.a_imagen(x, y);
        self.zoom = zoom.clamp(ZOOMS[0], ZOOMS[ZOOMS.len() - 1]);
        let despues = self.a_pantalla(antes);
        self.desp.0 += despues.0 - x;
        self.desp.1 += despues.1 - y;
        self.limitar_desplazamiento();
    }

    /// El siguiente nivel de zoom hacia arriba o hacia abajo.
    pub fn paso_de_zoom(&mut self, acercar: bool, x: f32, y: f32) {
        let z = if acercar { ZOOMS.iter().copied().find(|&z| z > self.zoom * 1.01) } else { ZOOMS.iter().rev().copied().find(|&z| z < self.zoom * 0.99) };
        if let Some(z) = z {
            self.poner_zoom(z, x, y);
        }
    }

    pub fn zoom_al_centro(&mut self, acercar: bool) {
        let a = self.area;
        self.paso_de_zoom(acercar, a.x + a.w / 2.0, a.y + a.h / 2.0);
    }

    /// Que la imagen entera entre en la ventana.
    pub fn ajustar_a_ventana(&mut self) {
        let (w, h) = (self.doc.ancho() as f32 / self.escala, self.doc.alto() as f32 / self.escala);
        let z = ((self.area.w - vista::IZQUIERDA - vista::MARGEN) / w).min((self.area.h - 2.0 * vista::MARGEN) / h);
        self.zoom = z.clamp(ZOOMS[0], 1.0);
        self.desp = (0.0, 0.0);
    }

    pub fn limitar_desplazamiento(&mut self) {
        let extra = self.sobrante();
        let (w, h) = (self.doc.ancho() as f32 * self.k() + extra.0, self.doc.alto() as f32 * self.k() + extra.1);
        self.desp.0 = self.desp.0.clamp(0.0, (w - self.area.w).max(0.0));
        self.desp.1 = self.desp.1.clamp(0.0, (h - self.area.h).max(0.0));
    }

    // ---------- ratón ----------

    fn pulsar(&mut self, x: f32, y: f32, doble: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Z::Lienzo) => self.pulsar_lienzo(x, y, false, doble),
            Some(Z::Asa(asa)) => {
                self.asentar();
                self.accion = Accion::Lienzo { asa, tamano: (self.doc.ancho(), self.doc.alto()) };
                Respuesta::pintar()
            }
            Some(z @ (Z::Grosor | Z::Opacidad | Z::BarraZoom)) => {
                self.accion = Accion::Control(z);
                self.mover_control(z, x, y);
                Respuesta::pintar()
            }
            Some(z @ (Z::BarraV | Z::BarraH)) => {
                self.empezar_barra(z == Z::BarraV, x, y);
                Respuesta::pintar()
            }
            Some(z) => self.activar(z),
            None => Respuesta::pintar(),
        }
    }

    fn mover(&mut self, x: f32, y: f32) -> Respuesta {
        let cambio = self.zonas.mover(x, y);
        let antes = self.raton;
        let p = self.a_imagen(x, y);
        let dentro = self.area.contiene(x, y) && self.doc.entera().contiene(p.0.floor() as i32, p.1.floor() as i32);
        self.raton = dentro.then(|| (p.0.floor() as i32, p.1.floor() as i32));
        match self.accion {
            Accion::Nada => Respuesta::si(cambio || (antes != self.raton && self.barra_estado)),
            Accion::Control(z) => {
                self.mover_control(z, x, y);
                Respuesta::pintar()
            }
            Accion::Barra { vertical, agarre } => {
                self.mover_barra(vertical, agarre, x, y);
                Respuesta::pintar()
            }
            _ => {
                self.arrastrar_lienzo(x, y);
                Respuesta::pintar()
            }
        }
    }

    fn mover_control(&mut self, z: Z, x: f32, y: f32) {
        let Some(r) = self.zonas.rect(z) else { return };
        match z {
            // Las barras de los costados son verticales: arriba es más.
            Z::Grosor => {
                let t = 1.0 - ((y - r.y - 8.0) / (r.h - 16.0)).clamp(0.0, 1.0);
                let h = self.herramienta.grosor();
                // La mitad de abajo del recorrido es para los grosores finos.
                self.grosores[h] = (1.0 + t * t * 99.0).round();
                if self.forma_viva.is_some() {
                    self.redibujar_forma();
                }
            }
            Z::Opacidad => self.opacidad = (1.0 - ((y - r.y - 8.0) / (r.h - 16.0)).clamp(0.0, 1.0)).max(0.01),
            Z::BarraZoom => {
                let t = valor_en(r, x);
                let z = ZOOMS[0] * (ZOOMS[ZOOMS.len() - 1] / ZOOMS[0]).powf(t);
                let a = self.area;
                self.poner_zoom(z, a.x + a.w / 2.0, a.y + a.h / 2.0);
            }
            _ => {}
        }
    }

    fn soltar(&mut self) -> Respuesta {
        match std::mem::replace(&mut self.accion, Accion::Nada) {
            Accion::Nada | Accion::Control(_) | Accion::Barra { .. } => {}
            otra => self.soltar_lienzo(otra),
        }
        Respuesta::pintar()
    }

    fn rueda(&mut self, x: f32, y: f32, pasos: f32) -> Respuesta {
        if ventana::ctrl_pulsado() {
            self.paso_de_zoom(pasos > 0.0, x, y);
        } else if ventana::mayus_pulsado() {
            self.desp.0 -= pasos * 80.0;
        } else {
            self.desp.1 -= pasos * 80.0;
        }
        self.limitar_desplazamiento();
        Respuesta::pintar()
    }

    // ---------- teclado ----------

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Respuesta {
        // Escribiendo, las flechas y el borrado son del texto.
        if self.cuadro.is_some() && self.tecla_de_texto(vk, ctrl) {
            return Respuesta::pintar();
        }
        match (vk, ctrl) {
            (0x4E, true) => return self.puede_perder(archivo::Siguiente::Nuevo),
            (0x4F, true) => return self.puede_perder(archivo::Siguiente::Abrir(None)),
            (0x53, true) if mayus => return self.guardar_como(archivo::Siguiente::Nada),
            (0x53, true) => return self.guardar(archivo::Siguiente::Nada),
            (0x7B, false) => return self.guardar_como(archivo::Siguiente::Nada),
            (0x5A, true) if mayus => self.rehacer(),
            (0x5A, true) => self.deshacer(),
            (0x59, true) => self.rehacer(),
            (0x41, true) => self.seleccionar_todo(),
            (0x43, true) => self.copiar(),
            (0x58, true) => self.cortar(),
            (0x56, true) => self.pegar(),
            (0x2E, false) => self.eliminar_seleccion(),
            (0x49, true) if mayus => self.invertir_seleccion(),
            (0x58, false) if mayus => self.invertir_seleccion(),
            (0x52, true) => {
                self.reglas = !self.reglas;
                self.guardar_ajustes();
            }
            (0x47, true) => {
                self.cuadricula = !self.cuadricula;
                self.guardar_ajustes();
            }
            (0x45, true) => self.abrir_propiedades(),
            (0x57, true) => self.abrir_tamano(),
            // Re Pág, Av Pág y el 0.
            (0x21, true) => self.zoom_al_centro(true),
            (0x22, true) => self.zoom_al_centro(false),
            (0x30, true) => {
                let a = self.area;
                self.poner_zoom(1.0, a.x + a.w / 2.0, a.y + a.h / 2.0);
            }
            (0x6B | 0xBB, true) => self.cambiar_grosor(1.0),
            (0x6D | 0xBD, true) => self.cambiar_grosor(-1.0),
            (0x7A, false) => return self.pantalla_completa(!self.completa),
            (0x0D, false) if self.forma_viva.is_some() || self.seleccion.is_some() => self.asentar(),
            (0x1B, false) => {
                if self.completa {
                    return self.pantalla_completa(false);
                }
                if self.forma_viva.is_some() {
                    self.descartar_forma();
                } else if self.cuadro.is_some() {
                    self.descartar_texto();
                } else {
                    self.asentar();
                }
            }
            (0x25..=0x28, false) if self.seleccion.is_some() => {
                let paso = if mayus { 10 } else { 1 };
                let (dx, dy) = match vk {
                    0x25 => (-paso, 0),
                    0x26 => (0, -paso),
                    0x27 => (paso, 0),
                    _ => (0, paso),
                };
                self.correr_seleccion(dx, dy);
            }
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    pub fn cambiar_grosor(&mut self, d: f32) {
        let h = self.herramienta.grosor();
        self.grosores[h] = (self.grosores[h] + d).clamp(1.0, 100.0);
        if self.forma_viva.is_some() {
            self.redibujar_forma();
        }
    }

    pub fn pantalla_completa(&mut self, si: bool) -> Respuesta {
        self.completa = si;
        Respuesta::luego(move |v| ventana::pantalla_completa(v, si))
    }
}

impl App for Paint {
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
                Evento::Soltar { .. } | Evento::PulsarDerecho { .. } | Evento::Derecho { .. } | Evento::Caracter(_) => return Respuesta::nada(),
                _ => {}
            }
        }
        if self.dialogo.is_some() {
            return self.evento_de_dialogo(e);
        }
        match e {
            Evento::Mover { x, y } => self.mover(x, y),
            Evento::Salio => {
                self.zonas.sobre = None;
                self.raton = None;
                Respuesta::pintar()
            }
            Evento::Pulsar { x, y } => self.pulsar(x, y, false),
            Evento::DobleClic { x, y } => self.pulsar(x, y, true),
            Evento::Soltar { .. } => self.soltar(),
            // El botón derecho dibuja con el color 2.
            Evento::PulsarDerecho { x, y } => match self.zonas.en(x, y) {
                Some(Z::Lienzo) => self.pulsar_lienzo(x, y, true, false),
                Some(Z::Paleta(i)) => {
                    self.color2 = colores::PALETA[i];
                    Respuesta::pintar()
                }
                Some(Z::Propio(i)) => {
                    self.color2 = self.propios.get(i).copied().unwrap_or(self.color2);
                    Respuesta::pintar()
                }
                _ => Respuesta::nada(),
            },
            Evento::Derecho { .. } => self.soltar(),
            Evento::Rueda { x, y, pasos } => self.rueda(x, y, pasos),
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus),
            Evento::Caracter(c) => {
                if self.cuadro.is_some() {
                    self.escribir(c);
                    Respuesta::pintar()
                } else {
                    Respuesta::nada()
                }
            }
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
        y < dibujo::ARRIBA && !self.completa && self.menu.is_none() && self.dialogo.is_none() && self.zonas.en(x, y).is_none()
    }

    fn intervalo(&self) -> u32 {
        0
    }

    fn cursor(&self, x: f32, y: f32) -> Cursor {
        if self.menu.is_some() || self.dialogo.is_some() {
            return Cursor::Flecha;
        }
        match self.zonas.en(x, y) {
            Some(Z::Lienzo) if self.herramienta == Herramienta::Texto => Cursor::Texto,
            Some(Z::Lienzo) => Cursor::Cruz,
            Some(Z::Asa(0)) => Cursor::Ancho,
            _ => Cursor::Flecha,
        }
    }

    fn soltar_archivos(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        match rutas.into_iter().next() {
            Some(r) => self.puede_perder(archivo::Siguiente::Abrir(Some(r))),
            None => Respuesta::nada(),
        }
    }

    fn al_cerrar(&mut self) -> Option<Respuesta> {
        self.asentar();
        self.doc.modificado().then(|| self.puede_perder(archivo::Siguiente::Cerrar))
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let imagen = std::env::args_os().skip(1).find(|a| !a.to_string_lossy().starts_with("--")).map(PathBuf::from);
    ventana::minimo(760.0, 520.0);
    let op = Opciones { titulo: "Sin título - Paint", ancho: 1100.0, alto: 740.0, alto_titulo: dibujo::ARRIBA, icono: ventana::icono_propio(), ..Default::default() };
    ventana::ejecutar(op, move |v| {
        let mut p = Paint::nuevo_en(v);
        if let Some(ruta) = &imagen {
            p.abrir(ruta);
        }
        Box::new(p)
    })
}
