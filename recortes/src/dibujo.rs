//! Todo lo que se ve: la barra, la captura con sus anotaciones y la capa para elegir qué recortar.
use crate::captura;
use crate::marcas::{Forma, Marca, Tipo};
use crate::{COLORES, Fase, Herramienta, Modo, Recortes, Seleccion, Z};
use kit::controles::deslizador;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

const TITULO: f32 = 32.0;
const HERRAMIENTAS: f32 = 56.0;
/// Alto de la barra de título más la de herramientas.
pub const BARRAS: f32 = TITULO + HERRAMIENTAS;

/// El grosor más chico y el más grande de cada herramienta, en píxeles.
pub fn limites(h: Herramienta) -> (f32, f32) {
    match h {
        Herramienta::Resaltador => (8.0, 60.0),
        _ => (1.0, 24.0),
    }
}

/// Los colores elegidos se ven tal cual, también en el tema oscuro.
fn sin_noche(dibujar: impl FnOnce()) {
    let antes = tema::oscuro();
    tema::poner_oscuro(false);
    dibujar();
    tema::poner_oscuro(antes);
}

fn icono_de_formas(l: &Lienzo, r: Rect, c: Color) {
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    l.contorno(Rect::new(x - 9.0, y - 9.0, 12.0, 12.0), 1.0, c);
    l.circulo(x + 2.5, y + 2.5, 6.0, c, Some(1.0));
}

