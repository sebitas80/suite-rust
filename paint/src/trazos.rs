//! Lo que se hace sobre el lienzo con el ratón: trazos, formas, balde, selector y lupa.
use crate::formas::{self, Forma};
use crate::mapa::{Mapa, Zona, atenuar, opaco, sobre};
use crate::mascara::Mascara;
use crate::pinceles::{self, Azar};
use crate::{Accion, Herramienta, Paint};
use kit::Respuesta;

/// Un trazo en curso: la capa como estaba y por dónde pasó.
pub struct Trazo {
    mascara: Mascara,
    original: Mapa,
    ultimo: (f32, f32),
    color: u32,
    /// El borrador sobre una capa de arriba deja transparente en vez de pintar.
    borra: bool,
    azar: Azar,
}

/// Una forma recién dibujada, que se puede acomodar hasta que se asienta.
pub struct FormaViva {
    pub forma: Forma,
    pub a: (f32, f32),
    pub b: (f32, f32),
    /// Los puntos que doblan la curva.
    control: [(f32, f32); 2],
    /// Cuántas veces se dobló la curva.
    etapa: u8,
    /// Los vértices del polígono.
    vertices: Vec<(f32, f32)>,
    cerrado: bool,
    original: Mapa,
    color_contorno: u32,
    color_relleno: u32,
    pintada: Zona,
    agarre: Agarre,
}

#[derive(Clone, Copy)]
enum Agarre {
    /// Se está arrastrando su segundo punto.
    Punta,
    Mover((f32, f32)),
    Control(usize),
    Vertice,
}

/// Lleva `b` a 45° o a un cuadrado respecto de `a` (con Mayús).
fn derecho(forma: Forma, a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if matches!(forma, Forma::Linea | Forma::Curva | Forma::Poligono) {
        let paso = std::f32::consts::FRAC_PI_4;
        let angulo = (dy.atan2(dx) / paso).round() * paso;
        let largo = dx.hypot(dy);
        (a.0 + largo * angulo.cos(), a.1 + largo * angulo.sin())
    } else {
        let lado = dx.abs().max(dy.abs());
        (a.0 + lado * dx.signum(), a.1 + lado * dy.signum())
    }
}

impl FormaViva {
    fn abierta(&self) -> bool {
        matches!(self.forma, Forma::Linea | Forma::Curva) || (self.forma == Forma::Poligono && !self.cerrado)
    }

    fn puntos(&self) -> Vec<(f32, f32)> {
        match self.forma {
            Forma::Linea => vec![self.a, self.b],
            Forma::Curva => formas::curva(self.a, self.control[0], self.control[1], self.b),
            Forma::Poligono => self.vertices.clone(),
            f => formas::contorno(f, self.a, self.b),
        }
    }

    /// El rectángulo que la encierra.
    pub fn caja(&self) -> Zona {
        Zona::de_puntos(&self.puntos(), 0.0)
    }

    /// Las esquinas (o las puntas) de donde se la puede estirar.
    pub fn asas(&self) -> Vec<(f32, f32)> {
        match self.forma {
            Forma::Linea | Forma::Curva => vec![self.a, self.b],
            Forma::Poligono => self.vertices.clone(),
            _ => vec![self.a, (self.b.0, self.a.1), self.b, (self.a.0, self.b.1)],
        }
    }
}

impl Paint {
    // ---------- entrada ----------

    pub fn pulsar_lienzo(&mut self, x: f32, y: f32, derecho: bool, doble: bool) -> Respuesta {
        let p = self.a_imagen(x, y);
        let (color, otro) = if derecho { (self.color2, self.color1) } else { (self.color1, self.color2) };
        match self.herramienta {
            Herramienta::Lapiz | Herramienta::Pincel | Herramienta::Borrador => self.empezar_trazo(p, color),
            Herramienta::Forma => self.pulsar_forma(p, color, otro, doble),
            Herramienta::Relleno => self.rellenar_en(p, color),
            Herramienta::Selector => self.tomar_color(p, derecho),
            Herramienta::Lupa => self.paso_de_zoom(!derecho, x, y),
            Herramienta::Texto => self.pulsar_texto(p),
            Herramienta::Rectangular | Herramienta::Libre => self.pulsar_seleccion(p),
        }
        Respuesta::pintar()
    }

