//! Los cuadros propios: nueva lista, cambiar nombre, abrir dirección y editar información.
use crate::biblioteca::Pista;
use kit::campo::Campo;
use kit::controles::Zonas;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;

pub enum Tipo {
    NuevaLista(Vec<PathBuf>),
    Renombrar(String),
    Url,
    Editar(Pista),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Campo(usize),
    Aceptar,
    Cancelar,
}

pub struct Dialogo {
    pub tipo: Tipo,
    pub campos: Vec<(&'static str, Campo)>,
}

fn campo(texto: &str) -> Campo {
    let mut c = Campo::default();
    c.poner(texto, texto.chars().count());
    c
}

impl Dialogo {
    fn con(tipo: Tipo, campos: &[(&'static str, &str)]) -> Dialogo {
        let mut campos: Vec<(&'static str, Campo)> = campos.iter().map(|(t, v)| (*t, campo(v))).collect();
        if let Some(c) = campos.first_mut() {
            c.1.enfocado = true;
        }
        Dialogo { tipo, campos }
    }

    pub fn url() -> Dialogo {
        Dialogo::con(Tipo::Url, &[("Escribe la dirección URL de un archivo multimedia", "")])
    }

    pub fn nueva_lista(rutas: Vec<PathBuf>) -> Dialogo {
        Dialogo::con(Tipo::NuevaLista(rutas), &[("Nombre de la lista", "Lista de reproducción sin título")])
    }

    pub fn renombrar(nombre: String) -> Dialogo {
        let v = nombre.clone();
        Dialogo::con(Tipo::Renombrar(nombre), &[("Nombre de la lista", &v)])
    }

    pub fn editar(p: Pista) -> Dialogo {
        let numero = |n: u32| if n == 0 { String::new() } else { n.to_string() };
        let (anio, pista) = (numero(p.anio), numero(p.numero));
        let valores = [p.titulo.clone(), p.artista.clone(), p.album.clone(), p.genero.clone(), anio, pista];
        let campos: Vec<(&'static str, &str)> = ["Título", "Artista", "Álbum", "Género", "Año", "Número de pista"].into_iter().zip(valores.iter().map(String::as_str)).collect();
        Dialogo::con(Tipo::Editar(p), &campos)
    }

    fn foco(&self) -> usize {
        self.campos.iter().position(|c| c.1.enfocado).unwrap_or(0)
    }

    fn enfocar(&mut self, i: usize) {
        for (n, c) in self.campos.iter_mut().enumerate() {
            c.1.enfocado = n == i;
        }
    }

    pub fn clic(&mut self, i: usize, x: f32) {
        self.enfocar(i);
        if let Some(c) = self.campos.get_mut(i) {
            c.1.clic(x);
        }
    }

    pub fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, ventana: HWND) {
        let (i, n) = (self.foco(), self.campos.len());
        if vk == 0x09 {
            self.enfocar((i + if mayus { n - 1 } else { 1 }) % n);
        } else if let Some(c) = self.campos.get_mut(i) {
            c.1.tecla(vk, ctrl, mayus, ventana);
        }
    }

    pub fn caracter(&mut self, c: char) {
        let i = self.foco();
        // Año y número de pista son solo cifras.
        if matches!(self.tipo, Tipo::Editar(_)) && i >= 4 && !c.is_ascii_digit() {
            return;
        }
        if let Some(campo) = self.campos.get_mut(i) {
            campo.1.caracter(c);
        }
    }

    pub fn pintar(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>, acento: Color) {
        // Nada de lo de atrás responde mientras está abierto.
        zonas.limpiar();
        l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), Color::alfa(0, 0.3));
        let (titulo, aceptar) = match self.tipo {
            Tipo::NuevaLista(_) => ("Nombrar tu lista de reproducción", "Crear"),
            Tipo::Renombrar(_) => ("Cambiar nombre", "Guardar"),
            Tipo::Url => ("Abrir una dirección URL", "Abrir"),
            Tipo::Editar(_) => ("Editar información de la canción", "Guardar"),
        };
        let ancho = 420.0_f32.min(v.ancho - 24.0);
        let alto = 140.0 + self.campos.len() as f32 * 62.0;
        let r = Rect::new(((v.ancho - ancho) / 2.0).round(), ((v.alto - alto) / 2.0).max(8.0).round(), ancho, alto);
        l.redondo(r, 8.0, Color::rgb(0xFFFFFF));
        l.contorno(r, 8.0, Color::rgb(0xD6D6D6));
        l.texto(titulo, Rect::new(r.x + 24.0, r.y + 16.0, r.w - 48.0, 28.0), Estilo::new(20.0).negrita(), crate::TINTA);
        for (i, (t, c)) in self.campos.iter_mut().enumerate() {
            let y = r.y + 56.0 + i as f32 * 62.0;
            l.texto(t, Rect::new(r.x + 24.0, y, r.w - 48.0, 20.0), Estilo::new(14.0), crate::TINTA);
            let caja = Rect::new(r.x + 24.0, y + 22.0, r.w - 48.0, 32.0);
            l.redondo(caja, 4.0, Color::rgb(0xFBFBFB));
            l.contorno(caja, 4.0, crate::BORDE);
            let (linea, grosor) = if c.enfocado { (acento, 2.0) } else { (Color::rgb(0x8A8A8A), 1.0) };
            l.rellenar(Rect::new(caja.x + 1.0, caja.abajo() - grosor, caja.w - 2.0, grosor), linea);
            zonas.poner(caja, crate::Z::Dialogo(Z::Campo(i)));
            c.pintar(l, Rect::new(caja.x + 10.0, caja.y, caja.w - 20.0, caja.h), "", acento);
        }
        let medio = (r.w - 56.0) / 2.0;
        for (i, (z, t)) in [(Z::Aceptar, aceptar), (Z::Cancelar, "Cancelar")].into_iter().enumerate() {
            let caja = Rect::new(r.x + 24.0 + i as f32 * (medio + 8.0), r.abajo() - 56.0, medio, 32.0);
            let principal = z == Z::Aceptar;
            l.redondo(caja, 4.0, if principal { acento } else { Color::rgb(0xFBFBFB) });
            if !principal {
                l.contorno(caja, 4.0, crate::BORDE);
            }
            zonas.boton(l, caja, crate::Z::Dialogo(z), true, tema::CLARO);
            l.texto(t, caja, Estilo::new(14.0).centro(), if principal { Color::rgb(0xFFFFFF) } else { crate::TINTA });
        }
    }
}
