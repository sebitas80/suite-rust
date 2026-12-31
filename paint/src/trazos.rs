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

impl FormaViva {
    fn abierta(&self) -> bool {
        matches!(self.forma, Forma::Linea | Forma::Curva) || (self.forma == Forma::Poligono && !self.cerrado)
    }

    fn puntos(&self) -> Vec<(f32, f32)> {
        match self.forma {
            Forma::Linea => vec![self.a, self.b],
            Forma::Curva => formas::curva(self.a, self.control[0], self.control[1], self.b),
            Forma::Poligono => self.vertices.clone(),
            f => formas::contorno(f, self.a, self.b),
        }
    }

    /// El rectángulo que la encierra.
    pub fn caja(&self) -> Zona {
        Zona::de_puntos(&self.puntos(), 0.0)
    }

    /// Las esquinas (o las puntas) de donde se la puede estirar.
    pub fn asas(&self) -> Vec<(f32, f32)> {
        match self.forma {
            Forma::Linea | Forma::Curva => vec![self.a, self.b],
            Forma::Poligono => self.vertices.clone(),
            _ => vec![self.a, (self.b.0, self.a.1), self.b, (self.a.0, self.b.1)],
        }
    }
}

impl Paint {
    // ---------- entrada ----------

    pub fn pulsar_lienzo(&mut self, x: f32, y: f32, derecho: bool, doble: bool) -> Respuesta {
        let p = self.a_imagen(x, y);
        let (color, otro) = if derecho { (self.color2, self.color1) } else { (self.color1, self.color2) };
        match self.herramienta {
            Herramienta::Lapiz | Herramienta::Pincel | Herramienta::Borrador => self.empezar_trazo(p, color),
            Herramienta::Forma => self.pulsar_forma(p, color, otro, doble),
            Herramienta::Relleno => self.rellenar_en(p, color),
            Herramienta::Selector => self.tomar_color(p, derecho),
            Herramienta::Lupa => self.paso_de_zoom(!derecho, x, y),
            Herramienta::Texto => self.pulsar_texto(p),
            Herramienta::Rectangular | Herramienta::Libre => self.pulsar_seleccion(p),
        }
        Respuesta::pintar()
    }

    pub fn arrastrar_lienzo(&mut self, x: f32, y: f32) {
        let p = self.a_imagen(x, y);
        match &mut self.accion {
            Accion::Trazo(_) => self.seguir_trazo(p),
            Accion::Forma => self.arrastrar_forma(p),
            Accion::Lienzo { asa, tamano } => {
                if *asa != 1 {
                    tamano.0 = (p.0.round() as i32).clamp(1, 16384);
                }
                if *asa != 0 {
                    tamano.1 = (p.1.round() as i32).clamp(1, 16384);
                }
            }
            _ => self.arrastrar_seleccion(p),
        }
    }

    pub fn soltar_lienzo(&mut self, accion: Accion) {
        match accion {
            Accion::Trazo(t) => {
                self.doc.anotar(&t.original, t.mascara.usada);
                self.miniaturas.clear();
            }
            Accion::Lienzo { tamano, .. } => self.cambiar_lienzo(tamano.0, tamano.1),
            Accion::Forma => {
                if let Some(f) = &mut self.forma_viva {
                    // Una forma sin arrastrar no es nada.
                    if f.forma != Forma::Poligono && (f.a.0 - f.b.0).hypot(f.a.1 - f.b.1) < 1.0 {
                        self.descartar_forma();
                    }
                }
            }
            otra => self.soltar_seleccion(otra),
        }
    }

    // ---------- lápiz, pinceles y borrador ----------

    fn empezar_trazo(&mut self, p: (f32, f32), color: u32) {
        self.asentar();
        let original = self.doc.mapa().clone();
        self.semilla = self.semilla.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let borrador = self.herramienta == Herramienta::Borrador;
        let t = Trazo {
            mascara: Mascara::nueva(self.doc.ancho(), self.doc.alto()),
            original,
            ultimo: p,
            color: if borrador { self.color2 } else { color },
            borra: borrador && self.doc.activa > 0,
            azar: Azar::nuevo(self.semilla),
        };
        self.accion = Accion::Trazo(Box::new(t));
        self.seguir_trazo(p);
    }

}
