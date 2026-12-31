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

/// El tamaño de una imagen nueva, como en Paint.
pub const NUEVA: (i32, i32) = (1152, 648);
pub const ZOOMS: [f32; 11] = [0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herramienta {
    Rectangular,
    Libre,
    Lapiz,
    Relleno,
    Texto,
    Borrador,
    Selector,
    Lupa,
    Pincel,
    Forma,
}

impl Herramienta {
    pub fn selecciona(self) -> bool {
        matches!(self, Herramienta::Rectangular | Herramienta::Libre)
    }

    /// Cuál de los grosores usa.
    pub fn grosor(self) -> usize {
        match self {
            Herramienta::Pincel => 1,
            Herramienta::Borrador => 2,
            Herramienta::Forma => 3,
            _ => 0,
        }
    }
}

/// Lo que se puede pulsar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    MenuArchivo,
    MenuEditar,
    MenuVer,
    Guardar,
    Deshacer,
    Rehacer,
    Usar(Herramienta),
    MenuSeleccion,
    Recortar,
    Tamano,
    MenuGirar,
    Voltear,
    MenuPinceles,
    Figura(Forma),
    MenuFiguras,
    MenuContorno,
    MenuRelleno,
    Color1,
    Color2,
    Paleta(usize),
    Propio(usize),
    EditarColores,
    Capas,
    Grosor,
    Opacidad,
    Lienzo,
    /// Las asas para cambiar el tamaño del lienzo: derecha, abajo y esquina.
    Asa(u8),
    BarraV,
    BarraH,
    AgregarCapa,
    Capa(usize),
    VerCapa(usize),
    DuplicarCapa,
    CombinarCapa,
    SubirCapa,
    BajarCapa,
    EliminarCapa,
    MenuZoom,
    Menos,
    Mas,
    BarraZoom,
    Ajustar,
    MenuFamilia,
    MenuTamano,
    Negrita,
    Cursiva,
    Subrayado,
    Tachado,
    FondoTexto,
    // Cuadros de diálogo.
    Aceptar,
    Cancelar,
    Campo(usize),
    Unidad(bool),
    Proporcion,
    Matiz,
    Saturacion,
    Fondo,
}
