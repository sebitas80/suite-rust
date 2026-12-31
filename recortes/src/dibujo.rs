//! Todo lo que se ve: la barra, la captura con sus anotaciones y la capa para elegir qué recortar.
use crate::captura;
use crate::marcas::{Forma, Marca, Tipo};
use crate::{COLORES, Fase, Herramienta, Modo, Recortes, Seleccion, Z};
use kit::controles::deslizador;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

