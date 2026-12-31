//! El lienzo en pantalla: la imagen, la cuadrícula, las reglas, las asas y las barras.
use crate::dibujo::sin_noche;
use crate::{Accion, Herramienta, Paint, Z};
use kit::{Color, Estilo, Lienzo, Rect, tema};

pub const MARGEN: f32 = 10.0;
/// A la izquierda queda lugar para las barras de tamaño y opacidad.
pub const IZQUIERDA: f32 = 52.0;
/// Ancho del panel de capas.
pub const PANEL: f32 = 170.0;
const REGLA: f32 = 20.0;
const BARRA: f32 = 10.0;

/// Línea punteada en blanco y negro, que se ve sobre cualquier color (también de noche).
fn punteada(l: &Lienzo, a: (f32, f32), b: (f32, f32)) {
    sin_noche(|| {
        l.linea(a.0, a.1, b.0, b.1, Color::rgb(0xFFFFFF), 1.0);
        let largo = (b.0 - a.0).hypot(b.1 - a.1);
        let (ux, uy) = if largo > 0.0 { ((b.0 - a.0) / largo, (b.1 - a.1) / largo) } else { (0.0, 0.0) };
        let mut t = 0.0;
        while t < largo {
            let f = (t + 4.0).min(largo);
            l.linea(a.0 + ux * t, a.1 + uy * t, a.0 + ux * f, a.1 + uy * f, Color::rgb(0x000000), 1.0);
            t += 8.0;
        }
    });
}

fn contorno_punteado(l: &Lienzo, puntos: &[(f32, f32)]) {
    for i in 0..puntos.len() {
        punteada(l, puntos[i], puntos[(i + 1) % puntos.len()]);
    }
}

fn asa(l: &Lienzo, p: (f32, f32)) {
    let r = Rect::new(p.0 - 3.5, p.1 - 3.5, 7.0, 7.0);
    sin_noche(|| {
        l.rellenar(r, Color::rgb(0xFFFFFF));
        l.contorno(r, 0.0, Color::rgb(0x555555));
    });
}

impl Paint {
    /// Lo que queda libre a la izquierda y arriba de la imagen.
    fn margenes(&self) -> (f32, f32) {
        let regla = if self.reglas { REGLA } else { 0.0 };
        (IZQUIERDA + regla, MARGEN + regla)
    }

    /// Cuánto más que la imagen hace falta para verla con sus márgenes.
    pub fn sobrante(&self) -> (f32, f32) {
        let (x, y) = self.margenes();
        (x + MARGEN + 16.0, y + MARGEN + 16.0)
    }

    /// Dónde queda en la ventana la esquina de la imagen.
    pub fn origen(&self) -> (f32, f32) {
        let (x, y) = self.margenes();
        ((self.area.x + x - self.desp.0).round(), (self.area.y + y - self.desp.1).round())
    }

    fn rect_de_imagen(&self) -> Rect {
        let (x, y) = self.origen();
        Rect::new(x, y, self.doc.ancho() as f32 * self.k(), self.doc.alto() as f32 * self.k())
    }

    pub fn dibujar_vista(&mut self, l: &Lienzo) {
        let a = self.area;
        self.zonas.poner(a, Z::Lienzo);
        sin_noche(|| l.rellenar(a, if self.oscuro { Color::rgb(0x141414) } else { Color::rgb(0xE9EBEE) }));
        l.recortar(a);
        let r = self.rect_de_imagen();
        for i in 1..=4 {
            let d = i as f32;
            l.rellenar(Rect::new(r.x - d, r.y - d + 2.0, r.w + 2.0 * d, r.h + 2.0 * d), Color::alfa(0, 0.025));
        }
        sin_noche(|| {
            if self.doc.translucida {
                damero(l, r, a);
            }
            if let Some(img) = self.doc.vista.imagen(l) {
                l.foto(&img, r, None, self.zoom >= 1.0);
            }
        });
        if self.cuadricula {
            self.dibujar_cuadricula(l, r);
        }
        self.dibujar_sueltos(l);
        self.dibujar_asas(l, r);
        l.fin_recorte();
        if self.reglas {
            self.dibujar_reglas(l);
        }
        self.dibujar_barras(l, r);
    }

