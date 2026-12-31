//! Lo que se dibuja sobre la captura (bolígrafo, resaltador y formas) y su paso a píxeles.
use kit::imagenes::Pixeles;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Forma {
    Linea,
    Flecha,
    Rectangulo,
    Elipse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    Boli,
    Resaltador,
    Forma(Forma),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Marca {
    pub tipo: Tipo,
    /// 0xRRGGBB
    pub color: u32,
    pub grosor: f32,
    /// En píxeles de la captura sin recortar. Las formas guardan de dónde a dónde.
    pub puntos: Vec<(f32, f32)>,
}

/// Una zona de la captura: x, y, ancho y alto.
pub type Zona = (u32, u32, u32, u32);

impl Marca {
    /// Las líneas quebradas que la dibujan.
    pub fn lineas(&self) -> Vec<Vec<(f32, f32)>> {
        let Tipo::Forma(forma) = self.tipo else { return vec![self.puntos.clone()] };
        let (Some(&a), Some(&b)) = (self.puntos.first(), self.puntos.last()) else { return Vec::new() };
        match forma {
            Forma::Linea => vec![vec![a, b]],
            Forma::Flecha => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let largo = dx.hypot(dy);
                if largo < 1.0 {
                    return vec![vec![a, b]];
                }
                let punta = (self.grosor * 4.0).max(14.0).min(largo);
                let angulo = dy.atan2(dx);
                let ala = |giro: f32| {
                    let g = angulo + std::f32::consts::PI + giro;
                    (b.0 + punta * g.cos(), b.1 + punta * g.sin())
                };
                vec![vec![a, b], vec![ala(0.5), b, ala(-0.5)]]
            }
            Forma::Rectangulo => vec![vec![a, (b.0, a.1), b, (a.0, b.1), a]],
            Forma::Elipse => {
                let (cx, cy, rx, ry) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (b.0 - a.0).abs() / 2.0, (b.1 - a.1).abs() / 2.0);
                vec![(0..=96).map(|i| (i as f32 / 96.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (cx + rx * c, cy + ry * s)).collect()]
            }
        }
    }

    /// ¿El borrador, en ese punto, la toca?
    pub fn tocada(&self, x: f32, y: f32, radio: f32) -> bool {
        let alcance = radio + self.grosor / 2.0;
        self.lineas().iter().any(|l| tramos(l).any(|(a, b)| distancia((x, y), a, b) <= alcance))
    }
}

/// Los segmentos de una línea quebrada (un punto suelto es un segmento de largo cero).
fn tramos(l: &[(f32, f32)]) -> impl Iterator<Item = ((f32, f32), (f32, f32))> + '_ {
    let suelto = if l.len() == 1 { Some((l[0], l[0])) } else { None };
    l.windows(2).map(|p| (p[0], p[1])).chain(suelto)
}
