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

}
