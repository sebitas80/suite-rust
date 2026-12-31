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

}
