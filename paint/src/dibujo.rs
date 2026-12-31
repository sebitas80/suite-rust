//! La barra de menú, la cinta de herramientas, las barras de los costados y la de estado,
//! y lo que hace cada botón.
use crate::colores::PALETA;
use crate::formas::{self, Forma};
use crate::{Herramienta, Paint, Z};
use kit::{Color, Estilo, Lienzo, Rect, Respuesta, Ventana, tema};

const TITULO: f32 = 32.0;
const MENU: f32 = 40.0;
const CINTA: f32 = 98.0;
/// Alto de la barra de título más la del menú (desde acá se arrastra la ventana).
pub const ARRIBA: f32 = TITULO + MENU;
pub const ESTADO: f32 = 30.0;

/// Los colores elegidos se ven tal cual, también en el tema oscuro.
pub fn sin_noche<T>(f: impl FnOnce() -> T) -> T {
    let antes = tema::oscuro();
    tema::poner_oscuro(false);
    let r = f();
    tema::poner_oscuro(antes);
    r
}

/// Un balde inclinado, con su asa y la gota que cae.
fn balde(l: &Lienzo, x: f32, y: f32, c: Color) {
    l.trazo(&[(x - 7.0, y), (x, y - 7.0), (x + 7.0, y), (x, y + 7.0), (x - 7.0, y)], c, 1.3);
    l.linea(x - 7.0, y, x + 7.0, y, c, 1.3);
    l.linea(x - 3.5, y - 3.5, x - 3.5, y - 10.0, c, 1.3);
    l.circulo(x + 8.0, y + 5.5, 2.0, c, None);
}

/// El icono de una forma: su contorno en chico.
fn icono_de_forma(l: &Lienzo, f: Forma, r: Rect, c: Color) {
    let (a, b) = ((r.x + 4.0, r.y + 4.0), (r.derecha() - 4.0, r.abajo() - 4.0));
    let puntos = match f {
        Forma::Linea => vec![(a.0, b.1), (b.0, a.1)],
        Forma::Curva => formas::curva((a.0, b.1), (a.0, a.1 - 6.0), (b.0, b.1 + 6.0), (b.0, a.1)),
        Forma::Poligono => vec![(a.0, b.1), (a.0 + 2.0, a.1), (b.0 - 3.0, a.1 + 4.0), (b.0 - 5.0, a.1 + 7.0), (b.0, b.1), (a.0, b.1)],
        f => {
            let mut p = formas::contorno(f, a, b);
            p.push(p[0]);
            p
        }
    };
    l.trazo(&puntos, c, 1.0);
}
