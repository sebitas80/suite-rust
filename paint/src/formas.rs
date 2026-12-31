//! Las formas de Paint: cada una es un contorno dentro del rectángulo que se arrastra.
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Forma {
    Linea,
    Curva,
    Ovalo,
    Rectangulo,
    Redondeado,
    Poligono,
    Triangulo,
    TrianguloRectangulo,
    Rombo,
    Pentagono,
    Hexagono,
    FlechaDerecha,
    FlechaIzquierda,
    FlechaArriba,
    FlechaAbajo,
    Estrella4,
    Estrella5,
    Estrella6,
    GloboRedondeado,
    GloboOvalado,
    GloboNube,
    Corazon,
    Rayo,
}

impl Forma {
    pub const TODAS: [Forma; 23] = [
        Forma::Linea,
        Forma::Curva,
        Forma::Ovalo,
        Forma::Rectangulo,
        Forma::Redondeado,
        Forma::Poligono,
        Forma::Triangulo,
        Forma::TrianguloRectangulo,
        Forma::Rombo,
        Forma::Pentagono,
        Forma::Hexagono,
        Forma::FlechaDerecha,
        Forma::FlechaIzquierda,
        Forma::FlechaArriba,
        Forma::FlechaAbajo,
        Forma::Estrella4,
        Forma::Estrella5,
        Forma::Estrella6,
        Forma::GloboRedondeado,
        Forma::GloboOvalado,
        Forma::GloboNube,
        Forma::Corazon,
        Forma::Rayo,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Forma::Linea => "Línea",
            Forma::Curva => "Curva",
            Forma::Ovalo => "Óvalo",
            Forma::Rectangulo => "Rectángulo",
            Forma::Redondeado => "Rectángulo redondeado",
            Forma::Poligono => "Polígono",
            Forma::Triangulo => "Triángulo",
            Forma::TrianguloRectangulo => "Triángulo rectángulo",
            Forma::Rombo => "Rombo",
            Forma::Pentagono => "Pentágono",
            Forma::Hexagono => "Hexágono",
            Forma::FlechaDerecha => "Flecha derecha",
            Forma::FlechaIzquierda => "Flecha izquierda",
            Forma::FlechaArriba => "Flecha arriba",
            Forma::FlechaAbajo => "Flecha abajo",
            Forma::Estrella4 => "Estrella de cuatro puntas",
            Forma::Estrella5 => "Estrella de cinco puntas",
            Forma::Estrella6 => "Estrella de seis puntas",
            Forma::GloboRedondeado => "Llamada rectangular redondeada",
            Forma::GloboOvalado => "Llamada ovalada",
            Forma::GloboNube => "Llamada de nube",
            Forma::Corazon => "Corazón",
            Forma::Rayo => "Rayo",
        }
    }
}

/// Puntos de un arco de elipse de centro (cx, cy), del ángulo `de` al `a`.
fn arco(cx: f32, cy: f32, rx: f32, ry: f32, de: f32, a: f32, pasos: u32) -> impl Iterator<Item = (f32, f32)> {
    (0..=pasos).map(move |i| {
        let t = de + (a - de) * i as f32 / pasos as f32;
        (cx + rx * t.cos(), cy + ry * t.sin())
    })
}

/// Estrella de `puntas` puntas; `adentro` es cuánto se meten los huecos (0 a 1).
fn estrella(puntas: u32, adentro: f32) -> Vec<(f32, f32)> {
    let p: Vec<(f32, f32)> = (0..puntas * 2)
        .map(|i| {
            let t = -PI / 2.0 + i as f32 * PI / puntas as f32;
            let r = if i % 2 == 0 { 0.5 } else { 0.5 * adentro };
            (r * t.cos(), r * t.sin())
        })
        .collect();
    ajustar(p)
}

fn regular(lados: u32) -> Vec<(f32, f32)> {
    ajustar((0..lados).map(|i| {
        let t = -PI / 2.0 + i as f32 * TAU / lados as f32;
        (t.cos(), t.sin())
    }).collect())
}

/// Estira los puntos para que toquen los cuatro bordes del cuadrado 0..1.
fn ajustar(mut p: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    let c = p.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |c, q| (c.0.min(q.0), c.1.min(q.1), c.2.max(q.0), c.3.max(q.1)));
    for q in &mut p {
        *q = ((q.0 - c.0) / (c.2 - c.0), (q.1 - c.1) / (c.3 - c.1));
    }
    p
}

fn rectangulo_redondeado(x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    let mut p = Vec::new();
    p.extend(arco(x + w - rx, y + ry, rx, ry, -PI / 2.0, 0.0, 8));
    p.extend(arco(x + w - rx, y + h - ry, rx, ry, 0.0, PI / 2.0, 8));
    p.extend(arco(x + rx, y + h - ry, rx, ry, PI / 2.0, PI, 8));
    p.extend(arco(x + rx, y + ry, rx, ry, PI, PI * 1.5, 8));
    p
}

