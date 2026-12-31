//! Una página es una lista de filas: interruptores, listas, deslizadores, botones, enlaces a otras
//! páginas o a la Configuración de Windows. Acá están los tipos y los atajos para armarlas.
use crate::cambios::{self, Raiz};
use std::rc::Rc;

pub enum Control {
    /// Un título de grupo, sin tarjeta.
    Grupo,
    Interruptor(bool, Rc<dyn Fn(bool)>),
    /// Opciones y cuál está elegida.
    Lista(Vec<String>, Option<usize>, Rc<dyn Fn(usize)>),
    /// Mínimo, máximo, valor y lo que se escribe detrás.
    Deslizador(i32, i32, i32, &'static str, Rc<dyn Fn(i32)>),
    /// Un campo que se aplica con Entrar.
    Texto(String, Rc<dyn Fn(String)>),
    Boton(String, Rc<dyn Fn()>),
    Valor(String),
    /// Otra página de esta app.
    Pagina(String),
    /// La misma página en la Configuración de Windows.
    Original(String),
    /// Cuánto de algo está usado (0 a 1) y lo que se escribe al lado.
    Barra(f32, String),
}

pub struct Fila {
    pub icono: char,
    pub titulo: String,
    pub detalle: String,
    pub control: Control,
}

fn fila(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, control: Control) -> Fila {
    Fila { icono, titulo: titulo.into(), detalle: detalle.into(), control }
}

pub fn grupo(titulo: impl Into<String>) -> Fila {
    fila(' ', titulo, "", Control::Grupo)
}

pub fn interruptor(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, si: bool, f: impl Fn(bool) + 'static) -> Fila {
    fila(icono, titulo, detalle, Control::Interruptor(si, Rc::new(f)))
}

pub fn lista(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, opciones: Vec<String>, elegida: Option<usize>, f: impl Fn(usize) + 'static) -> Fila {
    fila(icono, titulo, detalle, Control::Lista(opciones, elegida, Rc::new(f)))
}
