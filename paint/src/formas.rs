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
