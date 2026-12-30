//! Modo edición: recortar, mejorar, reparar, estilizar y dibujar.
use crate::procesar::{self, Ajustes, ENTERO, FILTROS, Giro, Recorte, Trazo};
use crate::{BOTON, CAJA, PALETA, PIE, SUAVE, TEXTO};
use kit::controles::{Zonas, deslizador, deslizador_centrado, valor_en};
use kit::imagenes::{self, EnPantalla, Pixeles};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Atras,
    Comparar,
    Revertir,
    Deshacer,
    Rehacer,
    Marcar,
    Guardar,
    Pestana(Pestana),
    Enderezar,
    Girar(u8),
    Proporcion(usize),
    Mejorar,
    Grupo(u8),
    Ajuste(u8),
    Filtro(usize),
    Pincel,
    Color(usize),
    Grosor,
    Lienzo,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pestana {
    Recortar,
    Mejorar,
    Reparar,
    Estilizar,
}

/// (nombre, ancho/alto; 0 = libre, -1 = la de la foto, líneas)
const PROPORCIONES: &[(&str, f32)] = &[
    ("Forma libre", 0.0),
    ("Original", -1.0),
    ("Cuadrado", 1.0),
    ("9 : 16", 9.0 / 16.0),
    ("16 : 9", 16.0 / 9.0),
    ("4 : 5", 4.0 / 5.0),
    ("5 : 4", 5.0 / 4.0),
    ("3 : 4", 3.0 / 4.0),
    ("4 : 3", 4.0 / 3.0),
    ("2 : 3", 2.0 / 3.0),
    ("3 : 2", 3.0 / 2.0),
    ("5 : 7", 5.0 / 7.0),
    ("7 : 5", 7.0 / 5.0),
    ("1 : 2", 0.5),
    ("2 : 1", 2.0),
    ("Historia de Instagram", 9.0 / 16.0),
    ("Publicación de Instagram", 1.0),
    ("Publicación de Facebook", 1.91),
    ("Portada de X", 3.0),
    ("YouTube", 16.0 / 9.0),
    ("Portada de LinkedIn", 4.0),
    ("Publicación de LinkedIn", 1.91),
];

const LUZ: [&str; 6] = ["Brillo", "Exposición", "Contraste", "Iluminaciones", "Sombras", "Viñeta"];
const COLOR: [&str; 3] = ["Saturación", "Calidez", "Matiz"];
/// (color en pantalla, BGR)
const COLORES: [(u32, [u8; 3]); 8] = [
    (0xFFFFFF, [255, 255, 255]),
    (0x000000, [0, 0, 0]),
    (0xE81123, [35, 17, 232]),
    (0xFF8C00, [0, 140, 255]),
    (0xFFF100, [0, 241, 255]),
    (0x16C60C, [12, 198, 22]),
    (0x0078D7, [215, 120, 0]),
    (0x886CE4, [228, 108, 136]),
];
/// Lado mayor de la copia con la que se previsualiza.
const PREVIA: u32 = 1600;

#[derive(Clone)]
struct Estado {
    giro: Giro,
    recorte: Recorte,
    proporcion: usize,
    ajustes: Ajustes,
    filtro: usize,
    trazos: Vec<Trazo>,
    manchas: Vec<Trazo>,
}

fn inicial() -> Estado {
    Estado { giro: Giro::default(), recorte: ENTERO, proporcion: 0, ajustes: Ajustes::default(), filtro: 0, trazos: Vec::new(), manchas: Vec::new() }
}

enum Arrastre {
    Enderezar,
    Ajuste(u8),
    Grosor,
    /// Qué bordes del recorte se mueven: izquierda, arriba, derecha, abajo.
    Recorte { bordes: [bool; 4], x: f32, y: f32, antes: Recorte },
    Trazo,
    Mancha,
}

/// Girar a la izquierda, a la derecha, espejo horizontal y vertical.
fn icono_de_giro(l: &Lienzo, cual: u8, x: f32, y: f32) {
    let g = 1.2;
    let trazo = |p: &[(f32, f32)]| {
        let puntos: Vec<(f32, f32)> = p.iter().map(|&(a, b)| (x + a, y + b)).collect();
        l.trazo(&puntos, TEXTO, g);
    };
    match cual {
        0 | 1 => {
            let s = if cual == 0 { 1.0 } else { -1.0 };
            trazo(&[(-7.0 * s, 2.0), (3.0 * s, 2.0), (3.0 * s, 8.0), (-7.0 * s, 8.0), (-7.0 * s, 2.0)]);
            trazo(&[(7.0 * s, 1.0), (6.0 * s, -3.0), (3.0 * s, -6.0), (-1.0 * s, -6.0), (-4.0 * s, -4.0)]);
            trazo(&[(-5.0 * s, -8.0), (-4.0 * s, -4.0), (0.0, -3.0)]);
        }
        2 => {
            trazo(&[(-2.0, -7.0), (-2.0, 6.0), (-8.0, 6.0), (-2.0, -7.0)]);
            trazo(&[(2.0, -7.0), (2.0, 6.0), (8.0, 6.0), (2.0, -7.0)]);
        }
        _ => {
            trazo(&[(-7.0, -2.0), (6.0, -2.0), (6.0, -8.0), (-7.0, -2.0)]);
            trazo(&[(-7.0, 2.0), (6.0, 2.0), (6.0, 8.0), (-7.0, 2.0)]);
        }
    }
}

