//! Pestaña "Procesos": tabla agrupada, como la del Administrador de tareas de Windows.
use crate::formato::Formato;
use crate::modelo::{Categoria, Entrada, Estado, Modelo, Tipo, Valores};
use crate::{Zona, Zonas};
use kit::{Color, Estilo, Imagen, Lienzo, Rect, tema};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const FILA: f32 = 28.0;
const GRUPO: f32 = 38.0;
const CABECERA: f32 = 48.0;
/// Posición de las líneas verticales, desde el borde de la tarjeta.
const CORTES: [f32; 6] = [235.0, 355.0, 428.0, 501.0, 574.0, 647.0];
const BARRA: f32 = 17.0;

const CALOR: [Color; 3] = [Color::rgb(0xD6F1FF), Color::rgb(0x9CDDFF), Color::rgb(0x6CC8FA)];
const ELEGIDA: Color = Color::rgb(0xE5F3FF);
const ELEGIDA_CALOR: Color = Color::rgb(0xCFEAF8);
const HOJA: Color = Color::rgb(0x107C10);
const PAUSA: Color = Color::rgb(0xC27400);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Columna {
    Nombre,
    Estado,
    Cpu,
    Memoria,
    Disco,
    Red,
}

pub const COLUMNAS: [Columna; 6] = [Columna::Nombre, Columna::Estado, Columna::Cpu, Columna::Memoria, Columna::Disco, Columna::Red];

/// Lo elegido: una fila de primer nivel o una de sus hijas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Eleccion {
    pub clave: u64,
    /// (pid, 0) para un proceso hijo; (0, n) para la ventana o el servicio n.
    pub hijo: Option<(u32, usize)>,
}

#[derive(Clone, Copy)]
enum Fila {
    Grupo(Categoria, usize),
    Entrada(usize),
    Hijo(usize, usize),
}

impl Fila {
    fn alto(self) -> f32 {
        if matches!(self, Fila::Grupo(..)) { GRUPO } else { FILA }
    }
}

pub struct Tabla {
    pub abiertas: HashSet<u64>,
    pub eleccion: Option<Eleccion>,
    orden: (Columna, bool),
    pub desplazamiento: f32,
    filas: Vec<Fila>,
    /// Alto total y alto visible, de la última vez que se pintó.
    total: f32,
    visible: f32,
    origen: f32,
    mostrar_elegida: bool,
}

impl Default for Tabla {
    fn default() -> Self {
        Tabla {
            abiertas: HashSet::new(),
            eleccion: None,
            orden: (Columna::Nombre, true),
            desplazamiento: 0.0,
            filas: Vec::new(),
            total: 0.0,
            visible: 0.0,
            origen: 0.0,
            mostrar_elegida: false,
        }
    }
}

pub struct Recursos<'a> {
    pub modelo: &'a Modelo,
    pub formato: &'a Formato,
    pub imagenes: &'a mut HashMap<Rc<str>, Option<Imagen>>,
    pub busqueda: &'a str,
    pub sobre: Option<Zona>,
}

fn comparar_nombres(a: &str, b: &str) -> Ordering {
    a.chars().flat_map(char::to_lowercase).cmp(b.chars().flat_map(char::to_lowercase))
}

fn coincide(e: &Entrada, q: &str) -> bool {
    let tiene = |s: &str| s.to_lowercase().contains(q);
    tiene(&e.nombre) || tiene(&e.editor) || tiene(&e.exe) || e.pids.iter().any(|p| p.to_string().contains(q)) || e.hijos.iter().any(|h| tiene(&h.nombre))
}

impl Tabla {
    pub fn ordenar_por(&mut self, c: Columna) {
        self.orden = if self.orden.0 == c {
            (c, !self.orden.1)
        } else {
            // Los nombres empiezan de la A; los consumos, de mayor a menor.
            (c, matches!(c, Columna::Nombre | Columna::Estado))
        };
    }