impl Recortes {
    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        if matches!(self.fase, Fase::Eligiendo(_)) {
            // La selección se saca un momento para poder anotar zonas mientras se pinta.
            if let Fase::Eligiendo(s) = std::mem::replace(&mut self.fase, Fase::Inicio) {
                self.capa_de_seleccion(l, &s);
                self.fase = Fase::Eligiendo(s);
            }
            return;
        }
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), tema::FONDO);
        }
        l.icono('\u{F406}', Rect::new(14.0, 0.0, 16.0, TITULO), 14.0, tema::acento());
        l.texto("Recortes", Rect::new(40.0, 0.0, 200.0, TITULO), Estilo::new(12.0), if v.activa { tema::TINTA } else { tema::TINTA_APAGADA });
        self.barra(l, v);

        let area = Rect::new(16.0, BARRAS + 8.0, v.ancho - 32.0, v.alto - BARRAS - 24.0);
        if self.doc.is_some() {
            self.documento(l, v, area);
        } else {
            let medio = area.y + area.h / 2.0;
            l.texto("Presiona Nuevo para comenzar a recortar", Rect::new(area.x, medio - 28.0, area.w, 28.0), Estilo::new(16.0).centro(), tema::TINTA);
            l.texto("Ctrl+N: nueva captura · Ctrl+O: abrir una imagen", Rect::new(area.x, medio + 4.0, area.w, 22.0), Estilo::new(13.0).centro(), tema::TINTA_SUAVE);
        }
        if self.paleta {
            self.opciones_de_herramienta(l, v);
        }
        if let Some((texto, _)) = &self.aviso {
            let w = (l.ancho_texto(texto, Estilo::new(13.0)) + 32.0).min(v.ancho - 16.0);
            let r = Rect::new(((v.ancho - w) / 2.0).round(), v.alto - 44.0, w, 32.0);
            l.redondo(r, 6.0, tema::TARJETA);
            l.contorno(r, 6.0, tema::BORDE_TARJETA);
            l.texto(texto, r, Estilo::new(13.0).centro(), tema::TINTA);
        }
        if let Some(m) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    fn boton_de_barra(&mut self, l: &Lienzo, r: Rect, z: Z, habilitado: bool, elegido: bool) {
        if habilitado && (self.zonas.encima(z) || elegido) {
            l.redondo(r, 4.0, tema::RESALTE);
        }
        if elegido {
            l.redondo(Rect::new(r.x + r.w / 2.0 - 8.0, r.abajo() - 3.0, 16.0, 3.0), 1.5, tema::acento());
        }
        if habilitado {
            self.zonas.poner(r, z);
        }
    }

    fn icono_de_barra(&mut self, l: &Lienzo, r: Rect, z: Z, glifo: char, habilitado: bool, elegido: bool) {
        self.boton_de_barra(l, r, z, habilitado, elegido);
        l.icono(glifo, r, 16.0, if habilitado { tema::TINTA } else { tema::TINTA_APAGADA });
    }

    fn barra(&mut self, l: &Lienzo, v: &Ventana) {
        let y = TITULO + 8.0;
        let nuevo = Rect::new(8.0, y, 100.0, 40.0);
        l.redondo(nuevo, 4.0, if self.zonas.encima(Z::Nuevo) { tema::FONDO } else { tema::TARJETA });
        l.contorno(nuevo, 4.0, tema::BORDE_TARJETA);
        l.icono('\u{E710}', Rect::new(nuevo.x + 14.0, y, 16.0, 40.0), 14.0, tema::TINTA);
        l.texto("Nuevo", Rect::new(nuevo.x + 38.0, y, 56.0, 40.0), Estilo::new(14.0), tema::TINTA);
        self.zonas.poner(nuevo, Z::Nuevo);

        let modo = Rect::new(114.0, y, 56.0, 40.0);
        self.boton_de_barra(l, modo, Z::ElegirModo, true, false);
        l.icono(self.modo.glifo(), Rect::new(modo.x + 8.0, y, 24.0, 40.0), 16.0, tema::TINTA);
        l.icono('\u{E70D}', Rect::new(modo.x + 34.0, y, 16.0, 40.0), 9.0, tema::TINTA_SUAVE);
        let retraso = Rect::new(174.0, y, 56.0, 40.0);
        self.boton_de_barra(l, retraso, Z::ElegirRetraso, true, false);
        if self.retraso == 0 {
            l.icono('\u{E823}', Rect::new(retraso.x + 8.0, y, 24.0, 40.0), 16.0, tema::TINTA);
        } else {
            l.texto(&format!("{} s", self.retraso), Rect::new(retraso.x + 6.0, y, 28.0, 40.0), Estilo::new(13.0).centro(), tema::TINTA);
        }
        l.icono('\u{E70D}', Rect::new(retraso.x + 34.0, y, 16.0, 40.0), 9.0, tema::TINTA_SUAVE);

        let mut x = v.ancho - 48.0;
        self.icono_de_barra(l, Rect::new(x, y, 40.0, 40.0), Z::Mas, '\u{E712}', true, false);
        let (hay, atras, adelante) = self.doc.as_ref().map_or((false, false, false), |d| (true, d.puede_deshacer(), d.puede_rehacer()));
        if !hay {
            return;
        }
        for (z, glifo, habilitado) in [(Z::Guardar, '\u{E74E}', true), (Z::Copiar, '\u{E8C8}', true), (Z::Rehacer, '\u{E7A6}', adelante), (Z::Deshacer, '\u{E7A7}', atras)] {
            x -= 44.0;
            self.icono_de_barra(l, Rect::new(x, y, 40.0, 40.0), z, glifo, habilitado, false);
        }
        // Las herramientas van al medio, sin pisar a las de los costados.
        let herramientas = [(Herramienta::Boli, '\u{ED63}'), (Herramienta::Resaltador, '\u{ED64}'), (Herramienta::Borrador, '\u{ED60}'), (Herramienta::Formas, ' '), (Herramienta::Recorte, '\u{E7A8}')];
        let ancho = herramientas.len() as f32 * 44.0;
        let inicio = ((v.ancho - ancho) / 2.0).clamp(236.0, (x - ancho - 4.0).max(236.0)).round();
        for (i, (h, glifo)) in herramientas.into_iter().enumerate() {
            let r = Rect::new(inicio + i as f32 * 44.0, y, 40.0, 40.0);
            let elegida = self.herramienta == h;
            if h == Herramienta::Formas {
                self.boton_de_barra(l, r, Z::Herramienta(h), true, elegida);
                icono_de_formas(l, r, tema::TINTA);
            } else {
                self.icono_de_barra(l, r, Z::Herramienta(h), glifo, true, elegida);
            }
        }
    }

    fn documento(&mut self, l: &Lienzo, v: &Ventana, area: Rect) {
        let Some(d) = &self.doc else { return };
        let (ancho, alto) = (d.vista.px.ancho as f32 / v.escala, d.vista.px.alto as f32 / v.escala);
        let k = (area.w / ancho).min(area.h / alto).min(1.0);
        let (w, h) = (ancho * k, alto * k);
        // En píxeles enteros, para que a tamaño real se vea nítida.
        let entero = |p: f32| (p * v.escala).round() / v.escala;
        let destino = Rect::new(entero(area.x + (area.w - w) / 2.0), entero(area.y + (area.h - h) / 2.0), w, h);
        let origen = d.origen();
        if let Some(img) = d.vista.imagen(l) {
            sin_noche(|| l.foto(&img, destino, None, k >= 0.999));
        }
        self.destino = destino;
        self.zonas.poner(destino, Z::Imagen);
        let por_dip = self.px_por_dip();
        let a_pantalla = |p: (f32, f32)| (destino.x + (p.0 - origen.0) / por_dip, destino.y + (p.1 - origen.1) / por_dip);
        if let Some(t) = &self.trazo {
            sin_noche(|| {
                l.recortar(destino);
                pintar_trazo(l, t, a_pantalla, por_dip);
                l.fin_recorte();
            });
        }
        if self.herramienta == Herramienta::Recorte {
            match self.marco {
                Some((a, b)) => {
                    let (a, b) = (a_pantalla(a), a_pantalla(b));
                    let m = Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
                    let velo = Color::alfa(0, 0.5);
                    sin_noche(|| {
                        l.rellenar(Rect::new(destino.x, destino.y, destino.w, m.y - destino.y), velo);
                        l.rellenar(Rect::new(destino.x, m.abajo(), destino.w, destino.abajo() - m.abajo()), velo);
                        l.rellenar(Rect::new(destino.x, m.y, m.x - destino.x, m.h), velo);
                        l.rellenar(Rect::new(m.derecha(), m.y, destino.derecha() - m.derecha(), m.h), velo);
                        l.contorno(m, 0.0, Color::rgb(0xFFFFFF));
                    });
                    let y = (m.abajo() + 6.0).min(v.alto - 40.0);
                    let x = (m.x + m.w / 2.0 - 36.0).clamp(8.0, v.ancho - 80.0);
                    for (i, (z, glifo)) in [(Z::AplicarRecorte, '\u{E73E}'), (Z::CancelarRecorte, '\u{E711}')].into_iter().enumerate() {
                        let b = Rect::new(x + i as f32 * 38.0, y, 34.0, 32.0);
                        l.redondo(b, 4.0, if self.zonas.encima(z) { tema::FONDO } else { tema::TARJETA });
                        l.contorno(b, 4.0, tema::BORDE_TARJETA);
                        l.icono(glifo, b, 14.0, tema::TINTA);
                        self.zonas.poner(b, z);
                    }
                }
                None => {
                    let r = Rect::new(destino.x + destino.w / 2.0 - 130.0, destino.y + 8.0, 260.0, 30.0);
                    l.redondo(r, 6.0, tema::TARJETA);
                    l.texto("Arrastra para elegir el recorte", r, Estilo::new(13.0).centro(), tema::TINTA);
                }
            }
        }
    }

    /// Colores, grosor y formas, debajo del botón de la herramienta.
    fn opciones_de_herramienta(&mut self, l: &Lienzo, v: &Ventana) {
        let h = self.herramienta;
        let Some(ancla) = self.zonas.rect(Z::Herramienta(h)) else { return };
        let (color, grosor) = match h {
            Herramienta::Boli => self.boli,
            Herramienta::Resaltador => self.resaltador,
            _ => self.formas,
        };
        let formas = if h == Herramienta::Formas { 44.0 } else { 0.0 };
        let (w, alto) = (184.0, 116.0 + formas);
        let r = Rect::new((ancla.x + ancla.w / 2.0 - w / 2.0).clamp(8.0, v.ancho - w - 8.0), ancla.abajo() + 6.0, w, alto);
        for i in (1..=8).rev() {
            let d = i as f32;
            l.redondo(Rect::new(r.x - d, r.y - d + 3.0, r.w + 2.0 * d, r.h + 2.0 * d), 8.0 + d, Color::alfa(0, 0.015));
        }
        l.redondo(r, 8.0, tema::EMERGENTE);
        l.contorno(r, 8.0, tema::BORDE_TARJETA);
        self.zonas.poner(r, Z::Fondo);
        let mut y = r.y + 8.0;
        if formas > 0.0 {
            for (i, f) in [Forma::Linea, Forma::Flecha, Forma::Rectangulo, Forma::Elipse].into_iter().enumerate() {
                let b = Rect::new(r.x + 8.0 + i as f32 * 42.0, y, 40.0, 36.0);
                let z = Z::Forma(f);
                if self.zonas.encima(z) || self.forma == f {
                    l.redondo(b, 4.0, tema::RESALTE);
                }
                let (a, c) = ((b.x + 10.0, b.abajo() - 9.0), (b.derecha() - 10.0, b.y + 9.0));
                let muestra = Marca { tipo: Tipo::Forma(f), color: 0, grosor: 1.6, puntos: vec![if f == Forma::Flecha || f == Forma::Linea { a } else { (b.x + 10.0, b.y + 9.0) }, if f == Forma::Flecha || f == Forma::Linea { c } else { (b.derecha() - 10.0, b.abajo() - 9.0) }] };
                for linea in muestra.lineas() {
                    l.trazo(&linea, tema::TINTA, 1.6);
                }
                self.zonas.poner(b, z);
            }
            y += 44.0;
        }
        for (i, &c) in COLORES.iter().enumerate() {
            let (cx, cy) = (r.x + 24.0 + (i % 5) as f32 * 34.0, y + 14.0 + (i / 5) as f32 * 30.0);
            sin_noche(|| l.circulo(cx, cy, 10.0, Color::rgb(c), None));
            l.circulo(cx, cy, 10.0, tema::BORDE_TARJETA, Some(1.0));
            if i == color {
                l.circulo(cx, cy, 13.0, tema::acento(), Some(2.0));
            }
            self.zonas.poner(Rect::new(cx - 15.0, cy - 15.0, 30.0, 30.0), Z::Color(i));
        }
        let pista = Rect::new(r.x + 8.0, y + 64.0, r.w - 16.0, 32.0);
        let (menor, mayor) = limites(h);
        deslizador(l, pista, (grosor - menor) / (mayor - menor), tema::acento(), tema::TARJETA, tema::BORDE_TARJETA, self.zonas.encima(Z::Grosor));
        self.zonas.poner(pista, Z::Grosor);
    }

    /// La pantalla congelada, oscurecida salvo lo que se va a recortar, y los botones arriba.
    fn capa_de_seleccion(&mut self, l: &Lienzo, s: &Seleccion) {
        let k = 1.0 / self.escala;
        let px = &s.imagen.px;
        let entera = Rect::new(0.0, 0.0, px.ancho as f32 * k, px.alto as f32 * k);
        let en_pantalla = |c: captura::Caja| Rect::new(c.0 as f32 * k, c.1 as f32 * k, c.2 as f32 * k, c.3 as f32 * k);
        let elegido = match self.modo {
            Modo::Rectangulo => s.marcado(),
            Modo::Ventana => captura::ventana_en(&s.ventanas, s.hasta.0, s.hasta.1),
            _ => None,
        };
        sin_noche(|| {
            let Some(img) = s.imagen.imagen(l) else { return };
            l.foto(&img, entera, None, true);
            l.rellenar(entera, Color::alfa(0, 0.4));
            if let Some(c) = elegido.filter(|c| c.2 > 0 && c.3 > 0) {
                let r = en_pantalla(c);
                l.foto(&img, r, Some(Rect::new(c.0 as f32, c.1 as f32, c.2 as f32, c.3 as f32)), true);
                l.contorno(r, 0.0, Color::rgb(0xFFFFFF));
            }
            if self.modo == Modo::Libre && s.camino.len() > 1 {
                let camino: Vec<(f32, f32)> = s.camino.iter().map(|p| (p.0 * k, p.1 * k)).collect();
                l.trazo(&camino, Color::rgb(0xFFFFFF), 2.0);
            }
            // Los botones, arriba y al medio de la pantalla principal.
            let p = en_pantalla(s.principal);
            let r = Rect::new((p.x + p.w / 2.0 - 116.0).round(), p.y + 12.0, 232.0, 52.0);
            l.redondo(r, 8.0, Color::rgb(0x2B2B2B));
            l.contorno(r, 8.0, Color::rgb(0x454545));
            self.zonas.poner(r, Z::Fondo);
            let botones = [(Z::Capa(Modo::Rectangulo), Modo::Rectangulo.glifo()), (Z::Capa(Modo::Ventana), Modo::Ventana.glifo()), (Z::Capa(Modo::Completa), Modo::Completa.glifo()), (Z::Capa(Modo::Libre), Modo::Libre.glifo()), (Z::Cerrar, '\u{E711}')];
            for (i, (z, glifo)) in botones.into_iter().enumerate() {
                let b = Rect::new(r.x + 6.0 + i as f32 * 44.0, r.y + 6.0, 44.0, 40.0).encoger(2.0);
                if self.zonas.encima(z) || z == Z::Capa(self.modo) {
                    l.redondo(b, 4.0, Color::alfa(0xFFFFFF, 0.12));
                }
                l.icono(glifo, b, 16.0, Color::rgb(0xFFFFFF));
                self.zonas.poner(b, z);
            }
        });
    }
}

/// Lo que se está dibujando, antes de soltar.
fn pintar_trazo(l: &Lienzo, t: &Marca, a_pantalla: impl Fn((f32, f32)) -> (f32, f32), por_dip: f32) {
    let color = if t.tipo == Tipo::Resaltador { Color::alfa(t.color, 0.45) } else { Color::rgb(t.color) };
    for linea in t.lineas() {
        let puntos: Vec<(f32, f32)> = linea.into_iter().map(&a_pantalla).collect();
        l.trazo(&puntos, color, t.grosor / por_dip);
    }
}