pub struct Edicion {
    pub ruta: PathBuf,
    original: Pixeles,
    previa: Pixeles,
    estado: Estado,
    historial: Vec<Estado>,
    rehechos: Vec<Estado>,
    pestana: Pestana,
    /// Luz y color desplegados.
    abiertos: [bool; 2],
    marcando: bool,
    color: usize,
    grosor: f32,
    arrastre: Option<Arrastre>,
    /// La previsualización ya calculada y la versión sin ajustes para comparar.
    vista: Option<EnPantalla>,
    antes: Option<EnPantalla>,
    comparando: bool,
    miniaturas: Vec<EnPantalla>,
    /// Dónde quedó la imagen en pantalla.
    foto: Rect,
}

impl Edicion {
    pub fn nueva(ruta: PathBuf, px: Pixeles) -> Edicion {
        let previa = if px.ancho.max(px.alto) > PREVIA { imagenes::reducir(&px, PREVIA).unwrap_or_else(|_| px.clone()) } else { px.clone() };
        Edicion {
            ruta,
            original: px,
            previa,
            estado: inicial(),
            historial: Vec::new(),
            rehechos: Vec::new(),
            pestana: Pestana::Recortar,
            abiertos: [true, false],
            marcando: false,
            color: 2,
            grosor: 0.3,
            arrastre: None,
            vista: None,
            antes: None,
            comparando: false,
            miniaturas: Vec::new(),
            foto: Rect::default(),
        }
    }

    fn cambiada(&self) -> bool {
        !self.historial.is_empty()
    }

    /// Antes de cambiar algo, se guarda cómo estaba.
    fn anotar(&mut self) {
        self.historial.push(self.estado.clone());
        self.rehechos.clear();
        self.vista = None;
    }

    pub fn deshacer(&mut self) {
        if let Some(e) = self.historial.pop() {
            self.rehechos.push(std::mem::replace(&mut self.estado, e));
            self.vista = None;
        }
    }

    pub fn rehacer(&mut self) {
        if let Some(e) = self.rehechos.pop() {
            self.historial.push(std::mem::replace(&mut self.estado, e));
            self.vista = None;
        }
    }

    /// El grosor va del 0,2 % al 5 % del lado mayor.
    fn grosor_real(&self) -> f32 {
        0.002 + self.grosor * 0.048
    }

    /// La imagen girada y con los ajustes; recortada salvo que se esté eligiendo el recorte.
    fn componer(&self, base: &Pixeles, recortar: bool) -> Pixeles {
        let e = &self.estado;
        let recorte = if recortar { e.recorte } else { ENTERO };
        let mut reparada;
        let base = if e.manchas.is_empty() {
            base
        } else {
            reparada = base.clone();
            procesar::retocar(&mut reparada, &e.manchas);
            &reparada
        };
        let mut px = procesar::transformar(base, e.giro, recorte);
        procesar::aplicar(&mut px, e.ajustes, &FILTROS[e.filtro]);
        procesar::dibujar(&mut px, &e.trazos, recorte);
        px
    }

    /// El resultado a tamaño completo, para guardar.
    pub fn resultado_entero(&self) -> Pixeles {
        self.componer(&self.original, true)
    }