    fn comparar(&self, a: (&str, Valores, Estado), b: (&str, Valores, Estado)) -> Ordering {
        let (col, asc) = self.orden;
        let o = match col {
            Columna::Nombre => comparar_nombres(a.0, b.0),
            Columna::Estado => (a.2 as u8).cmp(&(b.2 as u8)),
            Columna::Cpu => a.1.cpu.total_cmp(&b.1.cpu),
            Columna::Memoria => a.1.memoria.cmp(&b.1.memoria),
            Columna::Disco => a.1.disco.total_cmp(&b.1.disco),
            Columna::Red => a.1.red.total_cmp(&b.1.red),
        };
        let o = if asc { o } else { o.reverse() };
        o.then_with(|| comparar_nombres(a.0, b.0))
    }

    fn armar(&mut self, m: &Modelo, busqueda: &str) {
        self.filas.clear();
        let q = busqueda.trim().to_lowercase();
        for cat in [Categoria::Aplicacion, Categoria::SegundoPlano, Categoria::Windows] {
            let mut indices: Vec<usize> = m
                .entradas
                .iter()
                .enumerate()
                .filter(|(_, e)| e.categoria == cat && (q.is_empty() || coincide(e, &q)))
                .map(|(i, _)| i)
                .collect();
            if indices.is_empty() {
                continue;
            }
            indices.sort_by(|&a, &b| {
                let (a, b) = (&m.entradas[a], &m.entradas[b]);
                self.comparar((&a.nombre, a.valores, a.estado), (&b.nombre, b.valores, b.estado)).then(a.pid.cmp(&b.pid))
            });
            self.filas.push(Fila::Grupo(cat, indices.len()));
            for i in indices {
                self.filas.push(Fila::Entrada(i));
                let e = &m.entradas[i];
                if self.abiertas.contains(&e.clave) {
                    let mut hijos: Vec<usize> = (0..e.hijos.len()).collect();
                    hijos.sort_by(|&a, &b| {
                        let (a, b) = (&e.hijos[a], &e.hijos[b]);
                        self.comparar((&a.nombre, a.valores, a.estado), (&b.nombre, b.valores, b.estado))
                    });
                    self.filas.extend(hijos.into_iter().map(|h| Fila::Hijo(i, h)));
                }
            }
        }
    }

    fn eleccion_de(&self, f: Fila, m: &Modelo) -> Option<Eleccion> {
        match f {
            Fila::Grupo(..) => None,
            Fila::Entrada(i) => Some(Eleccion { clave: m.entradas.get(i)?.clave, hijo: None }),
            Fila::Hijo(i, j) => {
                let e = m.entradas.get(i)?;
                let h = e.hijos.get(j)?;
                Some(Eleccion { clave: e.clave, hijo: Some(if h.tipo == Tipo::Proceso { (h.pid, 0) } else { (0, j + 1) }) })
            }
        }
    }

    /// Fila n de la última pintada.
    pub fn en_fila(&self, n: usize, m: &Modelo) -> Option<Eleccion> {
        self.eleccion_de(*self.filas.get(n)?, m)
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
        let pista = self.visible - 2.0 * BARRA;
        let pulgar = (pista * self.visible / self.total.max(1.0)).max(30.0);
        if pista > pulgar {
            self.desplazar(dy * (self.total - self.visible) / (pista - pulgar));
        }
    }

    /// Flechas: elige la fila anterior o siguiente.
    pub fn mover(&mut self, paso: isize, m: &Modelo) {
        let elegibles: Vec<Eleccion> = self.filas.iter().filter_map(|&f| self.eleccion_de(f, m)).collect();
        if elegibles.is_empty() {
            return;
        }
        let ultimo = elegibles.len() as isize - 1;
        let actual = self.eleccion.and_then(|e| elegibles.iter().position(|&x| x == e));
        let n = actual.map_or(0, |a| (a as isize).saturating_add(paso).clamp(0, ultimo));
        self.eleccion = Some(elegibles[n as usize]);
        self.mostrar_elegida = true;
    }

