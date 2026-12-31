//! Piezas comunes: zonas sensibles, botones, deslizadores y barra de desplazamiento.
use crate::lienzo::{Color, Estilo, Lienzo, Rect};
use crate::tema::{self, Paleta};

/// Rectángulos que responden al puntero, anotados mientras se pinta.
pub struct Zonas<Z> {
    lista: Vec<(Rect, Z)>,
    pub sobre: Option<Z>,
}

impl<Z: Copy + PartialEq> Default for Zonas<Z> {
    fn default() -> Self {
        Zonas { lista: Vec::new(), sobre: None }
    }
}

impl<Z: Copy + PartialEq> Zonas<Z> {
    pub fn limpiar(&mut self) {
        self.lista.clear();
    }
    pub fn poner(&mut self, r: Rect, z: Z) {
        self.lista.push((r, z));
    }
    /// La última anotada es la que está encima.
    pub fn en(&self, x: f32, y: f32) -> Option<Z> {
        self.lista.iter().rev().find(|(r, _)| r.contiene(x, y)).map(|p| p.1)
    }
    pub fn rect(&self, z: Z) -> Option<Rect> {
        self.lista.iter().rev().find(|p| p.1 == z).map(|p| p.0)
    }
    /// Devuelve si cambió lo que está bajo el puntero.
    pub fn mover(&mut self, x: f32, y: f32) -> bool {
        let z = self.en(x, y);
        let cambio = z != self.sobre;
        self.sobre = z;
        cambio
    }
    pub fn encima(&self, z: Z) -> bool {
        self.sobre == Some(z)
    }
    /// Anota la zona y pinta su resalte si tiene el puntero encima.
    pub fn boton(&mut self, l: &Lienzo, r: Rect, z: Z, habilitado: bool, p: Paleta) {
        if habilitado {
            if self.encima(z) {
                l.redondo(r, 4.0, p.resalte);
            }
            self.poner(r, z);
        }
    }
}

/// Deslizador horizontal de Windows 11; `v` de 0 a 1.
pub fn deslizador(l: &Lienzo, r: Rect, v: f32, acento: Color, aro: Color, resto: Color, sobre: bool) {
    let v = v.clamp(0.0, 1.0);
    let y = (r.y + r.h / 2.0).floor();
    let (x0, ancho) = (r.x + 10.0, r.w - 20.0);
    l.redondo(Rect::new(x0 - 8.0, y - 2.0, ancho + 16.0, 4.0), 2.0, resto);
    l.redondo(Rect::new(x0 - 8.0, y - 2.0, 8.0 + ancho * v, 4.0), 2.0, acento);
    let x = x0 + ancho * v;
    l.circulo(x, y, 10.0, aro, None);
    l.circulo(x, y, if sobre { 7.0 } else { 6.0 }, acento, None);
}

/// Deslizador de valores con signo: se llena desde el centro.
pub fn deslizador_centrado(l: &Lienzo, r: Rect, v: f32, acento: Color, aro: Color, resto: Color, sobre: bool) {
    let v = v.clamp(0.0, 1.0);
    let y = (r.y + r.h / 2.0).floor();
    let (x0, ancho) = (r.x + 10.0, r.w - 20.0);
    l.redondo(Rect::new(x0 - 8.0, y - 2.0, ancho + 16.0, 4.0), 2.0, resto);
    let (centro, x) = (x0 + ancho / 2.0, x0 + ancho * v);
    l.rellenar(Rect::new(centro.min(x), y - 2.0, (x - centro).abs(), 4.0), acento);
    l.circulo(x, y, 10.0, aro, None);
    l.circulo(x, y, if sobre { 7.0 } else { 6.0 }, acento, None);
}

/// Interruptor de Windows 11 (40×20 dentro de `r`).
pub fn interruptor(l: &Lienzo, r: Rect, si: bool, sobre: bool, acento: Color) {
    let c = Rect::new(r.x, (r.y + (r.h - 20.0) / 2.0).floor(), 40.0, 20.0);
    let radio = if sobre { 7.0 } else { 6.0 };
    if si {
        l.redondo(c, 10.0, acento);
        l.circulo(c.x + 30.0, c.y + 10.0, radio, tema::TARJETA, None);
    } else {
        l.redondo(c, 10.0, if sobre { tema::RESALTE } else { Color::alfa(0, 0.0) });
        l.contorno(c, 10.0, tema::TINTA_APAGADA);
        l.circulo(c.x + 10.0, c.y + 10.0, radio, tema::TINTA_SUAVE, None);
    }
}

/// Botón de opción redondo, centrado en (x, y).
pub fn radio(l: &Lienzo, x: f32, y: f32, si: bool, sobre: bool, acento: Color) {
    if si {
        l.circulo(x, y, 10.0, acento, None);
        l.circulo(x, y, if sobre { 6.0 } else { 5.0 }, tema::TARJETA, None);
    } else {
        l.circulo(x, y, 9.5, if sobre { tema::RESALTE } else { tema::TARJETA }, None);
        l.circulo(x, y, 9.5, tema::TINTA_APAGADA, Some(1.0));
    }
}

