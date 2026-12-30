//! Cuadro "Cambiar el tamaño de la imagen".
use crate::{CAJA, PALETA, TEXTO};
use kit::campo::Campo;
use kit::controles::Zonas;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};
use windows::Win32::Foundation::HWND;

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Ancho,
    Alto,
    Mantener,
    Guardar,
    Cancelar,
}

pub struct Redimensionar {
    original: (u32, u32),
    ancho: Campo,
    alto: Campo,
    mantener: bool,
}

fn campo(n: u32) -> Campo {
    let texto = n.to_string();
    let mut c = Campo::default();
    c.poner(&texto, texto.len());
    c
}

impl Redimensionar {
    pub fn nuevo(ancho: u32, alto: u32) -> Redimensionar {
        let mut a = campo(ancho);
        a.enfocado = true;
        Redimensionar { original: (ancho, alto), ancho: a, alto: campo(alto), mantener: true }
    }

    pub fn medidas(&self) -> Option<(u32, u32)> {
        let leer = |c: &Campo| c.cadena().trim().parse::<u32>().ok().filter(|n| (1..=30000).contains(n));
        Some((leer(&self.ancho)?, leer(&self.alto)?))
    }

    /// Al escribir un lado, el otro acompaña si se mantiene la proporción.
    fn acompanar(&mut self) {
        if !self.mantener {
            return;
        }
        let (w, h) = self.original;
        let (origen, destino, a, b) = if self.ancho.enfocado { (&self.ancho, &mut self.alto, w, h) } else { (&self.alto, &mut self.ancho, h, w) };
        if let Ok(n) = origen.cadena().parse::<u32>() {
            let otro = ((n as u64 * b as u64 + a as u64 / 2) / a.max(1) as u64).max(1) as u32;
            let texto = otro.to_string();
            destino.poner(&texto, texto.len());
        }
    }

    pub fn caracter(&mut self, c: char) {
        if c.is_ascii_digit() {
            if self.ancho.enfocado { self.ancho.caracter(c) } else { self.alto.caracter(c) }
            self.acompanar();
        }
    }

    pub fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, v: HWND) {
        if vk == 0x09 {
            self.activar(if self.ancho.enfocado { Z::Alto } else { Z::Ancho });
            return;
        }
        if self.ancho.enfocado { self.ancho.tecla(vk, ctrl, mayus, v) } else { self.alto.tecla(vk, ctrl, mayus, v) }
        if matches!(vk, 0x08 | 0x2E | 0x56) {
            self.acompanar();
        }
    }

    pub fn activar(&mut self, z: Z) {
        match z {
            Z::Ancho | Z::Alto => {
                self.ancho.enfocado = z == Z::Ancho;
                self.alto.enfocado = z == Z::Alto;
            }
            Z::Mantener => self.mantener = !self.mantener,
            _ => {}
        }
    }

    pub fn pintar(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>) {
        // Nada de lo de atrás responde mientras está abierto.
        zonas.limpiar();
        l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), Color::alfa(0, 0.45));
        let r = Rect::new((v.ancho - 360.0) / 2.0, (v.alto - 260.0) / 2.0, 360.0, 260.0);
        l.redondo(r, 8.0, Color::rgb(0x2B2B2B));
        l.contorno(r, 8.0, Color::rgb(0x454545));
        l.texto("Cambiar el tamaño de la imagen", Rect::new(r.x + 24.0, r.y + 16.0, r.w - 48.0, 28.0), Estilo::new(20.0).negrita(), TEXTO);
        for (i, (z, t)) in [(Z::Ancho, "Ancho (px)"), (Z::Alto, "Alto (px)")].into_iter().enumerate() {
            let x = r.x + 24.0 + i as f32 * 164.0;
            l.texto(t, Rect::new(x, r.y + 62.0, 148.0, 20.0), Estilo::new(14.0), TEXTO);
            let caja = Rect::new(x, r.y + 86.0, 148.0, 32.0);
            l.redondo(caja, 4.0, CAJA);
            let c = if z == Z::Ancho { &mut self.ancho } else { &mut self.alto };
            if c.enfocado {
                l.rellenar(Rect::new(caja.x + 2.0, caja.abajo() - 2.0, caja.w - 4.0, 2.0), tema::acento_en_oscuro());
            }
            c.pintar_en(l, Rect::new(caja.x + 10.0, caja.y, caja.w - 20.0, caja.h), "", tema::acento_en_oscuro(), tema::OSCURO);
            zonas.poner(caja, crate::Z::Dialogo(z));
        }
        let casilla = Rect::new(r.x + 24.0, r.y + 140.0, 20.0, 20.0);
        if self.mantener {
            l.redondo(casilla, 4.0, tema::acento_en_oscuro());
            l.icono('\u{E73E}', casilla, 12.0, Color::rgb(0));
        } else {
            l.contorno(casilla, 4.0, Color::rgb(0x9D9D9D));
        }
        l.texto("Mantener la relación de aspecto", Rect::new(r.x + 54.0, casilla.y, 260.0, 20.0), Estilo::new(14.0), TEXTO);
        zonas.poner(Rect::new(casilla.x, casilla.y, 290.0, 20.0), crate::Z::Dialogo(Z::Mantener));
        for (i, (z, t)) in [(Z::Guardar, "Guardar"), (Z::Cancelar, "Cancelar")].into_iter().enumerate() {
            let caja = Rect::new(r.x + 24.0 + i as f32 * 160.0, r.abajo() - 56.0, 152.0, 32.0);
            let principal = z == Z::Guardar;
            l.redondo(caja, 4.0, if principal { tema::acento_en_oscuro() } else { CAJA });
            zonas.boton(l, caja, crate::Z::Dialogo(z), true, PALETA);
            l.texto(t, caja, Estilo::new(14.0).centro(), if principal { Color::rgb(0) } else { TEXTO });
        }
    }
}
