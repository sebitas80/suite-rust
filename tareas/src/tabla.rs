//! La tabla de "Usuarios", "Aplicaciones de arranque" e "Historial": filas de 28, una sangría para
//! las hijas, mapa de calor y columnas de ancho fijo.
use crate::{Zona, Zonas};
use kit::{Color, Estilo, Imagen, Lienzo, Rect, tema};
use std::collections::HashSet;
use std::rc::Rc;

pub const FILA: f32 = 28.0;
const BARRA: f32 = 17.0;

pub const CALOR: [Color; 3] = [Color::rgb(0xD6F1FF), Color::rgb(0x9CDDFF), Color::rgb(0x6CC8FA)];
pub const ELEGIDA: Color = Color::rgb(0xE5F3FF);
pub const ELEGIDA_CALOR: Color = Color::rgb(0xCFEAF8);
pub const HOJA: Color = Color::rgb(0x107C10);
pub const PAUSA: Color = Color::rgb(0xC27400);

pub struct Columna {
    pub titulo: &'static str,
    pub ancho: f32,
    pub derecha: bool,
    /// El porcentaje grande de la cabecera ("49%").
    pub total: Option<String>,
}

impl Columna {
    pub fn texto(titulo: &'static str, ancho: f32) -> Columna {
        Columna { titulo, ancho, derecha: false, total: None }
    }

    pub fn numero(titulo: &'static str, ancho: f32) -> Columna {
        Columna { titulo, ancho, derecha: true, total: None }
    }
}

/// Se carga recién al dibujar la fila, para no leer cientos de iconos de golpe.
#[derive(Clone)]
pub enum Icono {
    /// Clave en los iconos del modelo.
    Programa(Rc<str>),
    /// Ruta de un ejecutable.
    Archivo(Rc<str>),
    /// Identificador de una app de la tienda.
    Aplicacion(Rc<str>),
    Glifo(char),
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Marca {
    #[default]
    Ninguna,
    Eficiencia,
    Suspendido,
}

#[derive(Default)]
pub struct Celda {
    pub texto: String,
    /// Fondo azul del mapa de calor (0, 1 o 2); sin él la celda queda blanca.
    pub calor: Option<usize>,
}

impl Celda {
    pub fn de(texto: impl Into<String>) -> Celda {
        Celda { texto: texto.into(), calor: None }
    }

    pub fn con_calor(texto: impl Into<String>, calor: usize) -> Celda {
        Celda { texto: texto.into(), calor: Some(calor.min(2)) }
    }
}

pub struct Fila {
    pub clave: u64,
    /// Cuántas veces está dentro de otra (cada una corre el nombre 24 puntos).
    pub nivel: u8,
    /// `Some(abierta)` si tiene filas dentro.
    pub abierta: Option<bool>,
    pub icono: Icono,
    /// La primera es el nombre.
    pub celdas: Vec<Celda>,
    pub marca: Marca,
}

#[derive(Default)]
pub struct Tabla {
    pub eleccion: Option<u64>,
    pub desplazamiento: f32,
    /// Filas abiertas, por clave.
    pub abiertas: HashSet<u64>,
    claves: Vec<u64>,
    total: f32,
    visible: f32,
    origen: f32,
    mostrar_elegida: bool,
}

impl Tabla {
    pub fn en_fila(&self, n: usize) -> Option<u64> {
        self.claves.get(n).copied()
    }

    pub fn alternar(&mut self, clave: u64) {
        if !self.abiertas.remove(&clave) {
            self.abiertas.insert(clave);
        }
    }

    pub fn desplazar(&mut self, d: f32) {
        self.desplazamiento = (self.desplazamiento + d).clamp(0.0, (self.total - self.visible).max(0.0));
    }

    /// Arrastre de la barra: `dy` en píxeles de la barra.
    pub fn arrastrar(&mut self, dy: f32) {
        arrastrar_barra(&mut self.desplazamiento, self.total, self.visible, dy);
    }

