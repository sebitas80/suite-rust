//! La vista del texto: filas, cursor, selección, desplazamiento y el mouse sobre las letras.
//! Solo se arma lo que se ve, así un archivo enorme pesa casi lo mismo que uno chico.
use crate::texto::{Pos, Texto};
use kit::parrafo::{Fuente, Parrafo, Tipografo};
use kit::{Color, Lienzo, Rect};
use std::collections::HashMap;
use std::rc::Rc;

const IZQ: f32 = 12.0;
const ARRIBA: f32 = 4.0;
const DER: f32 = 16.0;

#[derive(Clone, Copy, Default)]
pub struct Vista {
    pub cursor: Pos,
    pub ancla: Pos,
    /// El cursor está al final de una fila cortada, y no al principio de la siguiente.
    atras: bool,
    /// La columna que se intenta conservar al subir y bajar.
    x_deseada: Option<f32>,
    /// Primer renglón a la vista y cuánto quedó arriba de él.
    pub arriba: usize,
    dentro: f32,
    pub izquierda: f32,
}

impl Vista {
    pub fn seleccion(&self) -> (Pos, Pos) {
        (self.cursor.min(self.ancla), self.cursor.max(self.ancla))
    }
    pub fn hay_seleccion(&self) -> bool {
        self.cursor != self.ancla
    }
    pub fn ir(&mut self, p: Pos, extender: bool) {
        self.cursor = p;
        if !extender {
            self.ancla = p;
        }
        self.atras = false;
        self.x_deseada = None;
    }
    pub fn seleccionar(&mut self, a: Pos, b: Pos) {
        self.ir(a, false);
        self.ir(b, true);
    }
}

pub fn a_u16(s: &str, col: usize) -> usize {
    s[..col].encode_utf16().count()
}

pub fn de_u16(s: &str, unidades: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n >= unidades {
            return i;
        }
        n += c.len_utf16();
    }
    s.len()
}

pub struct Editor {
    pub tipo: Tipografo,
    fuente: Fuente,
    ajuste: bool,
    /// Zona de la ventana que ocupa (se fija al pintar).
    pub area: Rect,
    /// Renglones ya armados, por su id, con el último cuadro en que se usaron.
    armados: HashMap<u64, (Rc<Parrafo>, u64)>,
    cuadro: u64,
    pub alto_fila: f32,
    ancho_letra: f32,
    /// El renglón más ancho que se vio (sin ajuste de línea).
    pub ancho_max: f32,
}

impl Editor {
    pub fn nuevo(tipo: Tipografo, fuente: Fuente, ajuste: bool) -> Editor {
        let mut e = Editor { tipo, fuente: fuente.clone(), ajuste, area: Rect::default(), armados: HashMap::new(), cuadro: 0, alto_fila: 0.0, ancho_letra: 0.0, ancho_max: 0.0 };
        e.configurar(fuente, ajuste);
        e
    }

    pub fn configurar(&mut self, fuente: Fuente, ajuste: bool) {
        self.fuente = fuente;
        self.ajuste = ajuste;
        self.armados.clear();
        self.ancho_max = 0.0;
        self.ancho_letra = self.tipo.ancho_medio(&self.fuente);
        self.alto_fila = self.tipo.parrafo("Ág", &self.fuente, None).map_or(self.fuente.tam * 1.3, |p| p.alto);
    }

    pub fn acomodar(&mut self, area: Rect) {
        if self.ajuste && area.w != self.area.w {
            self.armados.clear();
        }
        self.area = area;
    }

    fn zona(&self) -> Rect {
        Rect::new(self.area.x + IZQ, self.area.y + ARRIBA, (self.area.w - IZQ - DER).max(50.0), (self.area.h - ARRIBA).max(self.alto_fila))
    }

    fn corte(&self) -> Option<f32> {
        self.ajuste.then(|| self.zona().w)
    }

    fn parrafo(&mut self, t: &Texto, i: usize) -> Rc<Parrafo> {
        let linea = &t.lineas()[i];
        let cuadro = self.cuadro;
        if let Some(e) = self.armados.get_mut(&linea.id) {
            e.1 = cuadro;
            return e.0.clone();
        }
        let corte = self.corte();
        let p = self.tipo.parrafo(&linea.texto, &self.fuente, corte).or_else(|| self.tipo.parrafo("", &self.fuente, corte));
        let p = Rc::new(p.expect("DirectWrite no arma texto"));
        self.armados.insert(linea.id, (p.clone(), cuadro));
        p
    }

    fn alto(&mut self, t: &Texto, i: usize) -> f32 {
        self.parrafo(t, i).alto
    }

    /// Los ids son por documento: al cambiar de pestaña no sirve lo armado.
    pub fn olvidar(&mut self) {
        self.armados.clear();
        self.ancho_max = 0.0;
    }

