//! La lista clásica de "Detalles" y "Servicios": cabecera baja, filas de 25 y columnas que se pueden ensanchar.
use crate::{Zona, Zonas};
use kit::{Color, Estilo, Imagen, Lienzo, Rect, tema};

const CABECERA: f32 = 24.0;
const FILA: f32 = 25.0;
const BARRA: f32 = 16.0;
const MINIMO: f32 = 30.0;
/// Lo menos que mide la columna que ocupa lo que sobra (ancho 0).
const MINIMO_LIBRE: f32 = 200.0;

const ELEGIDA: Color = Color::rgb(0xCCE8FF);
const BORDE_ELEGIDA: Color = Color::rgb(0x0078D4);
const SOBRE: Color = Color::rgb(0xE5F3FF);
const LINEA_CABECERA: Color = Color::rgb(0xE5E5E5);
const LINEA: Color = Color::rgb(0xEBF4FE);
const PISTA: Color = Color::rgb(0xF0F0F0);
const PULGAR: Color = Color::rgb(0x858585);
/// La flecha de orden, píxel a píxel: (fila, columna desde el centro, gris sobre blanco).
const FLECHA: [(u8, i8, u8); 24] = [
    (0, -1, 242), (0, 0, 127), (0, 1, 242),
    (1, -2, 242), (1, -1, 89), (1, 0, 153), (1, 1, 101), (1, 2, 242),
    (2, -3, 242), (2, -2, 89), (2, -1, 178), (2, 1, 217), (2, 2, 101), (2, 3, 242),
    (3, -4, 242), (3, -3, 89), (3, -2, 178), (3, 2, 217), (3, 3, 101), (3, 4, 242),
    (4, -4, 242), (4, -3, 191), (4, 3, 217), (4, 4, 217),
];

/// En lo que se distinguen las dos listas originales.
#[derive(Clone, Copy)]
pub struct Aspecto {
    pub letra: Estilo,
    /// Sangría del primer título.
    pub sangria: f32,
    /// Lo que el texto de la primera columna deja libre (icono incluido) antes de cortarse.
    pub recorte: f32,
}

#[derive(Clone, Copy)]
pub struct Columna {
    pub titulo: &'static str,
    pub ancho: f32,
    pub derecha: bool,
    /// Sangría del texto de las celdas alineadas a la derecha.
    pub margen: f32,
}

/// Lo que la lista pregunta para dibujarse. Las filas ya vienen filtradas y ordenadas.
pub trait Datos {
    fn filas(&self) -> usize;
    fn clave(&self, n: usize) -> u64;
    fn texto(&self, n: usize, columna: usize) -> String;
    fn icono(&mut self, l: &Lienzo, n: usize) -> Option<Imagen>;
}

#[derive(Default)]
pub struct Lista {
    pub elegida: Option<u64>,
    pub desplazamiento: f32,
    pub lateral: f32,
    /// Claves de las filas, en el orden de la última pintada.
    claves: Vec<u64>,
    /// Alto y ancho del contenido y de lo que se ve.
    total: (f32, f32),
    visible: (f32, f32),
    origen: f32,
    mostrar_elegida: bool,
    /// Columna que hay que ajustar al contenido en la próxima pintada (`usize::MAX` = todas).
    pub ajustar: Option<usize>,
    /// Anchos con los que se pintó (la última columna puede estar estirada).
    pintados: Vec<f32>,
    /// Lo escrito para saltar a un nombre, y cuándo fue la última letra.
    escrito: (String, Option<std::time::Instant>),
}

impl Lista {
    pub fn desplazar(&mut self, d: f32) {
        self.desplazamiento = (self.desplazamiento + d).clamp(0.0, (self.total.1 - self.visible.1).max(0.0));
    }

    pub fn desplazar_lateral(&mut self, d: f32) {
        self.lateral = (self.lateral + d).clamp(0.0, (self.total.0 - self.visible.0).max(0.0));
    }

    /// Arrastre de la barra vertical: `dy` en píxeles de la barra.
    pub fn arrastrar(&mut self, dy: f32) {
        let pista = self.visible.1 - 2.0 * BARRA;
        let pulgar = (pista * self.visible.1 / self.total.1.max(1.0)).max(30.0);
        if pista > pulgar {
            self.desplazar(dy * (self.total.1 - self.visible.1) / (pista - pulgar));
        }
    }

