//! Menú emergente al estilo de Windows 11, dibujado dentro de la ventana.
use crate::lienzo::{Estilo, Lienzo, Rect};
use crate::tema;
use crate::ventana::Ventana;

const ALTO: f32 = 24.0;
const SEPARADOR: f32 = 7.0;
const MARGEN: f32 = 3.0;
const SANGRIA: f32 = 36.0;

pub enum Elemento {
    Item { id: u32, texto: String, habilitado: bool, negrita: bool, marcado: bool },
    Separador,
}

impl Elemento {
    pub fn item(id: u32, texto: impl Into<String>) -> Elemento {
        Elemento::Item { id, texto: texto.into(), habilitado: true, negrita: false, marcado: false }
    }
    pub fn si(mut self, v: bool) -> Elemento {
        if let Elemento::Item { habilitado, .. } = &mut self {
            *habilitado = v;
        }
        self
    }
    pub fn destacado(mut self) -> Elemento {
        if let Elemento::Item { negrita, .. } = &mut self {
            *negrita = true;
        }
        self
    }
    pub fn marca(mut self, v: bool) -> Elemento {
        if let Elemento::Item { marcado, .. } = &mut self {
            *marcado = v;
        }
        self
    }
    fn alto(&self) -> f32 {
        match self {
            Elemento::Item { .. } => ALTO,
            Elemento::Separador => SEPARADOR,
        }
    }
}

pub enum Clic {
    Elegido(u32),
    /// Dentro del menú pero sobre nada elegible.
    Dentro,
    Fuera,
}

pub struct Menu {
    elementos: Vec<Elemento>,
    origen: (f32, f32),
    rect: Rect,
    sobre: Option<usize>,
}

impl Menu {
    pub fn nuevo(x: f32, y: f32, elementos: Vec<Elemento>) -> Menu {
        Menu { elementos, origen: (x, y), rect: Rect::default(), sobre: None }
    }

    fn filas(&self) -> impl Iterator<Item = (usize, &Elemento, Rect)> {
        let mut y = self.rect.y + MARGEN;
        self.elementos.iter().enumerate().map(move |(i, e)| {
            let r = Rect::new(self.rect.x, y, self.rect.w, e.alto());
            y += e.alto();
            (i, e, r)
        })
    }

    pub fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        let letra = Estilo::new(12.0);
        let mut ancho: f32 = 90.0;
        let mut alto = 2.0 * MARGEN;
        for e in &self.elementos {
            alto += e.alto();
            if let Elemento::Item { texto, .. } = e {
                ancho = ancho.max(l.ancho_texto(texto, letra));
            }
        }
        let ancho = (ancho + 111.0).ceil();
        let x = self.origen.0.min(v.ancho - ancho - 4.0).max(4.0);
        let y = if self.origen.1 + alto > v.alto - 4.0 { (self.origen.1 - alto).max(4.0) } else { self.origen.1 };
        self.rect = Rect::new(x, y, ancho, alto);

        // Sombra
        for i in (1..=12).rev() {
            let d = i as f32;
            let s = Rect::new(x - d, y - d + 5.0, ancho + 2.0 * d, alto + 2.0 * d);
            l.redondo(s, 8.0 + d, crate::Color::alfa(0, 0.010));
        }
        l.redondo(self.rect, 8.0, tema::EMERGENTE);
        l.contorno(self.rect, 8.0, tema::BORDE_TARJETA);

        for (i, e, r) in self.filas() {
            match e {
                Elemento::Separador => {
                    let y = (r.y + r.h / 2.0).floor() + 0.5;
                    l.linea(r.x + 4.0, y, r.derecha() - 4.0, y, tema::BORDE_TARJETA, 1.0);
                }
                Elemento::Item { texto, habilitado, negrita, marcado, .. } => {
                    if self.sobre == Some(i) && *habilitado {
                        l.redondo(Rect::new(r.x + 4.0, r.y, r.w - 8.0, r.h), 4.0, tema::RESALTE);
                    }
                    let c = if *habilitado { tema::TINTA } else { tema::TINTA_APAGADA };
                    let estilo = if *negrita { letra.negrita() } else { letra };
                    l.texto(texto, Rect::new(r.x + SANGRIA, r.y, r.w - SANGRIA - 12.0, r.h), estilo, c);
                    if *marcado {
                        l.icono('\u{E73E}', Rect::new(r.x + 10.0, r.y, 20.0, r.h), 12.0, c);
                    }
                }
            }
        }
    }

    pub fn mover(&mut self, x: f32, y: f32) -> bool {
        let nuevo = self.filas().find(|(_, e, r)| matches!(e, Elemento::Item { .. }) && r.contiene(x, y)).map(|f| f.0);
        let cambio = nuevo != self.sobre;
        self.sobre = nuevo;
        cambio
    }

    pub fn clic(&self, x: f32, y: f32) -> Clic {
        if !self.rect.contiene(x, y) {
            return Clic::Fuera;
        }
        for (_, e, r) in self.filas() {
            if let Elemento::Item { id, habilitado: true, .. } = e
                && r.contiene(x, y)
            {
                return Clic::Elegido(*id);
            }
        }
        Clic::Dentro
    }

    /// Flechas e Intro. Devuelve el elegido al pulsar Intro.
    pub fn tecla(&mut self, vk: u16) -> Option<u32> {
        const INTRO: u16 = 0x0D;
        const ARRIBA: u16 = 0x26;
        const ABAJO: u16 = 0x28;
        let elegibles: Vec<usize> = self
            .elementos
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, Elemento::Item { habilitado: true, .. }))
            .map(|(i, _)| i)
            .collect();
        let n = elegibles.len();
        if n == 0 {
            return None;
        }
        let actual = self.sobre.and_then(|s| elegibles.iter().position(|&i| i == s));
        match vk {
            ABAJO => self.sobre = Some(elegibles[actual.map_or(0, |a| (a + 1) % n)]),
            ARRIBA => self.sobre = Some(elegibles[actual.map_or(n - 1, |a| (a + n - 1) % n)]),
            INTRO => {
                if let Some(Elemento::Item { id, .. }) = self.sobre.map(|i| &self.elementos[i]) {
                    return Some(*id);
                }
            }
            _ => {}
        }
        None
    }
}
