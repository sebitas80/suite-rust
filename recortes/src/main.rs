//! Recortes: captura una zona, una ventana, toda la pantalla o una forma libre, y la deja anotar.
//! `recortes.exe [--nuevo] [imagen]`
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod captura;
mod dibujo;
mod marcas;

use captura::Caja;
use kit::controles::Zonas;
use kit::imagenes::{self, EnPantalla, Pixeles};
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Evento, Lienzo, Rect, Respuesta, Ventana, shell, tema};
use marcas::{Forma, Marca, Tipo, Zona};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::FOLDERID_Screenshots;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    Rectangulo,
    Ventana,
    Completa,
    Libre,
}

impl Modo {
    pub const TODOS: [Modo; 4] = [Modo::Rectangulo, Modo::Ventana, Modo::Completa, Modo::Libre];
    pub fn nombre(self) -> &'static str {
        match self {
            Modo::Rectangulo => "Modo rectangular",
            Modo::Ventana => "Modo de ventana",
            Modo::Completa => "Modo de pantalla completa",
            Modo::Libre => "Modo de forma libre",
        }
    }
    pub fn glifo(self) -> char {
        match self {
            Modo::Rectangulo => '\u{F407}',
            Modo::Ventana => '\u{E737}',
            Modo::Completa => '\u{E740}',
            Modo::Libre => '\u{F408}',
        }
    }
}