    pub fn arrastrar_lateral(&mut self, dx: f32) {
        let pista = self.visible.0 - 2.0 * BARRA;
        let pulgar = (pista * self.visible.0 / self.total.0.max(1.0)).max(30.0);
        if pista > pulgar {
            self.desplazar_lateral(dx * (self.total.0 - self.visible.0) / (pista - pulgar));
        }
    }

    /// Ancho de la columna tal como se ve (para empezar a arrastrar su borde desde ahí).
    pub fn ancho_de(&self, i: usize) -> f32 {
        self.pintados.get(i).copied().unwrap_or(MINIMO)
    }

    pub fn en_fila(&self, n: usize) -> Option<u64> {
        self.claves.get(n).copied()
    }

    pub fn elegir(&mut self, clave: u64) {
        self.elegida = Some(clave);
        self.mostrar_elegida = true;
    }

    /// Flechas, Re Pág, Av Pág, Inicio y Fin.
    pub fn mover(&mut self, vk: u16) -> bool {
        let pagina = ((self.visible.1 / FILA) as isize - 1).max(1);
        let paso = match vk {
            0x26 => -1,
            0x28 => 1,
            0x21 => -pagina,
            0x22 => pagina,
            0x24 => isize::MIN / 2,
            0x23 => isize::MAX / 2,
            _ => return false,
        };
        if self.claves.is_empty() {
            return true;
        }
        let ultimo = self.claves.len() as isize - 1;
        let actual = self.elegida.and_then(|e| self.claves.iter().position(|&c| c == e));
        let n = actual.map_or(0, |a| (a as isize).saturating_add(paso).clamp(0, ultimo));
        self.elegir(self.claves[n as usize]);
        true
    }

    /// Escribir las primeras letras salta a esa fila, como en las listas de Windows.
    pub fn saltar(&mut self, c: char, nombre: impl Fn(usize) -> String) {
        let ahora = std::time::Instant::now();
        if self.escrito.1.is_none_or(|t| ahora.duration_since(t).as_millis() > 900) {
            self.escrito.0.clear();
        }
        self.escrito.1 = Some(ahora);
        self.escrito.0.extend(c.to_lowercase());
        // La misma letra repetida recorre las que empiezan con ella.
        let repetida = self.escrito.0.chars().all(|x| c.to_lowercase().eq([x]));
        let buscado = if repetida { c.to_lowercase().to_string() } else { self.escrito.0.clone() };
        let actual = self.elegida.and_then(|e| self.claves.iter().position(|&k| k == e));
        let desde = actual.map_or(0, |a| if repetida { a + 1 } else { a });
        let total = self.claves.len();
        for i in 0..total {
            let n = (desde + i) % total;
            if nombre(n).to_lowercase().starts_with(&buscado) {
                self.elegir(self.claves[n]);
                return;
            }
        }
    }

    /// Borde superior de la fila elegida, para abrir el menú desde el teclado.
    pub fn y_elegida(&self) -> Option<f32> {
        let n = self.claves.iter().position(|&c| Some(c) == self.elegida)?;
        Some(self.origen + n as f32 * FILA - self.desplazamiento)
    }

