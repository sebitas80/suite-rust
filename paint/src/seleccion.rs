//! La selección que se mueve y se estira, el cuadro de texto y los cambios a toda la imagen.
use crate::documento::Capa;
use crate::mapa::{Color, Mapa, TRANSPARENTE, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::texto;
use crate::{Accion, Herramienta, Paint};

pub struct Seleccion {
    /// Dónde está ahora, en píxeles.
    pub caja: Zona,
    /// Contorno de la selección libre, en fracciones de la caja.
    pub contorno: Option<Vec<(f32, f32)>>,
    /// Los píxeles levantados (a su tamaño original), si ya se movió algo.
    pub flotante: Option<Mapa>,
    /// La capa sin lo levantado, y como estaba antes de todo.
    base: Option<Mapa>,
    antes: Option<Mapa>,
    /// Todo lo que se tocó de la capa.
    tocada: Zona,
}

impl Seleccion {
    fn nueva(caja: Zona, contorno: Option<Vec<(f32, f32)>>) -> Seleccion {
        Seleccion { caja, contorno, flotante: None, base: None, antes: None, tocada: Zona::default() }
    }

    /// El contorno en píxeles de la imagen.
    pub fn puntos(&self) -> Vec<(f32, f32)> {
        let c = self.caja;
        let (x, y, w, h) = (c.x0 as f32, c.y0 as f32, c.ancho() as f32, c.alto() as f32);
        match &self.contorno {
            Some(p) => p.iter().map(|q| (x + q.0 * w, y + q.1 * h)).collect(),
            None => vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        }
    }
}

/// Deja transparente lo que queda fuera del contorno (en fracciones del mapa).
fn enmascarar(m: &mut Mapa, contorno: &[(f32, f32)]) {
    let mut mascara = Mascara::nueva(m.ancho, m.alto);
    let puntos: Vec<(f32, f32)> = contorno.iter().map(|p| (p.0 * m.ancho as f32, p.1 * m.alto as f32)).collect();
    mascara.poligono(&puntos, 255);
    for (c, &v) in m.px.iter_mut().zip(&mascara.v) {
        *c = atenuar(*c, v);
    }
}

/// El cuadro donde se escribe.
pub struct Cuadro {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
    pub texto: String,
    pub cursor: usize,
    /// Dónde se ve el cursor, respecto de la esquina del cuadro: (x, y, alto).
    pub lugar: (i32, i32, i32),
    original: Mapa,
    pintado: Zona,
}

impl Paint {
    // ---------- selección con el ratón ----------

    pub fn pulsar_seleccion(&mut self, p: (f32, f32)) {
        let margen = 7.0 / self.k();
        if let Some(s) = &self.seleccion {
            let c = s.caja;
            let esquinas = [(c.x0, c.y0), (c.x1, c.y0), (c.x1, c.y1), (c.x0, c.y1)].map(|q| (q.0 as f32, q.1 as f32));
            if let Some(i) = esquinas.iter().position(|q| (q.0 - p.0).abs() <= margen && (q.1 - p.1).abs() <= margen) {
                self.levantar();
                self.accion = Accion::Estirando { fija: esquinas[(i + 2) % 4] };
                return;
            }
            if c.contiene(p.0.floor() as i32, p.1.floor() as i32) {
                self.levantar();
                self.accion = Accion::Moviendo { agarre: (p.0 - c.x0 as f32, p.1 - c.y0 as f32) };
                return;
            }
        }
        self.asentar();
        self.accion = Accion::Marcando { desde: p, camino: vec![p] };
    }

    pub fn arrastrar_seleccion(&mut self, p: (f32, f32)) {
        let entera = self.doc.entera();
        match &mut self.accion {
            Accion::Marcando { desde, camino } => {
                if self.herramienta == Herramienta::Libre {
                    camino.push(p);
                } else {
                    let d = *desde;
                    let caja = Zona { x0: d.0.min(p.0).round() as i32, y0: d.1.min(p.1).round() as i32, x1: d.0.max(p.0).round() as i32, y1: d.1.max(p.1).round() as i32 }.cortar(entera);
                    self.seleccion = (!caja.vacia()).then(|| Seleccion::nueva(caja, None));
                }
            }
            Accion::Moviendo { agarre } => {
                let (x, y) = ((p.0 - agarre.0).round() as i32, (p.1 - agarre.1).round() as i32);
                let Some(s) = &mut self.seleccion else { return };
                s.caja = Zona::nueva(x, y, s.caja.ancho(), s.caja.alto());
                self.redibujar_seleccion();
            }
            Accion::Estirando { fija } => {
                let f = *fija;
                let Some(s) = &mut self.seleccion else { return };
                let (x0, y0) = (f.0.min(p.0).round() as i32, f.1.min(p.1).round() as i32);
                s.caja = Zona { x0, y0, x1: (f.0.max(p.0).round() as i32).max(x0 + 1), y1: (f.1.max(p.1).round() as i32).max(y0 + 1) };
                self.redibujar_seleccion();
            }
            Accion::CreandoTexto { desde } => {
                let d = *desde;
                let x = d.0.min(p.0).round() as i32;
                let ancho = (p.0 - d.0).abs().round() as i32;
                if let Some(c) = &mut self.cuadro {
                    c.x = x;
                    c.ancho = ancho.max(24);
                    self.redibujar_texto();
                }
            }
            Accion::MoviendoTexto { agarre } => {
                let a = *agarre;
                if let Some(c) = &mut self.cuadro {
                    (c.x, c.y) = ((p.0 - a.0).round() as i32, (p.1 - a.1).round() as i32);
                    self.redibujar_texto();
                }
            }
            _ => {}
        }
    }

    pub fn soltar_seleccion(&mut self, accion: Accion) {
        if let Accion::Marcando { camino, .. } = accion
            && self.herramienta == Herramienta::Libre
            && camino.len() > 2
        {
            let caja = Zona::de_puntos(&camino, 0.0).cortar(self.doc.entera());
            if caja.ancho() > 1 && caja.alto() > 1 {
                let contorno = camino.iter().map(|p| ((p.0 - caja.x0 as f32) / caja.ancho() as f32, (p.1 - caja.y0 as f32) / caja.alto() as f32)).collect();
                self.seleccion = Some(Seleccion::nueva(caja, Some(contorno)));
            }
        }
    }

    // ---------- lo que se hace con la selección ----------

    /// El color que queda donde se saca algo de la capa activa.
    fn hueco(&self) -> Color {
        if self.doc.activa == 0 { opaco(self.color2) } else { TRANSPARENTE }
    }

    /// Los píxeles seleccionados, recortados a su contorno.
    pub fn pixeles_seleccionados(&self) -> Option<Mapa> {
        let s = self.seleccion.as_ref()?;
        let mut m = match &s.flotante {
            Some(f) => f.escalar(s.caja.ancho(), s.caja.alto()),
            None => self.doc.mapa().copiar(s.caja),
        };
        if let (Some(c), None) = (&s.contorno, &s.flotante) {
            enmascarar(&mut m, c);
        }
        Some(m)
    }

    /// Separa de la capa lo seleccionado, para poder moverlo.
    fn levantar(&mut self) {
        let hueco = self.hueco();
        if self.seleccion.as_ref().is_none_or(|s| s.flotante.is_some()) {
            return;
        }
        let Some(pixeles) = self.pixeles_seleccionados() else { return };
        let antes = self.doc.mapa().clone();
        let Some(s) = &mut self.seleccion else { return };
        let mut mascara = Mascara::nueva(antes.ancho, antes.alto);
        mascara.poligono(&s.puntos(), 255);
        let capa = self.doc.mapa_mut();
        let z = s.caja.cortar(capa.entera());
        for y in z.y0..z.y1 {
            for x in z.x0..z.x1 {
                let v = mascara.en(x, y);
                let i = capa.indice(x, y);
                // Lo de adentro del contorno se cambia por el hueco.
                capa.px[i] = atenuar(capa.px[i], 255 - v) + atenuar(hueco, v);
            }
        }
        s.base = Some(capa.clone());
        s.antes = Some(antes);
        s.tocada = z;
        s.flotante = Some(pixeles);
        self.redibujar_seleccion();
    }

    pub fn redibujar_seleccion(&mut self) {
        let clave = self.transparente.then(|| opaco(self.color2));
        let Some(s) = &mut self.seleccion else { return };
        let (Some(flotante), Some(base)) = (&s.flotante, &s.base) else { return };
        let mut pegar = flotante.escalar(s.caja.ancho(), s.caja.alto());
        if let Some(clave) = clave {
            pegar.px.iter_mut().filter(|c| **c == clave).for_each(|c| *c = TRANSPARENTE);
        }
        let nueva = s.caja.cortar(base.entera());
        let zona = nueva.unir(s.tocada);
        s.tocada = zona;
        let capa = self.doc.mapa_mut();
        capa.pegar(&base.copiar(zona), zona.x0, zona.y0, false);
        capa.pegar(&pegar, s.caja.x0, s.caja.y0, true);
        self.doc.componer(zona);
    }

    pub fn correr_seleccion(&mut self, dx: i32, dy: i32) {
        self.levantar();
        if let Some(s) = &mut self.seleccion {
            s.caja = s.caja.corrida(dx, dy);
            self.redibujar_seleccion();
        }
    }

    pub fn asentar_seleccion(&mut self) {
        let Some(s) = self.seleccion.take() else { return };
        if let Some(antes) = &s.antes {
            self.doc.anotar(antes, s.tocada);
            self.miniaturas.clear();
        }
    }

    pub fn eliminar_seleccion(&mut self) {
        if self.seleccion.is_none() {
            return;
        }
        self.levantar();
        let Some(s) = self.seleccion.take() else { return };
        let (Some(base), Some(antes)) = (s.base, s.antes) else { return };
        self.doc.mapa_mut().pegar(&base.copiar(s.tocada), s.tocada.x0, s.tocada.y0, false);
        self.doc.componer(s.tocada);
        self.doc.anotar(&antes, s.tocada);
        self.miniaturas.clear();
    }

    pub fn seleccionar_todo(&mut self) {
        self.usar(Herramienta::Rectangular);
        self.seleccion = Some(Seleccion::nueva(self.doc.entera(), None));
    }

    /// Selecciona todo menos lo que estaba seleccionado.
    pub fn invertir_seleccion(&mut self) {
        let Some(s) = &self.seleccion else { return };
        let (w, h) = (self.doc.ancho() as f32, self.doc.alto() as f32);
        let dentro = s.puntos();
        self.asentar();
        // Un solo contorno par-impar: la imagen y, por un puente sin ancho, el agujero.
        let mut p = vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h), (0.0, 0.0)];
        p.extend(&dentro);
        p.push(dentro[0]);
        let contorno = p.into_iter().map(|q| (q.0 / w, q.1 / h)).collect();
        self.herramienta = Herramienta::Rectangular;
        self.seleccion = Some(Seleccion::nueva(self.doc.entera(), Some(contorno)));
    }

    /// Pone una imagen suelta en la esquina visible, agrandando el lienzo si no entra.
    pub fn pegar_mapa(&mut self, m: Mapa) {
        self.usar(Herramienta::Rectangular);
        if m.ancho > self.doc.ancho() || m.alto > self.doc.alto() {
            self.cambiar_lienzo(m.ancho.max(self.doc.ancho()), m.alto.max(self.doc.alto()));
        }
        let esquina = self.a_imagen(self.area.x, self.area.y);
        let x = (esquina.0.ceil() as i32).clamp(0, self.doc.ancho() - m.ancho);
        let y = (esquina.1.ceil() as i32).clamp(0, self.doc.alto() - m.alto);
        let capa = self.doc.mapa().clone();
        let mut s = Seleccion::nueva(Zona::nueva(x, y, m.ancho, m.alto), None);
        s.base = Some(capa.clone());
        s.antes = Some(capa);
        s.flotante = Some(m);
        self.seleccion = Some(s);
        self.redibujar_seleccion();
    }

    // ---------- cambios a toda la imagen ----------

    /// Recorta o agranda el lienzo (lo nuevo va del color 2 en la capa de abajo).
    pub fn cambiar_lienzo(&mut self, ancho: i32, alto: i32) {
        if (ancho, alto) == (self.doc.ancho(), self.doc.alto()) {
            return;
        }
        let fondo = opaco(self.color2);
        self.doc.cambiar(|capas, _| {
            for (i, c) in capas.iter_mut().enumerate() {
                let mut nuevo = Mapa::nuevo(ancho, alto, if i == 0 { fondo } else { TRANSPARENTE });
                nuevo.pegar(&c.mapa, 0, 0, false);
                c.mapa = nuevo;
            }
        });
        self.miniaturas.clear();
        self.limitar_desplazamiento();
    }

    /// Deja solo lo seleccionado.
    pub fn recortar_seleccion(&mut self) {
        let Some(s) = &self.seleccion else { return };
        let (caja, contorno) = (s.caja, s.contorno.clone());
        self.asentar();
        let caja = caja.cortar(self.doc.entera());
        if caja.vacia() {
            return;
        }
        self.doc.cambiar(|capas, _| {
            for c in capas.iter_mut() {
                c.mapa = c.mapa.copiar(caja);
                if let Some(p) = &contorno {
                    enmascarar(&mut c.mapa, p);
                }
            }
        });
        self.miniaturas.clear();
        self.desp = (0.0, 0.0);
    }

    /// Cambia cada capa; con algo seleccionado, solo lo seleccionado.
    pub fn transformar(&mut self, f: impl Fn(&Mapa) -> Mapa) {
        if self.seleccion.is_some() {
            self.levantar();
            let Some(s) = &mut self.seleccion else { return };
            let Some(flotante) = s.flotante.take() else { return };
            let actual = flotante.escalar(s.caja.ancho(), s.caja.alto());
            let nuevo = f(&actual);
            let (cx, cy) = ((s.caja.x0 + s.caja.x1) / 2, (s.caja.y0 + s.caja.y1) / 2);
            s.caja = Zona::nueva(cx - nuevo.ancho / 2, cy - nuevo.alto / 2, nuevo.ancho, nuevo.alto);
            s.contorno = None;
            s.flotante = Some(nuevo);
            self.redibujar_seleccion();
        } else {
            self.asentar();
            self.doc.cambiar(|capas, _| {
                for c in capas.iter_mut() {
                    *c = Capa { mapa: f(&c.mapa), visible: c.visible };
                }
            });
            self.miniaturas.clear();
            self.limitar_desplazamiento();
        }
    }

    // ---------- texto ----------

    pub fn pulsar_texto(&mut self, p: (f32, f32)) {
        if let Some(c) = &self.cuadro {
            let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
            let margen = (6.0 / self.k()).ceil() as i32;
            if Zona::nueva(c.x - margen, c.y - margen, c.ancho + 2 * margen, c.alto + 2 * margen).contiene(x, y) {
                self.accion = Accion::MoviendoTexto { agarre: (p.0 - c.x as f32, p.1 - c.y as f32) };
                return;
            }
            self.asentar();
            return;
        }
        self.asentar();
        let original = self.doc.mapa().clone();
        self.cuadro = Some(Cuadro { x: p.0.round() as i32, y: p.1.round() as i32, ancho: 200, alto: 0, texto: String::new(), cursor: 0, lugar: (0, 0, 0), original, pintado: Zona::default() });
        self.accion = Accion::CreandoTexto { desde: p };
        self.redibujar_texto();
    }

    pub fn redibujar_texto(&mut self) {
        let (color, fondo) = (opaco(self.color1), self.fondo_texto.then(|| opaco(self.color2)));
        let Some(c) = &mut self.cuadro else { return };
        let e = texto::escribir(&c.texto, &self.fuente, c.ancho, c.cursor);
        c.alto = e.mascara.alto;
        c.lugar = e.cursor;
        let nueva = Zona::nueva(c.x, c.y, c.ancho, c.alto).cortar(self.doc.entera());
        let zona = nueva.unir(c.pintado);
        c.pintado = nueva;
        let capa = self.doc.mapa_mut();
        capa.pegar(&c.original.copiar(zona), zona.x0, zona.y0, false);
        for y in nueva.y0..nueva.y1 {
            for x in nueva.x0..nueva.x1 {
                let i = capa.indice(x, y);
                if let Some(f) = fondo {
                    capa.px[i] = f;
                }
                capa.px[i] = sobre(capa.px[i], atenuar(color, e.mascara.en(x - c.x, y - c.y)));
            }
        }
        self.doc.componer(zona);
    }

    pub fn escribir(&mut self, ch: char) {
        let Some(c) = &mut self.cuadro else { return };
        c.texto.insert(c.cursor, ch);
        c.cursor += ch.len_utf8();
        self.redibujar_texto();
    }

    /// Las teclas de edición dentro del cuadro de texto; `false` si no era una.
    pub fn tecla_de_texto(&mut self, vk: u16, ctrl: bool) -> bool {
        let pegado = (vk == 0x56 && ctrl).then(|| kit::campo::pegar(self.hwnd)).flatten();
        let Some(c) = &mut self.cuadro else { return false };
        let previa = c.texto[..c.cursor].chars().next_back().map_or(0, char::len_utf8);
        let siguiente = c.texto[c.cursor..].chars().next().map_or(0, char::len_utf8);
        match vk {
            0x08 if previa > 0 => {
                c.cursor -= previa;
                c.texto.remove(c.cursor);
            }
            0x2E if siguiente > 0 => {
                c.texto.remove(c.cursor);
            }
            0x0D => {
                c.texto.insert(c.cursor, '\n');
                c.cursor += 1;
            }
            0x25 => c.cursor -= previa,
            0x27 => c.cursor += siguiente,
            0x24 => c.cursor = c.texto[..c.cursor].rfind('\n').map_or(0, |i| i + 1),
            0x23 => c.cursor = c.texto[c.cursor..].find('\n').map_or(c.texto.len(), |i| c.cursor + i),
            0x56 if ctrl => {
                if let Some(t) = pegado {
                    let t = t.replace("\r\n", "\n");
                    c.texto.insert_str(c.cursor, &t);
                    c.cursor += t.len();
                }
            }
            0x08 | 0x2E | 0x26 | 0x28 => {}
            _ => return false,
        }
        self.redibujar_texto();
        true
    }

    pub fn asentar_texto(&mut self) {
        let Some(c) = self.cuadro.take() else { return };
        if c.texto.trim().is_empty() {
            self.restaurar_texto(&c);
        } else {
            self.doc.anotar(&c.original, c.pintado);
            self.miniaturas.clear();
        }
    }

    pub fn descartar_texto(&mut self) {
        if let Some(c) = self.cuadro.take() {
            self.restaurar_texto(&c);
        }
    }

    fn restaurar_texto(&mut self, c: &Cuadro) {
        let z = c.pintado;
        self.doc.mapa_mut().pegar(&c.original.copiar(z), z.x0, z.y0, false);
        self.doc.componer(z);
    }
}
