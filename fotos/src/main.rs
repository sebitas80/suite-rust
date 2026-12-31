//! Visor de fotos y videos.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod archivo;
mod dialogo;
mod editar;
mod panel;
mod procesar;
mod video;

use archivo::{Abierta, Clase};
use kit::campo::Campo;
use kit::cargador::Cargador;
use kit::controles::{Zonas, deslizador, valor_en};
use kit::imagenes::{self, Foto, Pixeles, Vista};
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Opciones};
use kit::{App, Color, Estilo, Evento, Lienzo, Rect, Respuesta, Ventana, medios, shell, tema};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

pub const FONDO: Color = Color::rgb(0x202020);
pub const PIE: Color = Color::rgb(0x272727);
pub const BOTON: Color = Color::rgb(0x2A2A2A);
pub const CAJA: Color = Color::rgb(0x343434);
pub const PALETA: tema::Paleta = tema::OSCURO;
pub const TEXTO: Color = Color::rgb(0xD6D6D6);
pub const SUAVE: Color = Color::rgb(0xC4C4C4);
pub const APAGADO: Color = Color::rgb(0x6A6A6A);
pub const LINEA: Color = Color::rgb(0x3A3A3A);

const BARRA: f32 = 48.0;
const ALTO_PIE: f32 = 32.0;
const ALTO_TIRA: f32 = 98.0;
/// Lo que ocupa el panel lateral con su margen.
pub const ANCHO_PANEL: f32 = 361.0;
const AVISO_FOTO: u32 = 1;
const AVISO_MINI: u32 = 2;
/// Cada cuánto pasa de foto la presentación.
const PASO: u128 = 5000;

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Editar,
    Girar,
    Eliminar,
    Imprimir,
    Compartir,
    Mas,
    AbrirCon,
    Tira,
    Presentacion,
    Info,
    Ajustar,
    ListaZoom,
    Alejar,
    BarraZoom,
    Acercar,
    Completa,
    Anterior,
    Siguiente,
    Miniatura(usize),
    Abrir,
    Imagen,
    Panel(panel::Z),
    Edicion(editar::Z),
    Video(video::Z),
    Dialogo(dialogo::Z),
}

#[derive(Clone, Copy, PartialEq)]
enum DeQue {
    Archivo,
    Zoom,
    Guardar,
}

/// Lo que deja una acción que abrió un cuadro de Windows.
enum Pendiente {
    Abrir(PathBuf),
    Eliminado(PathBuf),
    Recargar,
}

enum Arrastre {
    Foto { x: f32, y: f32, dx: f32, dy: f32 },
    Zoom,
}

pub struct Fotos {
    hwnd: isize,
    dispositivo: Option<ID3D11Device>,
    lista: Vec<PathBuf>,
    actual: usize,
    abiertas: HashMap<PathBuf, Rc<Abierta>>,
    cargador: Cargador<PathBuf, Option<Foto>>,
    miniaturas: Cargador<PathBuf, Option<Pixeles>>,
    minis: HashMap<PathBuf, Option<imagenes::EnPantalla>>,
    /// `None` = ajustada a la ventana.
    zoom: Option<f32>,
    desp: (f32, f32),
    arrastre: Option<Arrastre>,
    zonas: Zonas<Z>,
    pulsada: Option<Z>,
    menu: Option<(Menu, DeQue)>,
    panel: bool,
    tira: bool,
    renombrando: Option<Campo>,
    edicion: Option<Box<editar::Edicion>>,
    dialogo: Option<dialogo::Redimensionar>,
    video: Option<video::Video>,
    /// Cuándo empezó la foto actual de la presentación.
    presentacion: Option<Instant>,
    /// Cuadro de una animación y cuándo se puso.
    cuadro: (usize, Instant),
    raton: (f32, f32),
    escala: f32,
    pendiente: Rc<RefCell<Option<Pendiente>>>,
}

