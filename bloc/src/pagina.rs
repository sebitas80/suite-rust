//! La página de configuración: tema, letra, ajuste de línea, barra de estado y qué mostrar al abrir.
use crate::{Bloc, CROMO, PAPEL, PESTANAS, Z, cmd};
use kit::controles::{self, Desplazamiento};
use kit::menu::{Elemento, Menu};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

/// Los comandos de la página, sumados a `cmd::DE_PAGINA`; el zoom usa el número directo.
pub const ZOOM: u32 = 0;
const FAMILIA: u32 = 1000;
const LETRA: u32 = 2000;
const TAMANO: u32 = 3000;

/// Las letras que se ofrecen (si están instaladas).
const FAMILIAS: [&str; 16] = [
    "Arial", "Calibri", "Cambria", "Cascadia Code", "Cascadia Mono", "Comic Sans MS", "Consolas", "Courier New", "Georgia", "Impact", "Lucida Console",
    "Segoe UI", "Tahoma", "Times New Roman", "Trebuchet MS", "Verdana",
];
const TAMANOS: [u32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];
const ESTILOS: [(&str, bool, bool); 4] = [("Normal", false, false), ("Cursiva", false, true), ("Negrita", true, false), ("Negrita cursiva", true, true)];

#[derive(Clone, Copy, PartialEq)]
pub enum P {
    Volver,
    Tema(u8),
    Familia,
    Letra,
    Tamano,
    Ajuste,
    Barra,
    Continuar(bool),
}

#[derive(Default)]
pub struct Pagina {
    pub desplazamiento: Desplazamiento,
    familias: Vec<String>,
}

impl Bloc {
    fn zona_de_pagina(&mut self, r: Rect, p: P, area: Rect) {
        // Lo que quedó escondido arriba no debe tapar las pestañas.
        let arriba = r.y.max(area.y);
        if r.abajo() > arriba {
            self.zonas.poner(Rect::new(r.x, arriba, r.w, r.abajo() - arriba), Z::Pagina(p));
        }
    }

}
