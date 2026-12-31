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

pub fn deslizador(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, rango: (i32, i32), valor: i32, sufijo: &'static str, f: impl Fn(i32) + 'static) -> Fila {
    fila(icono, titulo, detalle, Control::Deslizador(rango.0, rango.1, valor, sufijo, Rc::new(f)))
}

pub fn texto(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, valor: impl Into<String>, f: impl Fn(String) + 'static) -> Fila {
    fila(icono, titulo, detalle, Control::Texto(valor.into(), Rc::new(f)))
}

pub fn boton(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, rotulo: impl Into<String>, f: impl Fn() + 'static) -> Fila {
    fila(icono, titulo, detalle, Control::Boton(rotulo.into(), Rc::new(f)))
}

pub fn valor(icono: char, titulo: impl Into<String>, v: impl Into<String>) -> Fila {
    fila(icono, titulo, "", Control::Valor(v.into()))
}

pub fn pagina(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, id: impl Into<String>) -> Fila {
    fila(icono, titulo, detalle, Control::Pagina(id.into()))
}

/// Lo que solo se puede cambiar (o conviene ver) en la Configuración de Windows.
pub fn original(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, uri: impl Into<String>) -> Fila {
    fila(icono, titulo, detalle, Control::Original(uri.into()))
}

pub fn barra(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, parte: f32, texto: impl Into<String>) -> Fila {
    fila(icono, titulo, detalle, Control::Barra(parte, texto.into()))
}

// ---------- ajustes que son un valor del registro del usuario ----------

/// Interruptor sobre un número de `HKCU` (1 = sí).
pub fn reg(icono: char, titulo: &str, detalle: &str, ruta: &'static str, nombre: &'static str, por_defecto: bool) -> Fila {
    reg_con(icono, titulo, detalle, ruta, nombre, (1, 0), por_defecto, "")
}

/// Como [`reg`], avisando a Windows para que se aplique enseguida.
pub fn reg_avisa(icono: char, titulo: &str, detalle: &str, ruta: &'static str, nombre: &'static str, por_defecto: bool, aviso: &'static str) -> Fila {
    reg_con(icono, titulo, detalle, ruta, nombre, (1, 0), por_defecto, aviso)
}

/// Interruptor con los números que valen "sí" y "no".
pub fn reg_con(icono: char, titulo: &str, detalle: &str, ruta: &'static str, nombre: &'static str, valores: (u32, u32), por_defecto: bool, aviso: &'static str) -> Fila {
    let actual = cambios::leer_u32(Raiz::Usuario, ruta, nombre).map_or(por_defecto, |v| v != valores.1);
    interruptor(icono, titulo, detalle, actual, move |si| {
        cambios::poner_u32(Raiz::Usuario, ruta, nombre, if si { valores.0 } else { valores.1 });
        if !aviso.is_empty() {
            cambios::avisar(aviso);
        }
    })
}

/// Lista sobre un número de `HKCU`, con el valor de cada opción.
pub fn reg_lista(icono: char, titulo: &str, detalle: &str, ruta: &'static str, nombre: &'static str, por_defecto: u32, opciones: &[(&str, u32)], aviso: &'static str) -> Fila {
    let actual = cambios::leer_u32(Raiz::Usuario, ruta, nombre).unwrap_or(por_defecto);
    let elegida = opciones.iter().position(|o| o.1 == actual);
    let numeros: Vec<u32> = opciones.iter().map(|o| o.1).collect();
    lista(icono, titulo, detalle, opciones.iter().map(|o| o.0.to_string()).collect(), elegida, move |i| {
        cambios::poner_u32(Raiz::Usuario, ruta, nombre, numeros[i]);
        if !aviso.is_empty() {
            cambios::avisar(aviso);
        }
    })
}

/// Las cosas de `HKLM` que piden permisos, como interruptor.
pub fn reg_equipo(icono: char, titulo: &str, detalle: &str, ruta: &'static str, nombre: &'static str, valores: (u32, u32), por_defecto: bool) -> Fila {
    let actual = cambios::leer_u32(Raiz::Equipo, ruta, nombre).map_or(por_defecto, |v| v != valores.1);
    interruptor(icono, titulo, format!("{detalle}{}(pide permiso de administrador)", if detalle.is_empty() { "" } else { " " }), actual, move |si| {
        cambios::poner_u32(Raiz::Equipo, ruta, nombre, if si { valores.0 } else { valores.1 });
    })
}

/// Las opciones como `Vec<String>`.
pub fn textos(o: &[&str]) -> Vec<String> {
    o.iter().map(|s| s.to_string()).collect()
}