    pub fn arrastrar_lienzo(&mut self, x: f32, y: f32) {
        let p = self.a_imagen(x, y);
        match &mut self.accion {
            Accion::Trazo(_) => self.seguir_trazo(p),
            Accion::Forma => self.arrastrar_forma(p),
            Accion::Lienzo { asa, tamano } => {
                if *asa != 1 {
                    tamano.0 = (p.0.round() as i32).clamp(1, 16384);
                }
                if *asa != 0 {
                    tamano.1 = (p.1.round() as i32).clamp(1, 16384);
                }
            }
            _ => self.arrastrar_seleccion(p),
        }
    }

    pub fn soltar_lienzo(&mut self, accion: Accion) {
        match accion {
            Accion::Trazo(t) => {
                self.doc.anotar(&t.original, t.mascara.usada);
                self.miniaturas.clear();
            }
            Accion::Lienzo { tamano, .. } => self.cambiar_lienzo(tamano.0, tamano.1),
            Accion::Forma => {
                if let Some(f) = &mut self.forma_viva {
                    // Una forma sin arrastrar no es nada.
                    if f.forma != Forma::Poligono && (f.a.0 - f.b.0).hypot(f.a.1 - f.b.1) < 1.0 {
                        self.descartar_forma();
                    }
                }
            }
            otra => self.soltar_seleccion(otra),
        }
    }

    // ---------- lápiz, pinceles y borrador ----------

    fn empezar_trazo(&mut self, p: (f32, f32), color: u32) {
        self.asentar();
        let original = self.doc.mapa().clone();
        self.semilla = self.semilla.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let borrador = self.herramienta == Herramienta::Borrador;
        let t = Trazo {
            mascara: Mascara::nueva(self.doc.ancho(), self.doc.alto()),
            original,
            ultimo: p,
            color: if borrador { self.color2 } else { color },
            borra: borrador && self.doc.activa > 0,
            azar: Azar::nuevo(self.semilla),
        };
        self.accion = Accion::Trazo(Box::new(t));
        self.seguir_trazo(p);
    }

    fn seguir_trazo(&mut self, p: (f32, f32)) {
        let grosor = self.grosor();
        let (herramienta, pincel, opacidad) = (self.herramienta, self.pincel, self.opacidad);
        let Accion::Trazo(t) = &mut self.accion else { return };
        let z = match herramienta {
            Herramienta::Lapiz => {
                // El lápiz va de píxel en píxel.
                let centro = |q: (f32, f32)| (q.0.floor() + 0.5, q.1.floor() + 0.5);
                t.mascara.segmento(centro(t.ultimo), centro(p), grosor / 2.0, 255, false)
            }
            Herramienta::Borrador => {
                // Un cuadrado que se va apoyando a lo largo del camino.
                let (dx, dy) = (p.0 - t.ultimo.0, p.1 - t.ultimo.1);
                let pasos = dx.hypot(dy).ceil().max(1.0) as u32;
                let mut z = Zona::default();
                for i in 0..=pasos {
                    let k = i as f32 / pasos as f32;
                    let x = (t.ultimo.0 + dx * k - grosor / 2.0).round() as i32;
                    let y = (t.ultimo.1 + dy * k - grosor / 2.0).round() as i32;
                    let c = Zona::nueva(x, y, grosor as i32, grosor as i32).cortar(t.mascara.entera());
                    for yy in c.y0..c.y1 {
                        for xx in c.x0..c.x1 {
                            t.mascara.poner(xx, yy, 255);
                        }
                    }
                    z = z.unir(c);
                }
                t.mascara.anotar(z);
                z
            }
            _ => pinceles::tramo(&mut t.mascara, pincel, t.ultimo, p, grosor, &mut t.azar),
        };
        t.ultimo = p;
        let fuerza = if herramienta == Herramienta::Borrador { 1.0 } else { opacidad };
        let z = z.cortar(t.mascara.entera());
        let capa = self.doc.mapa_mut();
        for y in z.y0..z.y1 {
            for x in z.x0..z.x1 {
                let cobertura = (t.mascara.en(x, y) as f32 * fuerza).round() as u8;
                let i = capa.indice(x, y);
                let antes = t.original.px[i];
                capa.px[i] = if t.borra { atenuar(antes, 255 - cobertura) } else { sobre(antes, atenuar(opaco(t.color), cobertura)) };
            }
        }
        self.doc.componer(z);
    }