    pub fn pintar(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>) {
        self.pintar_barra(l, v, zonas);
        self.pintar_imagen(l, v, zonas);
        self.pintar_panel(l, v, zonas);
        let y = v.alto - 32.0;
        l.rellenar(Rect::new(0.0, y, v.ancho, 32.0), PIE);
        let formato = self.ruta.extension().map(|e| e.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
        l.texto(&formato, Rect::new(12.0, y, 30.0, 32.0), Estilo::new(12.0), SUAVE);
        l.rellenar(Rect::new(40.0, y + 8.0, 1.0, 16.0), crate::LINEA);
        l.contorno(Rect::new(49.0, y + 11.0, 9.0, 11.0), 1.0, SUAVE);
        l.contorno(Rect::new(54.0, y + 14.0, 7.0, 8.0), 1.0, SUAVE);
        let (w, h) = self.estado.giro.medida(self.original.ancho, self.original.alto);
        let (w, h) = ((w as f32 * self.estado.recorte.w).round(), (h as f32 * self.estado.recorte.h).round());
        l.texto(&format!("{w} x {h}"), Rect::new(69.0, y, 200.0, 32.0), Estilo::new(12.0), SUAVE);
        let escala = self.foto.w * v.escala / w.max(1.0) * 100.0;
        l.texto(&format!("{escala:.0} %"), Rect::new(v.ancho - 357.0, y, 60.0, 32.0), Estilo::new(12.0), SUAVE);
    }

    fn pintar_barra(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>) {
        let mut boton = |r: Rect, z: Z, g: char, activo: bool, marcado: bool| {
            if marcado {
                l.redondo(r.encoger(2.0), 4.0, BOTON);
            }
            zonas.boton(l, r.encoger(2.0), crate::Z::Edicion(z), activo, PALETA);
            l.icono(g, r, 16.0, if activo { TEXTO } else { crate::APAGADO });
        };
        boton(Rect::new(6.0, 6.0, 36.0, 36.0), Z::Atras, '\u{E72B}', true, false);
        boton(Rect::new(48.0, 6.0, 36.0, 36.0), Z::Comparar, ' ', self.cambiada(), self.comparando);
        boton(Rect::new(166.0, 6.0, 36.0, 36.0), Z::Deshacer, '\u{E7A7}', !self.historial.is_empty(), false);
        boton(Rect::new(206.0, 6.0, 36.0, 36.0), Z::Rehacer, '\u{E7A6}', !self.rehechos.is_empty(), false);
        boton(Rect::new(256.0, 6.0, 36.0, 36.0), Z::Marcar, '\u{E70F}', true, self.marcando);
        l.rellenar(Rect::new(248.0, 14.0, 1.0, 20.0), crate::LINEA);
        let c = if self.cambiada() { TEXTO } else { crate::APAGADO };
        l.contorno(Rect::new(59.0, 17.0, 14.0, 14.0), 2.0, c);
        l.rellenar(Rect::new(65.5, 15.0, 1.0, 18.0), c);
        let r = Rect::new(90.0, 6.0, 70.0, 36.0);
        zonas.boton(l, r, crate::Z::Edicion(Z::Revertir), self.cambiada(), PALETA);
        l.texto("Revertir", r, Estilo::new(14.0).centro(), if self.cambiada() { TEXTO } else { crate::APAGADO });
        let nombre = self.ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        l.texto(&nombre, Rect::new(v.ancho / 2.0 - 200.0, 0.0, 400.0, 48.0), Estilo::new(12.0).centro(), SUAVE);
        let r = Rect::new(v.ancho - 246.0, 8.0, 94.0, 32.0);
        l.redondo(r, 4.0, BOTON);
        zonas.boton(l, r, crate::Z::Edicion(Z::Guardar), true, PALETA);
        l.texto("Guardar", Rect::new(r.x + 12.0, r.y, 60.0, r.h), Estilo::new(14.0), TEXTO);
        l.icono('\u{E70D}', Rect::new(r.derecha() - 26.0, r.y, 16.0, r.h), 10.0, TEXTO);
    }

    fn pintar_imagen(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>) {
        let barra_de_marcar = if self.marcando { 56.0 } else { 0.0 };
        let recortando = self.pestana == Pestana::Recortar && !self.marcando;
        // Al recortar queda más margen, para las asas.
        let area = if recortando {
            Rect::new(88.0, 80.0, v.ancho - 514.0, v.alto - 153.0)
        } else {
            Rect::new(50.0, 56.0 + barra_de_marcar, v.ancho - 437.0, v.alto - 105.0 - barra_de_marcar)
        };
        if self.vista.is_none() {
            self.vista = Some(EnPantalla::nueva(self.componer(&self.previa, !recortando)));
        }
        if self.comparando && self.antes.is_none() {
            self.antes = Some(EnPantalla::nueva(self.previa.clone()));
        }
        let Some(vista) = (if self.comparando { self.antes.as_ref() } else { self.vista.as_ref() }) else { return };
        let (w, h) = (vista.px.ancho as f32, vista.px.alto as f32);
        let k = (area.w / w).min(area.h / h);
        let r = Rect::new((area.x + (area.w - w * k) / 2.0).round(), (area.y + (area.h - h * k) / 2.0).round(), (w * k).round(), (h * k).round());
        self.foto = r;
        if let Some(img) = vista.imagen(l) {
            l.foto(&img, r, None, false);
        }
        zonas.poner(r.encoger(-12.0), crate::Z::Edicion(Z::Lienzo));
        if self.marcando {
            self.pintar_marcador(l, v, zonas);
        }
        if recortando && !self.comparando {
            let c = self.estado.recorte;
            let m = Rect::new(r.x + c.x * r.w, r.y + c.y * r.h, c.w * r.w, c.h * r.h);
            let sombra = Color::alfa(0, 0.55);
            l.rellenar(Rect::new(r.x, r.y, r.w, m.y - r.y), sombra);
            l.rellenar(Rect::new(r.x, m.abajo(), r.w, r.abajo() - m.abajo()), sombra);
            l.rellenar(Rect::new(r.x, m.y, m.x - r.x, m.h), sombra);
            l.rellenar(Rect::new(m.derecha(), m.y, r.derecha() - m.derecha(), m.h), sombra);
            l.contorno(m, 0.0, Color::alfa(0xFFFFFF, 0.8));
            if matches!(self.arrastre, Some(Arrastre::Recorte { .. } | Arrastre::Enderezar)) {
                for i in 1..3 {
                    let t = i as f32 / 3.0;
                    l.rellenar(Rect::new(m.x + m.w * t, m.y, 1.0, m.h), Color::alfa(0xFFFFFF, 0.5));
                    l.rellenar(Rect::new(m.x, m.y + m.h * t, m.w, 1.0), Color::alfa(0xFFFFFF, 0.5));
                }
            }
            // Asas en las esquinas y en el medio de cada lado.
            let (a, g) = (30.0, 5.0);
            let (x0, y0, x1, y1) = (m.x - 3.0, m.y - 3.0, m.derecha() + 3.0, m.abajo() + 3.0);
            for (x, y, w, h) in [
                (x0, y0, a, g), (x0, y0, g, a), (x1 - a, y0, a, g), (x1 - g, y0, g, a),
                (x0, y1 - g, a, g), (x0, y1 - a, g, a), (x1 - a, y1 - g, a, g), (x1 - g, y1 - a, g, a),
                ((x0 + x1 - a) / 2.0, y0, a, g), ((x0 + x1 - a) / 2.0, y1 - g, a, g),
                (x0, (y0 + y1 - a) / 2.0, g, a), (x1 - g, (y0 + y1 - a) / 2.0, g, a),
            ] {
                l.redondo(Rect::new(x, y, w, h), 2.0, TEXTO);
            }
        }
    }

    fn pintar_marcador(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>) {
        let ancho = 8.0 * 36.0 + 200.0;
        let r = Rect::new(((v.ancho - 360.0 - ancho) / 2.0).round(), 56.0, ancho, 44.0);
        l.redondo(r, 8.0, Color::rgb(0x2C2C2C));
        for (i, (c, _)) in COLORES.iter().enumerate() {
            let caja = Rect::new(r.x + 8.0 + i as f32 * 36.0, r.y + 6.0, 32.0, 32.0);
            zonas.boton(l, caja, crate::Z::Edicion(Z::Color(i)), true, PALETA);
            l.circulo(caja.x + 16.0, caja.y + 16.0, 10.0, Color::rgb(*c), None);
            l.circulo(caja.x + 16.0, caja.y + 16.0, 10.0, Color::rgb(0x6A6A6A), Some(1.0));
            if i == self.color {
                l.circulo(caja.x + 16.0, caja.y + 16.0, 14.0, tema::acento_en_oscuro(), Some(2.0));
            }
        }
        let barra = Rect::new(r.x + 300.0, r.y + 6.0, 180.0, 32.0);
        zonas.poner(barra, crate::Z::Edicion(Z::Grosor));
        deslizador(l, barra, self.grosor, tema::acento_en_oscuro(), Color::rgb(0x454545), Color::rgb(0x9D9D9D), zonas.encima(crate::Z::Edicion(Z::Grosor)));
    }

    fn pintar_panel(&mut self, l: &Lienzo, v: &Ventana, zonas: &mut Zonas<crate::Z>) {
        let r = Rect::new(v.ancho - 336.0, 56.0, 320.0, v.alto - 32.0 - 73.0);
        l.redondo(r, 8.0, PIE);
        for (i, (p, g, t)) in [(Pestana::Recortar, '\u{E7A8}', "Recortar"), (Pestana::Mejorar, '\u{E706}', "Mejorar"), (Pestana::Reparar, '\u{E90F}', "Reparar"), (Pestana::Estilizar, '\u{E771}', "Estilizar")].into_iter().enumerate() {
            let c = Rect::new(r.x + 8.0 + i as f32 * 76.0, r.y - 1.0, 76.0, 66.0);
            zonas.boton(l, c, crate::Z::Edicion(Z::Pestana(p)), true, PALETA);
            l.icono(g, Rect::new(c.x, c.y + 6.0, c.w, 24.0), 16.0, TEXTO);
            l.texto(t, Rect::new(c.x, c.y + 32.0, c.w, 20.0), Estilo::new(12.0).centro(), TEXTO);
            if p == self.pestana {
                l.redondo(Rect::new(c.x + 30.0, c.y + 58.0, 16.0, 3.0), 1.5, tema::acento_en_oscuro());
            }
        }
        l.rellenar(Rect::new(r.x, r.y + 76.0, r.w, 1.0), crate::LINEA);
        let x = r.x + 16.0;
        let y = r.y + 92.0;
        let titulo = |t: &str, y: f32| l.texto(t, Rect::new(x, y, 200.0, 20.0), Estilo::new(14.0), TEXTO);
        l.recortar(Rect::new(r.x, r.y + 77.0, r.w, r.h - 77.0));
        match self.pestana {
            Pestana::Recortar => {
                titulo("Enderezar", y);
                l.texto(&format!("{:.0}°", self.estado.giro.enderezar), Rect::new(x, y, 288.0, 20.0), Estilo::new(14.0).der(), SUAVE);
                let barra = Rect::new(x - 6.0, y + 26.0, 300.0, 24.0);
                zonas.poner(barra, crate::Z::Edicion(Z::Enderezar));
                let centro = barra.x + barra.w / 2.0;
                deslizador_centrado(l, barra, self.estado.giro.enderezar / 90.0 + 0.5, tema::acento_en_oscuro(), Color::rgb(0x454545), Color::rgb(0x9D9D9D), zonas.encima(crate::Z::Edicion(Z::Enderezar)));
                l.rellenar(Rect::new(centro, barra.abajo() - 2.0, 1.0, 4.0), SUAVE);
                titulo("Girar", y + 72.0);
                for i in 0..4u8 {
                    let c = Rect::new(x + i as f32 * 72.0, y + 104.0, 68.0, 40.0);
                    zonas.boton(l, c, crate::Z::Edicion(Z::Girar(i)), true, PALETA);
                    icono_de_giro(l, i, c.x + c.w / 2.0, c.y + c.h / 2.0);
                }
                titulo("Relación de aspecto", y + 160.0);
                for (i, (nombre, p)) in PROPORCIONES.iter().enumerate() {
                    let fila = [0.0, 72.0, 128.0, 184.0, 256.0, 328.0][(i / 4).min(5)];
                    let c = Rect::new(x + (i % 4) as f32 * 72.0, y + 197.0 + fila, 68.0, 62.0);
                    if c.abajo() > r.abajo() + 60.0 {
                        break;
                    }
                    zonas.boton(l, c, crate::Z::Edicion(Z::Proporcion(i)), true, PALETA);
                    if i == self.estado.proporcion {
                        l.contorno(c, 4.0, tema::acento_en_oscuro());
                    }
                    let k = if *p <= 0.0 { 1.2 } else { p.clamp(0.5, 2.0) };
                    let (fw, fh) = if k >= 1.0 { (18.0, 18.0 / k) } else { (18.0 * k, 18.0) };
                    l.contorno(Rect::new((c.x + (c.w - fw) / 2.0).round(), (c.y + 6.0 + (18.0 - fh) / 2.0).round(), fw, fh), 2.0, TEXTO);
                    l.texto(nombre, Rect::new(c.x + 1.0, c.y + 28.0, c.w - 2.0, 34.0), Estilo::new(if nombre.len() > 11 { 10.0 } else { 12.0 }).centro().envuelto(), TEXTO);
                }
            }
            Pestana::Mejorar => {
                let b = Rect::new(x, y - 2.0, 288.0, 32.0);
                l.redondo(b, 4.0, CAJA);
                zonas.boton(l, b, crate::Z::Edicion(Z::Mejorar), true, PALETA);
                l.icono('\u{E771}', Rect::new(b.x + 56.0, b.y, 16.0, b.h), 14.0, TEXTO);
                l.texto("Mejorar automáticamente", Rect::new(b.x + 80.0, b.y, 200.0, b.h), Estilo::new(14.0), TEXTO);
                let mut y = y + 46.0;
                let valores = self.estado.ajustes;
                let valores = [valores.brillo, valores.exposicion, valores.contraste, valores.iluminaciones, valores.sombras, valores.vineta, valores.saturacion, valores.calidez, valores.matiz];
                for (g, (glifo, nombre, lista, base)) in [('\u{E706}', "Claro", &LUZ[..], 0usize), ('\u{E790}', "Color", &COLOR[..], 6)].into_iter().enumerate() {
                    let caja = Rect::new(x - 8.0, y, 304.0, 40.0);
                    l.redondo(caja, 4.0, Color::rgb(0x303030));
                    zonas.boton(l, caja, crate::Z::Edicion(Z::Grupo(g as u8)), true, PALETA);
                    l.icono(glifo, Rect::new(caja.x + 12.0, y, 16.0, 40.0), 16.0, TEXTO);
                    l.texto(nombre, Rect::new(caja.x + 40.0, y, 200.0, 40.0), Estilo::new(14.0), TEXTO);
                    l.icono(if self.abiertos[g] { '\u{E70E}' } else { '\u{E70D}' }, Rect::new(caja.derecha() - 32.0, y, 16.0, 40.0), 10.0, TEXTO);
                    y += 48.0;
                    if !self.abiertos[g] {
                        continue;
                    }
                    for (i, n) in lista.iter().enumerate() {
                        let cual = (base + i) as u8;
                        titulo(n, y);
                        l.texto(&format!("{:.0}", valores[base + i] * 100.0), Rect::new(x, y, 288.0, 20.0), Estilo::new(14.0).der(), SUAVE);
                        let barra = Rect::new(x - 6.0, y + 22.0, 300.0, 22.0);
                        zonas.poner(barra, crate::Z::Edicion(Z::Ajuste(cual)));
                        deslizador_centrado(l, barra, valores[base + i] / 2.0 + 0.5, tema::acento_en_oscuro(), Color::rgb(0x454545), Color::rgb(0x9D9D9D), zonas.encima(crate::Z::Edicion(Z::Ajuste(cual))));
                        y += 50.0;
                    }
                }
            }
            Pestana::Reparar => {
                l.texto("Quitar manchas", Rect::new(x, y, 288.0, 20.0), Estilo::new(14.0).negrita(), TEXTO);
                l.texto("Pinta sobre lo que quieras quitar: se rellena con lo que lo rodea. Sirve para manchas y detalles pequeños.", Rect::new(x, y + 28.0, 288.0, 60.0), Estilo::new(12.0).envuelto(), SUAVE);
                titulo("Tamaño del pincel", y + 100.0);
                let barra = Rect::new(x - 6.0, y + 124.0, 300.0, 24.0);
                zonas.poner(barra, crate::Z::Edicion(Z::Pincel));
                deslizador(l, barra, self.grosor, tema::acento_en_oscuro(), Color::rgb(0x454545), Color::rgb(0x9D9D9D), zonas.encima(crate::Z::Edicion(Z::Pincel)));
            }
            Pestana::Estilizar => {
                if self.miniaturas.is_empty() {
                    let chica = imagenes::reducir(&self.previa, 160).unwrap_or_else(|_| self.previa.clone());
                    self.miniaturas = FILTROS
                        .iter()
                        .map(|f| {
                            let mut px = chica.clone();
                            procesar::aplicar(&mut px, Ajustes::default(), f);
                            EnPantalla::nueva(px)
                        })
                        .collect();
                }
                for (i, (f, m)) in FILTROS.iter().zip(&self.miniaturas).enumerate() {
                    let c = Rect::new(x + (i % 3) as f32 * 100.0, y + (i / 3) as f32 * 100.0, 88.0, 92.0);
                    zonas.boton(l, c, crate::Z::Edicion(Z::Filtro(i)), true, PALETA);
                    let caja = Rect::new(c.x, c.y, 88.0, 66.0);
                    if let Some(img) = m.imagen(l) {
                        let (w, h) = (m.px.ancho as f32, m.px.alto as f32);
                        let k = (caja.w / w).max(caja.h / h);
                        l.foto(&img, caja, Some(Rect::new((w - caja.w / k) / 2.0, (h - caja.h / k) / 2.0, caja.w / k, caja.h / k)), false);
                    }
                    if i == self.estado.filtro {
                        l.contorno(caja.encoger(-2.0), 4.0, tema::acento_en_oscuro());
                    }
                    l.texto(f.nombre, Rect::new(c.x - 6.0, c.y + 70.0, 100.0, 18.0), Estilo::new(12.0).centro(), TEXTO);
                }
            }
        }
        l.fin_recorte();
    }

    fn elegir_proporcion(&mut self, i: usize) {
        self.anotar();
        self.estado.proporcion = i;
        let (w, h) = self.estado.giro.medida(self.original.ancho, self.original.alto);
        let (w, h) = (w as f32, h as f32);
        let p = match PROPORCIONES[i].1 {
            0.0 => return,
            p if p < 0.0 => w / h,
            p => p,
        };
        // El recorte más grande con esa forma, centrado.
        let (rw, rh) = if w / h > p { (h * p / w, 1.0) } else { (1.0, w / p / h) };
        self.estado.recorte = Recorte { x: (1.0 - rw) / 2.0, y: (1.0 - rh) / 2.0, w: rw, h: rh };
    }

    /// Posición del puntero en proporciones de la imagen mostrada.
    fn en_foto(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.foto.x) / self.foto.w.max(1.0), (y - self.foto.y) / self.foto.h.max(1.0))
    }

    /// De la imagen mostrada a las proporciones de la imagen girada entera.
    fn en_entera(&self, x: f32, y: f32) -> (f32, f32) {
        let (u, v) = self.en_foto(x, y);
        let r = if self.pestana == Pestana::Recortar && !self.marcando { ENTERO } else { self.estado.recorte };
        (r.x + u * r.w, r.y + v * r.h)
    }

    pub fn pulsar(&mut self, z: Z, r: Rect, x: f32, y: f32) {
        match z {
            Z::Comparar => self.comparando = !self.comparando,
            Z::Revertir => {
                self.anotar();
                self.estado = inicial();
            }
            Z::Deshacer => self.deshacer(),
            Z::Rehacer => self.rehacer(),
            Z::Marcar => {
                self.marcando = !self.marcando;
                self.vista = None;
            }
            Z::Pestana(p) => {
                self.pestana = p;
                self.marcando = false;
                self.vista = None;
            }
            Z::Enderezar => {
                self.anotar();
                self.arrastre = Some(Arrastre::Enderezar);
                self.estado.giro.enderezar = ((valor_en(r, x) - 0.5) * 90.0).round();
            }
            Z::Girar(i) => {
                self.anotar();
                let g = &mut self.estado.giro;
                match i {
                    0 => g.cuartos = (g.cuartos + 3) % 4,
                    1 => g.cuartos = (g.cuartos + 1) % 4,
                    // El espejo es de lo que se ve: con un cuarto de vuelta cambia de eje.
                    2 if g.cuartos % 2 == 0 => g.espejo_h = !g.espejo_h,
                    2 => g.espejo_v = !g.espejo_v,
                    _ if g.cuartos % 2 == 0 => g.espejo_v = !g.espejo_v,
                    _ => g.espejo_h = !g.espejo_h,
                }
                self.estado.recorte = ENTERO;
                self.estado.proporcion = 0;
            }
            Z::Proporcion(i) => self.elegir_proporcion(i),
            Z::Mejorar => {
                self.anotar();
                self.estado.ajustes = procesar::mejorar(&self.previa);
            }
            Z::Grupo(g) => self.abiertos[g as usize] = !self.abiertos[g as usize],
            Z::Ajuste(i) => {
                self.anotar();
                self.arrastre = Some(Arrastre::Ajuste(i));
                self.ajustar(i, valor_en(r, x));
            }
            Z::Filtro(i) => {
                self.anotar();
                self.estado.filtro = i;
            }
            Z::Color(i) => self.color = i,
            Z::Grosor | Z::Pincel => {
                self.arrastre = Some(Arrastre::Grosor);
                self.grosor = valor_en(r, x);
            }
            Z::Lienzo => self.pulsar_imagen(x, y),
            Z::Atras | Z::Guardar => {}
        }
    }

    fn pulsar_imagen(&mut self, x: f32, y: f32) {
        let punto = self.en_entera(x, y);
        if self.marcando {
            self.anotar();
            let color = COLORES[self.color].1;
            self.estado.trazos.push(Trazo { puntos: vec![punto], color, grosor: self.grosor_real() });
            self.arrastre = Some(Arrastre::Trazo);
        } else if self.pestana == Pestana::Reparar {
            // El retoque trabaja sobre la imagen original: con giro o recorte se deshace la cuenta.
            if self.estado.giro == Giro::default() {
                self.anotar();
                self.estado.manchas.push(Trazo { puntos: vec![punto], color: [0; 3], grosor: self.grosor_real() });
                self.arrastre = Some(Arrastre::Mancha);
            }
        } else if self.pestana == Pestana::Recortar {
            let c = self.estado.recorte;
            let f = self.foto;
            let (mx, my) = (16.0 / f.w.max(1.0), 16.0 / f.h.max(1.0));
            let (u, v) = self.en_foto(x, y);
            let dentro_x = u > c.x - mx && u < c.x + c.w + mx;
            let dentro_y = v > c.y - my && v < c.y + c.h + my;
            if !(dentro_x && dentro_y) {
                return;
            }
            let mut bordes = [(u - c.x).abs() < mx, (v - c.y).abs() < my, (u - c.x - c.w).abs() < mx, (v - c.y - c.h).abs() < my];
            if bordes == [false; 4] {
                bordes = [true; 4];
            }
            self.anotar();
            self.arrastre = Some(Arrastre::Recorte { bordes, x: u, y: v, antes: c });
        }
    }

    fn ajustar(&mut self, i: u8, t: f32) {
        // Cerca del centro se queda en cero.
        let v = (t - 0.5) * 2.0;
        let v = if v.abs() < 0.04 { 0.0 } else { (v * 100.0).round() / 100.0 };
        let a = &mut self.estado.ajustes;
        match i {
            0 => a.brillo = v,
            1 => a.exposicion = v,
            2 => a.contraste = v,
            3 => a.iluminaciones = v,
            4 => a.sombras = v,
            5 => a.vineta = v,
            6 => a.saturacion = v,
            7 => a.calidez = v,
            _ => a.matiz = v,
        }
        self.vista = None;
    }

    pub fn mover(&mut self, x: f32, y: f32) -> bool {
        let punto = self.en_entera(x, y);
        let (u, v) = self.en_foto(x, y);
        let (ancho, alto) = self.estado.giro.medida(self.original.ancho, self.original.alto);
        match &self.arrastre {
            None => return false,
            Some(Arrastre::Trazo) => {
                if let Some(t) = self.estado.trazos.last_mut() {
                    t.puntos.push(punto);
                }
                self.vista = None;
            }
            Some(Arrastre::Mancha) => {
                if let Some(t) = self.estado.manchas.last_mut() {
                    t.puntos.push(punto);
                }
                // Se rellena al soltar: hacerlo a cada paso sería lento.
                return false;
            }
            Some(Arrastre::Recorte { bordes, x: x0, y: y0, antes }) => {
                let (bordes, antes) = (*bordes, *antes);
                let (dx, dy) = (u - *x0, v - *y0);
                let mut c = antes;
                if bordes == [true; 4] {
                    c.x = (antes.x + dx).clamp(0.0, 1.0 - antes.w);
                    c.y = (antes.y + dy).clamp(0.0, 1.0 - antes.h);
                } else {
                    let (mut x1, mut y1, mut x2, mut y2) = (antes.x, antes.y, antes.x + antes.w, antes.y + antes.h);
                    if bordes[0] {
                        x1 = (x1 + dx).clamp(0.0, x2 - 0.05);
                    }
                    if bordes[1] {
                        y1 = (y1 + dy).clamp(0.0, y2 - 0.05);
                    }
                    if bordes[2] {
                        x2 = (x2 + dx).clamp(x1 + 0.05, 1.0);
                    }
                    if bordes[3] {
                        y2 = (y2 + dy).clamp(y1 + 0.05, 1.0);
                    }
                    c = Recorte { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
                    let forma = PROPORCIONES[self.estado.proporcion].1;
                    if forma != 0.0 {
                        let p = if forma < 0.0 { ancho as f32 / alto as f32 } else { forma };
                        // Alto en proporciones que corresponde al ancho elegido.
                        let h = c.w * ancho as f32 / p / alto as f32;
                        c.h = h;
                        if bordes[1] && !bordes[3] {
                            c.y = antes.y + antes.h - h;
                        }
                        if c.y < 0.0 || c.y + c.h > 1.0 {
                            return false;
                        }
                    }
                }
                self.estado.recorte = c;
            }
            Some(Arrastre::Enderezar | Arrastre::Ajuste(_) | Arrastre::Grosor) => return false,
        }
        true
    }

    /// Los deslizadores necesitan el rectángulo de su barra, que se conoce al mover sobre las zonas.
    pub fn arrastrar_barra(&mut self, r: Rect, x: f32) -> bool {
        match self.arrastre {
            Some(Arrastre::Enderezar) => {
                self.estado.giro.enderezar = ((valor_en(r, x) - 0.5) * 90.0).round();
                self.vista = None;
            }
            Some(Arrastre::Ajuste(i)) => self.ajustar(i, valor_en(r, x)),
            Some(Arrastre::Grosor) => self.grosor = valor_en(r, x),
            _ => return false,
        }
        true
    }

    /// La barra que se está arrastrando, si hay una.
    pub fn barra_activa(&self) -> Option<Z> {
        match self.arrastre {
            Some(Arrastre::Enderezar) => Some(Z::Enderezar),
            Some(Arrastre::Ajuste(i)) => Some(Z::Ajuste(i)),
            Some(Arrastre::Grosor) if self.marcando => Some(Z::Grosor),
            Some(Arrastre::Grosor) => Some(Z::Pincel),
            _ => None,
        }
    }

    pub fn soltar(&mut self) {
        if matches!(self.arrastre, Some(Arrastre::Mancha)) {
            self.vista = None;
        }
        self.arrastre = None;
    }
}
