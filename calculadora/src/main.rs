//! Calculadora: estándar, científica, programador, fechas y conversores, con historial y memoria.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod conversor;
mod dibujo;
mod fecha;
mod motor;
mod numero;

use conversor::CATEGORIAS;
use fecha::Fecha;
use kit::campo;
use kit::controles::{Desplazamiento, Zonas};
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Opciones};
use kit::{App, Evento, Lienzo, Rect, Respuesta, Ventana};
use motor::{Angulo, Calc, Modo, Op, Tecla, Unaria};
use numero::Num;
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pantalla {
    Estandar,
    Cientifica,
    Programador,
    Fecha,
    Conversor(usize),
}

impl Pantalla {
    pub fn titulo(self) -> &'static str {
        match self {
            Pantalla::Estandar => "Estándar",
            Pantalla::Cientifica => "Científica",
            Pantalla::Programador => "Programador",
            Pantalla::Fecha => "Cálculo de fecha",
            Pantalla::Conversor(i) => CATEGORIAS[i].nombre,
        }
    }
    fn guardado(self) -> String {
        match self {
            Pantalla::Conversor(i) => format!("conversor {i}"),
            p => format!("{p:?}").to_lowercase(),
        }
    }
    fn leido(s: &str) -> Option<Pantalla> {
        Some(match s {
            "estandar" => Pantalla::Estandar,
            "cientifica" => Pantalla::Cientifica,
            "programador" => Pantalla::Programador,
            "fecha" => Pantalla::Fecha,
            _ => Pantalla::Conversor(s.strip_prefix("conversor ")?.parse().ok().filter(|&i| i < CATEGORIAS.len())?),
        })
    }
}
