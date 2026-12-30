//! La barra de reproducción, la vista de lo que suena y el minirreproductor.
use crate::cola::Repetir;
use crate::paginas::logotipo;
use crate::{APAGADA, BORDE, Destino, FONDO, PIE, Reproductor, SUAVE, TINTA, Z};
use kit::controles::deslizador;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};
use windows::Win32::Foundation::SIZE;

/// "00:01:05", como el original.
fn reloj(segundos: f64) -> String {
    let s = segundos.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// El anillo de colores del botón de reproducir.
fn anillo(l: &Lienzo, x: f32, y: f32, radio: f32) {
    const COLORES: [(f32, f32, f32); 4] = [(240.0, 124.0, 43.0), (214.0, 68.0, 104.0), (109.0, 44.0, 145.0), (240.0, 124.0, 43.0)];
    const PASOS: usize = 48;
    let punto = |i: usize| {
        let a = i as f32 / PASOS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        (x + radio * a.cos(), y + radio * a.sin())
    };
    for i in 0..PASOS {
        let t = i as f32 / PASOS as f32 * 3.0;
        let (a, b, f) = (COLORES[t as usize], COLORES[t as usize + 1], t.fract());
        let mezcla = |a: f32, b: f32| (a + (b - a) * f) as u32;
        let c = Color::rgb((mezcla(a.0, b.0) << 16) | (mezcla(a.1, b.1) << 8) | mezcla(a.2, b.2));
        let (p, q) = (punto(i), punto(i + 1));
        l.linea(p.0, p.1, q.0, q.1, c, 3.0);
    }
}

impl Reproductor {
    fn posicion_y_duracion(&self) -> (f64, f64) {
        match &self.motor {
            Some(m) if self.sonando.is_some() => (m.posicion(), m.duracion()),
            _ => (0.0, 0.0),
        }
    }

    fn boton_de_barra(&mut self, l: &Lienzo, x: f32, y: f32, z: Z, glifo: char, activo: bool, tachado: bool) {
        let r = Rect::new(x - 20.0, y - 20.0, 40.0, 40.0);
        self.zonas.boton(l, r, z, activo, tema::CLARO);
        let c = if activo { TINTA } else { APAGADA };
        l.icono(glifo, r, 16.0, c);
        if tachado {
            l.linea(x - 8.0, y - 8.0, x + 8.0, y + 8.0, c, 1.3);
        }
    }

    pub fn pintar_barra(&mut self, l: &Lienzo, v: &Ventana) {
        let y0 = v.alto - PIE;
        l.rellenar(Rect::new(0.0, y0, v.ancho, PIE), if self.viendo { Color::rgb(0xFCFCFC) } else { FONDO });
        l.rellenar(Rect::new(0.0, y0, v.ancho, 1.0), BORDE);
        let hay = self.sonando.is_some();
        let acento = self.acento();
        let (posicion, total) = self.posicion_y_duracion();
        let chico = Estilo::new(12.0);
        l.texto(&reloj(posicion), Rect::new(16.0, y0 + 9.0, 70.0, 16.0), chico, TINTA);
        if hay {
            l.texto(&reloj((total - posicion).max(0.0)), Rect::new(v.ancho - 71.0, y0 + 9.0, 60.0, 16.0), chico.der(), TINTA);
        }
        let barra = Rect::new(83.0, y0 + 5.0, v.ancho - 158.0, 24.0);
        let t = if total > 0.0 { (posicion / total) as f32 } else { 0.0 };
        if hay {
            self.zonas.poner(barra, Z::Barra);
            deslizador(l, barra, t, acento, Color::rgb(0xFFFFFF), Color::rgb(0x8B8B8B), self.zonas.encima(Z::Barra));
        } else {
            let y = barra.y + 12.0;
            l.redondo(Rect::new(barra.x + 2.0, y - 2.0, barra.w - 4.0, 4.0), 2.0, Color::rgb(0xB0B0B0));
            l.circulo(barra.x + 10.0, y, 10.0, Color::rgb(0xF4F4F4), None);
            l.circulo(barra.x + 10.0, y, 6.0, Color::rgb(0xC4C4C4), None);
        }

        let (c, y) = ((v.ancho / 2.0).round(), y0 + 75.0);
        let angosta = v.ancho < 900.0;
        if hay {
            let t = self.sonando.as_ref().map(|p| p.titulo.clone()).unwrap_or_default();
            let t = self.error.clone().unwrap_or(t);
            let r = Rect::new(16.0, y - 16.0, (c - 190.0).max(0.0), 32.0);
            self.zonas.boton(l, r, Z::Titulo, !self.viendo, tema::CLARO);
            l.texto(&t, r, Estilo::new(if self.error.is_some() { 12.0 } else { 20.0 }).negrita(), if self.error.is_some() { Color::rgb(0xC42B1C) } else { TINTA });
        } else if let Some(e) = self.error.clone() {
            l.texto(&e, Rect::new(16.0, y - 16.0, c - 160.0, 32.0), chico, Color::rgb(0xC42B1C));
        }
        let lejos = if hay { [139.0, 95.0, 51.0] } else { [95.0, 51.0, 0.0] };
        let algo = !self.cola.pistas.is_empty();
        let aleatorio = self.cola.aleatorio;
        self.boton_de_barra(l, c - lejos[0], y, Z::Aleatorio, '\u{E8B1}', true, !aleatorio);
        self.boton_de_barra(l, c - lejos[1], y, Z::Anterior, '\u{E892}', algo, false);
        if hay {
            self.boton_de_barra(l, c - lejos[2], y, Z::Atras10, '\u{ED3C}', true, false);
            self.boton_de_barra(l, c + lejos[2], y, Z::Adelante30, '\u{ED3D}', true, false);
        }
        let siguiente = algo && self.cola.hay_siguiente();
        self.boton_de_barra(l, c + lejos[1], y, Z::Siguiente, '\u{E893}', siguiente, false);
        let repetir = self.cola.repetir;
        self.boton_de_barra(l, c + lejos[0], y, Z::Repetir, if repetir == Repetir::Una { '\u{E8ED}' } else { '\u{E8EE}' }, true, repetir == Repetir::No);

        let play = Rect::new(c - 24.0, y - 24.0, 48.0, 48.0);
        self.zonas.poner(play, Z::Reproducir);
        if self.zonas.encima(Z::Reproducir) {
            l.circulo(c, y, 23.0, Color::alfa(0, 0.04), None);
        }
        let activo = hay || algo || !self.vista.is_empty();
        if hay {
            anillo(l, c, y, 23.0);
        } else {
            l.circulo(c, y, 23.0, Color::rgb(0xEAEAEA), Some(3.0));
        }
        l.icono(if self.pausado() { '\u{F5B0}' } else { '\u{F8AE}' }, play, 18.0, if activo { TINTA } else { APAGADA });

        let mudo = self.ajustes.silencio || self.ajustes.volumen == 0.0;
        let glifo = if mudo { '\u{E74F}' } else if self.ajustes.volumen < 0.34 { '\u{E993}' } else if self.ajustes.volumen < 0.67 { '\u{E994}' } else { '\u{E995}' };
        self.boton_de_barra(l, v.ancho - 154.0, y, Z::Volumen, glifo, true, false);
        if !angosta {
            self.boton_de_barra(l, v.ancho - 110.0, y, Z::Completa, if self.completa { '\u{E73F}' } else { '\u{E740}' }, hay, false);
            self.boton_de_barra(l, v.ancho - 66.0, y, Z::Mini, '\u{EE47}', hay, false);
        }
        self.boton_de_barra(l, v.ancho - 22.0, y, Z::Mas, '\u{E712}', true, false);
    }

    pub fn pintar_volumen(&mut self, l: &Lienzo, v: &Ventana) {
        let r = Rect::new(v.ancho - 451.0, v.alto - PIE + 31.0, 282.0, 61.0);
        l.redondo(Rect::new(r.x - 2.0, r.y + 1.0, r.w + 4.0, r.h + 4.0), 10.0, Color::alfa(0, 0.06));
        l.redondo(r, 8.0, Color::rgb(0xF9F9F9));
        l.contorno(r, 8.0, BORDE);
        self.zonas.poner(r, Z::Panel);
        let mudo = self.ajustes.silencio || self.ajustes.volumen == 0.0;
        let boton = Rect::new(r.x + 9.0, r.y + 9.0, 42.0, 42.0);
        self.zonas.boton(l, boton, Z::VolSilencio, true, tema::CLARO);
        l.icono(if mudo { '\u{E74F}' } else { '\u{E995}' }, boton, 16.0, TINTA);
        let barra = Rect::new(r.x + 52.0, r.y + 18.0, 192.0, 24.0);
        self.zonas.poner(barra, Z::VolBarra);
        let valor = if mudo { 0.0 } else { self.ajustes.volumen as f32 };
        deslizador(l, barra, valor, self.acento(), Color::rgb(0xFFFFFF), Color::rgb(0x8B8B8B), self.zonas.encima(Z::VolBarra));
        l.texto(&format!("{:.0}", valor * 100.0), Rect::new(r.x + 246.0, r.y, 30.0, r.h), Estilo::new(12.0).centro(), TINTA);
    }

    /// Dibuja el cuadro actual del video ajustado a `area`.
    fn pintar_video(&mut self, l: &Lienzo, area: Rect) {
        let Some(m) = &mut self.motor else { return };
        let Some((w, h)) = m.tamano_de_video() else { return };
        let k = (area.w / w as f32).min(area.h / h as f32);
        let r = Rect::new((area.x + (area.w - w as f32 * k) / 2.0).round(), (area.y + (area.h - h as f32 * k) / 2.0).round(), (w as f32 * k).round(), (h as f32 * k).round());
        // No se copia a más resolución que la del video.
        let medida = ((r.w as u32).clamp(1, w), (r.h as u32).clamp(1, h));
        let nuevo = self.video.as_ref().is_none_or(|d| d.generacion != l.generacion() || d.medida != medida);
        if nuevo {
            self.video = l.textura_de_video(medida.0, medida.1).map(|(textura, imagen)| Destino { generacion: l.generacion(), textura, imagen, medida });
        }
        if let Some(d) = &self.video {
            m.cuadro(&d.textura, SIZE { cx: d.medida.0 as i32, cy: d.medida.1 as i32 }, nuevo);
            l.imagen(&d.imagen, r, 1.0);
        }
    }

    pub fn pintar_escena(&mut self, l: &Lienzo, v: &Ventana) {
        let video = self.sonando_video();
        let barra = if self.completa { 0.0 } else { 32.0 };
        let area = if self.completa { Rect::new(0.0, 0.0, v.ancho, v.alto) } else { Rect::new(0.0, barra, v.ancho, v.alto - PIE - barra) };
        let libre = if v.mica { barra } else { 0.0 };
        l.rellenar(Rect::new(0.0, libre, v.ancho, v.alto - libre), if video { Color::rgb(0) } else { Color::rgb(0xF3F3F3) });
        self.zonas.poner(area, Z::Escena);
        if video {
            self.pintar_video(l, area);
        } else if let Some(p) = self.sonando.clone() {
            let lado = 256.0_f32.min(area.h - 32.0).max(64.0);
            let abajo = if self.completa { v.alto - PIE - 16.0 } else { area.abajo() - 16.0 };
            let arte = Rect::new(16.0, abajo - lado, lado, lado);
            for i in (1..=10).rev() {
                let d = i as f32;
                l.redondo(Rect::new(arte.x - d, arte.y - d + 6.0, lado + 2.0 * d, lado + 2.0 * d), 8.0 + d, Color::alfa(0, 0.008));
            }
            self.caratula(l, &p.ruta, arte, false, 8.0);
            let detalle = [p.artista.as_str(), p.album.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
            l.texto(&detalle, Rect::new(arte.derecha() + 20.0, abajo - 28.0, v.ancho - arte.derecha() - 40.0, 24.0), Estilo::new(14.0), SUAVE);
        }
        let quieto = self.completa && !self.pausado() && self.movido.elapsed().as_secs() >= 3 && self.menu.is_none() && !self.volumen_abierto;
        if !self.completa {
            if !v.mica {
                l.rellenar(Rect::new(0.0, 0.0, v.ancho, 32.0), Color::rgb(0xFCFCFC));
            }
            let atras = Rect::new(4.0, 0.0, 40.0, 32.0);
            self.zonas.boton(l, atras, Z::Atras, true, tema::CLARO);
            l.icono('\u{E72B}', atras, 14.0, TINTA);
            logotipo(l, 68.0, 16.0, 9.0);
            l.texto("Reproductor multimedia", Rect::new(88.0, 6.0, 260.0, 20.0), Estilo::new(12.0), TINTA);
            self.pintar_barra(l, v);
        } else if !quieto {
            let atras = Rect::new(12.0, 12.0, 40.0, 40.0);
            l.redondo(atras, 4.0, Color::alfa(0xFFFFFF, 0.85));
            self.zonas.boton(l, atras, Z::Atras, true, tema::CLARO);
            l.icono('\u{E72B}', atras, 14.0, TINTA);
            self.pintar_barra(l, v);
        }
    }

    pub fn pintar_mini(&mut self, l: &Lienzo, v: &Ventana) {
        let libre = if v.mica { 32.0 } else { 0.0 };
        l.rellenar(Rect::new(0.0, libre, v.ancho, v.alto - libre), Color::rgb(0xFCFCFC));
        if self.sonando_video() {
            self.pintar_video(l, Rect::new(0.0, 32.0, v.ancho, v.alto - 32.0 - 64.0));
        }
        logotipo(l, 24.0, 18.0, 9.0);
        l.texto("Reproductor multimedia", Rect::new(44.0, 8.0, v.ancho - 100.0, 20.0), Estilo::new(12.0), TINTA);
        let cx = (v.ancho / 2.0).round();
        let cy = if self.sonando_video() { v.alto - 34.0 } else { (v.alto * 0.46).round() };
        if !self.sonando_video()
            && let Some(t) = self.sonando.as_ref().map(|p| p.titulo.clone())
        {
            l.texto(&t, Rect::new(20.0, cy + 36.0, v.ancho - 40.0, 24.0), Estilo::new(14.0).negrita().centro(), TINTA);
        }
        let algo = !self.cola.pistas.is_empty();
        self.boton_de_barra(l, cx - 48.0, cy, Z::Anterior, '\u{E892}', algo, false);
        let siguiente = algo && self.cola.hay_siguiente();
        self.boton_de_barra(l, cx + 48.0, cy, Z::Siguiente, '\u{E893}', siguiente, false);
        let play = Rect::new(cx - 22.0, cy - 22.0, 44.0, 44.0);
        self.zonas.poner(play, Z::Reproducir);
        anillo(l, cx, cy, 21.0);
        l.icono(if self.pausado() { '\u{F5B0}' } else { '\u{F8AE}' }, play, 16.0, TINTA);
        let restaurar = Rect::new(v.ancho - 48.0, v.alto - 48.0, 36.0, 36.0);
        self.zonas.boton(l, restaurar, Z::Restaurar, true, tema::CLARO);
        l.icono('\u{EE47}', restaurar, 16.0, TINTA);
        let (posicion, total) = self.posicion_y_duracion();
        if total > 0.0 {
            l.rellenar(Rect::new(0.0, v.alto - 3.0, v.ancho * (posicion / total) as f32, 3.0), self.acento());
        }
    }
}
