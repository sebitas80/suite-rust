//! Un mapa de píxeles y lo que se le puede hacer: eso es cada capa de la imagen.
use kit::imagenes::{self, Pixeles};

/// Color premultiplicado 0xAARRGGBB (en memoria B, G, R, A, como lo quiere Windows).
pub type Color = u32;

pub const TRANSPARENTE: Color = 0;
pub const BLANCO: Color = 0xFFFF_FFFF;

pub fn opaco(rgb: u32) -> Color {
    0xFF00_0000 | rgb
}

/// Multiplica los cuatro canales por `k`/255.
pub fn atenuar(c: Color, k: u8) -> Color {
    match k {
        255 => c,
        0 => 0,
        _ => {
            let canal = |n: u32| (((c >> n) & 255) * k as u32 + 127) / 255;
            canal(24) << 24 | canal(16) << 16 | canal(8) << 8 | canal(0)
        }
    }
}

/// `arriba` encima de `abajo` (los dos premultiplicados).
pub fn sobre(abajo: Color, arriba: Color) -> Color {
    match arriba >> 24 {
        255 => arriba,
        0 => abajo,
        a => arriba + atenuar(abajo, (255 - a) as u8),
    }
}

/// Un rectángulo en píxeles; el borde derecho y el de abajo quedan fuera.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Zona {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Zona {
    pub fn nueva(x: i32, y: i32, ancho: i32, alto: i32) -> Zona {
        Zona { x0: x, y0: y, x1: x + ancho, y1: y + alto }
    }

    /// La caja de unos puntos, con `margen` alrededor.
    pub fn de_puntos(puntos: &[(f32, f32)], margen: f32) -> Zona {
        if puntos.is_empty() {
            return Zona::default();
        }
        let mut c = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in puntos {
            c = (c.0.min(p.0), c.1.min(p.1), c.2.max(p.0), c.3.max(p.1));
        }
        Zona { x0: (c.0 - margen).floor() as i32, y0: (c.1 - margen).floor() as i32, x1: (c.2 + margen).ceil() as i32 + 1, y1: (c.3 + margen).ceil() as i32 + 1 }
    }

    pub fn vacia(self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn ancho(self) -> i32 {
        (self.x1 - self.x0).max(0)
    }

    pub fn alto(self) -> i32 {
        (self.y1 - self.y0).max(0)
    }

    pub fn unir(self, o: Zona) -> Zona {
        if self.vacia() {
            o
        } else if o.vacia() {
            self
        } else {
            Zona { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
        }
    }

    pub fn cortar(self, o: Zona) -> Zona {
        Zona { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }

    pub fn contiene(self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    pub fn corrida(self, dx: i32, dy: i32) -> Zona {
        Zona { x0: self.x0 + dx, y0: self.y0 + dy, x1: self.x1 + dx, y1: self.y1 + dy }
    }
}

#[derive(Clone, PartialEq)]
pub struct Mapa {
    pub ancho: i32,
    pub alto: i32,
    pub px: Vec<Color>,
}

impl Mapa {
    pub fn nuevo(ancho: i32, alto: i32, color: Color) -> Mapa {
        let (ancho, alto) = (ancho.max(1), alto.max(1));
        Mapa { ancho, alto, px: vec![color; ancho as usize * alto as usize] }
    }

    pub fn de_pixeles(p: &Pixeles) -> Mapa {
        let px = p.datos.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Mapa { ancho: p.ancho as i32, alto: p.alto as i32, px }
    }

    pub fn a_pixeles(&self) -> Pixeles {
        let datos = self.px.iter().flat_map(|c| c.to_le_bytes()).collect();
        Pixeles { ancho: self.ancho as u32, alto: self.alto as u32, datos }
    }

    pub fn entera(&self) -> Zona {
        Zona::nueva(0, 0, self.ancho, self.alto)
    }

    pub fn indice(&self, x: i32, y: i32) -> usize {
        y as usize * self.ancho as usize + x as usize
    }

    pub fn en(&self, x: i32, y: i32) -> Option<Color> {
        self.entera().contiene(x, y).then(|| self.px[self.indice(x, y)])
    }

    /// Una parte de la imagen; lo que caiga fuera sale transparente.
    pub fn copiar(&self, z: Zona) -> Mapa {
        let mut r = Mapa::nuevo(z.ancho(), z.alto(), TRANSPARENTE);
        let c = z.cortar(self.entera());
        if c.vacia() {
            return r;
        }
        let n = c.ancho() as usize;
        for y in c.y0..c.y1 {
            let (de, a) = (self.indice(c.x0, y), r.indice(c.x0 - z.x0, y - z.y0));
            r.px[a..a + n].copy_from_slice(&self.px[de..de + n]);
        }
        r
    }

    /// Pega `otro` con su esquina en (x, y). Con `mezclar` se respeta su transparencia.
    pub fn pegar(&mut self, otro: &Mapa, x: i32, y: i32, mezclar: bool) -> Zona {
        let z = Zona::nueva(x, y, otro.ancho, otro.alto).cortar(self.entera());
        if z.vacia() {
            return z;
        }
        for yy in z.y0..z.y1 {
            for xx in z.x0..z.x1 {
                let c = otro.px[otro.indice(xx - x, yy - y)];
                let i = self.indice(xx, yy);
                self.px[i] = if mezclar { sobre(self.px[i], c) } else { c };
            }
        }
        z
    }

    pub fn rellenar(&mut self, z: Zona, color: Color) {
        let z = z.cortar(self.entera());
        if z.vacia() {
            return;
        }
        for y in z.y0..z.y1 {
            let i = self.indice(z.x0, y);
            self.px[i..i + z.ancho() as usize].fill(color);
        }
    }

    /// El balde: cambia la mancha del mismo color que contiene a (x, y). Devuelve lo que tocó.
    pub fn inundar(&mut self, x: i32, y: i32, color: Color) -> Zona {
        let Some(viejo) = self.en(x, y) else { return Zona::default() };
        let mut tocado = Zona::default();
        if viejo == color {
            return tocado;
        }
        let mut pila = vec![(x, y)];
        while let Some((x, y)) = pila.pop() {
            if self.px[self.indice(x, y)] != viejo {
                continue;
            }
            let (mut a, mut b) = (x, x);
            while a > 0 && self.px[self.indice(a - 1, y)] == viejo {
                a -= 1;
            }
            while b + 1 < self.ancho && self.px[self.indice(b + 1, y)] == viejo {
                b += 1;
            }
            let i = self.indice(a, y);
            self.px[i..i + (b - a + 1) as usize].fill(color);
            tocado = tocado.unir(Zona { x0: a, y0: y, x1: b + 1, y1: y + 1 });
            for vecina in [y - 1, y + 1] {
                if vecina < 0 || vecina >= self.alto {
                    continue;
                }
                // Se anota un solo punto por cada tramo de la fila de al lado.
                let mut dentro = false;
                for xx in a..=b {
                    let es = self.px[self.indice(xx, vecina)] == viejo;
                    if es && !dentro {
                        pila.push((xx, vecina));
                    }
                    dentro = es;
                }
            }
        }
        tocado
    }

    /// Gira cuartos de vuelta en el sentido del reloj.
    pub fn girar(&self, cuartos: u32) -> Mapa {
        let (w, h) = (self.ancho, self.alto);
        let (nw, nh) = if cuartos % 2 == 1 { (h, w) } else { (w, h) };
        let mut r = Mapa::nuevo(nw, nh, TRANSPARENTE);
        for y in 0..h {
            for x in 0..w {
                let (a, b) = match cuartos % 4 {
                    1 => (h - 1 - y, x),
                    2 => (w - 1 - x, h - 1 - y),
                    3 => (y, w - 1 - x),
                    _ => (x, y),
                };
                let i = r.indice(a, b);
                r.px[i] = self.px[self.indice(x, y)];
            }
        }
        r
    }

    pub fn voltear(&self, horizontal: bool) -> Mapa {
        let mut r = self.clone();
        for y in 0..self.alto {
            for x in 0..self.ancho {
                let (a, b) = if horizontal { (self.ancho - 1 - x, y) } else { (x, self.alto - 1 - y) };
                r.px[self.indice(x, y)] = self.px[self.indice(a, b)];
            }
        }
        r
    }

    /// Estira la imagen a otro tamaño.
    pub fn escalar(&self, ancho: i32, alto: i32) -> Mapa {
        let (ancho, alto) = (ancho.max(1), alto.max(1));
        if ancho == self.ancho && alto == self.alto {
            return self.clone();
        }
        match imagenes::escalar(&self.a_pixeles(), ancho as u32, alto as u32) {
            Ok(p) => Mapa::de_pixeles(&p),
            Err(_) => self.copiar(Zona::nueva(0, 0, ancho, alto)),
        }
    }

    /// Inclina `h` grados en horizontal y `v` en vertical; lo que queda libre va de `fondo`.
    pub fn sesgar(&self, h: f32, v: f32, fondo: Color) -> Mapa {
        let horizontal = self.sesgar_filas(h, fondo);
        horizontal.girar(1).sesgar_filas(-v, fondo).girar(3)
    }

    fn sesgar_filas(&self, grados: f32, fondo: Color) -> Mapa {
        let t = grados.clamp(-89.0, 89.0).to_radians().tan();
        let extra = (t.abs() * (self.alto - 1) as f32).round() as i32;
        if extra == 0 {
            return self.clone();
        }
        let mut r = Mapa::nuevo(self.ancho + extra, self.alto, fondo);
        for y in 0..self.alto {
            let corrida = (t * y as f32).round() as i32 + if t < 0.0 { extra } else { 0 };
            let (de, a) = (self.indice(0, y), r.indice(corrida.clamp(0, extra), y));
            r.px[a..a + self.ancho as usize].copy_from_slice(&self.px[de..de + self.ancho as usize]);
        }
        r
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mezcla_premultiplicada() {
        assert_eq!(sobre(BLANCO, TRANSPARENTE), BLANCO);
        assert_eq!(sobre(BLANCO, opaco(0x102030)), opaco(0x102030));
        assert_eq!(sobre(BLANCO, 0x8000_0000), 0xFF7F_7F7F);
    }

    #[test]
    fn balde_solo_la_mancha() {
        let mut m = Mapa::nuevo(10, 10, BLANCO);
        m.rellenar(Zona::nueva(4, 0, 1, 10), opaco(0));
        let z = m.inundar(0, 0, opaco(0xFF0000));
        assert_eq!(z, Zona::nueva(0, 0, 4, 10));
        assert_eq!(m.en(3, 9), Some(opaco(0xFF0000)));
        assert_eq!(m.en(5, 5), Some(BLANCO));
    }

    #[test]
    fn girar_y_voltear() {
        let mut m = Mapa::nuevo(3, 2, BLANCO);
        m.px[0] = opaco(0);
        let g = m.girar(1);
        assert_eq!((g.ancho, g.alto), (2, 3));
        assert_eq!(g.en(1, 0), Some(opaco(0)));
        assert_eq!(g.girar(3).px, m.px);
        assert_eq!(m.voltear(true).en(2, 0), Some(opaco(0)));
        assert_eq!(m.voltear(false).en(0, 1), Some(opaco(0)));
    }

    #[test]
    fn pegar_fuera_de_borde_se_recorta() {
        let mut m = Mapa::nuevo(4, 4, BLANCO);
        let z = m.pegar(&Mapa::nuevo(4, 4, opaco(0)), 2, 2, true);
        assert_eq!(z, Zona::nueva(2, 2, 2, 2));
        assert_eq!(m.copiar(Zona::nueva(3, 3, 2, 2)).px, vec![opaco(0), TRANSPARENTE, TRANSPARENTE, TRANSPARENTE]);
    }
}
