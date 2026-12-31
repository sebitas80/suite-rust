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

}
