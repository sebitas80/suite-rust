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

impl Paint {
    pub fn panel_de_capas(&mut self, l: &Lienzo, v: &Ventana) {
        let r = Rect::new(v.ancho - PANEL, self.area.y, PANEL, self.area.h);
        l.rellenar(r, tema::TARJETA);
        l.linea(r.x + 0.5, r.y, r.x + 0.5, r.abajo(), tema::BORDE_TARJETA, 1.0);
        self.zonas.poner(r, Z::Fondo);
        l.texto("Capas", Rect::new(r.x + 12.0, r.y + 6.0, 100.0, 30.0), Estilo::new(14.0).negrita(), tema::TINTA);
        self.boton(l, Rect::new(r.derecha() - 38.0, r.y + 6.0, 30.0, 30.0), Z::AgregarCapa, '\u{E710}', 13.0, true, false);
        if self.miniaturas.len() != self.doc.capas.len() {
            self.miniaturas = self.doc.capas.iter().map(miniatura).collect();
        }
        // La de arriba primero; si no entran, se ven las que rodean a la activa.
        let n = self.doc.capas.len();
        let caben = (((r.h - 90.0) / 62.0).floor() as usize).max(1);
        let primera = (n - 1 - self.doc.activa).saturating_sub(caben / 2).min(n.saturating_sub(caben));
        for (fila, i) in (0..n).rev().skip(primera).take(caben).enumerate() {
            let f = Rect::new(r.x + 8.0, r.y + 42.0 + fila as f32 * 62.0, r.w - 16.0, 58.0);
            let activa = i == self.doc.activa;
            if activa || self.zonas.encima(Z::Capa(i)) {
                l.redondo(f, 4.0, tema::RESALTE);
            }
            if activa {
                l.redondo(Rect::new(f.x, f.y + 20.0, 3.0, 18.0), 1.5, tema::acento());
            }
            self.zonas.poner(f, Z::Capa(i));
            let img = &self.miniaturas[i];
            let (w, h) = (img.px.ancho as f32, img.px.alto as f32);
            let k = (72.0 / w).min(46.0 / h);
            let m = Rect::new(f.x + 10.0 + (72.0 - w * k) / 2.0, f.y + 6.0 + (46.0 - h * k) / 2.0, w * k, h * k);
            sin_noche(|| {
                if let Some(img) = img.imagen(l) {
                    l.foto(&img, m, None, false);
                }
                l.contorno(m, 0.0, Color::rgb(0xB0B0B0));
            });
            l.texto(&format!("{}", i + 1), Rect::new(f.x + 90.0, f.y, 30.0, f.h), Estilo::new(12.0), tema::TINTA_SUAVE);
            let ojo = Rect::new(f.derecha() - 32.0, f.y + 14.0, 30.0, 30.0);
            self.boton(l, ojo, Z::VerCapa(i), if self.doc.capas[i].visible { '\u{E7B3}' } else { '\u{ED1A}' }, 14.0, true, false);
        }
        let y = r.abajo() - 40.0;
        let a = self.doc.activa;
        let acciones = [(Z::DuplicarCapa, '\u{E8C8}', true), (Z::CombinarCapa, '\u{E73F}', a > 0), (Z::SubirCapa, '\u{E74A}', a + 1 < n), (Z::BajarCapa, '\u{E74B}', a > 0), (Z::EliminarCapa, '\u{E74D}', n > 1)];
        for (i, (z, g, si)) in acciones.into_iter().enumerate() {
            self.boton(l, Rect::new(r.x + 7.0 + i as f32 * 32.0, y, 30.0, 30.0), z, g, 13.0, si, false);
        }
    }
}
