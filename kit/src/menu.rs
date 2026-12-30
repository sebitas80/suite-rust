//! Menú emergente al estilo de Windows 11, dibujado dentro de la ventana.
use crate::lienzo::{Color, Estilo, Lienzo, Rect};
use crate::tema;
use crate::ventana::Ventana;

const ALTO: f32 = 24.0;
/// Alto de las opciones del menú "..." de la barra de comandos.
const ALTO_BARRA: f32 = 32.0;
const SEPARADOR: f32 = 7.0;
/// Relleno arriba y abajo, medido en los menús originales.
const MARGEN: (f32, f32) = (4.0, 6.0);
const MARGEN_BARRA: (f32, f32) = (3.0, 5.0);
const SANGRIA: f32 = 36.0;

/// Alto de la fila de botones de arriba del menú contextual.
const ALTO_FILA: f32 = 58.0;

pub struct BotonIcono {
    pub id: u32,
    pub glifo: char,
    pub texto: &'static str,
    pub habilitado: bool,
}

pub enum Elemento {
    Item { id: u32, texto: String, habilitado: bool, negrita: bool, marcado: bool, punto: bool, icono: Option<char>, atajo: &'static str },
    Submenu { texto: String, habilitado: bool, elementos: Vec<Elemento>, icono: Option<char> },
    /// Botones de icono con su nombre debajo (Cortar, Copiar...).
    Fila(Vec<BotonIcono>),
    Separador,
}

fn ancho_boton(l: &Lienzo, b: &BotonIcono) -> f32 {
    (l.ancho_texto(b.texto, Estilo::new(12.0).estrecha()) + 12.0).max(56.0).ceil()
}

impl Elemento {
    pub fn item(id: u32, texto: impl Into<String>) -> Elemento {
        Elemento::Item { id, texto: texto.into(), habilitado: true, negrita: false, marcado: false, punto: false, icono: None, atajo: "" }
    }
    pub fn submenu(texto: impl Into<String>, elementos: Vec<Elemento>) -> Elemento {
        Elemento::Submenu { texto: texto.into(), habilitado: true, elementos, icono: None }
    }
    pub fn si(mut self, v: bool) -> Elemento {
        if let Elemento::Item { habilitado, .. } | Elemento::Submenu { habilitado, .. } = &mut self {
            *habilitado = v;
        }
        self
    }
    pub fn destacado(mut self) -> Elemento {
        if let Elemento::Item { negrita, .. } = &mut self {
            *negrita = true;
        }
        self
    }
    pub fn marca(mut self, v: bool) -> Elemento {
        if let Elemento::Item { marcado, .. } = &mut self {
            *marcado = v;
        }
        self
    }
    /// Marca redonda, para opciones de las que solo vale una.
    pub fn opcion(mut self, v: bool) -> Elemento {
        if let Elemento::Item { punto, .. } = &mut self {
            *punto = v;
        }
        self
    }
    pub fn con_icono(mut self, glifo: char) -> Elemento {
        if let Elemento::Item { icono, .. } | Elemento::Submenu { icono, .. } = &mut self {
            *icono = Some(glifo);
        }
        self
    }
    /// La combinación de teclas que se muestra a la derecha.
    pub fn atajo(mut self, teclas: &'static str) -> Elemento {
        if let Elemento::Item { atajo, .. } = &mut self {
            *atajo = teclas;
        }
        self
    }
    fn elegible(&self) -> bool {
        matches!(self, Elemento::Item { habilitado: true, .. } | Elemento::Submenu { habilitado: true, .. })
    }
}

pub enum Clic {
    Elegido(u32),
    /// Dentro del menú pero sobre nada elegible.
    Dentro,
    Fuera,
}

pub struct Menu {
    elementos: Vec<Elemento>,
    origen: (f32, f32),
    rect: Rect,
    sobre: Option<usize>,
    alto_item: f32,
    /// En un submenú: borde izquierdo del padre, para abrirse hacia ese lado si no cabe.
    otro_lado: Option<f32>,
    /// Submenú abierto y la opción de la que salió.
    hijo: Option<(usize, Box<Menu>)>,
    paleta: tema::Paleta,
    ancho_minimo: f32,
    /// Menú contextual de Windows 11: el texto empieza más a la derecha.
    contextual: bool,
    /// Botón de la fila de iconos bajo el puntero, y los bordes medidos al pintar.
    boton: Option<usize>,
    botones: Vec<(Rect, u32, bool)>,
}

impl Menu {
    pub fn nuevo(x: f32, y: f32, elementos: Vec<Elemento>) -> Menu {
        Menu { elementos, origen: (x, y), rect: Rect::default(), sobre: None, alto_item: ALTO, otro_lado: None, hijo: None, paleta: tema::CLARO, ancho_minimo: 0.0, contextual: false, boton: None, botones: Vec::new() }
    }