impl Fotos {
    fn nueva(v: HWND, dispositivo: Option<ID3D11Device>, argumento: Option<PathBuf>) -> Fotos {
        let hwnd = v.0 as isize;
        let cargador = Cargador::nuevo(hwnd, AVISO_FOTO, |r: &PathBuf| imagenes::cargar(r, 16000).ok());
        let miniaturas = Cargador::nuevo(hwnd, AVISO_MINI, |r: &PathBuf| imagenes::miniatura(r, 96, Vista::Miniatura));
        let mut f = Fotos {
            hwnd,
            dispositivo,
            lista: Vec::new(),
            actual: 0,
            abiertas: HashMap::new(),
            cargador,
            miniaturas,
            minis: HashMap::new(),
            zoom: None,
            desp: (0.0, 0.0),
            arrastre: None,
            zonas: Zonas::default(),
            pulsada: None,
            menu: None,
            panel: false,
            tira: false,
            renombrando: None,
            edicion: None,
            dialogo: None,
            video: None,
            presentacion: None,
            cuadro: (0, Instant::now()),
            raton: (-1.0, -1.0),
            escala: 1.0,
            pendiente: Rc::default(),
        };
        if let Some(r) = argumento {
            f.abrir_archivo(&r);
        }
        f
    }

    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }

    pub fn ruta(&self) -> Option<&PathBuf> {
        self.lista.get(self.actual)
    }

    fn abierta(&self) -> Option<Rc<Abierta>> {
        self.abiertas.get(self.ruta()?).cloned()
    }

    fn abrir_archivo(&mut self, ruta: &Path) {
        let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
        self.lista = archivo::de_la_carpeta(&ruta);
        self.actual = self.lista.iter().position(|r| *r == ruta).unwrap_or(0);
        self.abiertas.clear();
        self.ir(self.actual);
    }

    /// Muestra el archivo `i` y prepara sus vecinos.
    fn ir(&mut self, i: usize) {
        self.video = None;
        if self.lista.is_empty() {
            return;
        }
        self.actual = i.min(self.lista.len() - 1);
        self.zoom = None;
        self.desp = (0.0, 0.0);
        self.cuadro = (0, Instant::now());
        self.renombrando = None;
        let ruta = self.lista[self.actual].clone();
        if archivo::clase(&ruta) == Clase::Video {
            self.video = video::Video::abrir(self.hwnd, self.dispositivo.as_ref(), &ruta);
        }
        let n = self.lista.len();
        let cerca: Vec<PathBuf> = [self.actual, (self.actual + 1) % n, (self.actual + n - 1) % n]
            .iter()
            .map(|&i| self.lista[i].clone())
            .filter(|r| archivo::clase(r) == Clase::Foto)
            .collect();
        self.abiertas.retain(|r, _| cerca.contains(r));
        // La pila atiende primero lo último: la foto actual se pide al final.
        for r in cerca.iter().rev() {
            if !self.abiertas.contains_key(r) {
                self.cargador.olvidar_uno(r);
                self.cargador.pedir(r.clone());
            }
        }
    }

    fn mover_foto(&mut self, paso: isize) {
        let n = self.lista.len() as isize;
        if n > 1 {
            self.ir((self.actual as isize + paso).rem_euclid(n) as usize);
        }
    }

    // ---- Geometría ----

    fn completa(&self) -> bool {
        ventana::es_pantalla_completa(self.hwnd())
    }

    /// La zona donde va la foto.
    fn area(&self, v: &Ventana) -> Rect {
        if self.completa() {
            return Rect::new(0.0, 0.0, v.ancho, v.alto);
        }
        let ancho = if self.panel { v.ancho - ANCHO_PANEL } else { v.ancho };
        let tira = if self.tira { ALTO_TIRA } else { 0.0 };
        Rect::new(0.0, BARRA, ancho, (v.alto - BARRA - ALTO_PIE - tira).max(1.0))
    }

    /// El zoom con el que la foto entra entera (las chicas no se agrandan).
    fn ajuste(&self, area: Rect, ancho: f32, alto: f32) -> f32 {
        (area.w * self.escala / ancho.max(1.0)).min(area.h * self.escala / alto.max(1.0)).min(1.0)
    }

    fn medida(&self) -> Option<(f32, f32)> {
        self.abierta().filter(|a| !a.cuadros.is_empty()).map(|a| (a.ancho as f32, a.alto as f32))
    }

    pub fn zoom_actual(&self, v: &Ventana) -> f32 {
        let area = self.area(v);
        self.medida().map_or(1.0, |(w, h)| self.zoom.unwrap_or_else(|| self.ajuste(area, w, h)))
    }

    fn rect_foto(&self, area: Rect) -> Option<Rect> {
        let (w, h) = self.medida()?;
        let k = self.zoom.unwrap_or_else(|| self.ajuste(area, w, h)) / self.escala;
        let (ancho, alto) = (w * k, h * k);
        let (x, y) = (area.x + (area.w - ancho) / 2.0 + self.desp.0, area.y + (area.h - alto) / 2.0 + self.desp.1);
        Some(Rect::new(x.round(), y.round(), ancho.round(), alto.round()))
    }

    /// No deja arrastrar la foto más allá de sus bordes.
    fn limitar(&mut self, area: Rect) {
        let Some((w, h)) = self.medida() else { return };
        let k = self.zoom.unwrap_or_else(|| self.ajuste(area, w, h)) / self.escala;
        let (mx, my) = (((w * k - area.w) / 2.0).max(0.0), ((h * k - area.h) / 2.0).max(0.0));
        self.desp = (self.desp.0.clamp(-mx, mx), self.desp.1.clamp(-my, my));
    }

    /// Cambia el zoom dejando quieto el punto (x, y) de la foto.
    fn poner_zoom(&mut self, v: &Ventana, z: f32, x: f32, y: f32) {
        let area = self.area(v);
        let Some((w, h)) = self.medida() else { return };
        let ajuste = self.ajuste(area, w, h);
        let antes = self.zoom.unwrap_or(ajuste);
        let z = z.clamp(ajuste.min(0.1), 8.0);
        let k = z / antes;
        let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        self.desp = ((x - cx) - (x - cx - self.desp.0) * k, (y - cy) - (y - cy - self.desp.1) * k);
        self.zoom = ((z - ajuste).abs() > 0.001).then_some(z);
        self.limitar(area);
    }

    /// Posición de la barra de zoom (0 a 1, en escala logarítmica).
    fn zoom_a_barra(&self, v: &Ventana) -> f32 {
        let area = self.area(v);
        let Some((w, h)) = self.medida() else { return 0.0 };
        let min = self.ajuste(area, w, h).min(0.99);
        (self.zoom_actual(v) / min).ln().max(0.0) / (8.0 / min).ln()
    }

    fn barra_a_zoom(&mut self, v: &Ventana, t: f32) {
        let area = self.area(v);
        let Some((w, h)) = self.medida() else { return };
        let min = self.ajuste(area, w, h).min(0.99);
        let z = min * (8.0 / min).powf(t);
        self.poner_zoom(v, z, area.x + area.w / 2.0, area.y + area.h / 2.0);
    }

    // ---- Pintado ----

    fn boton(&mut self, l: &Lienzo, r: Rect, z: Z, glifo: char, habilitado: bool) {
        self.zonas.boton(l, Rect::new(r.x + 2.0, r.y + 6.0, r.w - 4.0, r.h - 12.0), z, habilitado, PALETA);
        l.icono(glifo, r, 16.0, if habilitado { TEXTO } else { APAGADO });
    }

    fn pintar_barra(&mut self, l: &Lienzo, v: &Ventana) {
        let hay = self.ruta().is_some();
        let foto = hay && self.video.is_none();
        if foto {
            let r = Rect::new(6.0, 6.0, 84.0, 36.0);
            l.redondo(r, 4.0, BOTON);
            self.zonas.boton(l, r, Z::Editar, true, PALETA);
            l.icono('\u{E91B}', Rect::new(14.0, 16.0, 16.0, 16.0), 16.0, TEXTO);
            l.texto("Editar", Rect::new(42.0, 6.0, 48.0, 36.0), Estilo::new(14.0), TEXTO);
        }
        let x0 = if foto { 100.0 } else { 8.0 };
        let botones = [(Z::Girar, '\u{E7AD}', foto), (Z::Eliminar, '\u{E74D}', hay), (Z::Imprimir, '\u{E749}', foto), (Z::Compartir, '\u{E72D}', hay), (Z::Mas, '\u{E712}', hay)];
        for (i, (z, g, activo)) in botones.into_iter().enumerate() {
            let r = Rect::new(x0 + 44.0 * i as f32, 0.0, 44.0, BARRA);
            if z == Z::Mas {
                self.zonas.boton(l, r.encoger(4.0), z, activo, PALETA);
                l.icono(g, Rect::new(r.x, r.y, 44.0, r.h), 20.0, TEXTO);
            } else {
                self.boton(l, r, z, g, activo);
            }
        }
        if let Some(r) = self.ruta() {
            let nombre = r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let ancho = (v.ancho - 680.0).max(60.0);
            l.texto(&nombre, Rect::new((v.ancho - ancho) / 2.0, 0.0, ancho, BARRA), Estilo::new(12.0).centro(), TEXTO);
            let r = Rect::new(v.ancho - 254.0, 8.0, 102.0, 32.0);
            l.redondo(r, 4.0, BOTON);
            self.zonas.boton(l, r, Z::AbrirCon, true, PALETA);
            l.texto("Abrir con", Rect::new(r.x + 12.0, r.y, 70.0, r.h), Estilo::new(14.0), TEXTO);
            l.icono('\u{E70D}', Rect::new(r.derecha() - 26.0, r.y, 16.0, r.h), 10.0, TEXTO);
        }
    }

    fn pintar_pie(&mut self, l: &Lienzo, v: &Ventana) {
        let y = v.alto - ALTO_PIE;
        l.rellenar(Rect::new(0.0, y, v.ancho, ALTO_PIE), PIE);
        let caja = |x: f32| Rect::new(x, y, 32.0, ALTO_PIE);
        // Tira de película: un marco con la franja de abajo.
        let r = caja(12.0);
        self.zonas.boton(l, r, Z::Tira, true, PALETA);
        l.contorno(Rect::new(r.x + 8.0, y + 10.0, 16.0, 12.0), 2.0, TEXTO);
        if self.tira {
            l.rellenar(Rect::new(r.x + 9.0, y + 17.0, 14.0, 4.0), TEXTO);
        }
        for x in [11.0, 15.0, 19.0] {
            l.rellenar(Rect::new(r.x + x, y + 18.0, 2.0, 2.0), if self.tira { PIE } else { TEXTO });
        }
        self.zonas.boton(l, caja(52.0), Z::Presentacion, !self.lista.is_empty(), PALETA);
        l.icono('\u{E786}', caja(52.0), 16.0, TEXTO);
        if let Some(a) = self.abierta() {
            archivo::pintar_datos(l, &a, y);
        }
        let centro = (v.ancho / 2.0).floor();
        let r = caja(centro - 24.0);
        self.zonas.boton(l, r, Z::Info, self.ruta().is_some(), PALETA);
        if self.panel {
            l.circulo(r.x + 16.0, y + 16.0, 8.0, TEXTO, None);
            l.texto("i", Rect::new(r.x, y - 1.0, 32.0, ALTO_PIE), Estilo::new(12.0).negrita().centro(), PIE);
        } else {
            l.icono('\u{E946}', r, 16.0, TEXTO);
        }
        self.pintar_zoom(l, v);
        let r = caja(v.ancho - 44.0);
        self.zonas.boton(l, r, Z::Completa, true, PALETA);
        l.icono('\u{E740}', r, 16.0, TEXTO);
        l.rellenar(Rect::new(v.ancho - 57.0, y + 8.0, 1.0, 16.0), LINEA);
    }

    /// Ajustar, lista de porcentajes y barra de zoom.
    pub fn pintar_zoom(&mut self, l: &Lienzo, v: &Ventana) {
        let y = v.alto - ALTO_PIE;
        let hay = self.medida().is_some();
        let c = if hay { TEXTO } else { APAGADO };
        let r = Rect::new(v.ancho - 413.0, y, 32.0, ALTO_PIE);
        self.zonas.boton(l, r, Z::Ajustar, hay, PALETA);
        l.icono('\u{E9A6}', r, 16.0, c);
        let r = Rect::new(v.ancho - 369.0, y + 5.0, 80.0, 22.0);
        l.redondo(r, 4.0, CAJA);
        self.zonas.boton(l, r, Z::ListaZoom, hay, PALETA);
        let porcentaje = if hay { format!("{:.0}%", self.zoom_actual(v) * 100.0) } else { String::new() };
        l.texto(&porcentaje, Rect::new(r.x + 12.0, r.y, 50.0, r.h), Estilo::new(12.0), c);
        l.icono('\u{E70D}', Rect::new(r.derecha() - 28.0, r.y, 16.0, r.h), 9.0, c);
        let r = Rect::new(v.ancho - 277.0, y, 32.0, ALTO_PIE);
        self.zonas.boton(l, r, Z::Alejar, hay, PALETA);
        l.icono('\u{E71F}', r, 16.0, c);
        let r = Rect::new(v.ancho - 227.0, y, 107.0, ALTO_PIE);
        if hay {
            self.zonas.poner(r, Z::BarraZoom);
        }
        let sobre = self.zonas.encima(Z::BarraZoom);
        deslizador(l, r, self.zoom_a_barra(v), tema::acento_en_oscuro(), Color::rgb(0x454545), Color::rgb(0x9D9D9D), sobre);
        let r = Rect::new(v.ancho - 99.0, y, 32.0, ALTO_PIE);
        self.zonas.boton(l, r, Z::Acercar, hay, PALETA);
        l.icono('\u{E8A3}', r, 16.0, c);
    }

    fn pintar_tira(&mut self, l: &Lienzo, v: &Ventana) {
        let area = self.area(v);
        let y = area.abajo() + 6.0;
        let centro = area.x + area.w / 2.0;
        let paso = 100.0;
        let caben = (area.w / paso / 2.0).ceil() as isize + 1;
        l.recortar(Rect::new(area.x, area.abajo(), area.w, ALTO_TIRA));
        for d in -caben..=caben {
            let i = self.actual as isize + d;
            if i < 0 || i >= self.lista.len() as isize {
                continue;
            }
            let i = i as usize;
            let r = Rect::new((centro + d as f32 * paso - 48.0).floor(), y, 96.0, 72.0);
            let ruta = self.lista[i].clone();
            l.redondo(r, 4.0, BOTON);
            match self.minis.get(&ruta) {
                Some(Some(m)) => {
                    if let Some(img) = m.imagen(l) {
                        // Se llena el recuadro recortando lo que sobra.
                        let (w, h) = (m.px.ancho as f32, m.px.alto as f32);
                        let k = (r.w / w).max(r.h / h);
                        let origen = Rect::new((w - r.w / k) / 2.0, (h - r.h / k) / 2.0, r.w / k, r.h / k);
                        l.foto(&img, r.encoger(2.0), Some(origen), false);
                    }
                }
                Some(None) => l.icono('\u{E91B}', r, 20.0, SUAVE),
                None => self.miniaturas.pedir(ruta),
            }
            if i == self.actual {
                l.contorno(r, 4.0, tema::acento_en_oscuro());
                l.contorno(r.encoger(1.0), 3.0, tema::acento_en_oscuro());
            } else if self.zonas.encima(Z::Miniatura(i)) {
                l.contorno(r, 4.0, SUAVE);
            }
            self.zonas.poner(r, Z::Miniatura(i));
        }
        l.fin_recorte();
    }

    /// Flechas a los costados, al acercar el ratón.
    fn pintar_flechas(&mut self, l: &Lienzo, area: Rect) {
        if self.lista.len() < 2 || self.presentacion.is_some() || !area.contiene(self.raton.0, self.raton.1) {
            return;
        }
        let y = area.y + area.h / 2.0 - 32.0;
        for (z, x, g) in [(Z::Anterior, area.x + 8.0, '\u{E76B}'), (Z::Siguiente, area.derecha() - 48.0, '\u{E76C}')] {
            let r = Rect::new(x, y, 40.0, 64.0);
            l.redondo(r, 4.0, Color::alfa(0x202020, if self.zonas.encima(z) { 0.95 } else { 0.7 }));
            l.icono(g, r, 16.0, TEXTO);
            self.zonas.poner(r, z);
        }
    }

    fn pintar_foto(&mut self, l: &Lienzo, v: &Ventana) {
        let area = self.area(v);
        if let Some(video) = &mut self.video {
            video.pintar(l, area, &mut self.zonas);
            return;
        }
        let Some(ruta) = self.ruta().cloned() else {
            let c = Rect::new(area.x, area.y + area.h / 2.0 - 60.0, area.w, 24.0);
            l.texto("No hay ninguna foto abierta", c, Estilo::new(16.0).centro(), SUAVE);
            let r = Rect::new(area.x + area.w / 2.0 - 70.0, c.y + 40.0, 140.0, 32.0);
            l.redondo(r, 4.0, BOTON);
            self.zonas.boton(l, r, Z::Abrir, true, PALETA);
            l.texto("Abrir archivo", r, Estilo::new(14.0).centro(), TEXTO);
            return;
        };
        self.zonas.poner(area, Z::Imagen);
        let Some(a) = self.abierta() else { return };
        if a.cuadros.is_empty() {
            let c = Rect::new(area.x, area.y + area.h / 2.0 - 12.0, area.w, 24.0);
            let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            l.texto(&format!("No se puede abrir {nombre}: el formato no es compatible o el archivo está dañado."), c, Estilo::new(14.0).centro(), SUAVE);
            return;
        }
        let Some(r) = self.rect_foto(area) else { return };
        let i = self.cuadro.0 % a.cuadros.len();
        if let Some(img) = a.cuadros[i].0.imagen(l) {
            l.recortar(area);
            let z = self.zoom_actual(v);
            l.foto(&img, r, None, z >= 4.0);
            l.fin_recorte();
        }
    }

    fn pintar_visor(&mut self, l: &Lienzo, v: &Ventana) {
        let area = self.area(v);
        self.pintar_foto(l, v);
        self.pintar_flechas(l, area);
        if self.presentacion.is_some() {
            return;
        }
        if self.completa() {
            // En pantalla completa la barra aparece al llevar el ratón arriba.
            if (0.0..BARRA).contains(&self.raton.1) {
                l.rellenar(Rect::new(0.0, 0.0, v.ancho, BARRA), Color::alfa(0x202020, 0.9));
                let r = Rect::new(v.ancho - 48.0, 0.0, 48.0, BARRA);
                self.zonas.boton(l, r, Z::Completa, true, PALETA);
                l.icono('\u{E73F}', r, 16.0, TEXTO);
            }
            return;
        }
        if self.tira && !self.lista.is_empty() {
            self.pintar_tira(l, v);
        }
        self.pintar_barra(l, v);
        self.pintar_pie(l, v);
        if self.panel
            && let Some(ruta) = self.ruta().cloned()
        {
            let r = Rect::new(v.ancho - 349.0, 61.0, 336.0, v.alto - ALTO_PIE - 74.0);
            let a = self.abierta();
            panel::pintar(l, r, &ruta, a.as_deref(), self.renombrando.as_mut(), &mut self.zonas);
        }
    }

    // ---- Acciones ----

    fn menu_de_archivo(&self, x: f32, y: f32, contextual: bool) -> (Menu, DeQue) {
        let foto = self.video.is_none() && self.medida().is_some();
        let mut e = vec![
            Elemento::item(cmd::GUARDAR_COMO, "Guardar como").atajo("Ctrl+S").con_icono('\u{E792}').si(foto),
            Elemento::item(cmd::COPIAR, "Copiar").atajo("Ctrl+C").con_icono('\u{E8C8}'),
            Elemento::item(cmd::COPIAR_RUTA, "Copiar como ruta de acceso").atajo("Ctrl+Mayúsculas+C").con_icono('\u{E71B}'),
            Elemento::Separador,
            Elemento::item(cmd::TAMANO, "Cambiar el tamaño de la imagen").con_icono('\u{E9A6}').si(foto),
            Elemento::submenu("Establecer como", vec![Elemento::item(cmd::FONDO_PANTALLA, "Fondo de pantalla")]).con_icono('\u{E91B}').si(foto),
            Elemento::Separador,
        ];
        if contextual {
            e.extend([
                Elemento::item(cmd::ABRIR_CON, "Abrir con").con_icono('\u{E7AC}'),
                Elemento::item(cmd::GIRAR, "Girar").atajo("Ctrl+R").con_icono('\u{E7AD}').si(foto),
                Elemento::item(cmd::ELIMINAR, "Eliminar").atajo("Supr").con_icono('\u{E74D}'),
                Elemento::item(cmd::IMPRIMIR, "Imprimir").atajo("Ctrl+P").con_icono('\u{E749}').si(foto),
                Elemento::item(cmd::UBICACION, "Abrir ubicación").con_icono('\u{E838}'),
                Elemento::item(cmd::PROPIEDADES, "Propiedades").con_icono('\u{E946}'),
            ]);
        } else {
            e.extend([
                Elemento::item(cmd::ABRIR, "Abrir archivo").atajo("Ctrl+O").con_icono('\u{E8E5}'),
                Elemento::item(cmd::PROPIEDADES, "Propiedades").con_icono('\u{E946}'),
            ]);
        }
        let menu = if contextual { Menu::nuevo(x, y, e).con_alto(32.0).oscuro() } else { Menu::de_barra(x, y, e).oscuro().con_ancho(390.0) };
        (menu, DeQue::Archivo)
    }

    fn hacer(&mut self, c: u32, v: &Ventana) -> Respuesta {
        if (cmd::ZOOM..cmd::ZOOM + 1000).contains(&c) {
            let area = self.area(v);
            self.poner_zoom(v, (c - cmd::ZOOM) as f32 / 100.0, area.x + area.w / 2.0, area.y + area.h / 2.0);
            return Respuesta::pintar();
        }
        if (cmd::VELOCIDAD..cmd::VELOCIDAD + 100).contains(&c) {
            if let Some(video) = &mut self.video {
                video.poner_velocidad((c - cmd::VELOCIDAD) as f64 / 4.0);
            }
            return Respuesta::pintar();
        }
        if c == cmd::ABRIR {
            return self.pedir_archivo();
        }
        if c == cmd::GUARDAR || c == cmd::GUARDAR_COPIA {
            return self.guardar_edicion(c == cmd::GUARDAR_COPIA);
        }
        let Some(ruta) = self.ruta().cloned() else { return Respuesta::pintar() };
        let pendiente = self.pendiente.clone();
        match c {
            cmd::GUARDAR_COMO => return self.guardar_como(),
            cmd::COPIAR => {
                if let Some(a) = self.abierta().filter(|a| !a.cuadros.is_empty()) {
                    let px = a.cuadros[0].0.px.clone();
                    return Respuesta::luego(move |h| shell::copiar_imagen(&px, h));
                }
                return Respuesta::luego(move |h| shell::copiar_archivos(std::slice::from_ref(&ruta), false, h));
            }
            cmd::COPIAR_RUTA => return Respuesta::luego(move |h| kit::campo::copiar(&format!("\"{}\"", ruta.display()), h)),
            cmd::TAMANO => {
                if let Some((w, h)) = self.medida() {
                    self.dialogo = Some(dialogo::Redimensionar::nuevo(w as u32, h as u32));
                }
            }
            cmd::FONDO_PANTALLA => archivo::poner_de_fondo(&ruta),
            cmd::ABRIR_CON => return Respuesta::luego(move |h| shell::abrir_con(h, &ruta)),
            cmd::GIRAR => self.girar(),
            cmd::ELIMINAR => {
                self.video = None;
                return Respuesta::luego(move |h| {
                    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let texto = format!("{nombre} se moverá a la Papelera de reciclaje.");
                    let borrado = shell::preguntar(h, "Fotos", "¿Quieres eliminar este archivo?", &texto, "Eliminar") && shell::a_la_papelera(std::slice::from_ref(&ruta), h);
                    *pendiente.borrow_mut() = Some(if borrado { Pendiente::Eliminado(ruta) } else { Pendiente::Recargar });
                });
            }
            cmd::IMPRIMIR => return Respuesta::luego(move |h| shell::imprimir(h, &ruta)),
            cmd::UBICACION => return Respuesta::luego(move |_| shell::mostrar_en_carpeta(&ruta)),
            cmd::PROPIEDADES => return Respuesta::luego(move |h| shell::propiedades(h, &ruta)),
            _ => {}
        }
        Respuesta::pintar()
    }

    fn pedir_archivo(&mut self) -> Respuesta {
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            let filtros = [("Fotos y videos", archivo::FILTRO), ("Todos los archivos", "*.*")];
            if let Some(r) = shell::elegir_archivos(h, &filtros, false).into_iter().next() {
                *pendiente.borrow_mut() = Some(Pendiente::Abrir(r));
            }
        })
    }

    fn guardar_como(&mut self) -> Respuesta {
        let (Some(ruta), Some(a)) = (self.ruta().cloned(), self.abierta()) else { return Respuesta::nada() };
        let Some(px) = a.cuadros.first().map(|c| c.0.px.clone()) else { return Respuesta::nada() };
        Respuesta::luego(move |h| archivo::guardar_como(h, &ruta, &px))
    }

    fn girar(&mut self) {
        let (Some(ruta), Some(a)) = (self.ruta().cloned(), self.abierta()) else { return };
        if a.cuadros.len() != 1 {
            return;
        }
        let px = imagenes::girar(&a.cuadros[0].0.px, 1);
        let guardado = archivo::girar_en_disco(&ruta, &px);
        self.abiertas.insert(ruta.clone(), Rc::new(a.girada(px)));
        self.zoom = None;
        self.desp = (0.0, 0.0);
        if guardado {
            self.minis.remove(&ruta);
            self.miniaturas.olvidar_uno(&ruta);
        }
    }

    fn entrar_a_editar(&mut self) {
        let (Some(ruta), Some(a)) = (self.ruta().cloned(), self.abierta()) else { return };
        if self.video.is_some() || a.cuadros.is_empty() {
            return;
        }
        self.edicion = Some(Box::new(editar::Edicion::nueva(ruta, a.cuadros[0].0.px.clone())));
        self.menu = None;
        self.zoom = None;
    }

    fn guardar_edicion(&mut self, copia: bool) -> Respuesta {
        let Some(ed) = self.edicion.take() else { return Respuesta::nada() };
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            let destino = if copia { archivo::pedir_destino(h, &ed.ruta) } else { Some(archivo::destino_de_edicion(&ed.ruta)) };
            let Some(destino) = destino else {
                return;
            };
            let px = ed.resultado_entero();
            match imagenes::guardar(&px, &destino) {
                Ok(()) => *pendiente.borrow_mut() = Some(Pendiente::Abrir(destino)),
                Err(e) => {
                    shell::preguntar(h, "Fotos", "No se pudo guardar", &e.message(), "Cerrar");
                }
            }
        })
    }

    fn pantalla_completa(&mut self, si: bool) -> Respuesta {
        Respuesta::luego(move |h| ventana::pantalla_completa(h, si))
    }

    fn empezar_presentacion(&mut self) -> Respuesta {
        if self.lista.is_empty() {
            return Respuesta::nada();
        }
        self.presentacion = Some(Instant::now());
        self.zoom = None;
        self.desp = (0.0, 0.0);
        self.pantalla_completa(true)
    }

    fn terminar_presentacion(&mut self) -> Respuesta {
        self.presentacion = None;
        self.pantalla_completa(false)
    }

    fn activar(&mut self, z: Z, v: &Ventana) -> Respuesta {
        let area = self.area(v);
        let centro = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        match z {
            Z::Editar => self.entrar_a_editar(),
            Z::Girar => self.girar(),
            Z::Eliminar => return self.hacer(cmd::ELIMINAR, v),
            Z::Imprimir => return self.hacer(cmd::IMPRIMIR, v),
            Z::Compartir => {
                if let Some(r) = self.ruta().cloned() {
                    return Respuesta::luego(move |h| {
                        if let Err(e) = shell::compartir(h, std::slice::from_ref(&r)) {
                            shell::preguntar(h, "Fotos", "No se pudo compartir", &e.message(), "Cerrar");
                        }
                    });
                }
            }
            Z::Mas => self.menu = Some(self.menu_de_archivo(99.0, 51.0, false)),
            Z::AbrirCon => return self.hacer(cmd::ABRIR_CON, v),
            Z::Abrir => return self.pedir_archivo(),
            Z::Tira => self.tira = !self.tira,
            Z::Presentacion => return self.empezar_presentacion(),
            Z::Info => {
                self.panel = !self.panel;
                self.renombrando = None;
            }
            Z::Ajustar => {
                // Alterna entre ajustada y tamaño real.
                if self.zoom.is_none() {
                    self.poner_zoom(v, 1.0, centro.0, centro.1);
                } else {
                    self.zoom = None;
                    self.desp = (0.0, 0.0);
                }
            }
            Z::ListaZoom => {
                let e = [800, 700, 600, 500, 400, 300, 200, 100, 75, 50, 25, 10].iter().map(|&p| Elemento::item(cmd::ZOOM + p, format!("{p}%"))).collect();
                self.menu = Some((Menu::nuevo(v.ancho - 369.0, v.alto - ALTO_PIE, e).con_alto(32.0).oscuro().con_ancho(80.0), DeQue::Zoom));
            }
            Z::Alejar => self.poner_zoom(v, self.zoom_actual(v) / 1.25, centro.0, centro.1),
            Z::Acercar => self.poner_zoom(v, self.zoom_actual(v) * 1.25, centro.0, centro.1),
            Z::Completa => return self.pantalla_completa(!self.completa()),
            Z::Anterior => self.mover_foto(-1),
            Z::Siguiente => self.mover_foto(1),
            Z::Miniatura(i) => {
                if i != self.actual {
                    self.ir(i);
                }
            }
            Z::Panel(p) => return self.activar_panel(p, v),
            Z::Video(a) => {
                let Some(ruta) = self.ruta().cloned() else { return Respuesta::pintar() };
                match a {
                    video::Z::Completa => return self.pantalla_completa(!self.completa()),
                    video::Z::Capturar => {
                        let dispositivo = self.dispositivo.clone();
                        if let Some(px) = self.video.as_mut().and_then(|x| x.capturar(dispositivo.as_ref())) {
                            return Respuesta::luego(move |h| archivo::guardar_captura(h, &ruta, &px));
                        }
                    }
                    video::Z::Velocidad => {
                        if let Some(video) = &self.video {
                            let menu = Menu::nuevo(self.raton.0 - 40.0, self.raton.1 - 16.0, video.menu_de_velocidad()).con_alto(32.0).oscuro();
                            self.menu = Some((menu, DeQue::Archivo));
                        }
                    }
                    otro => {
                        if let Some(video) = &mut self.video {
                            video.activar(otro);
                        }
                    }
                }
            }
            Z::Edicion(_) | Z::Dialogo(_) | Z::BarraZoom | Z::Imagen => {}
        }
        Respuesta::pintar()
    }

    fn activar_panel(&mut self, p: panel::Z, v: &Ventana) -> Respuesta {
        match p {
            panel::Z::Cerrar => {
                self.panel = false;
                self.renombrando = None;
            }
            panel::Z::Tamano => return self.hacer(cmd::TAMANO, v),
            panel::Z::Ruta => return self.hacer(cmd::COPIAR_RUTA, v),
            panel::Z::Ubicacion => return self.hacer(cmd::UBICACION, v),
            panel::Z::Renombrar => {
                if self.renombrando.is_none()
                    && let Some(r) = self.ruta()
                {
                    let nombre = r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let sin_ext = r.file_stem().map_or(0, |n| n.to_string_lossy().chars().count());
                    let mut c = Campo::default();
                    c.enfocado = true;
                    c.poner(&nombre, sin_ext);
                    self.renombrando = Some(c);
                }
            }
        }
        Respuesta::pintar()
    }

    fn confirmar_nombre(&mut self) -> Respuesta {
        let (Some(c), Some(ruta)) = (self.renombrando.take(), self.ruta().cloned()) else { return Respuesta::pintar() };
        let nombre = c.cadena().trim().to_string();
        if nombre.is_empty() || ruta.file_name().is_some_and(|n| n.to_string_lossy() == nombre) {
            return Respuesta::pintar();
        }
        self.video = None;
        let pendiente = self.pendiente.clone();
        Respuesta::luego(move |h| {
            let destino = ruta.with_file_name(&nombre);
            let listo = shell::renombrar(&ruta, &nombre, h) && destino.exists();
            *pendiente.borrow_mut() = Some(if listo { Pendiente::Abrir(destino) } else { Pendiente::Recargar });
        })
    }

    fn pulsar(&mut self, x: f32, y: f32, doble: bool, v: &Ventana) -> Respuesta {
        if let Some((menu, de)) = &mut self.menu {
            let de = *de;
            return match menu.clic(x, y) {
                Clic::Elegido(c) => {
                    self.menu = None;
                    let _ = de;
                    self.hacer(c, v)
                }
                Clic::Dentro => Respuesta::pintar(),
                Clic::Fuera => {
                    self.menu = None;
                    Respuesta::pintar()
                }
            };
        }
        let z = self.zonas.en(x, y);
        if self.dialogo.is_some() {
            if let Some(Z::Dialogo(d)) = z {
                return self.activar_dialogo(d);
            }
            return Respuesta::pintar();
        }
        if let Some(ed) = &mut self.edicion {
            match z {
                Some(Z::Edicion(editar::Z::Guardar)) => {
                    let e = vec![Elemento::item(cmd::GUARDAR, "Guardar").con_icono('\u{E74E}'), Elemento::item(cmd::GUARDAR_COPIA, "Guardar como copia").con_icono('\u{E792}')];
                    self.menu = Some((Menu::nuevo(v.ancho - 246.0, 44.0, e).con_alto(32.0).oscuro(), DeQue::Guardar));
                }
                Some(Z::Edicion(editar::Z::Atras)) => self.edicion = None,
                Some(Z::Edicion(a)) => {
                    if let Some(r) = self.zonas.rect(Z::Edicion(a)) {
                        ed.pulsar(a, r, x, y);
                    }
                }
                _ => {}
            }
            return Respuesta::pintar();
        }
        if self.presentacion.is_some() {
            return self.terminar_presentacion();
        }
        if self.renombrando.is_some() && z != Some(Z::Panel(panel::Z::Renombrar)) {
            return self.confirmar_nombre();
        }
        match z {
            Some(Z::BarraZoom) => {
                self.arrastre = Some(Arrastre::Zoom);
                if let Some(r) = self.zonas.rect(Z::BarraZoom) {
                    self.barra_a_zoom(v, valor_en(r, x));
                }
            }
            Some(Z::Imagen) => {
                if doble {
                    if self.zoom.is_none() {
                        self.poner_zoom(v, 1.0, x, y);
                    } else {
                        self.zoom = None;
                        self.desp = (0.0, 0.0);
                    }
                } else {
                    self.arrastre = Some(Arrastre::Foto { x, y, dx: self.desp.0, dy: self.desp.1 });
                }
            }
            Some(Z::Video(a)) => {
                if let Some(video) = &mut self.video
                    && let Some(r) = self.zonas.rect(Z::Video(a))
                    && video.pulsar(a, r, x)
                {
                    return Respuesta::pintar();
                }
                self.pulsada = z;
            }
            _ => self.pulsada = z,
        }
        Respuesta::pintar()
    }

    fn activar_dialogo(&mut self, d: dialogo::Z) -> Respuesta {
        let Some(dl) = &mut self.dialogo else { return Respuesta::nada() };
        match d {
            dialogo::Z::Guardar => {
                let Some((ancho, alto)) = dl.medidas() else { return Respuesta::pintar() };
                self.dialogo = None;
                let (Some(ruta), Some(a)) = (self.ruta().cloned(), self.abierta()) else { return Respuesta::pintar() };
                let Some(px) = a.cuadros.first().map(|c| c.0.px.clone()) else { return Respuesta::pintar() };
                return Respuesta::luego(move |h| {
                    if let Ok(chica) = imagenes::escalar(&px, ancho, alto) {
                        archivo::guardar_como(h, &ruta, &chica);
                    }
                });
            }
            dialogo::Z::Cancelar => self.dialogo = None,
            otro => dl.activar(otro),
        }
        Respuesta::pintar()
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, v: &Ventana) -> Respuesta {
        if let Some((menu, _)) = &mut self.menu {
            if vk == 0x1B {
                self.menu = None;
            } else if let Some(c) = menu.tecla(vk) {
                self.menu = None;
                return self.hacer(c, v);
            }
            return Respuesta::pintar();
        }
        let hwnd = self.hwnd();
        if let Some(d) = &mut self.dialogo {
            return match vk {
                0x1B => self.activar_dialogo(dialogo::Z::Cancelar),
                0x0D => self.activar_dialogo(dialogo::Z::Guardar),
                _ => {
                    d.tecla(vk, ctrl, mayus, hwnd);
                    Respuesta::pintar()
                }
            };
        }
        if let Some(c) = &mut self.renombrando {
            return match vk {
                0x0D => self.confirmar_nombre(),
                0x1B => {
                    self.renombrando = None;
                    Respuesta::pintar()
                }
                _ => {
                    c.tecla(vk, ctrl, mayus, hwnd);
                    Respuesta::pintar()
                }
            };
        }
        if let Some(ed) = &mut self.edicion {
            match vk {
                0x1B => self.edicion = None,
                0x5A if ctrl && !mayus => ed.deshacer(),
                0x59 | 0x5A if ctrl => ed.rehacer(),
                0x53 if ctrl => return self.guardar_edicion(false),
                _ => {}
            }
            return Respuesta::pintar();
        }
        if self.presentacion.is_some() {
            return match vk {
                0x25 | 0x27 => {
                    self.mover_foto(if vk == 0x25 { -1 } else { 1 });
                    self.presentacion = Some(Instant::now());
                    Respuesta::pintar()
                }
                _ => self.terminar_presentacion(),
            };
        }
        if let Some(video) = &mut self.video
            && video.tecla(vk, ctrl)
        {
            return Respuesta::pintar();
        }
        let area = self.area(v);
        let centro = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        match vk {
            0x25 => self.mover_foto(-1),
            0x27 => self.mover_foto(1),
            0x24 => self.ir(0),
            0x23 => self.ir(usize::MAX),
            0x2E => return self.hacer(cmd::ELIMINAR, v),
            0x1B if self.completa() => return self.pantalla_completa(false),
            0x1B => return Respuesta::luego(shell::cerrar),
            0x7A => return self.pantalla_completa(!self.completa()),
            0x74 => return self.empezar_presentacion(),
            0x71 => {
                self.panel = true;
                return self.activar_panel(panel::Z::Renombrar, v);
            }
            0x0D if ctrl => return self.hacer(cmd::PROPIEDADES, v),
            0x43 if ctrl && mayus => return self.hacer(cmd::COPIAR_RUTA, v),
            0x43 if ctrl => return self.hacer(cmd::COPIAR, v),
            0x53 if ctrl => return self.hacer(cmd::GUARDAR_COMO, v),
            0x50 if ctrl => return self.hacer(cmd::IMPRIMIR, v),
            0x52 if ctrl => self.girar(),
            0x4F if ctrl => return self.pedir_archivo(),
            0x45 if ctrl => self.entrar_a_editar(),
            0x49 if ctrl => self.panel = !self.panel,
            0x30 | 0x60 if ctrl => {
                self.zoom = None;
                self.desp = (0.0, 0.0);
            }
            0x31 | 0x61 if ctrl => self.poner_zoom(v, 1.0, centro.0, centro.1),
            0x46 => self.tira = !self.tira,
            0x6B | 0xBB => self.poner_zoom(v, self.zoom_actual(v) * 1.25, centro.0, centro.1),
            0x6D | 0xBD => self.poner_zoom(v, self.zoom_actual(v) / 1.25, centro.0, centro.1),
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn al_refrescar(&mut self) {
        let pendiente = self.pendiente.borrow_mut().take();
        match pendiente {
            Some(Pendiente::Abrir(r)) => {
                self.edicion = None;
                self.minis.remove(&r);
                self.miniaturas.olvidar_uno(&r);
                self.abrir_archivo(&r);
            }
            Some(Pendiente::Eliminado(r)) => {
                self.abiertas.remove(&r);
                self.lista.retain(|x| *x != r);
                self.ir(self.actual.min(self.lista.len().saturating_sub(1)));
            }
            Some(Pendiente::Recargar) => self.ir(self.actual),
            None => {}
        }
    }

    fn avisos(&mut self, n: u32) -> Respuesta {
        match n {
            AVISO_FOTO => {
                for (r, foto) in self.cargador.recibir() {
                    if self.lista.contains(&r) {
                        self.abiertas.insert(r.clone(), Rc::new(Abierta::de(&r, foto)));
                    }
                }
            }
            AVISO_MINI => {
                for (r, px) in self.miniaturas.recibir() {
                    self.minis.insert(r, px.map(imagenes::EnPantalla::nueva));
                }
            }
            medios::LISTO | medios::CARGADO | medios::FIN | medios::ERROR => {
                if let Some(video) = &mut self.video {
                    video.aviso(n);
                }
            }
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn al_latir(&mut self) -> Respuesta {
        if let Some(t) = self.presentacion
            && t.elapsed().as_millis() >= PASO
        {
            self.mover_foto(1);
            self.presentacion = Some(Instant::now());
            return Respuesta::pintar();
        }
        if let Some(video) = &mut self.video {
            return Respuesta::si(video.latir());
        }
        if let Some(a) = self.abierta()
            && a.cuadros.len() > 1
        {
            let (i, desde) = self.cuadro;
            if desde.elapsed().as_millis() >= a.cuadros[i % a.cuadros.len()].1 as u128 {
                self.cuadro = ((i + 1) % a.cuadros.len(), Instant::now());
                return Respuesta::pintar();
            }
        }
        Respuesta::nada()
    }
}

pub mod cmd {
    pub const ABRIR: u32 = 1;
    pub const GUARDAR_COMO: u32 = 2;
    pub const COPIAR: u32 = 3;
    pub const COPIAR_RUTA: u32 = 4;
    pub const TAMANO: u32 = 5;
    pub const FONDO_PANTALLA: u32 = 6;
    pub const ABRIR_CON: u32 = 7;
    pub const GIRAR: u32 = 8;
    pub const ELIMINAR: u32 = 9;
    pub const IMPRIMIR: u32 = 10;
    pub const UBICACION: u32 = 11;
    pub const PROPIEDADES: u32 = 12;
    pub const GUARDAR: u32 = 13;
    pub const GUARDAR_COPIA: u32 = 14;
    /// Más el porcentaje.
    pub const ZOOM: u32 = 1000;
    /// Más la velocidad en cuartos.
    pub const VELOCIDAD: u32 = 3000;
}

impl App for Fotos {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.escala = v.escala;
        self.zonas.limpiar();
        let negro = self.presentacion.is_some() || self.completa();
        l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), if negro { Color::rgb(0) } else { FONDO });
        if let Some(ed) = &mut self.edicion {
            ed.pintar(l, v, &mut self.zonas);
        } else {
            self.pintar_visor(l, v);
        }
        if let Some(d) = &mut self.dialogo {
            d.pintar(l, v, &mut self.zonas);
        }
        if let Some((m, _)) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta {
        self.escala = v.escala;
        match e {
            Evento::Mover { x, y } => {
                let antes = self.raton;
                self.raton = (x, y);
                if let Some((m, _)) = &mut self.menu {
                    return Respuesta::si(m.mover(x, y));
                }
                if let Some(ed) = &mut self.edicion {
                    if let Some(z) = ed.barra_activa()
                        && let Some(r) = self.zonas.rect(Z::Edicion(z))
                    {
                        return Respuesta::si(ed.arrastrar_barra(r, x));
                    }
                    let cambio = self.zonas.mover(x, y);
                    return Respuesta::si(ed.mover(x, y) || cambio);
                }
                match self.arrastre {
                    Some(Arrastre::Foto { x: x0, y: y0, dx, dy }) => {
                        let area = self.area(v);
                        self.desp = (dx + x - x0, dy + y - y0);
                        self.limitar(area);
                        return Respuesta::pintar();
                    }
                    Some(Arrastre::Zoom) => {
                        if let Some(r) = self.zonas.rect(Z::BarraZoom) {
                            self.barra_a_zoom(v, valor_en(r, x));
                        }
                        return Respuesta::pintar();
                    }
                    None => {}
                }
                if let Some(video) = &mut self.video
                    && video.mover(x)
                {
                    return Respuesta::pintar();
                }
                let area = self.area(v);
                // Las flechas y la barra de pantalla completa dependen de dónde está el ratón.
                let cambia = area.contiene(x, y) != area.contiene(antes.0, antes.1) || (self.completa() && (y < BARRA) != (antes.1 < BARRA));
                Respuesta::si(self.zonas.mover(x, y) || cambia)
            }
            Evento::Salio => {
                self.raton = (-1.0, -1.0);
                self.zonas.sobre = None;
                Respuesta::pintar()
            }
            Evento::Pulsar { x, y } => self.pulsar(x, y, false, v),
            Evento::DobleClic { x, y } => self.pulsar(x, y, true, v),
            Evento::Soltar { x, y } => {
                self.arrastre = None;
                if let Some(ed) = &mut self.edicion {
                    ed.soltar();
                }
                if let Some(video) = &mut self.video {
                    video.soltar();
                }
                match self.pulsada.take() {
                    Some(z) if self.zonas.en(x, y) == Some(z) => self.activar(z, v),
                    _ => Respuesta::pintar(),
                }
            }
            Evento::Derecho { x, y } => {
                if self.edicion.is_none() && self.dialogo.is_none() && self.ruta().is_some() && self.area(v).contiene(x, y) {
                    self.menu = Some(self.menu_de_archivo(x, y, true));
                }
                Respuesta::pintar()
            }
            Evento::Rueda { x, y, pasos } => {
                if self.menu.is_some() || self.dialogo.is_some() {
                    return Respuesta::nada();
                }
                if self.edicion.is_some() {
                    return Respuesta::nada();
                }
                if let Some(video) = &mut self.video {
                    video.rueda(pasos);
                } else if self.area(v).contiene(x, y) {
                    let z = self.zoom_actual(v) * 1.2f32.powf(pasos);
                    self.poner_zoom(v, z, x, y);
                } else if self.tira {
                    self.mover_foto(-pasos.signum() as isize);
                }
                Respuesta::pintar()
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus, v),
            Evento::Caracter(c) => {
                if let Some(d) = &mut self.dialogo {
                    d.caracter(c);
                } else if let Some(campo) = &mut self.renombrando {
                    campo.caracter(c);
                } else {
                    return Respuesta::nada();
                }
                Respuesta::pintar()
            }
            Evento::Temporizador => self.al_latir(),
            Evento::TeclaAlt(_) | Evento::Central { .. } | Evento::PulsarDerecho { .. } => Respuesta::nada(),
            Evento::Aviso(n) => self.avisos(n),
            Evento::Refrescar => {
                self.al_refrescar();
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
        y < BARRA && self.menu.is_none() && self.zonas.en(x, y).is_none_or(|z| z == Z::Imagen) && !self.completa()
    }

    fn intervalo(&self) -> u32 {
        if let Some(video) = &self.video {
            return video.intervalo();
        }
        if self.presentacion.is_some() {
            return 100;
        }
        match self.abierta() {
            Some(a) if a.cuadros.len() > 1 => a.cuadros[self.cuadro.0 % a.cuadros.len()].1.clamp(15, 1000),
            _ => 0,
        }
    }

    fn soltar_archivos(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        if let Some(r) = rutas.first() {
            self.edicion = None;
            self.abrir_archivo(r);
        }
        Respuesta::pintar()
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let archivo = argumentos.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);
    let dispositivo = medios::dispositivo_de_video();
    let op = Opciones {
        titulo: "Fotos",
        ancho: 1100.0,
        alto: 720.0,
        alto_titulo: BARRA,
        maximizada: argumentos.iter().any(|a| a == "--max"),
        gpu: true,
        icono: ventana::icono_propio(),
        oscura: true,
        dispositivo: dispositivo.clone(),
    };
    ventana::ejecutar(op, |v| Box::new(Fotos::nueva(v, dispositivo, archivo)))
}
