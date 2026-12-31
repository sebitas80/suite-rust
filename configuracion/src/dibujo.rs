//! La barra lateral, el título con su camino y las filas de cada página.
use crate::filas::{Control, Fila};
use crate::indice::{self, SECCIONES};
use crate::{Config, Z};
use kit::controles::{boton, desplegable, interruptor, tarjeta};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

pub const TITULO: f32 = 40.0;
pub const OPCION: f32 = 34.0;
/// Dónde empiezan las filas.
const ARRIBA: f32 = 108.0;

fn alto(f: &Fila) -> f32 {
    match f.control {
        Control::Grupo => 40.0,
        _ if f.detalle.is_empty() => 54.0,
        _ => 66.0,
    }
}

impl Config {
    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), tema::FONDO);
        }
        let lateral = if v.ancho >= 900.0 { 280.0 } else { 56.0 };
        self.barra_lateral(l, v, lateral);
        self.contenido(l, v, lateral);
        self.barra_de_titulo(l, v);
        // Con la barra compacta, el cuadro de búsqueda aparece flotando.
        if lateral < 100.0 && self.busqueda.enfocado {
            let fondo = Rect::new(lateral, 44.0, 344.0, 46.0);
            l.redondo(fondo, 8.0, tema::EMERGENTE);
            l.contorno(fondo, 8.0, tema::BORDE_TARJETA);
            self.zonas.poner(fondo, Z::Fondo);
            self.caja_de_busqueda(l, Rect::new(fondo.x + 6.0, fondo.y + 6.0, fondo.w - 12.0, 34.0));
        }
        if !self.resultados.is_empty() {
            self.lista_de_resultados(l);
        }
        if self.emergente.is_some() {
            self.lista_abierta(l, v);
        }
    }

    fn barra_de_titulo(&mut self, l: &Lienzo, v: &Ventana) {
        let tinta = if v.activa { tema::TINTA } else { tema::TINTA_APAGADA };
        let atras = Rect::new(6.0, 4.0, 40.0, 32.0);
        let puede = !self.historial.is_empty();
        if puede {
            self.zonas.boton(l, atras, Z::Atras, true, tema::CLARO);
        }
        l.icono('\u{E72B}', atras, 12.0, if puede { tinta } else { tema::TINTA_APAGADA });
        l.texto("Configuración", Rect::new(56.0, 4.0, 200.0, 32.0), Estilo::new(12.0), tinta);
    }

    fn barra_lateral(&mut self, l: &Lienzo, v: &Ventana, ancho: f32) {
        let ancha = ancho > 100.0;
        let mut y = 48.0;
        if ancha {
            let r = Rect::new(8.0, y, ancho - 16.0, 64.0);
            if self.zonas.encima(Z::Usuario) {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            self.zonas.poner(r, Z::Usuario);
            l.circulo(44.0, y + 32.0, 26.0, tema::acento(), None);
            let inicial: String = self.usuario.0.chars().take(1).flat_map(char::to_uppercase).collect();
            l.texto(&inicial, Rect::new(18.0, y + 6.0, 52.0, 52.0), Estilo::new(22.0).negrita().centro(), tema::TARJETA);
            l.texto(&self.usuario.0, Rect::new(82.0, y + 10.0, ancho - 96.0, 22.0), Estilo::new(14.0).negrita(), tema::TINTA);
            l.texto(&self.usuario.1, Rect::new(82.0, y + 32.0, ancho - 96.0, 20.0), Estilo::new(12.0), tema::TINTA_SUAVE);
            y += 76.0;
            self.caja_de_busqueda(l, Rect::new(16.0, y, ancho - 32.0, 34.0));
            y += 46.0;
        } else {
            let r = Rect::new(8.0, y, ancho - 16.0, 34.0);
            if self.zonas.encima(Z::Lupa) || self.busqueda.enfocado {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            l.icono('\u{E721}', Rect::new(r.x + 8.0, r.y, 28.0, r.h), 16.0, tema::TINTA);
            self.zonas.poner(r, Z::Lupa);
            y += 40.0;
        }
        let actual = indice::seccion(&self.pagina).to_string();
        let paso = ((v.alto - y - 6.0) / SECCIONES.len() as f32).min(38.0);
        for (i, (id, nombre, glifo)) in SECCIONES.into_iter().enumerate() {
            let r = Rect::new(8.0, y, ancho - 16.0, paso - 2.0);
            let elegida = id == actual;
            if elegida || self.zonas.encima(Z::Seccion(i)) {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            if elegida {
                l.redondo(Rect::new(r.x, r.y + r.h / 2.0 - 8.0, 3.0, 16.0), 1.5, tema::acento());
            }
            l.icono(glifo, Rect::new(r.x + 8.0, r.y, 28.0, r.h), 16.0, tema::TINTA);
            if ancha {
                l.texto(nombre, Rect::new(r.x + 46.0, r.y, r.w - 52.0, r.h), Estilo::new(14.0), tema::TINTA);
            }
            self.zonas.poner(r, Z::Seccion(i));
            y += paso;
        }
    }

    fn caja_de_busqueda(&mut self, l: &Lienzo, b: Rect) {
        l.redondo(b, 4.0, tema::TARJETA);
        l.contorno(b, 4.0, tema::BORDE_TARJETA);
        let raya = if self.busqueda.enfocado { 2.0 } else { 1.0 };
        l.rellenar(Rect::new(b.x + 2.0, b.abajo() - raya, b.w - 4.0, raya), if self.busqueda.enfocado { tema::acento() } else { tema::TINTA_APAGADA });
        self.busqueda.pintar(l, Rect::new(b.x + 12.0, b.y, b.w - 44.0, b.h), "Buscar una configuración", tema::acento());
        l.icono('\u{E721}', Rect::new(b.derecha() - 30.0, b.y, 24.0, b.h), 12.0, tema::TINTA_SUAVE);
        self.zonas.poner(b, Z::Buscar);
    }

    fn contenido(&mut self, l: &Lienzo, v: &Ventana, lateral: f32) {
        let area = Rect::new(lateral, ARRIBA, v.ancho - lateral, v.alto - ARRIBA);
        let x = lateral + 28.0;
        let ancho = (v.ancho - x - 28.0).min(1000.0);
        let total: f32 = self.filas.iter().map(|f| alto(f) + 4.0).sum::<f32>() + 24.0;
        self.desp.ajustar(area, total);
        l.recortar(area);
        let mut y = area.y - self.desp.pos;
        for i in 0..self.filas.len() {
            let h = alto(&self.filas[i]);
            if y + h > area.y && y < area.abajo() {
                self.fila(l, i, Rect::new(x, y, ancho, h), area);
            }
            y += h + 4.0;
        }
        if self.filas.is_empty() {
            l.texto("No hay nada que mostrar en este equipo.", Rect::new(x, area.y + 8.0, ancho, 30.0), Estilo::new(14.0), tema::TINTA_SUAVE);
        }
        l.fin_recorte();
        self.desp.pintar(l, tema::TINTA_APAGADA);
        // El título, con las páginas de arriba como enlaces.
        let partes: Vec<&str> = self.pagina.split('/').collect();
        let grande = Estilo::new(26.0).negrita();
        let mut nombres: Vec<String> = (0..partes.len()).map(|n| indice::titulo(&partes[..=n].join("/"))).collect();
        // Si la ruta no entra, se abrevian las de más arriba, nunca la página actual.
        for n in 0..partes.len() - 1 {
            let total: f32 = nombres.iter().map(|t| l.ancho_texto(t, grande) + 34.0).sum::<f32>() - 34.0;
            if total <= v.ancho - x - 16.0 {
                break;
            }
            nombres[n] = "…".into();
        }
        let mut tx = x;
        for (n, nombre) in nombres.iter().enumerate() {
            let ultima = n + 1 == partes.len();
            let w = l.ancho_texto(nombre, grande).min(v.ancho - tx - 16.0);
            let r = Rect::new(tx, 52.0, w + 2.0, 44.0);
            let color = if ultima || self.zonas.encima(Z::Miga(n)) { tema::TINTA } else { tema::TINTA_SUAVE };
            l.texto(nombre, r, grande, color);
            if !ultima {
                self.zonas.poner(r, Z::Miga(n));
                l.icono('\u{E76C}', Rect::new(r.derecha() + 4.0, 52.0, 24.0, 44.0), 13.0, tema::TINTA_SUAVE);
            }
            tx += w + 34.0;
        }
        // `SUITE_FOTO` lo esconde para las capturas del README.
        if crate::cambios::en_prueba() && std::env::var_os("SUITE_FOTO").is_none() {
            l.texto("Modo de prueba: no se cambia nada", Rect::new(v.ancho - 420.0, 4.0, 260.0, 32.0), Estilo::new(11.0).der(), tema::TINTA_SUAVE);
        }
    }

    fn fila(&mut self, l: &Lienzo, i: usize, r: Rect, area: Rect) {
        // Solo responde lo que se ve dentro del área.
        let visible = |q: Rect| {
            let (y0, y1) = (q.y.max(area.y), q.abajo().min(area.abajo()));
            Rect::new(q.x, y0, q.w, (y1 - y0).max(0.0))
        };
        let fila = &self.filas[i];
        if matches!(fila.control, Control::Grupo) {
            l.texto(&fila.titulo, Rect::new(r.x, r.y + 8.0, r.w, 30.0), Estilo::new(14.0).negrita(), tema::TINTA);
            return;
        }
        tarjeta(l, r);
        let entera = matches!(fila.control, Control::Pagina(_) | Control::Original(_));
        if entera && self.zonas.encima(Z::Fila(i)) {
            l.redondo(r, 4.0, tema::RESALTE);
        }
        if entera {
            self.zonas.poner(visible(r), Z::Fila(i));
        }
        l.icono(fila.icono, Rect::new(r.x + 14.0, r.y, 24.0, r.h), 18.0, tema::TINTA);
        // El control va a la derecha; el texto ocupa lo que quede.
        let derecha = r.derecha() - 16.0;
        let cy = r.y + r.h / 2.0;
        let control = |w: f32, h: f32| Rect::new(derecha - w, (cy - h / 2.0).round(), w, h);
        let ancho_control = match &fila.control {
            Control::Interruptor(..) => 140.0,
            // La lista se ensancha si lo elegido es largo.
            Control::Lista(o, e, _) => (e.and_then(|n| o.get(n)).map_or(0.0, |t| l.ancho_texto(t, Estilo::new(14.0))) + 52.0).clamp(240.0, (r.w * 0.45).max(240.0)),
            Control::Deslizador(..) => 290.0,
            Control::Texto(..) => 260.0,
            Control::Boton(t, _) => (l.ancho_texto(t, Estilo::new(14.0)) + 32.0).max(96.0),
            Control::Valor(t) => (l.ancho_texto(t, Estilo::new(14.0)) + 4.0).min(r.w * 0.55),
            Control::Barra(..) => 340.0,
            _ => 24.0,
        };
        let w_texto = (r.w - 52.0 - 32.0 - ancho_control).max(60.0);
        if fila.detalle.is_empty() {
            l.texto(&fila.titulo, Rect::new(r.x + 52.0, r.y, w_texto, r.h), Estilo::new(14.0), tema::TINTA);
        } else {
            l.texto(&fila.titulo, Rect::new(r.x + 52.0, r.y + 11.0, w_texto, 22.0), Estilo::new(14.0), tema::TINTA);
            l.texto(&fila.detalle, Rect::new(r.x + 52.0, r.y + 34.0, w_texto, 20.0), Estilo::new(12.0), tema::TINTA_SUAVE);
        }
        let sobre = self.zonas.encima(Z::Control(i));
        match &fila.control {
            Control::Interruptor(si, _) => {
                let s = control(40.0, 32.0);
                l.texto(if *si { "Activado" } else { "Desactivado" }, Rect::new(s.x - 100.0, s.y, 90.0, s.h), Estilo::new(14.0).der(), tema::TINTA);
                interruptor(l, s, *si, sobre, tema::acento());
                self.zonas.poner(visible(Rect::new(s.x - 4.0, s.y, 48.0, s.h)), Z::Control(i));
            }
            Control::Lista(o, elegida, _) => {
                let s = control(ancho_control, 32.0);
                desplegable(l, s, elegida.and_then(|n| o.get(n)).map_or("Elegir…", String::as_str), sobre);
                self.zonas.poner(visible(s), Z::Control(i));
            }
            Control::Deslizador(min, max, v, sufijo, _) => {
                let s = control(220.0, 32.0);
                let t = (*v - *min) as f32 / (*max - *min).max(1) as f32;
                l.texto(&format!("{v}{sufijo}"), Rect::new(s.x - 66.0, s.y, 58.0, s.h), Estilo::new(14.0).der(), tema::TINTA);
                kit::controles::deslizador(l, s, t, tema::acento(), tema::TARJETA, tema::BORDE_TARJETA, sobre);
                self.zonas.poner(visible(s), Z::Control(i));
            }
            Control::Texto(actual, _) => {
                let s = control(260.0, 32.0);
                l.redondo(s, 4.0, tema::TARJETA);
                l.contorno(s, 4.0, tema::BORDE_TARJETA);
                let dentro = Rect::new(s.x + 8.0, s.y, s.w - 16.0, s.h);
                match &mut self.editando {
                    Some((n, c)) if *n == i => {
                        l.rellenar(Rect::new(s.x + 2.0, s.abajo() - 2.0, s.w - 4.0, 2.0), tema::acento());
                        c.pintar(l, dentro, "", tema::acento());
                    }
                    _ => l.texto(actual, dentro, Estilo::new(14.0), tema::TINTA),
                }
                self.zonas.poner(visible(s), Z::Control(i));
            }
            Control::Boton(t, _) => {
                let s = control(ancho_control, 32.0);
                boton(l, s, t, sobre, None);
                self.zonas.poner(visible(s), Z::Control(i));
            }
            Control::Valor(t) => {
                l.texto(t, control(ancho_control, 32.0), Estilo::new(14.0).der(), tema::TINTA_SUAVE);
            }
            Control::Barra(parte, t) => {
                let s = Rect::new(derecha - 160.0, cy - 3.0, 160.0, 6.0);
                l.redondo(s, 3.0, tema::BORDE_TARJETA);
                let lleno = if *parte > 0.9 { Color::rgb(0xC42B1C) } else { tema::acento() };
                l.redondo(Rect::new(s.x, s.y, s.w * parte.clamp(0.0, 1.0), s.h), 3.0, lleno);
                l.texto(t, Rect::new(s.x - 182.0, cy - 12.0, 172.0, 24.0), Estilo::new(13.0).der(), tema::TINTA_SUAVE);
            }
            Control::Pagina(_) => l.icono('\u{E76C}', control(24.0, 32.0), 12.0, tema::TINTA_SUAVE),
            Control::Original(_) => l.icono('\u{E8A7}', control(24.0, 32.0), 14.0, tema::TINTA_SUAVE),
            Control::Grupo => {}
        }
    }

    fn lista_de_resultados(&mut self, l: &Lienzo) {
        let Some(b) = self.zonas.rect(Z::Buscar) else { return };
        let r = Rect::new(b.x, b.abajo() + 4.0, b.w.max(420.0), self.resultados.len() as f32 * OPCION + 8.0);
        l.redondo(r, 8.0, tema::EMERGENTE);
        l.contorno(r, 8.0, tema::BORDE_TARJETA);
        self.zonas.poner(r, Z::Fondo);
        for (i, (nombre, pagina)) in self.resultados.iter().enumerate() {
            let f = Rect::new(r.x + 4.0, r.y + 4.0 + i as f32 * OPCION, r.w - 8.0, OPCION - 2.0);
            if self.zonas.encima(Z::Resultado(i)) {
                l.redondo(f, 4.0, tema::RESALTE);
            }
            let glifo = SECCIONES.iter().find(|s| s.0 == indice::seccion(pagina)).map_or('\u{E713}', |s| s.2);
            l.icono(glifo, Rect::new(f.x + 6.0, f.y, 24.0, f.h), 14.0, tema::TINTA);
            // A la derecha, en qué página está, si no es ella misma.
            let donde = Some(indice::titulo(pagina)).filter(|d| d != nombre);
            let ancho = donde.as_ref().map_or(0.0, |d| l.ancho_texto(d, Estilo::new(12.0)).min(150.0) + 10.0);
            l.texto(nombre, Rect::new(f.x + 38.0, f.y, f.w - 44.0 - ancho, f.h), Estilo::new(14.0), tema::TINTA);
            if let Some(d) = &donde {
                l.texto(d, Rect::new(f.derecha() - ancho - 4.0, f.y, ancho, f.h), Estilo::new(12.0).der(), tema::TINTA_SUAVE);
            }
            self.zonas.poner(f, Z::Resultado(i));
        }
    }

    /// Las opciones de la lista abierta, con desplazamiento si son muchas.
    fn lista_abierta(&mut self, l: &Lienzo, v: &Ventana) {
        let Some(e) = &self.emergente else { return };
        let Some(Fila { control: Control::Lista(opciones, elegida, _), .. }) = self.filas.get(e.fila) else { return };
        let Some(boton) = self.zonas.rect(Z::Control(e.fila)) else {
            self.emergente = None;
            return;
        };
        let ancho = opciones.iter().map(|o| l.ancho_texto(o, Estilo::new(14.0)) + 56.0).fold(boton.w, f32::max).min(v.ancho - 32.0);
        let total = opciones.len() as f32 * OPCION + 8.0;
        let alto = total.min(v.alto - TITULO - 16.0).min(OPCION * 12.0 + 8.0);
        // Se abre tapando el botón, como en Windows, sin salirse de la ventana.
        let y = (boton.y - elegida.unwrap_or(0) as f32 * OPCION - 4.0 + e.desp.pos).clamp(TITULO + 8.0, v.alto - alto - 8.0);
        let r = Rect::new((boton.derecha() - ancho).max(16.0), y, ancho, alto);
        // Todo lo de atrás queda tapado para el puntero.
        self.zonas.poner(Rect::new(0.0, 0.0, v.ancho, v.alto), Z::Fondo);
        for d in 1..=6 {
            let d = d as f32;
            l.redondo(Rect::new(r.x - d, r.y - d + 4.0, r.w + 2.0 * d, r.h + 2.0 * d), 8.0 + d, Color::alfa(0, 0.012));
        }
        l.redondo(r, 8.0, tema::EMERGENTE);
        l.contorno(r, 8.0, tema::BORDE_TARJETA);
        let mut desp = e.desp;
        desp.ajustar(r, total);
        let (marcada, elegida) = (e.marcada, *elegida);
        l.recortar(Rect::new(r.x, r.y + 2.0, r.w, r.h - 4.0));
        for (i, o) in opciones.iter().enumerate() {
            let f = Rect::new(r.x + 4.0, r.y + 4.0 + i as f32 * OPCION - desp.pos, r.w - 8.0, OPCION - 2.0);
            if f.abajo() < r.y || f.y > r.abajo() {
                continue;
            }
            let si = elegida == Some(i);
            if si || i == marcada || self.zonas.encima(Z::Opcion(i)) {
                l.redondo(f, 4.0, tema::RESALTE);
            }
            if si {
                l.redondo(Rect::new(f.x, f.y + 8.0, 3.0, 16.0), 1.5, tema::acento());
            }
            l.texto(o, Rect::new(f.x + 14.0, f.y, f.w - 20.0, f.h), Estilo::new(14.0), tema::TINTA);
            let (y0, y1) = (f.y.max(r.y), f.abajo().min(r.abajo()));
            self.zonas.poner(Rect::new(f.x, y0, f.w - 12.0, (y1 - y0).max(0.0)), Z::Opcion(i));
        }
        l.fin_recorte();
        desp.pintar(l, tema::TINTA_APAGADA);
        if let Some(e) = &mut self.emergente {
            e.desp = desp;
        }
    }
}