    /// El contextual de Windows 11: opciones altas, con icono y fila de botones arriba.
    pub fn contextual(x: f32, y: f32, elementos: Vec<Elemento>) -> Menu {
        Menu { alto_item: ALTO_BARRA, contextual: true, ..Menu::nuevo(x, y, elementos) }
    }

    /// El de las apps de fondo oscuro.
    pub fn oscuro(mut self) -> Menu {
        self.paleta = tema::OSCURO;
        self
    }

    pub fn con_ancho(mut self, ancho: f32) -> Menu {
        self.ancho_minimo = ancho;
        self
    }

    /// Otro alto de opción (32 o más: letra e iconos de 14 px).
    pub fn con_alto(mut self, alto: f32) -> Menu {
        self.alto_item = alto;
        self
    }

    /// El de los tres puntos: opciones más altas y con icono.
    pub fn de_barra(x: f32, y: f32, elementos: Vec<Elemento>) -> Menu {
        Menu { alto_item: ALTO_BARRA, ..Menu::nuevo(x, y, elementos) }
    }

    fn margen(&self) -> (f32, f32) {
        if self.alto_item > ALTO { MARGEN_BARRA } else { MARGEN }
    }

    fn alto_de(&self, e: &Elemento) -> f32 {
        match e {
            Elemento::Separador => SEPARADOR,
            Elemento::Fila(_) => ALTO_FILA,
            _ => self.alto_item,
        }
    }

    fn filas(&self) -> impl Iterator<Item = (usize, &Elemento, Rect)> {
        let mut y = self.rect.y + self.margen().0;
        self.elementos.iter().enumerate().map(move |(i, e)| {
            let r = Rect::new(self.rect.x, y, self.rect.w, self.alto_de(e));
            y += r.h;
            (i, e, r)
        })
    }

    pub fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        let de_barra = self.alto_item > ALTO;
        // El de los tres puntos usa letra e iconos más grandes que los contextuales.
        let letra = if de_barra { Estilo::new(14.0) } else { Estilo::new(12.0).estrecha() };
        let tam_icono = if de_barra { 16.0 } else { 14.0 };
        let contextual = self.contextual;
        let (sangria, cola) = if contextual { (43.0, 34.0) } else if de_barra { (38.0, 26.0) } else { (SANGRIA, 76.0) };
        let centro_icono = if contextual { 24.0 } else { 20.0 };
        let mut ancho: f32 = if contextual { 180.0 } else if de_barra { 90.0 - sangria } else { 64.0 };
        let mut alto = self.margen().0 + self.margen().1;
        for e in &self.elementos {
            alto += self.alto_de(e);
            if let Elemento::Fila(b) = e {
                ancho = ancho.max(b.iter().map(|b| ancho_boton(l, b) + 8.0).sum::<f32>() + 8.0 - sangria - cola);
            }
            if let Elemento::Submenu { texto, .. } = e {
                ancho = ancho.max(l.ancho_texto(texto, letra));
            }
            if let Elemento::Item { texto, atajo, .. } = e {
                let extra = if atajo.is_empty() { 0.0 } else { l.ancho_texto(atajo, Estilo::new(12.0)) + 24.0 };
                ancho = ancho.max(l.ancho_texto(texto, letra) + extra);
            }
        }
        let ancho = if de_barra { (ancho + sangria + cola).max(159.0).ceil() } else { (ancho + sangria + cola).ceil() }.max(self.ancho_minimo);
        // El de los tres puntos llega hasta el borde de la ventana.
        let hueco = if de_barra && !contextual { 0.0 } else { 4.0 };
        let mut x = self.origen.0.min(v.ancho - ancho - hueco).max(4.0);
        if let Some(izquierda) = self.otro_lado
            && self.origen.0 + ancho > v.ancho - 4.0
        {
            x = (izquierda - ancho + 4.0).max(4.0);
        }
        let y = if self.origen.1 + alto > v.alto - 4.0 { (self.origen.1 - alto).min(v.alto - alto - 4.0).max(4.0) } else { self.origen.1 };
        self.rect = Rect::new(x, y, ancho, alto);
        self.botones.clear();

