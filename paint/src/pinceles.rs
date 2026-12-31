//! Los pinceles de Paint: cada uno deja su marca en una máscara de cobertura.
use crate::mapa::Zona;
use crate::mascara::Mascara;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pincel {
    Redondo,
    Caligrafia1,
    Caligrafia2,
    Aerografo,
    Oleo,
    Crayon,
    Rotulador,
    LapizNatural,
    Acuarela,
}

impl Pincel {
    pub const TODOS: [Pincel; 9] =
        [Pincel::Redondo, Pincel::Caligrafia1, Pincel::Caligrafia2, Pincel::Aerografo, Pincel::Oleo, Pincel::Crayon, Pincel::Rotulador, Pincel::LapizNatural, Pincel::Acuarela];

    pub fn nombre(self) -> &'static str {
        match self {
            Pincel::Redondo => "Pincel",
            Pincel::Caligrafia1 => "Pluma caligráfica 1",
            Pincel::Caligrafia2 => "Pluma caligráfica 2",
            Pincel::Aerografo => "Aerógrafo",
            Pincel::Oleo => "Pincel de óleo",
            Pincel::Crayon => "Crayón",
            Pincel::Rotulador => "Rotulador",
            Pincel::LapizNatural => "Lápiz natural",
            Pincel::Acuarela => "Pincel de acuarela",
        }
    }
}

/// Números al azar que se repiten igual con la misma semilla.
pub struct Azar(u32);

impl Azar {
    pub fn nuevo(semilla: u32) -> Azar {
        Azar(semilla | 1)
    }

    /// Entre 0 y 1 (sin llegar a 1).
    pub fn parte(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Grano fijo de cada píxel (de 0 a 255), como el del papel.
fn grano(x: i32, y: i32) -> u32 {
    let h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) & 255
}

/// Cobertura de un borde suave a distancia `d` del centro de un trazo de `radio`.
fn borde(radio: f32, d: f32) -> f32 {
    (radio - d + 0.5).clamp(0.0, 1.0)
}

/// Marca el tramo de `a` a `b` con un pincel de `grosor` píxeles.
pub fn tramo(m: &mut Mascara, pincel: Pincel, a: (f32, f32), b: (f32, f32), grosor: f32, azar: &mut Azar) -> Zona {
    let r = (grosor / 2.0).max(0.6);
    match pincel {
        Pincel::Redondo => m.segmento(a, b, r, 255, true),
        Pincel::Rotulador => m.segmento(a, b, r, 190, true),
        Pincel::Caligrafia1 | Pincel::Caligrafia2 => {
            // Una punta chata inclinada que barre el camino.
            let d = r * FRAC_1_SQRT_2;
            let (dx, dy) = if pincel == Pincel::Caligrafia1 { (d, -d) } else { (d, d) };
            let z = m.poligono(&[(a.0 - dx, a.1 - dy), (a.0 + dx, a.1 + dy), (b.0 + dx, b.1 + dy), (b.0 - dx, b.1 - dy)], 255);
            z.unir(m.segmento((b.0 - dx, b.1 - dy), (b.0 + dx, b.1 + dy), 0.7, 255, true))
        }
        Pincel::Aerografo => {
            let pasos = ((b.0 - a.0).hypot(b.1 - a.1) / (r * 0.5).max(2.0)).ceil().max(1.0) as u32;
            let gotas = (r * 1.5).clamp(6.0, 400.0) as u32;
            for s in 1..=pasos {
                let t = s as f32 / pasos as f32;
                let (cx, cy) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                for _ in 0..gotas {
                    let (angulo, lejos) = (azar.parte() * TAU, azar.parte().sqrt() * r);
                    m.sumar((cx + angulo.cos() * lejos).floor() as i32, (cy + angulo.sin() * lejos).floor() as i32, 110);
                }
            }
            let z = Zona::de_puntos(&[a, b], r + 1.0);
            m.anotar(z);
            z
        }
        Pincel::Oleo => {
            // Cerdas repartidas por la punta, cada una con su carga de pintura. Van fijas
            // respecto del puntero, así las rayas siguen enteras al doblar.
            let cerdas = (r as i32 * 2).clamp(8, 40);
            let mut z = m.segmento(a, b, r * 0.6, 200, true);
            for i in 0..cerdas {
                let angulo = i as f32 * 2.4;
                let lejos = ((i as f32 + 0.5) / cerdas as f32).sqrt() * r * 0.85;
                let (ox, oy) = (angulo.cos() * lejos, angulo.sin() * lejos);
                let carga = 110 + (grano(i, 7) % 146) as u8;
                z = z.unir(m.segmento((a.0 + ox, a.1 + oy), (b.0 + ox, b.1 + oy), (r / 7.0).max(0.7), carga, true));
            }
            z
        }
        Pincel::Crayon => m.capsula(a, b, r, |x, y, d| if grano(x, y) > 95 { (borde(r, d) * 235.0) as u8 } else { 0 }),
        Pincel::LapizNatural => {
            let r = (r * 0.7).max(0.7);
            m.capsula(a, b, r, |x, y, d| (borde(r, d) * (90 + grano(x, y) * 160 / 255) as f32) as u8)
        }
        Pincel::Acuarela => m.capsula(a, b, r, |x, y, d| {
            let centro = (1.0 - (d / r).powi(2)).max(0.0).sqrt();
            (centro * (70 + grano(x / 3, y / 3) % 30) as f32) as u8
        }),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_dejan_marca_cerca_del_camino() {
        for p in Pincel::TODOS {
            let mut m = Mascara::nueva(100, 100);
            tramo(&mut m, p, (20.0, 50.0), (80.0, 50.0), 12.0, &mut Azar::nuevo(3));
            assert!(m.v.iter().any(|&c| c > 0), "{p:?} no marcó nada");
            assert!((0..100).all(|x| m.en(x, 20) == 0 && m.en(x, 80) == 0), "{p:?} marcó lejos");
        }
    }

    #[test]
    fn el_azar_se_repite() {
        let (mut a, mut b) = (Azar::nuevo(9), Azar::nuevo(9));
        assert!((0..50).all(|_| a.parte() == b.parte()));
    }
}