    fn dibujar_cuadricula(&self, l: &Lienzo, r: Rect) {
        let a = self.area;
        let k = self.k();
        // Acercado se marca cada píxel; si no, cada diez.
        let paso = if self.zoom >= 4.0 { 1 } else { 10 };
        let color = Color::alfa(0x808080, 0.55);
        let primero = |desde: f32, inicio: f32| (((desde - inicio) / (k * paso as f32)).floor() as i32).max(0) * paso;
        let mut x = primero(a.x, r.x);
        while x <= self.doc.ancho() && r.x + x as f32 * k <= a.derecha() {
            let px = (r.x + x as f32 * k).round() + 0.5;
            l.linea(px, r.y.max(a.y), px, r.abajo().min(a.abajo()), color, 1.0 / self.escala);
            x += paso;
        }
        let mut y = primero(a.y, r.y);
        while y <= self.doc.alto() && r.y + y as f32 * k <= a.abajo() {
            let py = (r.y + y as f32 * k).round() + 0.5;
            l.linea(r.x.max(a.x), py, r.derecha().min(a.derecha()), py, color, 1.0 / self.escala);
            y += paso;
        }
    }

    /// La forma, la selección y el cuadro de texto todavía sueltos.
    fn dibujar_sueltos(&mut self, l: &Lienzo) {
        if let Some(f) = &self.forma_viva {
            let c = f.caja();
            let esquinas = [(c.x0, c.y0), (c.x1 - 1, c.y0), (c.x1 - 1, c.y1 - 1), (c.x0, c.y1 - 1)].map(|p| self.a_pantalla((p.0 as f32, p.1 as f32)));
            contorno_punteado(l, &esquinas);
            for p in f.asas() {
                asa(l, self.a_pantalla(p));
            }
        }
        if let Some(s) = &self.seleccion {
            let puntos: Vec<(f32, f32)> = s.puntos().into_iter().map(|p| self.a_pantalla(p)).collect();
            contorno_punteado(l, &puntos);
            let c = s.caja;
            for p in [(c.x0, c.y0), (c.x1, c.y0), (c.x1, c.y1), (c.x0, c.y1)] {
                asa(l, self.a_pantalla((p.0 as f32, p.1 as f32)));
            }
        }
        if let Accion::Marcando { camino, .. } = &self.accion
            && self.herramienta == Herramienta::Libre
        {
            let puntos: Vec<(f32, f32)> = camino.iter().map(|&p| self.a_pantalla(p)).collect();
            for par in puntos.windows(2) {
                punteada(l, par[0], par[1]);
            }
        }
        if let Some(c) = &self.cuadro {
            let (x, y) = (c.x as f32, c.y as f32);
            let (w, h) = (c.ancho as f32, c.alto as f32);
            let esquinas = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|p| self.a_pantalla(p));
            contorno_punteado(l, &esquinas);
            let arriba = self.a_pantalla((x + c.lugar.0 as f32, y + c.lugar.1 as f32));
            sin_noche(|| l.linea(arriba.0, arriba.1, arriba.0, arriba.1 + c.lugar.2 as f32 * self.k(), Color::rgb(self.color1), 1.5));
        }
    }

    /// Las asas para agrandar el lienzo.
    fn dibujar_asas(&mut self, l: &Lienzo, r: Rect) {
        let asas = [(r.derecha() + 4.0, r.y + r.h / 2.0), (r.x + r.w / 2.0, r.abajo() + 4.0), (r.derecha() + 4.0, r.abajo() + 4.0)];
        for (i, p) in asas.into_iter().enumerate() {
            asa(l, p);
            self.zonas.poner(Rect::new(p.0 - 7.0, p.1 - 7.0, 14.0, 14.0), Z::Asa(i as u8));
        }
        if let Accion::Lienzo { tamano, .. } = self.accion {
            let (w, h) = (tamano.0 as f32 * self.k(), tamano.1 as f32 * self.k());
            contorno_punteado(l, &[(r.x, r.y), (r.x + w, r.y), (r.x + w, r.y + h), (r.x, r.y + h)]);
        }
    }

    fn dibujar_reglas(&self, l: &Lienzo) {
        let a = self.area;
        let (ox, oy) = self.origen();
        let k = self.k();
        // Una marca numerada cada tantos píxeles, según el zoom.
        let paso = [10, 20, 50, 100, 200, 500, 1000, 2000, 5000].into_iter().find(|&p| p as f32 * k >= 48.0).unwrap_or(5000);
        let chico = paso as f32 / 5.0;
        let fondo = tema::FONDO;
        let (horizontal, vertical) = (Rect::new(a.x, a.y, a.w, REGLA), Rect::new(a.x, a.y, REGLA, a.h));
        l.rellenar(horizontal, fondo);
        l.rellenar(vertical, fondo);
        l.linea(a.x, a.y + REGLA - 0.5, a.derecha(), a.y + REGLA - 0.5, tema::BORDE_TARJETA, 1.0);
        l.linea(a.x + REGLA - 0.5, a.y, a.x + REGLA - 0.5, a.abajo(), tema::BORDE_TARJETA, 1.0);
        let e = Estilo::new(9.0);
        l.recortar(Rect::new(a.x + REGLA, a.y, a.w - REGLA, REGLA));
        let mut i = ((a.x - ox) / (chico * k)).floor() as i32;
        while ox + i as f32 * chico * k <= a.derecha() {
            let x = ox + i as f32 * chico * k;
            let mayor = i.rem_euclid(5) == 0;
            l.linea(x, a.y + if mayor { 4.0 } else { 14.0 }, x, a.y + REGLA, tema::TINTA_APAGADA, 1.0);
            if mayor {
                l.texto(&((i / 5) * paso).to_string(), Rect::new(x + 3.0, a.y + 1.0, 44.0, 12.0), e, tema::TINTA_SUAVE);
            }
            i += 1;
        }
        l.fin_recorte();
        l.recortar(Rect::new(a.x, a.y + REGLA, REGLA, a.h - REGLA));
        let mut i = ((a.y - oy) / (chico * k)).floor() as i32;
        while oy + i as f32 * chico * k <= a.abajo() {
            let y = oy + i as f32 * chico * k;
            let mayor = i.rem_euclid(5) == 0;
            l.linea(a.x + if mayor { 4.0 } else { 14.0 }, y, a.x + REGLA, y, tema::TINTA_APAGADA, 1.0);
            if mayor {
                // La regla es angosta: las cifras van una debajo de la otra.
                for (n, cifra) in ((i / 5) * paso).to_string().chars().enumerate() {
                    l.texto(&cifra.to_string(), Rect::new(a.x + 3.0, y + 1.0 + n as f32 * 8.0, 10.0, 10.0), e, tema::TINTA_SUAVE);
                }
            }
            i += 1;
        }
        l.fin_recorte();
        l.rellenar(Rect::new(a.x, a.y, REGLA - 1.0, REGLA - 1.0), fondo);
    }

    /// (pista, pulgar, cuánto se puede desplazar) de cada barra.
    fn barra(&self, vertical: bool, r: Rect) -> Option<(Rect, Rect, f32)> {
        let a = self.area;
        let extra = self.sobrante();
        let (contenido, vista) = if vertical { (r.h + extra.1, a.h) } else { (r.w + extra.0, a.w) };
        let maximo = contenido - vista;
        if maximo <= 0.0 {
            return None;
        }
        let pista = if vertical { Rect::new(a.derecha() - BARRA - 2.0, a.y + 2.0, BARRA, a.h - BARRA - 6.0) } else { Rect::new(a.x + 2.0, a.abajo() - BARRA - 2.0, a.w - BARRA - 6.0, BARRA) };
        let largo_pista = if vertical { pista.h } else { pista.w };
        let largo = (largo_pista * vista / contenido).max(30.0).min(largo_pista);
        let pos = (largo_pista - largo) * (if vertical { self.desp.1 } else { self.desp.0 } / maximo).clamp(0.0, 1.0);
        let pulgar = if vertical { Rect::new(pista.x + 2.0, pista.y + pos, BARRA - 4.0, largo) } else { Rect::new(pista.x + pos, pista.y + 2.0, largo, BARRA - 4.0) };
        Some((pista, pulgar, maximo))
    }

    fn dibujar_barras(&mut self, l: &Lienzo, r: Rect) {
        for (vertical, z) in [(true, Z::BarraV), (false, Z::BarraH)] {
            if let Some((pista, pulgar, _)) = self.barra(vertical, r) {
                let sobre = self.zonas.encima(z) || matches!(self.accion, Accion::Barra { vertical: v, .. } if v == vertical);
                l.redondo(pulgar, 3.0, if sobre { tema::TINTA_SUAVE } else { tema::TINTA_APAGADA });
                self.zonas.poner(pista, z);
            }
        }
    }

    pub fn empezar_barra(&mut self, vertical: bool, x: f32, y: f32) {
        let Some((_, pulgar, _)) = self.barra(vertical, self.rect_de_imagen()) else { return };
        let (p, inicio, largo) = if vertical { (y, pulgar.y, pulgar.h) } else { (x, pulgar.x, pulgar.w) };
        // Fuera del pulgar, se salta con el pulgar centrado en el puntero.
        let agarre = if p >= inicio && p < inicio + largo { p - inicio } else { largo / 2.0 };
        self.accion = Accion::Barra { vertical, agarre };
        self.mover_barra(vertical, agarre, x, y);
    }

    pub fn mover_barra(&mut self, vertical: bool, agarre: f32, x: f32, y: f32) {
        let Some((pista, pulgar, maximo)) = self.barra(vertical, self.rect_de_imagen()) else { return };
        let (p, inicio, libre) = if vertical { (y, pista.y, pista.h - pulgar.h) } else { (x, pista.x, pista.w - pulgar.w) };
        let nuevo = ((p - agarre - inicio) / libre.max(1.0)).clamp(0.0, 1.0) * maximo;
        if vertical {
            self.desp.1 = nuevo;
        } else {
            self.desp.0 = nuevo;
        }
    }
}

