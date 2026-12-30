//! Operaciones sobre los píxeles: ajustes de luz y color, filtros, giro, recorte, trazos y retoque.
use kit::imagenes::Pixeles;

/// Cada ajuste va de -1 a 1.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Ajustes {
    pub brillo: f32,
    pub exposicion: f32,
    pub contraste: f32,
    pub iluminaciones: f32,
    pub sombras: f32,
    pub vineta: f32,
    pub saturacion: f32,
    pub calidez: f32,
    pub matiz: f32,
}

#[derive(Clone, Copy)]
pub struct Filtro {
    pub nombre: &'static str,
    ajustes: Ajustes,
    /// En blanco y negro, el tinte que se le da al gris.
    tinte: Option<[f32; 3]>,
    /// Negros levantados, como foto gastada.
    velado: f32,
}

const fn filtro(nombre: &'static str, contraste: f32, saturacion: f32, calidez: f32, exposicion: f32) -> Filtro {
    let ajustes = Ajustes { brillo: 0.0, exposicion, contraste, iluminaciones: 0.0, sombras: 0.0, vineta: 0.0, saturacion, calidez, matiz: 0.0 };
    Filtro { nombre, ajustes, tinte: None, velado: 0.0 }
}

pub const FILTROS: &[Filtro] = &[
    filtro("Original", 0.0, 0.0, 0.0, 0.0),
    filtro("Intenso", 0.3, 0.2, 0.0, 0.0),
    filtro("Dorado", 0.05, 0.1, 0.55, 0.05),
    filtro("Radiante", 0.1, 0.25, 0.1, 0.2),
    filtro("Cálido", 0.0, 0.05, 0.4, 0.0),
    filtro("Sereno", -0.15, -0.2, -0.1, 0.05),
    filtro("Frío", 0.0, 0.0, -0.45, 0.0),
    filtro("Vívido", 0.15, 0.55, 0.0, 0.0),
    Filtro { velado: 0.1, ..filtro("Desvanecido", -0.2, -0.3, 0.1, 0.05) },
    Filtro { tinte: Some([1.0, 1.0, 1.0]), ..filtro("Blanco y negro", 0.1, 0.0, 0.0, 0.0) },
    Filtro { tinte: Some([1.0, 1.0, 1.0]), ..filtro("Noir", 0.5, 0.0, 0.0, -0.1) },
    Filtro { tinte: Some([1.07, 0.96, 0.8]), ..filtro("Sepia", 0.0, 0.0, 0.0, 0.05) },
];

/// Reparte filas entre los núcleos.
fn en_paralelo(datos: &mut [u8], ancho: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    if datos.is_empty() || ancho == 0 {
        return;
    }
    let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
    let filas = datos.len() / (ancho * 4);
    let por_hilo = filas.div_ceil(nucleos).max(1);
    let f = &f;
    std::thread::scope(|s| {
        for (i, trozo) in datos.chunks_mut(por_hilo * ancho * 4).enumerate() {
            s.spawn(move || {
                for (j, fila) in trozo.chunks_exact_mut(ancho * 4).enumerate() {
                    f(i * por_hilo + j, fila);
                }
            });
        }
    });
}

fn suma(a: Ajustes, b: Ajustes) -> Ajustes {
    Ajustes {
        brillo: a.brillo + b.brillo,
        exposicion: a.exposicion + b.exposicion,
        contraste: a.contraste + b.contraste,
        iluminaciones: a.iluminaciones + b.iluminaciones,
        sombras: a.sombras + b.sombras,
        vineta: a.vineta + b.vineta,
        saturacion: a.saturacion + b.saturacion,
        calidez: a.calidez + b.calidez,
        matiz: a.matiz + b.matiz,
    }
}