    /// Cuántas filas ocupa un renglón, calculado sin armarlo (para la barra de desplazamiento).
    fn filas_estimadas(&self, bytes: usize) -> f32 {
        match self.corte() {
            Some(w) => (bytes as f32 * self.ancho_letra / w).ceil().max(1.0),
            None => 1.0,
        }
    }

    /// Alto total aproximado y cuánto queda arriba de la vista.
    pub fn medidas(&self, t: &Texto, v: &Vista) -> (f32, f32) {
        let (mut total, mut antes) = (0.0, 0.0);
        for (i, l) in t.lineas().iter().enumerate() {
            if i == v.arriba {
                antes = total;
            }
            total += self.filas_estimadas(l.texto.len()) * self.alto_fila;
        }
        (total + ARRIBA, antes + v.dentro)
    }

    /// Lleva la vista a una posición de la barra.
    pub fn ir_a(&mut self, t: &Texto, v: &mut Vista, pos: f32) {
        let mut antes = 0.0;
        let n = t.lineas().len();
        for (i, l) in t.lineas().iter().enumerate() {
            let alto = self.filas_estimadas(l.texto.len()) * self.alto_fila;
            if antes + alto > pos || i + 1 == n {
                v.arriba = i;
                v.dentro = (pos - antes).max(0.0);
                let real = self.alto(t, i);
                v.dentro = v.dentro.min((real - 1.0).max(0.0));
                break;
            }
            antes += alto;
        }
        self.acotar(t, v);
    }

    /// Mueve la vista `dy` (positivo: hacia abajo) sin pasarse de las puntas.
    pub fn desplazar(&mut self, t: &Texto, v: &mut Vista, dy: f32) {
        v.dentro += dy;
        while v.dentro < 0.0 && v.arriba > 0 {
            v.arriba -= 1;
            v.dentro += self.alto(t, v.arriba);
        }
        while v.arriba + 1 < t.lineas().len() && v.dentro >= self.alto(t, v.arriba) {
            v.dentro -= self.alto(t, v.arriba);
            v.arriba += 1;
        }
        self.acotar(t, v);
    }

    /// Que no quede un hueco abajo habiendo texto arriba para llenarlo.
    fn acotar(&mut self, t: &Texto, v: &mut Vista) {
        let n = t.lineas().len();
        v.arriba = v.arriba.min(n - 1);
        let visible = self.zona().h;
        let (mut resto, mut i) = (-v.dentro, v.arriba);
        while i < n && resto < visible {
            resto += self.alto(t, i);
            i += 1;
        }
        if resto < visible {
            v.dentro -= visible - resto;
            while v.dentro < 0.0 && v.arriba > 0 {
                v.arriba -= 1;
                v.dentro += self.alto(t, v.arriba);
            }
        }
        v.dentro = v.dentro.max(0.0);
    }

    /// El cursor, medido desde la esquina de su renglón.
    fn del_cursor(&mut self, t: &Texto, v: &Vista) -> Rect {
        let col = a_u16(t.linea(v.cursor.linea), v.cursor.col);
        self.parrafo(t, v.cursor.linea).cursor(col, v.atras)
    }

    /// Desplaza lo justo para que se vea el cursor.
    pub fn mostrar_cursor(&mut self, t: &Texto, v: &mut Vista) {
        let c = self.del_cursor(t, v);
        let zona = self.zona();
        let linea = v.cursor.linea;
        if linea < v.arriba || (linea == v.arriba && c.y < v.dentro) {
            v.arriba = linea;
            v.dentro = c.y;
        } else {
            let (mut d, mut i) = (-v.dentro, v.arriba);
            while i < linea && d <= zona.h {
                d += self.alto(t, i);
                i += 1;
            }
            if d + c.y + c.h > zona.h {
                // Queda abajo del todo.
                let (mut resto, mut i) = (zona.h - c.y - c.h, linea);
                while resto > 0.0 && i > 0 {
                    i -= 1;
                    resto -= self.alto(t, i);
                }
                v.arriba = i;
                v.dentro = if i == linea { (c.y + c.h - zona.h).max(0.0) } else { (-resto).max(0.0) };
            }
        }
        if self.ajuste {
            v.izquierda = 0.0;
        } else if c.x < v.izquierda {
            v.izquierda = (c.x - 40.0).max(0.0);
        } else if c.x > v.izquierda + zona.w - 4.0 {
            v.izquierda = c.x - zona.w + 40.0;
        }
    }

    /// La posición del texto bajo un punto de la ventana.
    fn en(&mut self, t: &Texto, v: &Vista, x: f32, y: f32) -> (Pos, bool) {
        let zona = self.zona();
        let (mut i, mut arriba) = (v.arriba.min(t.lineas().len() - 1), zona.y - v.dentro);
        while y < arriba && i > 0 {
            i -= 1;
            arriba -= self.alto(t, i);
        }
        while i + 1 < t.lineas().len() && y >= arriba + self.alto(t, i) {
            arriba += self.alto(t, i);
            i += 1;
        }
        let (u, atras) = self.parrafo(t, i).en(x - zona.x + v.izquierda, y - arriba);
        (Pos { linea: i, col: de_u16(t.linea(i), u) }, atras)
    }

