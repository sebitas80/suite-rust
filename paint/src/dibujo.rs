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
