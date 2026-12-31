//! Kit común de la suite: ventana con marco propio, dibujo con Direct2D/DirectWrite y controles.
pub mod campo;
pub mod cargador;
pub mod controles;
pub mod imagenes;
pub mod lienzo;
pub mod medios;
pub mod menu;
pub mod parrafo;
pub mod shell;
pub mod tema;
pub mod ventana;

pub use lienzo::{Alineacion, Color, Estilo, Imagen, Lienzo, Rect};
pub use ventana::{App, Evento, Respuesta, Ventana};