/// El contorno cerrado de la forma en un cuadrado de 1×1.
pub fn unidad(f: Forma) -> Vec<(f32, f32)> {
    let flecha = vec![(0.0, 0.3), (0.55, 0.3), (0.55, 0.05), (1.0, 0.5), (0.55, 0.95), (0.55, 0.7), (0.0, 0.7)];
    match f {
        Forma::Linea | Forma::Curva => vec![(0.0, 0.0), (1.0, 1.0)],
        Forma::Ovalo => arco(0.5, 0.5, 0.5, 0.5, 0.0, TAU, 120).collect(),
        Forma::Rectangulo => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        Forma::Redondeado => rectangulo_redondeado(0.0, 0.0, 1.0, 1.0, 0.12, 0.12),
        Forma::Poligono => Vec::new(),
        Forma::Triangulo => vec![(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)],
        Forma::TrianguloRectangulo => vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        Forma::Rombo => vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)],
        Forma::Pentagono => regular(5),
        Forma::Hexagono => vec![(0.25, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)],
        Forma::FlechaDerecha => flecha,
        Forma::FlechaIzquierda => flecha.into_iter().map(|p| (1.0 - p.0, p.1)).collect(),
        Forma::FlechaAbajo => flecha.into_iter().map(|p| (p.1, p.0)).collect(),
        Forma::FlechaArriba => flecha.into_iter().map(|p| (p.1, 1.0 - p.0)).collect(),
        Forma::Estrella4 => estrella(4, 0.38),
        Forma::Estrella5 => estrella(5, 0.382),
        Forma::Estrella6 => estrella(6, 0.577),
        Forma::GloboRedondeado => {
            let mut p = rectangulo_redondeado(0.0, 0.0, 1.0, 0.75, 0.1, 0.1);
            // La cola sale del lado de abajo, entre las dos esquinas de ese lado.
            p.splice(18..18, [(0.45, 0.75), (0.2, 1.0), (0.25, 0.75)]);
            p
        }
        Forma::GloboOvalado => {
            let mut p: Vec<(f32, f32)> = arco(0.5, 0.4, 0.5, 0.4, PI * 0.72, PI * 2.6, 100).collect();
            p.push((0.15, 1.0));
            p
        }
        Forma::GloboNube => {
            let mut p = Vec::new();
            let bolas = 10;
            for i in 0..bolas {
                let t = i as f32 * TAU / bolas as f32;
                let medio = t + PI / bolas as f32;
                let (cx, cy) = (0.5 + 0.39 * medio.cos(), 0.4 + 0.29 * medio.sin());
                p.extend(arco(cx, cy, 0.13, 0.11, medio - PI * 0.55, medio + PI * 0.55, 8));
            }
            // Las burbujas que bajan hacia quien habla, unidas por un hilo sin ancho.
            let desde = bolas * 9 * 3 / 10;
            let base = p[desde];
            let burbujas: Vec<(f32, f32)> = arco(0.2, 0.86, 0.055, 0.045, -PI / 2.0, PI * 1.5, 16).chain([base, (0.12, 0.97)]).chain(arco(0.1, 0.97, 0.03, 0.025, 0.0, TAU, 10)).chain([(0.12, 0.97), base]).collect();
            p.splice(desde + 1..desde + 1, std::iter::once((0.2, 0.815)).chain(burbujas));
            p
        }
        Forma::Corazon => {
            let p = (0..100)
                .map(|i| {
                    let t = i as f32 / 100.0 * TAU;
                    let x = 16.0 * t.sin().powi(3);
                    let y = -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
                    (x, y)
                })
                .collect();
            ajustar(p)
        }
        Forma::Rayo => vec![(0.4, 0.0), (0.62, 0.26), (0.54, 0.3), (0.77, 0.53), (0.69, 0.57), (1.0, 1.0), (0.49, 0.67), (0.59, 0.62), (0.24, 0.42), (0.36, 0.36), (0.0, 0.16)],
    }
}

/// El contorno de la forma arrastrada de `a` a `b` (arrastrar hacia atrás la da vuelta).
pub fn contorno(f: Forma, a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    unidad(f).into_iter().map(|p| (a.0 + p.0 * (b.0 - a.0), a.1 + p.1 * (b.1 - a.1))).collect()
}

/// Una curva de Bézier de `a` a `b` con sus dos puntos de control.
pub fn curva(a: (f32, f32), c: (f32, f32), d: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    (0..=64)
        .map(|i| {
            let t = i as f32 / 64.0;
            let u = 1.0 - t;
            let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (k0 * a.0 + k1 * c.0 + k2 * d.0 + k3 * b.0, k0 * a.1 + k1 * c.1 + k2 * d.1 + k3 * b.1)
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todas_caben_en_el_rectangulo() {
        for f in Forma::TODAS {
            for p in unidad(f) {
                assert!((-0.02..=1.02).contains(&p.0) && (-0.02..=1.02).contains(&p.1), "{f:?} se sale: {p:?}");
            }
        }
    }

    #[test]
    fn se_estira_al_arrastre() {
        let p = contorno(Forma::Rectangulo, (10.0, 10.0), (30.0, 20.0));
        assert_eq!(p, vec![(10.0, 10.0), (30.0, 10.0), (30.0, 20.0), (10.0, 20.0)]);
        let c = curva((0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0));
        assert_eq!((c[0], c[64]), ((0.0, 0.0), (10.0, 0.0)));
    }
}