    // ---------- balde y selector ----------

    fn rellenar_en(&mut self, p: (f32, f32), color: u32) {
        self.asentar();
        let original = self.doc.mapa().clone();
        let z = self.doc.mapa_mut().inundar(p.0.floor() as i32, p.1.floor() as i32, opaco(color));
        self.doc.componer(z);
        self.doc.anotar(&original, z);
        self.miniaturas.clear();
    }

    fn tomar_color(&mut self, p: (f32, f32), derecho: bool) {
        let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
        if !self.doc.entera().contiene(x, y) {
            return;
        }
        let i = (y * self.doc.ancho() + x) as usize * 4;
        let d = &self.doc.vista.px.datos;
        let color = u32::from_le_bytes([d[i], d[i + 1], d[i + 2], 0]);
        if derecho {
            self.color2 = color;
        } else {
            self.color1 = color;
        }
        // Como en Paint, se vuelve a lo que se estaba usando.
        self.herramienta = self.anterior;
    }

    // ---------- formas ----------

    fn pulsar_forma(&mut self, p: (f32, f32), color: u32, otro: u32, doble: bool) {
        // ¿Se agarra la forma que ya está?
        let margen = 7.0 / self.k();
        if let Some(f) = &mut self.forma_viva {
            let cerca = |q: (f32, f32)| (q.0 - p.0).abs() <= margen && (q.1 - p.1).abs() <= margen;
            if f.forma == Forma::Poligono && !f.cerrado {
                if doble || f.vertices.first().is_some_and(|&q| cerca(q)) {
                    f.cerrado = true;
                } else {
                    f.vertices.push(p);
                    f.agarre = Agarre::Vertice;
                    self.accion = Accion::Forma;
                }
                self.redibujar_forma();
                return;
            }
            if f.forma == Forma::Curva && f.etapa < 2 {
                f.agarre = Agarre::Control(f.etapa as usize);
                f.etapa += 1;
                self.accion = Accion::Forma;
                self.arrastrar_forma(p);
                return;
            }
            if let Some(i) = f.asas().iter().position(|&q| cerca(q))
                && f.forma != Forma::Poligono
            {
                // La punta agarrada pasa a ser `b` y la opuesta `a`.
                let asas = f.asas();
                let opuesta = if asas.len() == 2 { asas[1 - i] } else { asas[(i + 2) % 4] };
                (f.a, f.b) = (opuesta, asas[i]);
                f.agarre = Agarre::Punta;
                self.accion = Accion::Forma;
                return;
            }
            let c = f.caja();
            if c.contiene(p.0 as i32, p.1 as i32) {
                f.agarre = Agarre::Mover(p);
                self.accion = Accion::Forma;
                return;
            }
        }
        self.asentar();
        self.forma_viva = Some(FormaViva {
            forma: self.figura,
            a: p,
            b: p,
            control: [p, p],
            etapa: 0,
            vertices: vec![p, p],
            cerrado: false,
            original: self.doc.mapa().clone(),
            color_contorno: color,
            color_relleno: otro,
            pintada: Zona::default(),
            agarre: if self.figura == Forma::Poligono { Agarre::Vertice } else { Agarre::Punta },
        });
        self.accion = Accion::Forma;
    }