    /// Una columna de ancho 0 ocupa lo que sobra; al ajustar al contenido se le pone un ancho fijo.
    #[allow(clippy::too_many_arguments)]
    pub fn pintar<D: Datos>(&mut self, l: &Lienzo, area: Rect, columnas: &mut [Columna], orden: (usize, bool), aspecto: Aspecto, datos: &mut D, sobre: Option<Zona>, zonas: &mut Zonas) {
        let letra = aspecto.letra;
        self.claves.clear();
        self.claves.extend((0..datos.filas()).map(|n| datos.clave(n)));

        if let Some(cual) = self.ajustar.take() {
            for (i, c) in columnas.iter_mut().enumerate() {
                if cual != usize::MAX && cual != i {
                    continue;
                }
                // El título solo cuenta si es corto: los largos se cortan, como en Windows.
                let mut ancho = l.ancho_texto(c.titulo, letra).min(100.0) + 14.0;
                for n in 0..self.claves.len() {
                    let extra = if i == 0 { 38.0 } else { 14.0 };
                    ancho = ancho.max(l.ancho_texto(&datos.texto(n, i), letra) + extra);
                }
                c.ancho = ancho.ceil().clamp(MINIMO, 2000.0);
            }
        }

        // La barra vertical ocupa sitio solo si las filas no caben.
        let alto_filas = self.claves.len() as f32 * FILA;
        let fijo: f32 = columnas.iter().map(|c| if c.ancho <= 0.0 { MINIMO_LIBRE } else { c.ancho }).sum();
        let mut alto_util = area.h - CABECERA;
        let mut ancho_util = area.w - if alto_filas > alto_util { BARRA + 1.0 } else { 0.0 };
        if fijo > ancho_util + 0.5 {
            alto_util -= BARRA;
            ancho_util = area.w - if alto_filas > alto_util { BARRA + 1.0 } else { 0.0 };
        }
        let sobra = (ancho_util - fijo).max(0.0);
        self.pintados.clear();
        self.pintados.extend(columnas.iter().map(|c| if c.ancho <= 0.0 { MINIMO_LIBRE + sobra } else { c.ancho }));
        let total: f32 = self.pintados.iter().sum();
        self.total = (total, alto_filas);
        self.visible = (ancho_util.max(0.0), alto_util.max(0.0));
        self.origen = area.y + CABECERA;

        if self.mostrar_elegida {
            self.mostrar_elegida = false;
            if let Some(n) = self.claves.iter().position(|&c| Some(c) == self.elegida) {
                let y = n as f32 * FILA;
                self.desplazamiento = self.desplazamiento.min(y).max(y + FILA - self.visible.1);
            }
        }
        self.desplazar(0.0);
        self.desplazar_lateral(0.0);

        let tabla = Rect::new(area.x, area.y, self.visible.0, CABECERA + self.visible.1);
        let cuerpo = Rect::new(area.x, self.origen, tabla.w, self.visible.1);
        l.recortar(tabla);

        // Cabecera
        let mut x = area.x - self.lateral;
        for (i, (c, &ancho)) in columnas.iter().zip(&self.pintados).enumerate() {
            let caja = Rect::new(x, area.y, ancho - 1.0, CABECERA);
            if sobre == Some(Zona::Columna(i)) {
                l.rellenar(caja, SOBRE);
            }
            let dentro = if i == 0 { aspecto.sangria } else { 6.0 };
            let fuera = 6.0;
            let texto = Rect::new(x + dentro, area.y, (ancho - dentro - fuera).max(0.0), CABECERA);
            l.texto(c.titulo, texto, if c.derecha { letra.der() } else { letra }, tema::TINTA_TABLA);
            if orden.0 == i {
                let centro = x + (ancho / 2.0).floor();
                for (fila, columna, gris) in FLECHA {
                    let fila = if orden.1 { fila } else { 4 - fila };
                    let punto = Rect::new(centro + f32::from(columna), area.y + f32::from(fila), 1.0, 1.0);
                    l.rellenar(punto, Color::alfa(0x595959, f32::from(255 - gris) / 166.0));
                }
            }
            l.rellenar(Rect::new(x + ancho - 1.0, area.y, 1.0, CABECERA), LINEA_CABECERA);
            empujar(zonas, caja, tabla, Zona::Columna(i));
            x += ancho;
        }
        // Los bordes van después, para que ganen a las columnas vecinas.
        let mut x = area.x - self.lateral;
        for (i, &ancho) in self.pintados.iter().enumerate() {
            x += ancho;
            empujar(zonas, Rect::new(x - 4.0, area.y, 7.0, CABECERA), tabla, Zona::Borde(i));
        }

        // Filas
        l.recortar(cuerpo);
        let primera = (self.desplazamiento / FILA) as usize;
        let ancho_filas = (total - self.lateral).min(tabla.w);
        for n in primera..self.claves.len() {
            let y = cuerpo.y + n as f32 * FILA - self.desplazamiento;
            if y >= cuerpo.abajo() {
                break;
            }
            let fila = Rect::new(area.x, y, ancho_filas - 1.0, FILA);
            let elegida = self.elegida == Some(self.claves[n]);
            if elegida {
                l.rellenar(fila, ELEGIDA);
            } else if sobre == Some(Zona::Fila(n)) {
                l.rellenar(fila, SOBRE);
            }
            empujar(zonas, fila, cuerpo, Zona::Fila(n));
            let mut x = area.x - self.lateral;
            for (i, (c, &ancho)) in columnas.iter().zip(&self.pintados).enumerate() {
                if x + ancho > area.x && x < tabla.derecha() {
                    if i == 0 {
                        if let Some(img) = datos.icono(l, n) {
                            l.imagen(&img, Rect::new(x + 8.0, y + 4.0, 16.0, 16.0), 1.0);
                        }
                        l.texto(&datos.texto(n, 0), Rect::new(x + 30.0, y, (ancho - aspecto.recorte).max(0.0), FILA), letra, tema::TINTA_TABLA);
                    } else {
                        let (dentro, fuera) = if c.derecha { (4.0, c.margen) } else { (6.0, 5.0) };
                        let caja = Rect::new(x + dentro, y, (ancho - 1.0 - dentro - fuera).max(0.0), FILA);
                        l.texto(&datos.texto(n, i), caja, if c.derecha { letra.der() } else { letra }, tema::TINTA_TABLA);
                    }
                    if !elegida {
                        l.rellenar(Rect::new(x + ancho - 1.0, y, 1.0, FILA), LINEA);
                    }
                }
                x += ancho;
            }
            if elegida {
                for r in [
                    Rect::new(fila.x, fila.y, fila.w, 1.0),
                    Rect::new(fila.x, fila.abajo() - 1.0, fila.w, 1.0),
                    Rect::new(fila.x, fila.y, 1.0, fila.h),
                    Rect::new(area.x + total - self.lateral - 1.0, fila.y, 1.0, fila.h),
                ] {
                    l.rellenar(r, BORDE_ELEGIDA);
                }
            }
        }
        l.fin_recorte();
        l.fin_recorte();

        self.barra_vertical(l, area, cuerpo, sobre, zonas);
        self.barra_horizontal(l, tabla, sobre, zonas);
    }