    /// Clic (o arrastre, con `extender`) sobre el texto.
    pub fn apuntar(&mut self, t: &Texto, v: &mut Vista, x: f32, y: f32, extender: bool) {
        let (p, atras) = self.en(t, v, x, y);
        v.ir(p, extender);
        v.atras = atras;
    }

    /// Sube o baja `filas` filas conservando la columna.
    pub fn vertical(&mut self, t: &Texto, v: &mut Vista, filas: i32, extender: bool) {
        let c = self.del_cursor(t, v);
        let x = v.x_deseada.unwrap_or(c.x);
        let (mut linea, mut y) = (v.cursor.linea, c.y + c.h / 2.0);
        let mut movido = false;
        for _ in 0..filas.unsigned_abs() {
            if filas > 0 {
                if y + c.h < self.alto(t, linea) {
                    y += c.h;
                } else if linea + 1 < t.lineas().len() {
                    (linea, y) = (linea + 1, c.h / 2.0);
                } else {
                    break;
                }
            } else if y - c.h > 0.0 {
                y -= c.h;
            } else if linea > 0 {
                linea -= 1;
                y = self.alto(t, linea) - c.h / 2.0;
            } else {
                break;
            }
            movido = true;
        }
        if movido {
            let (u, atras) = self.parrafo(t, linea).en(x, y);
            v.ir(Pos { linea, col: de_u16(t.linea(linea), u) }, extender);
            v.atras = atras;
        } else if !extender {
            v.ir(v.cursor, false);
        }
        v.x_deseada = Some(x);
    }

    /// Inicio y Fin van a las puntas de la fila que se ve, no del renglón entero.
    pub fn punta_de_fila(&mut self, t: &Texto, v: &mut Vista, al_final: bool, extender: bool) {
        let c = self.del_cursor(t, v);
        let linea = v.cursor.linea;
        let (u, atras) = self.parrafo(t, linea).en(if al_final { 1.0e7 } else { -1.0e7 }, c.y + c.h / 2.0);
        v.ir(Pos { linea, col: de_u16(t.linea(linea), u) }, extender);
        v.atras = al_final && atras;
    }

    pub fn filas_visibles(&self) -> i32 {
        ((self.zona().h / self.alto_fila.max(1.0)) as i32 - 1).max(1)
    }

    pub fn pintar(&mut self, l: &Lienzo, t: &Texto, v: &mut Vista, tinta: Color, sobre_acento: Color, acento: Color, cursor: bool) {
        self.cuadro += 1;
        self.acotar(t, v);
        let zona = self.zona();
        l.recortar(Rect::new(self.area.x, zona.y, self.area.w, self.area.abajo() - zona.y));
        let (a, b) = v.seleccion();
        let x0 = (zona.x - v.izquierda).round();
        let mut y = zona.y - v.dentro.round();
        let mut i = v.arriba;
        while i < t.lineas().len() && y < self.area.abajo() {
            let p = self.parrafo(t, i);
            self.ancho_max = self.ancho_max.max(p.ancho);
            let s = t.linea(i);
            let mut marcas = Vec::new();
            if a != b && (a.linea..=b.linea).contains(&i) {
                let desde = if a.linea == i { a_u16(s, a.col) } else { 0 };
                let hasta = a_u16(s, if b.linea == i { b.col } else { s.len() });
                marcas = p.rects(desde, hasta);
                // El salto de línea seleccionado se ve como un espacio.
                if b.linea > i {
                    let fin = p.cursor(a_u16(s, s.len()), false);
                    marcas.push(Rect::new(fin.x, fin.y, self.ancho_letra, fin.h));
                }
            }
            let marcas: Vec<Rect> = marcas.iter().map(|m| Rect::new(x0 + m.x, y + m.y, m.w, m.h)).collect();
            for m in &marcas {
                l.rellenar(*m, acento);
            }
            l.parrafo(&p, x0, y, tinta);
            for m in &marcas {
                l.recortar(*m);
                l.parrafo(&p, x0, y, sobre_acento);
                l.fin_recorte();
            }
            if cursor && i == v.cursor.linea {
                let c = p.cursor(a_u16(s, v.cursor.col), v.atras);
                l.rellenar(Rect::new((x0 + c.x).round(), y + c.y, 1.0, c.h), tinta);
            }
            y += p.alto;
            i += 1;
        }
        l.fin_recorte();
        // Lo que hace rato no se ve se suelta.
        if self.armados.len() > 1500 {
            let cuadro = self.cuadro;
            self.armados.retain(|_, e| e.1 + 1 >= cuadro);
        }
    }
}
