//! Máscara de cobertura (de 0 a 255): se rasteriza acá y el color se pone después, así un trazo
//! que pasa dos veces por el mismo lugar no se oscurece.
use crate::mapa::Zona;

pub struct Mascara {
    pub ancho: i32,
    pub alto: i32,
    pub v: Vec<u8>,
    /// Lo que tiene algo escrito.
    pub usada: Zona,
}

impl Mascara {
    pub fn nueva(ancho: i32, alto: i32) -> Mascara {
        Mascara { ancho, alto, v: vec![0; ancho as usize * alto as usize], usada: Zona::default() }
    }

    pub fn entera(&self) -> Zona {
        Zona::nueva(0, 0, self.ancho, self.alto)
    }

    pub fn en(&self, x: i32, y: i32) -> u8 {
        if self.entera().contiene(x, y) { self.v[(y * self.ancho + x) as usize] } else { 0 }
    }

    /// Deja la cobertura más alta entre la que había y `c`.
    pub fn poner(&mut self, x: i32, y: i32, c: u8) {
        if self.entera().contiene(x, y) {
            let v = &mut self.v[(y * self.ancho + x) as usize];
            *v = (*v).max(c);
        }
    }

    /// Suma cobertura (el aerógrafo se va cargando).
    pub fn sumar(&mut self, x: i32, y: i32, c: u8) {
        if self.entera().contiene(x, y) {
            let v = &mut self.v[(y * self.ancho + x) as usize];
            *v = v.saturating_add(c);
        }
    }

    pub fn anotar(&mut self, z: Zona) {
        let z = z.cortar(self.entera());
        self.usada = self.usada.unir(z);
    }

    /// Recorre los píxeles cercanos al segmento; `f` recibe la distancia y devuelve la cobertura.
    pub fn capsula(&mut self, a: (f32, f32), b: (f32, f32), radio: f32, mut f: impl FnMut(i32, i32, f32) -> u8) -> Zona {
        let z = Zona::de_puntos(&[a, b], radio + 1.0).cortar(self.entera());
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let largo = dx * dx + dy * dy;
        for y in z.y0..z.y1 {
            for x in z.x0..z.x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = if largo > 0.0 { (((px - a.0) * dx + (py - a.1) * dy) / largo).clamp(0.0, 1.0) } else { 0.0 };
                let d = (px - a.0 - t * dx).hypot(py - a.1 - t * dy);
                if d <= radio + 1.0 {
                    let c = f(x, y, d);
                    if c > 0 {
                        self.poner(x, y, c);
                    }
                }
            }
        }
        self.anotar(z);
        z
    }

    /// Segmento de puntas redondas; sin `suave` el borde queda duro, como el del lápiz.
    pub fn segmento(&mut self, a: (f32, f32), b: (f32, f32), radio: f32, fuerza: u8, suave: bool) -> Zona {
        self.capsula(a, b, radio, |_, _, d| {
            let c = if suave { (radio - d + 0.5).clamp(0.0, 1.0) } else { f32::from(d <= radio.max(0.5)) };
            (c * fuerza as f32).round() as u8
        })
    }

    /// Polígono cerrado relleno (regla par-impar), con el borde suave.
    pub fn poligono(&mut self, p: &[(f32, f32)], fuerza: u8) -> Zona {
        let z = Zona::de_puntos(p, 1.0).cortar(self.entera());
        if p.len() < 3 || z.vacia() {
            return Zona::default();
        }
        let mut fila = vec![0f32; z.ancho() as usize];
        let mut cortes: Vec<f32> = Vec::new();
        for y in z.y0..z.y1 {
            fila.fill(0.0);
            // Cuatro pasadas por fila para suavizar arriba y abajo; a los costados es exacto.
            for s in 0..4 {
                let yy = y as f32 + (s as f32 + 0.5) / 4.0;
                cortes.clear();
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    if (a.1 <= yy) != (b.1 <= yy) {
                        cortes.push(a.0 + (yy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                    }
                }
                cortes.sort_by(f32::total_cmp);
                for par in cortes.chunks_exact(2) {
                    let (desde, hasta) = (par[0].max(z.x0 as f32), par[1].min(z.x1 as f32));
                    let mut x = desde.floor() as i32;
                    while (x as f32) < hasta {
                        fila[(x - z.x0) as usize] += (hasta.min(x as f32 + 1.0) - desde.max(x as f32)).max(0.0) * 0.25;
                        x += 1;
                    }
                }
            }
            for (i, &c) in fila.iter().enumerate() {
                if c > 0.0 {
                    self.poner(z.x0 + i as i32, y, (c.min(1.0) * fuerza as f32).round() as u8);
                }
            }
        }
        self.anotar(z);
        z
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_lapiz_no_suaviza() {
        let mut m = Mascara::nueva(10, 5);
        m.segmento((1.5, 2.5), (8.5, 2.5), 0.5, 255, false);
        assert!((1..9).all(|x| m.en(x, 2) == 255));
        assert_eq!((m.en(5, 1), m.en(5, 3)), (0, 0));
    }

    #[test]
    fn un_rectangulo_se_llena_justo() {
        let mut m = Mascara::nueva(10, 10);
        m.poligono(&[(2.0, 2.0), (6.0, 2.0), (6.0, 5.0), (2.0, 5.0)], 255);
        assert_eq!(m.v.iter().filter(|&&c| c == 255).count(), 12);
        assert_eq!(m.v.iter().filter(|&&c| c > 0 && c < 255).count(), 0);
    }
}
