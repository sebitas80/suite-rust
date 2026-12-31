//! Lo que se hace sobre el lienzo con el ratón: trazos, formas, balde, selector y lupa.
use crate::formas::{self, Forma};
use crate::mapa::{Mapa, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::pinceles::{self, Azar};
use crate::{Accion, Herramienta, Paint};
use kit::Respuesta;

/// Un trazo en curso: la capa como estaba y por dónde pasó.
pub struct Trazo {
    mascara: Mascara,
    original: Mapa,
    ultimo: (f32, f32),
    color: u32,
    /// El borrador sobre una capa de arriba deja transparente en vez de pintar.
    borra: bool,
    azar: Azar,
}

/// Una forma recién dibujada, que se puede acomodar hasta que se asienta.
pub struct FormaViva {
    pub forma: Forma,
    pub a: (f32, f32),
    pub b: (f32, f32),
    /// Los puntos que doblan la curva.
    control: [(f32, f32); 2],
    /// Cuántas veces se dobló la curva.
    etapa: u8,
    /// Los vértices del polígono.
    vertices: Vec<(f32, f32)>,
    cerrado: bool,
    original: Mapa,
    color_contorno: u32,
    color_relleno: u32,
    pintada: Zona,
    agarre: Agarre,
}

#[derive(Clone, Copy)]
enum Agarre {
    /// Se está arrastrando su segundo punto.
    Punta,
    Mover((f32, f32)),
    Control(usize),
    Vertice,
}

/// Lleva `b` a 45° o a un cuadrado respecto de `a` (con Mayús).
fn derecho(forma: Forma, a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if matches!(forma, Forma::Linea | Forma::Curva | Forma::Poligono) {
        let paso = std::f32::consts::FRAC_PI_4;
        let angulo = (dy.atan2(dx) / paso).round() * paso;
        let largo = dx.hypot(dy);
        (a.0 + largo * angulo.cos(), a.1 + largo * angulo.sin())
    } else {
        let lado = dx.abs().max(dy.abs());
        (a.0 + lado * dx.signum(), a.1 + lado * dy.signum())
    }
}
