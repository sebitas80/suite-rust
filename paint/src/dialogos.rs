//! Cambiar tamaño e inclinar, propiedades de la imagen y editar colores.
use crate::colores::{a_hsv, de_hex, de_hsv};
use crate::dibujo::sin_noche;
use crate::{Accion, Paint, Z};
use kit::campo::Campo;
use kit::controles::{boton, radio};
use kit::{Color, Estilo, Evento, Lienzo, Rect, Respuesta, Ventana, tema};

pub enum Dialogo {
    /// Horizontal, vertical, inclinación horizontal y vertical.
    Tamano { campos: [Campo; 4], pixeles: bool, proporcion: bool, foco: usize },
    /// Ancho y alto del lienzo.
    Propiedades { campos: [Campo; 2], foco: usize },
    Colores { h: f32, s: f32, v: f32, hex: Campo },
}

fn campo(texto: impl ToString) -> Campo {
    let t = texto.to_string();
    let mut c = Campo::default();
    c.poner(&t, t.chars().count());
    c
}

/// El aire entre el borde de un campo y su texto.
const RELLENO: f32 = 8.0;

/// Un campo en su recuadro, con la raya de color cuando se escribe en él.
fn recuadro(l: &Lienzo, c: Rect, campo: &mut Campo, ayuda: &str, acento: Color) {
    l.redondo(c, 4.0, tema::TARJETA);
    l.contorno(c, 4.0, tema::BORDE_TARJETA);
    if campo.enfocado {
        l.rellenar(Rect::new(c.x + 3.0, c.abajo() - 2.0, c.w - 6.0, 2.0), acento);
    }
    campo.pintar(l, Rect::new(c.x + RELLENO, c.y, c.w - 2.0 * RELLENO, c.h), ayuda, acento);
}

fn numero(c: &Campo) -> Option<f32> {
    c.cadena().trim().replace(',', ".").parse().ok().filter(|n: &f32| n.is_finite())
}

impl Paint {
    pub fn abrir_tamano(&mut self) {
        let mut campos = [campo(100), campo(100), campo(0), campo(0)];
        campos[0].enfocado = true;
        self.dialogo = Some(Dialogo::Tamano { campos, pixeles: false, proporcion: true, foco: 0 });
    }

    pub fn abrir_propiedades(&mut self) {
        self.asentar();
        let mut campos = [campo(self.doc.ancho()), campo(self.doc.alto())];
        campos[0].enfocado = true;
        self.dialogo = Some(Dialogo::Propiedades { campos, foco: 0 });
    }

    pub fn abrir_colores(&mut self) {
        let c = if self.segundo { self.color2 } else { self.color1 };
        let (h, s, v) = a_hsv(c);
        self.dialogo = Some(Dialogo::Colores { h, s, v, hex: campo(format!("#{c:06X}")) });
    }

}
