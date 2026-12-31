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

fn distancia(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo2 = dx * dx + dy * dy;
    let t = if largo2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / largo2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Pinta una marca sobre los píxeles; `origen` es la esquina de la imagen dentro de la captura.
pub fn pintar(px: &mut Pixeles, m: &Marca, origen: (f32, f32)) {
    let lineas: Vec<Vec<(f32, f32)>> = m.lineas().into_iter().map(|l| l.into_iter().map(|p| (p.0 - origen.0, p.1 - origen.1)).collect()).collect();
    let radio = (m.grosor / 2.0).max(0.5);
    // La zona que puede tocar la marca, dentro de la imagen.
    let todos = || lineas.iter().flatten();
    let caja = |menor: f32, mayor: f32, tope: u32| {
        let a = (menor - radio - 1.0).floor().clamp(0.0, tope as f32) as usize;
        let b = (mayor + radio + 2.0).ceil().clamp(0.0, tope as f32) as usize;
        (a, b.saturating_sub(a))
    };
    if todos().next().is_none() {
        return;
    }
    let (x0, ancho) = caja(todos().map(|p| p.0).fold(f32::MAX, f32::min), todos().map(|p| p.0).fold(f32::MIN, f32::max), px.ancho);
    let (y0, alto) = caja(todos().map(|p| p.1).fold(f32::MAX, f32::min), todos().map(|p| p.1).fold(f32::MIN, f32::max), px.alto);
    // La cobertura se junta por píxel para que la marca no se oscurezca donde se cruza consigo misma.
    let mut cubierto = vec![0u8; ancho * alto];
    for (a, b) in lineas.iter().flat_map(|l| tramos(l)) {
        let (sx, sw) = caja(a.0.min(b.0), a.0.max(b.0), px.ancho);
        let (sy, sh) = caja(a.1.min(b.1), a.1.max(b.1), px.alto);
        for y in sy.max(y0)..(sy + sh).min(y0 + alto) {
            for x in sx.max(x0)..(sx + sw).min(x0 + ancho) {
                let d = distancia((x as f32 + 0.5, y as f32 + 0.5), a, b);
                let c = ((radio + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
                let i = (y - y0) * ancho + (x - x0);
                cubierto[i] = cubierto[i].max(c);
            }
        }
    }
    let color = [m.color & 255, (m.color >> 8) & 255, (m.color >> 16) & 255].map(|c| c as f32);
    let fila_px = px.ancho as usize * 4;
    for y in 0..alto {
        for x in 0..ancho {
            let c = cubierto[y * ancho + x];
            if c == 0 {
                continue;
            }
            let a = c as f32 / 255.0;
            let p = &mut px.datos[(y0 + y) * fila_px + (x0 + x) * 4..][..4];
            if m.tipo == Tipo::Resaltador {
                // Multiplica: lo oscuro (el texto) sigue oscuro debajo del color.
                for (d, s) in p[..3].iter_mut().zip(color) {
                    *d = (*d as f32 * (1.0 - a * (1.0 - s / 255.0))).round() as u8;
                }
            } else {
                for (d, s) in p[..3].iter_mut().zip(color) {
                    *d = (s * a + *d as f32 * (1.0 - a)).round() as u8;
                }
                p[3] = (255.0 * a + p[3] as f32 * (1.0 - a)).round() as u8;
            }
        }
    }
}

pub fn recortar(px: &Pixeles, z: Zona) -> Pixeles {
    let x = z.0.min(px.ancho.saturating_sub(1));
    let y = z.1.min(px.alto.saturating_sub(1));
    let (w, h) = (z.2.clamp(1, px.ancho - x), z.3.clamp(1, px.alto - y));
    let fila = px.ancho as usize * 4;
    let mut datos = Vec::with_capacity(w as usize * h as usize * 4);
    for f in y..y + h {
        let desde = f as usize * fila + x as usize * 4;
        datos.extend_from_slice(&px.datos[desde..desde + w as usize * 4]);
    }
    Pixeles { ancho: w, alto: h, datos }
}

/// Deja transparente lo que queda fuera del contorno (recorte de forma libre).
pub fn enmascarar(px: &mut Pixeles, contorno: &[(f32, f32)]) {
    let ancho = px.ancho as usize;
    let mut cortes: Vec<f32> = Vec::new();
    for (y, fila) in px.datos.chunks_exact_mut(ancho * 4).enumerate() {
        let centro = y as f32 + 0.5;
        cortes.clear();
        for (i, &a) in contorno.iter().enumerate() {
            let b = contorno[(i + 1) % contorno.len()];
            if (a.1 <= centro) != (b.1 <= centro) {
                cortes.push(a.0 + (centro - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        cortes.sort_by(f32::total_cmp);
        let mut desde = 0;
        // Entre cada par de cortes está adentro; el resto se borra.
        for par in cortes.chunks_exact(2) {
            let a = ((par[0] - 0.5).ceil().max(0.0) as usize).min(ancho);
            let b = ((par[1] - 0.5).floor().max(-1.0) as isize + 1).clamp(a as isize, ancho as isize) as usize;
            fila[desde * 4..a.max(desde) * 4].fill(0);
            desde = b.max(desde);
        }
        fila[desde * 4..].fill(0);
    }
}

/// La captura con su recorte y sus marcas, lista para mostrar o guardar.
pub fn componer(base: &Pixeles, marcas: &[Marca], recorte: Option<Zona>) -> Pixeles {
    let z = recorte.unwrap_or((0, 0, base.ancho, base.alto));
    let mut salida = recortar(base, z);
    for m in marcas {
        pintar(&mut salida, m, (z.0 as f32, z.1 as f32));
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn blanca(ancho: u32, alto: u32) -> Pixeles {
        Pixeles { ancho, alto, datos: vec![255; (ancho * alto * 4) as usize] }
    }

    /// (B, G, R, A)
    fn en(px: &Pixeles, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * px.ancho + x) * 4) as usize;
        px.datos[i..i + 4].try_into().unwrap()
    }

    fn marca(tipo: Tipo, color: u32, grosor: f32, puntos: &[(f32, f32)]) -> Marca {
        Marca { tipo, color, grosor, puntos: puntos.to_vec() }
    }

    #[test]
    fn boli_y_resaltador() {
        let mut px = blanca(20, 20);
        pintar(&mut px, &marca(Tipo::Boli, 0xFF0000, 4.0, &[(2.0, 10.0), (18.0, 10.0)]), (0.0, 0.0));
        assert_eq!(en(&px, 10, 9), [0, 0, 255, 255]);
        assert_eq!(en(&px, 10, 3), [255, 255, 255, 255]);
        // El resaltador deja el negro como está y tiñe el blanco.
        let mut px = blanca(20, 20);
        px.datos[((10 * 20 + 10) * 4) as usize..][..3].fill(0);
        pintar(&mut px, &marca(Tipo::Resaltador, 0xFFFF00, 8.0, &[(2.0, 10.0), (18.0, 10.0), (2.0, 10.0)]), (0.0, 0.0));
        assert_eq!(en(&px, 10, 10), [0, 0, 0, 255]);
        assert_eq!(en(&px, 5, 10), [0, 255, 255, 255]);
    }

    #[test]
    fn formas() {
        let r = marca(Tipo::Forma(Forma::Rectangulo), 0, 2.0, &[(2.0, 2.0), (18.0, 12.0)]);
        assert!(r.tocada(10.0, 2.0, 1.0) && r.tocada(18.0, 7.0, 1.0));
        assert!(!r.tocada(10.0, 7.0, 1.0));
        let f = marca(Tipo::Forma(Forma::Flecha), 0, 2.0, &[(0.0, 0.0), (50.0, 0.0)]);
        assert_eq!(f.lineas().len(), 2);
        let e = marca(Tipo::Forma(Forma::Elipse), 0, 2.0, &[(0.0, 0.0), (20.0, 10.0)]);
        assert!(e.tocada(20.0, 5.0, 0.5) && !e.tocada(10.0, 5.0, 0.5));
    }

    #[test]
    fn recorte_y_marcas_fuera() {
        let base = blanca(30, 30);
        let z = componer(&base, &[marca(Tipo::Boli, 0, 6.0, &[(12.0, 12.0)]), marca(Tipo::Boli, 0, 4.0, &[(-50.0, -50.0), (-40.0, -40.0)])], Some((10, 10, 8, 6)));
        assert_eq!((z.ancho, z.alto), (8, 6));
        assert_eq!(en(&z, 2, 2), [0, 0, 0, 255]);
        assert_eq!(en(&z, 7, 5), [255, 255, 255, 255]);
        assert_eq!((recortar(&base, (25, 25, 100, 100)).ancho, recortar(&base, (99, 0, 1, 1)).ancho), (5, 1));
    }

    #[test]
    fn forma_libre() {
        let mut px = blanca(10, 10);
        // Un triángulo: esquina de arriba a la izquierda.
        enmascarar(&mut px, &[(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]);
        assert_eq!(en(&px, 1, 1)[3], 255);
        assert_eq!(en(&px, 8, 8), [0, 0, 0, 0]);
    }
}