/// Botón con texto; con `acento` es el destacado (relleno de color).
pub fn boton(l: &Lienzo, r: Rect, texto: &str, sobre: bool, acento: Option<Color>) {
    match acento {
        Some(a) => {
            l.redondo(r, 4.0, Color { a: if sobre { 0.9 } else { 1.0 }, ..a });
            l.texto(texto, r, Estilo::new(14.0).centro(), tema::TARJETA);
        }
        None => {
            l.redondo(r, 4.0, if sobre { tema::FONDO } else { tema::TARJETA });
            l.contorno(r, 4.0, tema::BORDE_TARJETA);
            l.texto(texto, r, Estilo::new(14.0).centro(), tema::TINTA);
        }
    }
}

/// Lista desplegable cerrada: el valor elegido y la flechita.
pub fn desplegable(l: &Lienzo, r: Rect, texto: &str, sobre: bool) {
    l.redondo(r, 4.0, if sobre { tema::FONDO } else { tema::TARJETA });
    l.contorno(r, 4.0, tema::BORDE_TARJETA);
    l.texto(texto, Rect::new(r.x + 11.0, r.y, r.w - 40.0, r.h), Estilo::new(14.0), tema::TINTA);
    l.icono('\u{E70D}', Rect::new(r.derecha() - 30.0, r.y, 22.0, r.h), 12.0, tema::TINTA_SUAVE);
}

/// Fondo de una fila de ajustes (tarjeta de Configuración).
pub fn tarjeta(l: &Lienzo, r: Rect) {
    l.redondo(r, 4.0, tema::TARJETA);
    l.contorno(r, 4.0, tema::BORDE_TARJETA);
}

/// El valor (0 a 1) que corresponde a una posición del puntero.
pub fn valor_en(r: Rect, x: f32) -> f32 {
    ((x - r.x - 10.0) / (r.w - 20.0).max(1.0)).clamp(0.0, 1.0)
}

/// Barra de desplazamiento vertical: fina, y ancha con flechas al acercarse.
#[derive(Default, Clone, Copy)]
pub struct Desplazamiento {
    pub pos: f32,
    contenido: f32,
    vista: Rect,
    /// Dónde se agarró el control mientras se arrastra.
    agarre: Option<f32>,
    pub sobre: bool,
}

impl Desplazamiento {
    pub fn ajustar(&mut self, vista: Rect, contenido: f32) {
        self.vista = vista;
        self.contenido = contenido;
        self.pos = self.pos.clamp(0.0, self.maximo());
    }
    pub fn maximo(&self) -> f32 {
        (self.contenido - self.vista.h).max(0.0)
    }
    pub fn ir(&mut self, pos: f32) -> bool {
        let nuevo = pos.clamp(0.0, self.maximo()).round();
        let cambio = nuevo != self.pos;
        self.pos = nuevo;
        cambio
    }
    pub fn rueda(&mut self, pasos: f32) -> bool {
        self.ir(self.pos - pasos * 100.0)
    }
    /// Desplaza lo justo para que se vea la franja `y..y+h` (en coordenadas del contenido).
    pub fn mostrar(&mut self, y: f32, h: f32) {
        if y < self.pos {
            self.ir(y);
        } else if y + h > self.pos + self.vista.h {
            self.ir(y + h - self.vista.h);
        }
    }
    fn pista(&self) -> Rect {
        Rect::new(self.vista.derecha() - 14.0, self.vista.y + 2.0, 14.0, self.vista.h - 4.0)
    }
    fn pulgar(&self) -> Rect {
        let p = self.pista();
        let h = (p.h * self.vista.h / self.contenido.max(1.0)).clamp(24.0_f32.min(p.h), p.h);
        let y = p.y + (p.h - h) * self.pos / self.maximo().max(1.0);
        Rect::new(p.x, y, p.w, h)
    }
    pub fn pintar(&self, l: &Lienzo, c: Color) {
        if self.maximo() <= 0.0 {
            return;
        }
        let t = self.pulgar();
        let ancho = if self.sobre || self.agarre.is_some() { 6.0 } else { 2.0 };
        l.redondo(Rect::new(t.derecha() - 4.0 - ancho, t.y, ancho, t.h), ancho / 2.0, c);
    }
    /// ¿El clic fue en la barra? Entonces se arrastra o salta una página.
    pub fn pulsar(&mut self, x: f32, y: f32) -> bool {
        if self.maximo() <= 0.0 || !self.pista().contiene(x, y) {
            return false;
        }
        let t = self.pulgar();
        if t.contiene(x, y) {
            self.agarre = Some(y - t.y);
        } else {
            self.ir(self.pos + if y < t.y { -self.vista.h } else { self.vista.h });
        }
        true
    }
    pub fn mover(&mut self, x: f32, y: f32) -> bool {
        if let Some(a) = self.agarre {
            let (p, t) = (self.pista(), self.pulgar());
            let k = (y - a - p.y) / (p.h - t.h).max(1.0);
            self.ir(k * self.maximo());
            return true;
        }
        let antes = self.sobre;
        self.sobre = self.maximo() > 0.0 && self.pista().contiene(x, y);
        antes != self.sobre
    }
    pub fn soltar(&mut self) {
        self.agarre = None;
    }
    pub fn arrastrando(&self) -> bool {
        self.agarre.is_some()
    }
}