    fn barra_vertical(&self, l: &Lienzo, area: Rect, cuerpo: Rect, sobre: Option<Zona>, zonas: &mut Zonas) {
        if self.total.1 <= self.visible.1 {
            return;
        }
        let x = area.derecha() - BARRA;
        l.rellenar(Rect::new(x, area.y, BARRA, cuerpo.abajo() - area.y), PISTA);
        let pista = Rect::new(x, area.y + BARRA + 1.0, BARRA, cuerpo.abajo() - area.y - 2.0 * BARRA - 1.0);
        let alto = (pista.h * self.visible.1 / self.total.1).max(30.0);
        let y = pista.y + (pista.h - alto) * self.desplazamiento / (self.total.1 - self.visible.1);
        zonas.push((pista, Zona::Pista));
        zonas.push((Rect::new(x, y, BARRA, alto), Zona::Pulgar));
        if matches!(sobre, Some(Zona::Pista | Zona::Pulgar)) {
            l.redondo(Rect::new(x + 5.0, y, 6.0, alto), 3.0, PULGAR);
        } else {
            l.rellenar(Rect::new(x + 7.0, y, 2.0, alto), PULGAR);
        }
    }

    fn barra_horizontal(&self, l: &Lienzo, tabla: Rect, sobre: Option<Zona>, zonas: &mut Zonas) {
        if self.total.0 <= self.visible.0 + 0.5 {
            return;
        }
        let y = tabla.abajo();
        l.rellenar(Rect::new(tabla.x, y, tabla.w, BARRA), PISTA);
        let pista = Rect::new(tabla.x + BARRA, y, tabla.w - 2.0 * BARRA, BARRA);
        let ancho = (pista.w * self.visible.0 / self.total.0).max(30.0);
        let x = pista.x + (pista.w - ancho) * self.lateral / (self.total.0 - self.visible.0);
        zonas.push((pista, Zona::PistaLateral));
        zonas.push((Rect::new(x, y, ancho, BARRA), Zona::PulgarLateral));
        if matches!(sobre, Some(Zona::PistaLateral | Zona::PulgarLateral)) {
            l.redondo(Rect::new(x, y + 5.0, ancho, 6.0), 3.0, PULGAR);
        } else {
            l.rellenar(Rect::new(x, y + 7.0, ancho, 2.0), PULGAR);
        }
    }
}

/// Agrega la zona recortada a lo visible, para no responder por fuera de la lista.
fn empujar(zonas: &mut Zonas, r: Rect, marco: Rect, zona: Zona) {
    let x = r.x.max(marco.x);
    let y = r.y.max(marco.y);
    let ancho = r.derecha().min(marco.derecha()) - x;
    let alto = r.abajo().min(marco.abajo()) - y;
    if ancho > 0.0 && alto > 0.0 {
        zonas.push((Rect::new(x, y, ancho, alto), zona));
    }
}