        // Sombra
        for i in (1..=12).rev() {
            let d = i as f32;
            let s = Rect::new(x - d, y - d + 5.0, ancho + 2.0 * d, alto + 2.0 * d);
            l.redondo(s, 8.0 + d, Color::alfa(0, 0.010));
        }
        let p = self.paleta;
        l.redondo(self.rect, 8.0, p.emergente);
        l.contorno(self.rect, 8.0, p.borde);

        let mut botones = Vec::new();
        for (i, e, r) in self.filas() {
            let activa = self.sobre == Some(i) || self.hijo.as_ref().is_some_and(|h| h.0 == i);
            if activa && e.elegible() {
                l.redondo(Rect::new(r.x + 4.0, r.y, r.w - 8.0, r.h), 4.0, p.resalte);
            }
            let caja_texto = Rect::new(r.x + sangria, r.y, r.w - sangria - 12.0, r.h);
            match e {
                Elemento::Fila(fila) => {
                    let mut x = r.x + 6.0;
                    for b in fila {
                        let w = ancho_boton(l, b);
                        let caja = Rect::new(x, r.y + 2.0, w, ALTO_FILA - 8.0);
                        let c = if b.habilitado { p.tinta } else { p.tinta_apagada };
                        if b.habilitado && self.boton == Some(botones.len()) {
                            l.redondo(caja, 4.0, p.resalte);
                        }
                        l.icono(b.glifo, Rect::new(x, caja.y + 6.0, w, 20.0), 16.0, c);
                        l.texto(b.texto, Rect::new(x, caja.y + 28.0, w, 18.0), Estilo::new(12.0).estrecha().centro(), c);
                        botones.push((caja, b.id, b.habilitado));
                        x += w + 8.0;
                    }
                    let y = r.abajo().floor() - 0.5;
                    l.linea(r.x + 4.0, y, r.derecha() - 4.0, y, p.divisor, 1.0);
                }
                Elemento::Separador => {
                    let y = r.y.floor() + 4.5;
                    l.linea(r.x + 4.0, y, r.derecha() - 4.0, y, p.divisor, 1.0);
                }
                Elemento::Item { texto, habilitado, negrita, marcado, punto, icono, atajo, .. } => {
                    let c = if *habilitado { p.tinta } else { p.tinta_apagada };
                    let estilo = if *negrita { letra.negrita() } else { letra };
                    l.texto(texto, caja_texto, estilo, c);
                    if !atajo.is_empty() {
                        l.texto(atajo, Rect::new(r.x, r.y, r.w - 14.0, r.h), Estilo::new(12.0).der(), p.tinta_suave);
                    }
                    if *marcado {
                        l.icono('\u{E73E}', Rect::new(r.x + 10.0, r.y, 20.0, r.h), 12.0, c);
                    }
                    if *punto {
                        l.circulo(r.x + centro_icono, r.y + r.h / 2.0, 3.0, c, None);
                    }
                    if let Some(g) = icono {
                        l.icono(*g, Rect::new(r.x + centro_icono - 8.0, r.y, 16.0, r.h), tam_icono, c);
                    }
                }
                Elemento::Submenu { texto, habilitado, icono, .. } => {
                    let c = if *habilitado { p.tinta } else { p.tinta_apagada };
                    l.texto(texto, caja_texto, letra, c);
                    if let Some(g) = icono {
                        l.icono(*g, Rect::new(r.x + centro_icono - 8.0, r.y, 16.0, r.h), tam_icono, c);
                    }
                    l.icono('\u{E76C}', Rect::new(r.derecha() - 26.0, r.y, 16.0, r.h), 9.0, c);
                }
            }
        }
        self.botones = botones;
        if let Some((_, hijo)) = &mut self.hijo {
            hijo.pintar(l, v);
        }
    }

