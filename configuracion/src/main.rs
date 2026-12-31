//! Configuración de Windows 11, con todas sus páginas: lo que una app puede cambiar se cambia acá,
//! y lo que Windows se reserva abre la página original.
//! `configuracion.exe [página]`, por ejemplo `configuracion.exe sistema/pantalla`.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod apps;
mod audio;
mod cambios;
mod cuentas;
mod dibujo;
mod dispositivos;
mod energia;
mod filas;
mod fondo;
mod indice;
mod juegos;
mod paginas;
mod pantalla;
mod personalizacion;
mod privacidad;
mod radios;
mod red;
mod sistema;
mod tiempo;
mod update;

use filas::{Control, Fila};
use kit::campo::Campo;
use kit::controles::{Desplazamiento, Zonas, valor_en};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Evento, Lienzo, Respuesta, Ventana, tema};
use std::cell::Cell;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

