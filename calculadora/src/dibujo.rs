//! Todo lo que se ve.
use crate::conversor::CATEGORIAS;
use crate::fecha::{self, Fecha, MESES};
use crate::motor::{Op, Tecla, Unaria};
use crate::numero::Num;
use crate::{Calculadora, Flotante, Pantalla, Z, hoy};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

pub const TITULO: f32 = 32.0;
pub const CABECERA: f32 = 40.0;
/// Alto de una opción de las listas desplegables.
pub const OPCION: f32 = 32.0;
const COSTADO: f32 = 320.0;
const NAV: f32 = 260.0;

#[derive(Clone, Copy)]
struct Colores {
    fondo: Color,
    numero: [Color; 3],
    funcion: [Color; 3],
    borde: Color,
    tinta: Color,
    suave: Color,
    apagada: Color,
    acento: Color,
    sobre_acento: Color,
    panel: Color,
    resalte: Color,
    linea: Color,
}

fn colores(oscuro: bool) -> Colores {
    if oscuro {
        Colores {
            fondo: Color::rgb(0x202020),
            numero: [Color::rgb(0x3B3B3B), Color::rgb(0x323232), Color::rgb(0x2E2E2E)],
            funcion: [Color::rgb(0x323232), Color::rgb(0x3B3B3B), Color::rgb(0x2E2E2E)],
            borde: Color::rgb(0x2A2A2A),
            tinta: Color::rgb(0xFFFFFF),
            suave: Color::rgb(0xC5C5C5),
            apagada: Color::rgb(0x5C5C5C),
            acento: tema::acento_en_oscuro(),
            sobre_acento: Color::rgb(0x000000),
            panel: Color::rgb(0x2C2C2C),
            resalte: Color::alfa(0xFFFFFF, 0.061),
            linea: Color::rgb(0x404040),
        }
    } else {
        Colores {
            fondo: Color::rgb(0xF3F3F3),
            numero: [Color::rgb(0xFFFFFF), Color::rgb(0xF6F6F6), Color::rgb(0xEFEFEF)],
            funcion: [Color::rgb(0xF9F9F9), Color::rgb(0xF0F0F0), Color::rgb(0xEAEAEA)],
            borde: Color::rgb(0xE5E5E5),
            tinta: Color::rgb(0x1A1A1A),
            suave: Color::rgb(0x5D5D5D),
            apagada: Color::rgb(0xA3A3A3),
            acento: tema::acento(),
            sobre_acento: Color::rgb(0xFFFFFF),
            panel: Color::rgb(0xF9F9F9),
            resalte: Color::alfa(0x000000, 0.045),
            linea: Color::rgb(0xE0E0E0),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Clase {
    Numero,
    Funcion,
    Igual,
}

/// Celda (columna, fila) de una rejilla de botones con 2 px de separación.
fn celda(area: Rect, columnas: usize, filas: usize, c: usize, f: usize) -> Rect {
    let (w, h) = ((area.w - 2.0 * (columnas - 1) as f32) / columnas as f32, (area.h - 2.0 * (filas - 1) as f32) / filas as f32);
    Rect::new(area.x + c as f32 * (w + 2.0), area.y + f as f32 * (h + 2.0), w, h)
}

/// El tamaño de letra más grande (entre `minimo` y `maximo`) con el que el texto entra.
fn ajustar(l: &Lienzo, texto: &str, estilo: Estilo, minimo: f32, maximo: f32, ancho: f32) -> Estilo {
    let medido = l.ancho_texto(texto, Estilo { tam: maximo, ..estilo });
    let tam = if medido > ancho { (maximo * ancho / medido).floor().max(minimo) } else { maximo };
    Estilo { tam, ..estilo }
}

/// Si no entra, se ve el final.
fn cola(l: &Lienzo, texto: &str, estilo: Estilo, ancho: f32) -> String {
    if l.ancho_texto(texto, estilo) <= ancho {
        return texto.to_string();
    }
    let letras: Vec<char> = texto.chars().collect();
    let (mut desde, mut hasta) = (0, letras.len());
    while desde < hasta {
        let medio = (desde + hasta) / 2;
        let t: String = std::iter::once('…').chain(letras[medio..].iter().copied()).collect();
        if l.ancho_texto(&t, estilo) <= ancho { hasta = medio } else { desde = medio + 1 }
    }
    std::iter::once('…').chain(letras[desde..].iter().copied()).collect()
}