    fn abrir_hijo(&mut self, i: usize) {
        if self.hijo.as_ref().is_some_and(|h| h.0 == i) {
            return;
        }
        let Some((_, _, r)) = self.filas().nth(i) else { return };
        let (x, y, izquierda) = (r.derecha() - 4.0, r.y - self.margen().0, r.x);
        // Los elementos pasan al hijo y vuelven al cerrarlo.
        self.cerrar_hijo();
        if let Elemento::Submenu { elementos, habilitado: true, .. } = &mut self.elementos[i] {
            let mut hijo = Menu::nuevo(x, y, std::mem::take(elementos));
            hijo.paleta = self.paleta;
            hijo.otro_lado = Some(izquierda);
            self.hijo = Some((i, Box::new(hijo)));
        }
    }

    fn cerrar_hijo(&mut self) {
        if let Some((i, hijo)) = self.hijo.take()
            && let Elemento::Submenu { elementos, .. } = &mut self.elementos[i]
        {
            *elementos = hijo.elementos;
        }
    }

    fn en(&self, x: f32, y: f32) -> Option<usize> {
        self.filas().find(|(_, e, r)| e.elegible() && r.contiene(x, y)).map(|f| f.0)
    }

    pub fn mover(&mut self, x: f32, y: f32) -> bool {
        if let Some((_, hijo)) = &mut self.hijo
            && hijo.rect.contiene(x, y)
        {
            return hijo.mover(x, y);
        }
        let nuevo = self.en(x, y);
        let boton = self.botones.iter().position(|b| b.0.contiene(x, y));
        let cambio = nuevo != self.sobre || boton != self.boton;
        self.sobre = nuevo;
        self.boton = boton;
        if let Some(i) = nuevo {
            if matches!(self.elementos[i], Elemento::Submenu { .. }) {
                self.abrir_hijo(i);
            } else {
                self.cerrar_hijo();
            }
        }
        cambio
    }

    pub fn clic(&mut self, x: f32, y: f32) -> Clic {
        if let Some((_, hijo)) = &mut self.hijo {
            match hijo.clic(x, y) {
                Clic::Fuera => {}
                otro => return otro,
            }
        }
        if !self.rect.contiene(x, y) {
            return Clic::Fuera;
        }
        if let Some(b) = self.botones.iter().find(|b| b.0.contiene(x, y)) {
            return if b.2 { Clic::Elegido(b.1) } else { Clic::Dentro };
        }
        let Some(i) = self.en(x, y) else { return Clic::Dentro };
        match &self.elementos[i] {
            Elemento::Item { id, .. } => Clic::Elegido(*id),
            _ => {
                self.abrir_hijo(i);
                Clic::Dentro
            }
        }
    }

    /// Flechas e Intro. Devuelve el elegido al pulsar Intro.
    pub fn tecla(&mut self, vk: u16) -> Option<u32> {
        const INTRO: u16 = 0x0D;
        const IZQUIERDA: u16 = 0x25;
        const ARRIBA: u16 = 0x26;
        const DERECHA: u16 = 0x27;
        const ABAJO: u16 = 0x28;
        if let Some((_, hijo)) = &mut self.hijo
            && hijo.sobre.is_some()
        {
            if vk == IZQUIERDA {
                self.cerrar_hijo();
                return None;
            }
            return hijo.tecla(vk);
        }
        let elegibles: Vec<usize> = self.elementos.iter().enumerate().filter(|(_, e)| e.elegible()).map(|(i, _)| i).collect();
        let n = elegibles.len();
        if n == 0 {
            return None;
        }
        let actual = self.sobre.and_then(|s| elegibles.iter().position(|&i| i == s));
        match vk {
            ABAJO => self.sobre = Some(elegibles[actual.map_or(0, |a| (a + 1) % n)]),
            ARRIBA => self.sobre = Some(elegibles[actual.map_or(n - 1, |a| (a + n - 1) % n)]),
            INTRO | DERECHA => {
                let i = self.sobre?;
                match &self.elementos[i] {
                    Elemento::Item { id, .. } if vk == INTRO => return Some(*id),
                    Elemento::Item { .. } => {}
                    _ => {
                        self.abrir_hijo(i);
                        if let Some((_, hijo)) = &mut self.hijo {
                            hijo.sobre = hijo.elementos.iter().position(Elemento::elegible);
                        }
                    }
                }
            }
            _ => {}
        }
        None
    }
}