/// El cuadriculado gris que muestra lo transparente, solo donde se ve.
fn damero(l: &Lienzo, imagen: Rect, area: Rect) {
    let lado = 8.0;
    let visible = Rect::new(imagen.x.max(area.x), imagen.y.max(area.y), imagen.derecha().min(area.derecha()) - imagen.x.max(area.x), imagen.abajo().min(area.abajo()) - imagen.y.max(area.y));
    if visible.w <= 0.0 || visible.h <= 0.0 {
        return;
    }
    l.rellenar(visible, Color::rgb(0xFFFFFF));
    let mut j = ((visible.y - imagen.y) / lado) as i32;
    while imagen.y + j as f32 * lado < visible.abajo() {
        let y = imagen.y + j as f32 * lado;
        let mut i = ((visible.x - imagen.x) / lado) as i32;
        i += (i + j) % 2;
        while imagen.x + i as f32 * lado < visible.derecha() {
            let x = imagen.x + i as f32 * lado;
            l.rellenar(Rect::new(x.max(visible.x), y.max(visible.y), (x + lado).min(visible.derecha()) - x.max(visible.x), (y + lado).min(visible.abajo()) - y.max(visible.y)), Color::rgb(0xCCCCCC));
            i += 2;
        }
        j += 1;
    }
}
