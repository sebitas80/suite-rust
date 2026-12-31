//! Paint: lápiz, pinceles y formas, selección, texto, capas y deshacer, como el de Windows 11.
//! `paint.exe [imagen]`
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod archivo;
mod colores;
mod dialogos;
mod dibujo;
mod documento;
mod formas;
mod mapa;
mod mascara;
mod menus;
mod panel;
mod pinceles;
mod seleccion;
mod texto;
mod trazos;
mod vista;

use documento::Documento;
use formas::Forma;
use kit::controles::{Zonas, valor_en};
use kit::imagenes::EnPantalla;
use kit::menu::{Clic, Menu};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Evento, Lienzo, Rect, Respuesta, Ventana, tema};
use mapa::{BLANCO, Mapa};
use pinceles::Pincel;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

