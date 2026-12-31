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