pub fn aplicar(px: &mut Pixeles, ajustes: Ajustes, filtro: &Filtro) {
    let a = suma(ajustes, filtro.ajustes);
    if a == Ajustes::default() && filtro.tinte.is_none() && filtro.velado == 0.0 {
        return;
    }
    // Lo que no depende de los otros canales se precalcula.
    let tabla: Vec<f32> = (0..256)
        .map(|i| {
            let mut v = i as f32 / 255.0 * 2f32.powf(a.exposicion);
            v += a.brillo * 0.25;
            v = (v - 0.5) * (1.0 + a.contraste) + 0.5;
            v * (1.0 - filtro.velado) + filtro.velado
        })
        .collect();
    let (ancho, alto) = (px.ancho as usize, px.alto as usize);
    let (cx, cy) = (ancho as f32 / 2.0, alto as f32 / 2.0);
    let radio2 = (cx * cx + cy * cy).max(1.0);
    en_paralelo(&mut px.datos, ancho, |y, fila| {
        for (x, p) in fila.chunks_exact_mut(4).enumerate() {
            let (mut r, mut g, mut b) = (tabla[p[2] as usize], tabla[p[1] as usize], tabla[p[0] as usize]);
            let luz = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
            let extra = a.iluminaciones * 0.35 * ((luz - 0.4) / 0.6).clamp(0.0, 1.0) + a.sombras * 0.35 * ((0.6 - luz) / 0.6).clamp(0.0, 1.0);
            r += extra;
            g += extra;
            b += extra;
            let gris = 0.299 * r + 0.587 * g + 0.114 * b;
            let s = (1.0 + a.saturacion).max(0.0);
            r = gris + (r - gris) * s;
            g = gris + (g - gris) * s;
            b = gris + (b - gris) * s;
            r += a.calidez * 0.12 + a.matiz * 0.05;
            g -= a.matiz * 0.10;
            b += a.matiz * 0.05 - a.calidez * 0.12;
            if let Some(t) = filtro.tinte {
                let gris = 0.299 * r + 0.587 * g + 0.114 * b;
                (r, g, b) = (gris * t[0], gris * t[1], gris * t[2]);
            }
            if a.vineta != 0.0 {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let d = (dx * dx + dy * dy) / radio2;
                let k = 1.0 - a.vineta * 0.85 * d * d.sqrt();
                r *= k;
                g *= k;
                b *= k;
            }
            p[2] = (r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            p[1] = (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            p[0] = (b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    });
}

/// "Mejorar automáticamente": estira los tonos si la foto no los usa todos y sube algo el color.
pub fn mejorar(px: &Pixeles) -> Ajustes {
    let mut h = [0u32; 256];
    let salto = (px.datos.len() / 4 / 200_000).max(1);
    for p in px.datos.chunks_exact(4).step_by(salto) {
        h[(p[2] as usize * 299 + p[1] as usize * 587 + p[0] as usize * 114) / 1000] += 1;
    }
    let total: u32 = h.iter().sum();
    let percentil = |p: f32| {
        let mut acumulado = 0;
        h.iter().position(|&n| {
            acumulado += n;
            acumulado as f32 >= total as f32 * p
        }).unwrap_or(255) as f32 / 255.0
    };
    let (bajo, alto, medio) = (percentil(0.01), percentil(0.99), percentil(0.5));
    let contraste = (1.0 / (alto - bajo).max(0.3) - 1.0).clamp(0.0, 0.5) * 0.7;
    Ajustes {
        contraste,
        brillo: (0.5 - medio).clamp(-0.2, 0.2) * 0.6,
        sombras: if medio < 0.35 { 0.25 } else { 0.08 },
        iluminaciones: if alto > 0.97 { -0.12 } else { 0.0 },
        saturacion: 0.12,
        ..Default::default()
    }
}

/// Recorte en proporciones (0 a 1) de la imagen ya girada.
#[derive(Clone, Copy, PartialEq)]
pub struct Recorte {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const ENTERO: Recorte = Recorte { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Giro {
    pub espejo_h: bool,
    pub espejo_v: bool,
    /// Cuartos de vuelta a la derecha.
    pub cuartos: u32,
    /// Grados para enderezar, de -45 a 45.
    pub enderezar: f32,
}

impl Giro {
    /// Tamaño de la imagen una vez girada.
    pub fn medida(&self, ancho: u32, alto: u32) -> (u32, u32) {
        if self.cuartos % 2 == 1 { (alto, ancho) } else { (ancho, alto) }
    }
}

/// Espejo, cuartos de vuelta, enderezado (agrandando lo justo para no dejar esquinas) y recorte.
pub fn transformar(px: &Pixeles, giro: Giro, recorte: Recorte) -> Pixeles {
    let (sw, sh) = (px.ancho as f32, px.alto as f32);
    let (gw, gh) = giro.medida(px.ancho, px.alto);
    let (gw, gh) = (gw as f32, gh as f32);
    let x0 = (recorte.x * gw).round().clamp(0.0, gw - 1.0);
    let y0 = (recorte.y * gh).round().clamp(0.0, gh - 1.0);
    let w = ((recorte.w * gw).round().max(1.0) as u32).min((gw - x0) as u32).max(1);
    let h = ((recorte.h * gh).round().max(1.0) as u32).min((gh - y0) as u32).max(1);
    if giro == Giro::default() && (w, h) == (px.ancho, px.alto) {
        return px.clone();
    }
    let (s, c) = giro.enderezar.to_radians().sin_cos();
    let escala = c.abs() + s.abs() * (gw / gh).max(gh / gw);
    let cuartos = giro.cuartos % 4;
    let ancho_origen = px.ancho as usize;
    let mut datos = vec![0u8; w as usize * h as usize * 4];
    en_paralelo(&mut datos, w as usize, |fila, salida| {
        for (col, d) in salida.chunks_exact_mut(4).enumerate() {
            // Centro del píxel en la imagen girada.
            let (mut x, mut y) = (x0 + col as f32 + 0.5, y0 + fila as f32 + 0.5);
            if giro.enderezar != 0.0 {
                let (dx, dy) = ((x - gw / 2.0) / escala, (y - gh / 2.0) / escala);
                (x, y) = (gw / 2.0 + dx * c + dy * s, gh / 2.0 - dx * s + dy * c);
            }
            // Se deshacen los cuartos y el espejo para llegar al original.
            let (mut x, mut y) = match cuartos {
                1 => (y, sh - x),
                2 => (sw - x, sh - y),
                3 => (sw - y, x),
                _ => (x, y),
            };
            if giro.espejo_h {
                x = sw - x;
            }
            if giro.espejo_v {
                y = sh - y;
            }
            let (x, y) = ((x - 0.5).clamp(0.0, sw - 1.0), (y - 0.5).clamp(0.0, sh - 1.0));
            let (xi, yi) = (x as usize, y as usize);
            let (fx, fy) = (x - xi as f32, y - yi as f32);
            let en = |x: usize, y: usize| {
                let o = (y * ancho_origen + x) * 4;
                &px.datos[o..o + 4]
            };
            if fx < 0.001 && fy < 0.001 {
                d.copy_from_slice(en(xi, yi));
                continue;
            }
            let (xj, yj) = ((xi + 1).min(sw as usize - 1), (yi + 1).min(sh as usize - 1));
            let (a, b, e, f) = (en(xi, yi), en(xj, yi), en(xi, yj), en(xj, yj));
            for i in 0..4 {
                let arriba = a[i] as f32 + (b[i] as f32 - a[i] as f32) * fx;
                let abajo = e[i] as f32 + (f[i] as f32 - e[i] as f32) * fx;
                d[i] = (arriba + (abajo - arriba) * fy + 0.5) as u8;
            }
        }
    });
    Pixeles { ancho: w, alto: h, datos }
}

/// Un trazo hecho a mano, en proporciones de la imagen girada.
#[derive(Clone)]
pub struct Trazo {
    pub puntos: Vec<(f32, f32)>,
    /// BGR.
    pub color: [u8; 3],
    /// En proporción del lado mayor.
    pub grosor: f32,
}

/// Distancia de un punto al segmento a-b.
fn distancia(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let largo2 = abx * abx + aby * aby;
    let t = if largo2 == 0.0 { 0.0 } else { (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / largo2).clamp(0.0, 1.0) };
    ((p.0 - a.0 - t * abx).powi(2) + (p.1 - a.1 - t * aby).powi(2)).sqrt()
}

/// Qué píxeles toca un trazo y cuánto los cubre (0 a 1).
fn cobertura(ancho: usize, alto: usize, puntos: &[(f32, f32)], radio: f32) -> Vec<f32> {
    let mut m = vec![0f32; ancho * alto];
    let segmentos = puntos.len().max(2) - 1;
    for i in 0..segmentos {
        let a = puntos[i];
        let b = puntos[(i + 1).min(puntos.len() - 1)];
        let x0 = (a.0.min(b.0) - radio - 1.0).max(0.0) as usize;
        let x1 = ((a.0.max(b.0) + radio + 2.0).max(0.0) as usize).min(ancho);
        let y0 = (a.1.min(b.1) - radio - 1.0).max(0.0) as usize;
        let y1 = ((a.1.max(b.1) + radio + 2.0).max(0.0) as usize).min(alto);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = (radio + 0.5 - distancia((x as f32 + 0.5, y as f32 + 0.5), a, b)).clamp(0.0, 1.0);
                let v = &mut m[y * ancho + x];
                *v = v.max(c);
            }
        }
    }
    m
}

/// Dibuja los trazos sobre una imagen que es el recorte `recorte` de la imagen girada.
pub fn dibujar(px: &mut Pixeles, trazos: &[Trazo], recorte: Recorte) {
    let (w, h) = (px.ancho as usize, px.alto as usize);
    let (total_w, total_h) = (w as f32 / recorte.w, h as f32 / recorte.h);
    for t in trazos {
        let puntos: Vec<(f32, f32)> = t.puntos.iter().map(|p| ((p.0 - recorte.x) * total_w, (p.1 - recorte.y) * total_h)).collect();
        if puntos.is_empty() {
            continue;
        }
        let radio = t.grosor * total_w.max(total_h) / 2.0;
        for (p, c) in px.datos.chunks_exact_mut(4).zip(cobertura(w, h, &puntos, radio)) {
            if c > 0.0 {
                for i in 0..3 {
                    p[i] = (p[i] as f32 + (t.color[i] as f32 - p[i] as f32) * c).round() as u8;
                }
                p[3] = p[3].max((c * 255.0) as u8);
            }
        }
    }
}

/// Quita lo pintado rellenándolo con lo que lo rodea (difusión desde los bordes).
pub fn retocar(px: &mut Pixeles, manchas: &[Trazo]) {
    let (w, h) = (px.ancho as usize, px.alto as usize);
    for t in manchas {
        let puntos: Vec<(f32, f32)> = t.puntos.iter().map(|p| (p.0 * w as f32, p.1 * h as f32)).collect();
        if puntos.is_empty() {
            continue;
        }
        let radio = t.grosor * (w.max(h)) as f32 / 2.0;
        let mascara = cobertura(w, h, &puntos, radio);
        let mut faltan: Vec<usize> = (0..w * h).filter(|&i| mascara[i] > 0.0).collect();
        let mut pendiente: Vec<bool> = mascara.iter().map(|&c| c > 0.0).collect();
        // De afuera hacia adentro, cada píxel toma el promedio de sus vecinos ya resueltos.
        while !faltan.is_empty() {
            let mut resueltos = Vec::new();
            let mut siguen = Vec::new();
            for &i in &faltan {
                let (x, y) = (i % w, i / w);
                let (mut suma, mut n) = ([0u32; 3], 0);
                for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let (vx, vy) = (x as i32 + dx, y as i32 + dy);
                        if vx >= 0 && vy >= 0 && (vx as usize) < w && (vy as usize) < h {
                            let j = vy as usize * w + vx as usize;
                            if !pendiente[j] {
                                for k in 0..3 {
                                    suma[k] += px.datos[j * 4 + k] as u32;
                                }
                                n += 1;
                            }
                        }
                    }
                }
                if n >= 3 {
                    resueltos.push((i, [(suma[0] / n) as u8, (suma[1] / n) as u8, (suma[2] / n) as u8]));
                } else {
                    siguen.push(i);
                }
            }
            if resueltos.is_empty() {
                break;
            }
            for (i, c) in resueltos {
                px.datos[i * 4..i * 4 + 3].copy_from_slice(&c);
                pendiente[i] = false;
            }
            faltan = siguen;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(w: u32, h: u32) -> Pixeles {
        let datos = (0..w * h).flat_map(|i| [(i % w) as u8, (i / w) as u8, 0, 255]).collect();
        Pixeles { ancho: w, alto: h, datos }
    }

    #[test]
    fn transformar_coincide_con_girar_y_voltear() {
        let px = imagen(7, 4);
        for cuartos in 0..4 {
            let t = transformar(&px, Giro { cuartos, ..Default::default() }, ENTERO);
            let g = kit::imagenes::girar(&px, cuartos);
            assert_eq!((t.ancho, t.alto), (g.ancho, g.alto), "cuartos {cuartos}");
            assert!(t.datos == g.datos, "cuartos {cuartos}");
        }
        let t = transformar(&px, Giro { espejo_h: true, ..Default::default() }, ENTERO);
        assert!(t.datos == kit::imagenes::voltear(&px, true).datos);
    }

    #[test]
    fn el_recorte_toma_la_zona_pedida() {
        let t = transformar(&imagen(10, 10), Giro::default(), Recorte { x: 0.2, y: 0.3, w: 0.5, h: 0.4 });
        assert_eq!((t.ancho, t.alto), (5, 4));
        assert_eq!(&t.datos[..2], &[2, 3]);
    }

    #[test]
    fn sin_ajustes_no_cambia_nada() {
        let mut px = imagen(8, 8);
        let original = px.datos.clone();
        aplicar(&mut px, Ajustes::default(), &FILTROS[0]);
        assert!(px.datos == original);
    }

    #[test]
    fn el_retoque_borra_un_punto() {
        let mut px = Pixeles { ancho: 20, alto: 20, datos: [100, 100, 100, 255].repeat(400) };
        px.datos[(10 * 20 + 10) * 4] = 255;
        retocar(&mut px, &[Trazo { puntos: vec![(0.52, 0.52)], color: [0; 3], grosor: 0.2 }]);
        assert!(px.datos.chunks_exact(4).all(|p| p[0] == 100));
    }
}