    fn arrastrar_forma(&mut self, p: (f32, f32)) {
        let mayus = kit::ventana::mayus_pulsado();
        let Some(f) = &mut self.forma_viva else { return };
        match f.agarre {
            Agarre::Punta => {
                f.b = if mayus { derecho(f.forma, f.a, p) } else { p };
                let (a, b) = (f.a, f.b);
                let tercio = |k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                if f.forma == Forma::Curva && f.etapa == 0 {
                    f.control = [tercio(1.0 / 3.0), tercio(2.0 / 3.0)];
                }
            }
            Agarre::Mover(desde) => {
                let (dx, dy) = (p.0 - desde.0, p.1 - desde.1);
                let correr = |q: &mut (f32, f32)| *q = (q.0 + dx, q.1 + dy);
                correr(&mut f.a);
                correr(&mut f.b);
                f.control.iter_mut().for_each(correr);
                f.vertices.iter_mut().for_each(correr);
                f.agarre = Agarre::Mover(p);
            }
            Agarre::Control(i) => {
                f.control[i] = p;
                // Con un solo doblez, los dos puntos van juntos.
                if i == 0 && f.etapa < 2 {
                    f.control[1] = p;
                }
            }
            Agarre::Vertice => {
                let n = f.vertices.len();
                let previo = f.vertices[n - 2];
                f.vertices[n - 1] = if mayus { derecho(f.forma, previo, p) } else { p };
                f.b = f.vertices[n - 1];
            }
        }
        self.redibujar_forma();
    }

    /// Vuelve a pintar la forma suelta sobre la capa como estaba.
    pub fn redibujar_forma(&mut self) {
        let grosor = self.grosores[3];
        let (contorno, relleno, opacidad) = (self.contorno, self.relleno, self.opacidad);
        let Some(f) = &mut self.forma_viva else { return };
        let puntos = f.puntos();
        let abierta = f.abierta();
        let nueva = Zona::de_puntos(&puntos, grosor + 2.0).cortar(self.doc.entera());
        let zona = nueva.unir(f.pintada);
        f.pintada = nueva;
        let (w, h) = (self.doc.ancho(), self.doc.alto());
        let capa = self.doc.mapa_mut();
        for y in zona.y0..zona.y1 {
            let i = capa.indice(zona.x0, y);
            let n = zona.ancho() as usize;
            capa.px[i..i + n].copy_from_slice(&f.original.px[i..i + n]);
        }
        let mut pintar = |m: &Mascara, color: u32| {
            let z = m.usada.cortar(m.entera());
            for y in z.y0..z.y1 {
                for x in z.x0..z.x1 {
                    let c = (m.en(x, y) as f32 * opacidad).round() as u8;
                    let i = capa.indice(x, y);
                    capa.px[i] = sobre(capa.px[i], atenuar(opaco(color), c));
                }
            }
        };
        let mut m = Mascara::nueva(w, h);
        if relleno && !abierta && puntos.len() > 2 {
            m.poligono(&puntos, 255);
            pintar(&m, f.color_relleno);
            m = Mascara::nueva(w, h);
        }
        // Las líneas siempre se ven, con o sin contorno.
        if contorno || abierta || !relleno {
            let n = puntos.len();
            for i in 0..n.saturating_sub(usize::from(abierta)) {
                m.segmento(puntos[i], puntos[(i + 1) % n], (grosor / 2.0).max(0.5), 255, true);
            }
            pintar(&m, f.color_contorno);
        }
        self.doc.componer(zona);
    }

    pub fn asentar_forma(&mut self) {
        if let Some(f) = self.forma_viva.take() {
            self.doc.anotar(&f.original, f.pintada);
            self.miniaturas.clear();
        }
    }

    pub fn descartar_forma(&mut self) {
        if let Some(f) = self.forma_viva.take() {
            let z = f.pintada;
            let capa = self.doc.mapa_mut();
            capa.pegar(&f.original.copiar(z), z.x0, z.y0, false);
            self.doc.componer(z);
        }
    }
}