    pub fn pintar(&mut self, l: &Lienzo, area: Rect, r: &mut Recursos, zonas: &mut Zonas) {
        self.armar(r.modelo, r.busqueda);
        let x0 = area.x;
        let cuerpo = Rect::new(x0 + 1.0, area.y + CABECERA + 1.0, area.w - 1.0, area.h - CABECERA - 1.0);
        self.visible = cuerpo.h.max(0.0);
        self.origen = cuerpo.y;
        self.total = self.filas.iter().map(|f| f.alto()).sum();
        if self.mostrar_elegida {
            self.mostrar_elegida = false;
            let mut y = 0.0;
            for &f in &self.filas {
                if self.eleccion.is_some() && self.eleccion_de(f, r.modelo) == self.eleccion {
                    self.desplazamiento = self.desplazamiento.min(y).max(y + f.alto() - self.visible);
                }
                y += f.alto();
            }
        }
        self.desplazar(0.0);

        self.pintar_cabecera(l, area, r, zonas);

        l.recortar(cuerpo);
        let mut y = cuerpo.y - self.desplazamiento;
        for (n, &fila) in self.filas.iter().enumerate() {
            let alto = fila.alto();
            if y + alto > cuerpo.y && y < cuerpo.abajo() {
                let caja = Rect::new(x0 + 1.0, y, CORTES[5], alto);
                match fila {
                    Fila::Grupo(cat, cuantos) => {
                        let nombre = match cat {
                            Categoria::Aplicacion => "Aplicaciones",
                            Categoria::SegundoPlano => "Procesos en segundo plano",
                            Categoria::Windows => "Procesos de Windows",
                        };
                        l.texto(&format!("{nombre} ({cuantos})"), Rect::new(x0 + 18.0, y, CORTES[0] - 15.0, alto), Estilo::new(16.0), tema::TINTA);
                    }
                    _ => {
                        let visible = Rect::new(caja.x, y.max(cuerpo.y), caja.w, (y + alto).min(cuerpo.abajo()) - y.max(cuerpo.y));
                        zonas.push((visible, Zona::Fila(n)));
                        self.pintar_fila(l, caja, fila, n, r, zonas, cuerpo);
                    }
                }
            }
            y += alto;
        }
        for c in CORTES {
            l.rellenar(Rect::new(x0 + c, cuerpo.y, 1.0, cuerpo.h), tema::DIVISOR);
        }
        l.fin_recorte();
        self.pintar_barra(l, area, cuerpo, r.sobre, zonas);
    }

