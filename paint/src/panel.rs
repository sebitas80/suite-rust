//! El panel de capas, a la derecha.
use crate::dibujo::sin_noche;
use crate::documento::Capa;
use crate::vista::PANEL;
use crate::{Paint, Z};
use kit::imagenes::{EnPantalla, Pixeles};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

/// Vista chica de una capa sobre blanco: cada punto promedia su pedazo, para que
/// las líneas finas no se pierdan.
fn miniatura(c: &Capa) -> EnPantalla {
    let m = &c.mapa;
    let k = (128.0 / m.ancho as f32).min(80.0 / m.alto as f32).min(1.0);
    let (w, h) = (((m.ancho as f32 * k) as i32).max(1), ((m.alto as f32 * k) as i32).max(1));
    let donde = |i: i32, de: i32, total: i32| (i as i64 * total as i64 / de as i64) as i32;
    let mut datos = Vec::with_capacity((w * h) as usize * 4);
    for y in 0..h {
        let (y0, y1) = (donde(y, h, m.alto), donde(y + 1, h, m.alto));
        for x in 0..w {
            let (x0, x1) = (donde(x, w, m.ancho), donde(x + 1, w, m.ancho));
            let mut suma = [0u32; 4];
            for yy in y0..y1.max(y0 + 1) {
                for &p in &m.px[m.indice(x0, yy)..m.indice(x1.max(x0 + 1) - 1, yy) + 1] {
                    for (s, b) in suma.iter_mut().zip(p.to_le_bytes()) {
                        *s += u32::from(b);
                    }
                }
            }
            let n = ((x1 - x0).max(1) * (y1 - y0).max(1)) as u32;
            let promedio = u32::from_le_bytes(suma.map(|s| (s / n) as u8));
            datos.extend_from_slice(&crate::mapa::sobre(crate::mapa::BLANCO, promedio).to_le_bytes());
        }
    }
    EnPantalla::nueva(Pixeles { ancho: w as u32, alto: h as u32, datos })
}