    /// Flechas, Re Pág, Av Pág, Inicio y Fin. `false` si la tecla no mueve.
    pub fn mover(&mut self, vk: u16) -> bool {
        let pagina = ((self.visible / FILA) as isize - 1).max(1);
        let paso = match vk {
            0x26 => -1,
            0x28 => 1,
            0x21 => -pagina,
            0x22 => pagina,
            0x24 => isize::MIN / 2,
            0x23 => isize::MAX / 2,
            _ => return false,
        };
        if !self.claves.is_empty() {
            let ultimo = self.claves.len() as isize - 1;
            let actual = self.eleccion.and_then(|e| self.claves.iter().position(|&c| c == e));
            let n = actual.map_or(0, |a| (a as isize).saturating_add(paso).clamp(0, ultimo));
            self.eleccion = Some(self.claves[n as usize]);
            self.mostrar_elegida = true;
        }
        true
    }

    /// Borde superior de la fila elegida, para abrir el menú desde el teclado.
    pub fn y_elegida(&self) -> Option<f32> {
        let n = self.claves.iter().position(|&c| Some(c) == self.eleccion)?;
        Some(self.origen + n as f32 * FILA - self.desplazamiento)
    }

    /// `cabecera`: alto de la fila de títulos. `orden`: (columna, ascendente).
    #[allow(clippy::too_many_arguments)]
    pub fn pintar(
        &mut self,
        l: &Lienzo,
        area: Rect,
        cabecera: f32,
        columnas: &[Columna],
        orden: (usize, bool),
        filas: &[Fila],
        imagen: &mut dyn FnMut(&Lienzo, &Icono) -> Option<Imagen>,
        sobre: Option<Zona>,
        zonas: &mut Zonas,
    ) {
        self.claves.clear();
        self.claves.extend(filas.iter().map(|f| f.clave));
        let cuerpo = Rect::new(area.x + 1.0, area.y + cabecera + 1.0, area.w - 1.0, (area.h - cabecera - 1.0).max(0.0));
        self.visible = cuerpo.h;
        self.origen = cuerpo.y;
        self.total = filas.len() as f32 * FILA;
        if self.mostrar_elegida {
            self.mostrar_elegida = false;
            if let Some(n) = self.claves.iter().position(|&c| Some(c) == self.eleccion) {
                let y = n as f32 * FILA;
                self.desplazamiento = self.desplazamiento.min(y).max(y + FILA - self.visible);
            }
        }
        self.desplazar(0.0);

        cabeceras(l, area, cabecera, columnas, orden, sobre, zonas);

        let ancho: f32 = columnas.iter().map(|c| c.ancho).sum();
        l.recortar(cuerpo);
        let primera = (self.desplazamiento / FILA) as usize;
        let mut fin = cuerpo.y;
        for (n, f) in filas.iter().enumerate().skip(primera) {
            let y = cuerpo.y + n as f32 * FILA - self.desplazamiento;
            if y >= cuerpo.abajo() {
                break;
            }
            fin = y + FILA;
            let caja = Rect::new(area.x + 1.0, y, ancho - 1.0, FILA);
            let arriba = y.max(cuerpo.y);
            zonas.push((Rect::new(caja.x, arriba, caja.w, (y + FILA).min(cuerpo.abajo()) - arriba), Zona::Fila(n)));
            self.fila(l, caja, n, f, columnas, imagen, sobre, zonas, cuerpo);
        }
        // Las líneas de las columnas llegan hasta la última fila.
        let mut x = area.x;
        for c in columnas {
            x += c.ancho;
            l.rellenar(Rect::new(x - 1.0, cuerpo.y, 1.0, (fin - cuerpo.y).clamp(0.0, cuerpo.h)), tema::DIVISOR);
        }
        l.fin_recorte();
        barra(l, area, cuerpo, (self.total, self.visible, self.desplazamiento), sobre, zonas);
    }

