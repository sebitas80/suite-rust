//! La página de configuración: tema, letra, ajuste de línea, barra de estado y qué mostrar al abrir.
use crate::{Bloc, CROMO, PAPEL, PESTANAS, Z, cmd};
use kit::controles::{self, Desplazamiento};
use kit::menu::{Elemento, Menu};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

