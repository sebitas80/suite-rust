//! Nuevo, abrir, guardar, el portapapeles, el fondo de escritorio y el título.
use crate::documento::Documento;
use crate::mapa::{BLANCO, Mapa, sobre};
use crate::{NUEVA, Paint};
use kit::imagenes::{self, Pixeles};
use kit::ventana;
use kit::{Respuesta, shell};
use std::path::{Path, PathBuf};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

/// Lo que se quería hacer antes de preguntar por los cambios sin guardar.
#[derive(Clone)]
pub enum Siguiente {
    Nada,
    Nuevo,
    Abrir(Option<PathBuf>),
    Cerrar,
}

/// Lo que respondió un cuadro de diálogo de Windows.
pub enum Elegido {
    Pregunta(Option<bool>, Siguiente),
    Abrir(PathBuf),
    Guardar(PathBuf, Siguiente),
    Pegar(PathBuf),
}