    #[allow(clippy::too_many_arguments)]
    fn fila(
        &self,
        l: &Lienzo,
        caja: Rect,
        n: usize,
        f: &Fila,
        columnas: &[Columna],
        imagen: &mut dyn FnMut(&Lienzo, &Icono) -> Option<Imagen>,
        sobre: Option<Zona>,
        zonas: &mut Zonas,
        cuerpo: Rect,
    ) {
        let (x0, y) = (caja.x - 1.0, caja.y);
        let elegida = self.eleccion == Some(f.clave);
        if elegida {
            l.rellenar(caja, ELEGIDA);
        } else if matches!(sobre, Some(Zona::Fila(m) | Zona::Flecha(m)) if m == n) {
            l.rellenar(caja, tema::RESALTE);
        }
        let letra = Estilo::new(12.0).tabla();
        let sangria = 24.0 * f32::from(f.nivel);
        let mut x = x0;
        for (i, (columna, celda)) in columnas.iter().zip(&f.celdas).enumerate() {
            let izq = x + 1.0;
            let ancho = columna.ancho - 1.0;
            if let Some(calor) = celda.calor {
                let fondo = if elegida && calor == 0 { ELEGIDA_CALOR } else { CALOR[calor] };
                l.rellenar(Rect::new(izq, y, ancho, caja.h), fondo);
            }
            if i > 0 {
                // Los números se pegan a la derecha y necesitan todo el ancho ("4.567,8 MB").
                let margen = if columna.derecha { 0.0 } else { 6.0 };
                let dentro = Rect::new(izq + margen, y, (ancho - 6.0 - margen).max(0.0), caja.h);
                l.texto(&celda.texto, dentro, if columna.derecha { letra.der() } else { letra }, tema::TINTA_TABLA);
            }
            x += columna.ancho;
        }

        let primera = columnas.first().map_or(0.0, |c| c.ancho);
        if let Some(abierta) = f.abierta {
            let zona = Rect::new(x0 + 12.0 + sangria, y, 24.0, caja.h);
            if cuerpo.contiene(zona.x, y + caja.h / 2.0) {
                zonas.push((zona, Zona::Flecha(n)));
            }
            let c = if sobre == Some(Zona::Flecha(n)) { tema::TINTA } else { tema::TINTA_SUAVE };
            l.icono(if abierta { '\u{E70D}' } else { '\u{E76C}' }, zona, 9.0, c);
        }
        let icono = Rect::new(x0 + 38.0 + sangria, y + 6.0, 16.0, 16.0);
        match &f.icono {
            Icono::Glifo(g) => l.icono(*g, icono, 14.0, tema::TINTA_SUAVE),
            otro => {
                if let Some(img) = imagen(l, otro) {
                    l.imagen(&img, icono, 1.0);
                }
            }
        }
        if let Some(c) = f.celdas.first() {
            l.texto(&c.texto, Rect::new(x0 + 60.0 + sangria, y, (primera - 66.0 - sangria).max(0.0), caja.h), letra, tema::TINTA_TABLA);
        }
        // La marca va centrada en la segunda columna ("Estado").
        if f.marca != Marca::Ninguna && columnas.len() > 1 {
            let cx = x0 + primera + columnas[1].ancho - 18.0;
            marca(l, f.marca, cx, y, caja.h);
        }
    }
}

/// La hoja del modo de eficiencia o la pausa de un programa suspendido.
pub fn marca(l: &Lienzo, m: Marca, cx: f32, y: f32, alto: f32) {
    let cy = y + alto / 2.0;
    match m {
        Marca::Eficiencia => l.icono('\u{EC0A}', Rect::new(cx - 10.0, y, 20.0, alto), 16.0, HOJA),
        Marca::Suspendido => {
            l.circulo(cx, cy, 7.0, PAUSA, Some(1.2));
            l.rellenar(Rect::new(cx - 2.5, cy - 3.0, 1.5, 6.0), PAUSA);
            l.rellenar(Rect::new(cx + 1.0, cy - 3.0, 1.5, 6.0), PAUSA);
        }
        Marca::Ninguna => {}
    }
}

fn cabeceras(l: &Lienzo, area: Rect, alto: f32, columnas: &[Columna], orden: (usize, bool), sobre: Option<Zona>, zonas: &mut Zonas) {
    let y0 = area.y;
    let mut x = area.x;
    for (i, c) in columnas.iter().enumerate() {
        let izq = x + 1.0;
        let caja = Rect::new(izq, y0, c.ancho - 1.0, alto);
        zonas.push((caja, Zona::Columna(i)));
        if sobre == Some(Zona::Columna(i)) {
            l.rellenar(caja, tema::EMERGENTE);
        }
        let sangria = if i == 0 { 16.0 } else { 6.0 };
        // Los títulos a la izquierda llegan hasta la raya ("Impacto de inicio" entra justo).
        let margen = if c.derecha { 6.0 } else { 0.0 };
        let pie = Rect::new(izq + sangria, y0 + alto - 21.0, (caja.w - sangria - margen).max(0.0), 18.0);
        // La cabecera usa la Segoe UI clásica, sin ClearType.
        let e = Estilo::new(12.0).clasica();
        l.texto(c.titulo, pie, if c.derecha { e.der() } else { e }, tema::TINTA_SUAVE);
        if let Some(total) = &c.total {
            l.texto(total, Rect::new(pie.x, y0 + 5.0, pie.w, 22.0), Estilo::new(16.0).der(), tema::TINTA);
        }
        if orden.0 == i {
            let flecha = if orden.1 { '\u{E70E}' } else { '\u{E70D}' };
            l.icono(flecha, Rect::new(izq, y0 + 3.0, caja.w - 6.0, 12.0), 9.0, tema::TINTA_SUAVE);
        }
        x += c.ancho;
        l.rellenar(Rect::new(x - 1.0, y0, 1.0, alto), tema::DIVISOR);
    }
    l.rellenar(Rect::new(area.x + 1.0, y0 + alto, area.w, 1.0), tema::DIVISOR);
}

/// Arrastre de una barra vertical: `dy` en píxeles de la barra.
pub fn arrastrar_barra(desplazamiento: &mut f32, total: f32, visible: f32, dy: f32) {
    let pista = visible - 2.0 * BARRA;
    let pulgar = (pista * visible / total.max(1.0)).max(30.0);
    if pista > pulgar {
        *desplazamiento = (*desplazamiento + dy * (total - visible) / (pista - pulgar)).clamp(0.0, (total - visible).max(0.0));
    }
}

/// La barra vertical fina de Windows 11; `medidas` = (alto del contenido, alto visible, desplazamiento).
pub fn barra(l: &Lienzo, area: Rect, cuerpo: Rect, medidas: (f32, f32, f32), sobre: Option<Zona>, zonas: &mut Zonas) {
    let (total, visible, desplazamiento) = medidas;
    if total <= visible {
        return;
    }
    // Como la de Windows: deja libre el hueco de las flechas arriba y abajo.
    let pista = Rect::new(area.derecha() - BARRA, cuerpo.y + BARRA, BARRA, cuerpo.h - 2.0 * BARRA);
    let alto = (pista.h * visible / total).max(30.0);
    let y = pista.y + (pista.h - alto) * desplazamiento / (total - visible);
    zonas.push((pista, Zona::Pista));
    zonas.push((Rect::new(pista.x, y, BARRA, alto), Zona::Pulgar));
    let gris = Color::rgb(0x8A8A8A);
    if matches!(sobre, Some(Zona::Pista | Zona::Pulgar)) {
        l.redondo(Rect::new(pista.x + 2.0, pista.y, BARRA - 4.0, pista.h), 6.0, tema::EMERGENTE);
        l.redondo(Rect::new(pista.x + 5.0, y, 6.0, alto), 3.0, gris);
    } else {
        l.redondo(Rect::new(pista.x + 7.0, y, 2.0, alto), 1.0, gris);
    }
}