    fn pintar_cabecera(&self, l: &Lienzo, area: Rect, r: &Recursos, zonas: &mut Zonas) {
        let (x0, y0) = (area.x, area.y);
        let t = &r.modelo.totales;
        for (i, col) in COLUMNAS.iter().enumerate() {
            let izq = if i == 0 { x0 + 1.0 } else { x0 + CORTES[i - 1] + 1.0 };
            let der = x0 + CORTES[i];
            let caja = Rect::new(izq, y0, der - izq, CABECERA);
            zonas.push((caja, Zona::Columna(i)));
            if r.sobre == Some(Zona::Columna(i)) {
                l.rellenar(caja, tema::EMERGENTE);
            }
            let (etiqueta, total) = match col {
                Columna::Nombre => ("Nombre", None),
                Columna::Estado => ("Estado", None),
                Columna::Cpu => ("CPU", Some(t.cpu)),
                Columna::Memoria => ("Memoria", Some(t.memoria)),
                Columna::Disco => ("Disco", Some(t.disco)),
                Columna::Red => ("Red", Some(t.red)),
            };
            let pie = Rect::new(izq + if i == 0 { 16.0 } else { 6.0 }, y0 + 27.0, caja.w - if i == 0 { 22.0 } else { 12.0 }, 18.0);
            // La cabecera usa la Segoe UI clásica, sin ClearType.
            let e = Estilo::new(12.0).clasica();
            match total {
                Some(v) => {
                    let grande = Rect::new(pie.x, y0 + 5.0, pie.w, 22.0);
                    l.texto(&format!("{v:.0}%"), grande, Estilo::new(16.0).der(), tema::TINTA);
                    l.texto(etiqueta, pie, e.der(), tema::TINTA_SUAVE);
                }
                None => l.texto(etiqueta, pie, e, tema::TINTA_SUAVE),
            }
            if self.orden.0 == *col {
                let flecha = if self.orden.1 { '\u{E70E}' } else { '\u{E70D}' };
                l.icono(flecha, Rect::new(izq, y0 + 3.0, caja.w - 6.0, 12.0), 9.0, tema::TINTA_SUAVE);
            }
        }
        for c in CORTES {
            l.rellenar(Rect::new(x0 + c, y0, 1.0, CABECERA), tema::DIVISOR);
        }
        l.rellenar(Rect::new(x0 + 1.0, y0 + CABECERA, area.w, 1.0), tema::DIVISOR);
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_fila(&self, l: &Lienzo, caja: Rect, fila: Fila, n: usize, r: &mut Recursos, zonas: &mut Zonas, cuerpo: Rect) {
        let (x0, y) = (caja.x - 1.0, caja.y);
        let m = r.modelo;
        let (nombre, icono, valores, estado, sangria, abierta, expandible, hay_valores) = match fila {
            Fila::Entrada(i) => {
                let e = &m.entradas[i];
                (&e.nombre, &e.icono, e.valores, e.estado, 0.0, self.abiertas.contains(&e.clave), !e.hijos.is_empty(), true)
            }
            Fila::Hijo(i, j) => {
                let h = &m.entradas[i].hijos[j];
                (&h.nombre, &h.icono, h.valores, h.estado, 24.0, false, false, h.tipo == Tipo::Proceso)
            }
            Fila::Grupo(..) => return,
        };
        let elegida = self.eleccion.is_some() && self.eleccion_de(fila, m) == self.eleccion;
        let sobre = matches!(r.sobre, Some(Zona::Fila(f) | Zona::Flecha(f)) if f == n);
        if elegida {
            l.rellenar(caja, ELEGIDA);
        } else if sobre {
            l.rellenar(caja, tema::RESALTE);
        }

        // Celdas de consumo con su mapa de calor.
        let total = m.totales.memoria_total.max(1) as f64;
        let memoria = valores.memoria as f64 / total;
        let celdas = [
            (hay_valores.then(|| r.formato.porcentaje(valores.cpu)), nivel(valores.cpu as f64, 10.0, 50.0)),
            (hay_valores.then(|| r.formato.memoria(valores.memoria)), nivel(memoria, 0.01, 0.25)),
            (hay_valores.then(|| r.formato.disco(valores.disco)), nivel(valores.disco as f64, 1.0, 20.0)),
            // Sin permisos de administrador no se puede medir el tráfico de cada proceso.
            (hay_valores.then(|| if m.hay_red() { r.formato.red(valores.red) } else { "—".to_string() }), nivel(valores.red as f64, 0.05, 10.0)),
        ];
        let letra = Estilo::new(12.0).tabla();
        let tinta = if estado == Estado::Eficiencia && sangria > 0.0 { tema::TINTA_SUAVE } else { tema::TINTA_TABLA };
        for (i, (texto, calor)) in celdas.into_iter().enumerate() {
            let izq = x0 + CORTES[i + 1] + 1.0;
            let ancho = CORTES[i + 2] - CORTES[i + 1] - 1.0;
            let fondo = if elegida && calor == 0 { ELEGIDA_CALOR } else { CALOR[calor] };
            l.rellenar(Rect::new(izq, y, ancho, caja.h), fondo);
            if let Some(t) = texto {
                l.texto(&t, Rect::new(izq, y, ancho - 6.0, caja.h), letra.der(), tinta);
            }
        }

        if expandible {
            let zona = Rect::new(x0 + 12.0, y, 24.0, caja.h);
            if cuerpo.contiene(zona.x, y + caja.h / 2.0) {
                zonas.push((zona, Zona::Flecha(n)));
            }
            let c = if r.sobre == Some(Zona::Flecha(n)) { tema::TINTA } else { tema::TINTA_SUAVE };
            l.icono(if abierta { '\u{E70D}' } else { '\u{E76C}' }, zona, 9.0, c);
        }
        let imagen = r
            .imagenes
            .entry(icono.clone())
            .or_insert_with(|| m.iconos.get(icono).and_then(Option::as_ref).and_then(|p| l.crear_imagen(p.lado, p.lado, &p.datos)));
        if let Some(img) = imagen {
            l.imagen(img, Rect::new(x0 + 38.0 + sangria, y + 6.0, 16.0, 16.0), 1.0);
        }
        l.texto(nombre, Rect::new(x0 + 60.0 + sangria, y, CORTES[0] - 66.0 - sangria, caja.h), letra, tinta);

        let (cx, cy) = (x0 + 337.0, y + caja.h / 2.0);
        match estado {
            Estado::Eficiencia => {
                if sangria > 0.0 {
                    l.texto("Modo de eficiencia", Rect::new(x0 + CORTES[0] + 7.0, y, 76.0, caja.h), Estilo::new(12.0), tema::TINTA_SUAVE);
                }
                l.icono('\u{EC0A}', Rect::new(cx - 10.0, y, 20.0, caja.h), 16.0, HOJA);
            }
            Estado::Suspendido => {
                l.circulo(cx, cy, 7.0, PAUSA, Some(1.2));
                l.rellenar(Rect::new(cx - 2.5, cy - 3.0, 1.5, 6.0), PAUSA);
                l.rellenar(Rect::new(cx + 1.0, cy - 3.0, 1.5, 6.0), PAUSA);
            }
            Estado::Normal => {}
        }
    }

    fn pintar_barra(&self, l: &Lienzo, area: Rect, cuerpo: Rect, sobre: Option<Zona>, zonas: &mut Zonas) {
        if self.total <= self.visible {
            return;
        }
        // Como la de Windows: deja libre el hueco de las flechas arriba y abajo.
        let pista = Rect::new(area.derecha() - BARRA, cuerpo.y + BARRA, BARRA, cuerpo.h - 2.0 * BARRA);
        let alto = (pista.h * self.visible / self.total).max(30.0);
        let y = pista.y + (pista.h - alto) * self.desplazamiento / (self.total - self.visible);
        zonas.push((pista, Zona::Pista));
        let pulgar = Rect::new(pista.x, y, BARRA, alto);
        zonas.push((pulgar, Zona::Pulgar));
        let activa = matches!(sobre, Some(Zona::Pista | Zona::Pulgar));
        let gris = Color::rgb(0x8A8A8A);
        if activa {
            l.redondo(Rect::new(pista.x + 2.0, pista.y, BARRA - 4.0, pista.h), 6.0, tema::EMERGENTE);
            l.redondo(Rect::new(pista.x + 5.0, y, 6.0, alto), 3.0, gris);
        } else {
            l.redondo(Rect::new(pista.x + 7.0, y, 2.0, alto), 1.0, gris);
        }
    }

    /// Borde superior de la fila n, para abrir el menú desde el teclado.
    pub fn y_de(&self, e: Eleccion, m: &Modelo) -> Option<f32> {
        let mut y = self.origen - self.desplazamiento;
        for &f in &self.filas {
            if self.eleccion_de(f, m) == Some(e) {
                return Some(y);
            }
            y += f.alto();
        }
        None
    }
}

fn nivel(v: f64, medio: f64, alto: f64) -> usize {
    if v >= alto {
        2
    } else if v >= medio {
        1
    } else {
        0
    }
}
