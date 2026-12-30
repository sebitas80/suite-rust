//! La lista de archivos: orden, grupos, selección y dibujo en cada tipo de vista.
use crate::datos::Forma;
use crate::iconos::Iconos;
use crate::lugar::{Entrada, es_imagen, es_video, extension, fecha_texto, natural, tamano_texto};
use kit::controles::Desplazamiento;
use kit::{Color, Estilo, Lienzo, Rect};
use std::collections::HashSet;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ver {
    MuyGrandes = 0,
    Grandes,
    Medianos,
    Pequenos,
    Lista,
    Detalles,
    Mosaicos,
    Contenido,
}

impl Ver {
    pub const TODAS: [(Ver, &str); 8] = [
        (Ver::MuyGrandes, "Iconos muy grandes"),
        (Ver::Grandes, "Iconos grandes"),
        (Ver::Medianos, "Iconos medianos"),
        (Ver::Pequenos, "Iconos pequeños"),
        (Ver::Lista, "Lista"),
        (Ver::Detalles, "Detalles"),
        (Ver::Mosaicos, "Iconos"),
        (Ver::Contenido, "Contenido"),
    ];

    pub fn de(n: u8) -> Ver {
        Ver::TODAS.iter().find(|v| v.0 as u8 == n).map_or(Ver::Detalles, |v| v.0)
    }
}

/// Columnas y criterios de orden y de grupo.
pub const COLUMNAS: [&str; 4] = ["Nombre", "Fecha de modificación", "Tipo", "Tamaño"];
pub const GRUPOS: [&str; 5] = ["(Ninguno)", "Nombre", "Fecha de modificación", "Tipo", "Tamaño"];

/// Carpetas primero (salvo que se ordene al revés) y luego por la columna elegida.
/// Al agrupar, los de cada grupo quedan seguidos.
pub fn ordenar(v: &mut [Entrada], orden: u8, ascendente: bool, grupo: u8, ahora: u64) {
    v.sort_by(|a, b| {
        let por_nombre = || natural(&a.nombre, &b.nombre);
        let r = b.carpeta.cmp(&a.carpeta).then_with(|| match orden {
            1 => a.modificado.cmp(&b.modificado).then_with(por_nombre),
            2 => natural(a.origen.as_deref().unwrap_or(&a.tipo), b.origen.as_deref().unwrap_or(&b.tipo)).then_with(por_nombre),
            3 => a.tamano.cmp(&b.tamano).then_with(por_nombre),
            _ => por_nombre(),
        });
        if ascendente { r } else { r.reverse() }
    });
    match grupo {
        1 => v.sort_by_key(|e| grupo_de(e, 1, ahora)),
        2 => v.sort_by_key(|e| std::cmp::Reverse(e.modificado)),
        3 => v.sort_by(|a, b| natural(&a.tipo, &b.tipo)),
        4 => v.sort_by_key(|e| e.tamano),
        _ => {}
    }
}

/// El encabezado bajo el que cae una entrada al agrupar.
pub fn grupo_de(e: &Entrada, grupo: u8, ahora: u64) -> String {
    const DIA: u64 = 864_000_000_000;
    match grupo {
        1 => {
            let c = e.nombre.chars().next().unwrap_or(' ').to_uppercase().next().unwrap_or(' ');
            match c {
                '0'..='9' => "0 - 9".into(),
                'A'..='H' => "A - H".into(),
                'I'..='P' => "I - P".into(),
                'Q'..='Z' => "Q - Z".into(),
                _ => "Otros".into(),
            }
        }
        2 => {
            let dias = (ahora / DIA).saturating_sub(e.modificado / DIA);
            match dias {
                0 => "Hoy",
                1 => "Ayer",
                2..=7 => "La semana pasada",
                8..=31 => "El mes pasado",
                32..=365 => "Este año",
                _ => "Hace mucho tiempo",
            }
            .into()
        }
        3 => e.tipo.clone(),
        4 => match e.tamano {
            None => "Sin especificar".into(),
            Some(n) if n == 0 => "Vacío (0 KB)".into(),
            Some(n) if n < 16 * 1024 => "Muy pequeño (0 - 16 KB)".into(),
            Some(n) if n < 1 << 20 => "Pequeño (16 KB - 1 MB)".into(),
            Some(n) if n < 128 << 20 => "Mediano (1 - 128 MB)".into(),
            Some(n) if n < 1 << 30 => "Grande (128 MB - 1 GB)".into(),
            _ => "Muy grande (> 1 GB)".into(),
        },
        _ => String::new(),
    }
}

/// Qué archivos hay marcados y desde dónde se extiende el rango.
#[derive(Default)]
pub struct Seleccion {
    pub marcados: HashSet<usize>,
    pub foco: Option<usize>,
    ancla: Option<usize>,
}

impl Seleccion {
    pub fn vaciar(&mut self) {
        self.marcados.clear();
        self.foco = None;
        self.ancla = None;
    }

    pub fn una(&mut self, i: usize) {
        self.marcados = HashSet::from([i]);
        self.foco = Some(i);
        self.ancla = Some(i);
    }

    /// Clic con las teclas Ctrl y Mayús como en el Explorador.
    pub fn pulsar(&mut self, i: usize, ctrl: bool, mayus: bool) {
        if mayus && let Some(a) = self.ancla {
            if !ctrl {
                self.marcados.clear();
            }
            self.marcados.extend(a.min(i)..=a.max(i));
            self.foco = Some(i);
        } else if ctrl {
            if !self.marcados.remove(&i) {
                self.marcados.insert(i);
            }
            self.foco = Some(i);
            self.ancla = Some(i);
        } else {
            self.una(i);
        }
    }

    /// Con las flechas: mueve el foco (Ctrl no toca la selección, Mayús la extiende).
    pub fn mover_a(&mut self, i: usize, ctrl: bool, mayus: bool) {
        if ctrl && !mayus {
            self.foco = Some(i);
        } else {
            self.pulsar(i, false, mayus);
        }
    }

    pub fn todo(&mut self, n: usize) {
        self.marcados = (0..n).collect();
    }

    pub fn invertir(&mut self, n: usize) {
        self.marcados = (0..n).filter(|i| !self.marcados.contains(i)).collect();
    }
}

enum Pieza {
    Titulo(String, usize),
    Elemento(usize),
}

/// Dónde va cada cosa (coordenadas del contenido, sin desplazamiento).
pub struct Disposicion {
    piezas: Vec<(Rect, Pieza)>,
    /// Posición de cada entrada en `piezas`.
    lugar: Vec<usize>,
    pub alto: f32,
    pub ancho: f32,
    pub columnas: usize,
    pub filas: usize,
}

/// Alto de la cabecera de columnas en la vista de detalles.
pub const CABECERA: f32 = 26.0;

fn celda(ver: Ver, ancho: f32) -> (f32, f32) {
    match ver {
        Ver::MuyGrandes => (272.0, 304.0),
        Ver::Grandes => (124.0, 148.0),
        Ver::Medianos => (80.0, 100.0),
        Ver::Pequenos => (220.0, 24.0),
        Ver::Lista => (240.0, 24.0),
        Ver::Detalles => (ancho, 28.0),
        Ver::Mosaicos => (268.0, 64.0),
        Ver::Contenido => (ancho, 52.0),
    }
}

/// Ancho que ocupan las columnas de detalles.
pub fn ancho_columnas(columnas: &[f32; 4]) -> f32 {
    columnas.iter().sum::<f32>() + 16.0
}

/// `zona` es el área del contenido; en la vista "Lista" las columnas llenan el alto.
pub fn disponer(v: &[Entrada], forma: Forma, zona: Rect, columnas: &[f32; 4], ahora: u64) -> Disposicion {
    let ver = forma.ver;
    let detalles = ver == Ver::Detalles;
    let (cw, ch) = celda(ver, if detalles { ancho_columnas(columnas).max(zona.w - 24.0) } else { zona.w - 24.0 });
    let por_fila = if matches!(ver, Ver::Detalles | Ver::Contenido) { 1 } else { (((zona.w - 24.0) / cw) as usize).max(1) };
    let filas_lista = (((zona.h - 20.0) / ch) as usize).max(1);
    let mut piezas = Vec::new();
    let mut lugar = vec![0; v.len()];
    let margen = if detalles { 0.0 } else { 12.0 };
    let mut y: f32 = if detalles { 5.0 } else { 8.0 };
    // Tramos seguidos con el mismo encabezado.
    let mut tramos: Vec<(String, std::ops::Range<usize>)> = Vec::new();
    for (i, e) in v.iter().enumerate() {
        let g = grupo_de(e, forma.grupo, ahora);
        match tramos.last_mut() {
            Some(t) if t.0 == g => t.1.end = i + 1,
            _ => tramos.push((g, i..i + 1)),
        }
    }
    let mut ancho: f32 = if detalles { ancho_columnas(columnas) } else { zona.w };
    let mut filas = 1;
    for (titulo, rango) in tramos {
        if forma.grupo != 0 {
            piezas.push((Rect::new(8.0, y, zona.w - 24.0, 30.0), Pieza::Titulo(titulo, rango.len())));
            y += 32.0;
        }
        let n = rango.len();
        if ver == Ver::Lista && forma.grupo == 0 {
            // Columnas de arriba abajo, con desplazamiento horizontal.
            for (k, i) in rango.enumerate() {
                lugar[i] = piezas.len();
                piezas.push((Rect::new(margen + (k / filas_lista) as f32 * cw, y + (k % filas_lista) as f32 * ch, cw - 4.0, ch), Pieza::Elemento(i)));
            }
            ancho = margen + n.div_ceil(filas_lista) as f32 * cw;
            filas = filas_lista;
            y += n.min(filas_lista) as f32 * ch;
        } else {
            for (k, i) in rango.enumerate() {
                lugar[i] = piezas.len();
                let r = match ver {
                    Ver::Detalles => Rect::new(12.0, y + k as f32 * ch, cw - 12.0, 24.0),
                    Ver::Contenido => Rect::new(margen, y + k as f32 * ch, cw, ch - 2.0),
                    _ => Rect::new(margen + (k % por_fila) as f32 * cw, y + (k / por_fila) as f32 * ch, cw - 4.0, ch - if ch > 30.0 { 4.0 } else { 0.0 }),
                };
                piezas.push((r, Pieza::Elemento(i)));
            }
            y += n.div_ceil(por_fila) as f32 * ch;
        }
    }
    Disposicion { piezas, lugar, alto: y + 8.0, ancho, columnas: por_fila, filas }
}

impl Disposicion {
    /// Rectángulo de una entrada, en coordenadas del contenido.
    pub fn rect(&self, i: usize) -> Option<Rect> {
        self.lugar.get(i).map(|&p| self.piezas[p].0)
    }

    pub fn en(&self, x: f32, y: f32) -> Option<usize> {
        self.piezas.iter().find_map(|(r, p)| match p {
            Pieza::Elemento(i) if r.contiene(x, y) => Some(*i),
            _ => None,
        })
    }

    /// Los que toca un rectángulo de selección con el ratón.
    pub fn dentro(&self, z: Rect) -> impl Iterator<Item = usize> + '_ {
        self.piezas.iter().filter_map(move |(r, p)| match p {
            Pieza::Elemento(i) if r.x < z.derecha() && r.derecha() > z.x && r.y < z.abajo() && r.abajo() > z.y => Some(*i),
            _ => None,
        })
    }
}

pub struct Colores {
    pub texto: Color,
    pub suave: Color,
    pub encima: Color,
    pub marcado: Color,
    pub marcado_encima: Color,
    pub borde: Color,
}

pub const CLARO: Colores = Colores {
    texto: Color::rgb(0x1B1B1B),
    suave: Color::rgb(0x6D6D6D),
    encima: Color::rgb(0xE5F3FF),
    marcado: Color::rgb(0xCCE8FF),
    marcado_encima: Color::rgb(0xCCE8FF),
    borde: Color::rgb(0x99D1FF),
};

/// Lo que cambia de un dibujo a otro.
pub struct Estado<'a> {
    pub zona: Rect,
    /// Desplazamiento horizontal y vertical.
    pub dx: f32,
    pub dy: f32,
    pub encima: Option<usize>,
    pub extensiones: bool,
    /// Entradas en el portapapeles para cortar (se ven atenuadas).
    pub cortadas: &'a HashSet<std::path::PathBuf>,
    /// Entrada cuyo nombre se está escribiendo (el cuadro lo dibuja quien llama).
    pub renombrando: Option<usize>,
    pub columnas: &'a [f32; 4],
    /// En los resultados de búsqueda se muestra dónde está cada cosa.
    pub rutas: bool,
}

/// Dibuja solo lo que se ve.
pub fn pintar(l: &Lienzo, v: &[Entrada], d: &Disposicion, s: &Seleccion, iconos: &mut Iconos, forma: Forma, st: &Estado) {
    let p = &CLARO;
    let (ox, oy) = (st.zona.x - st.dx, st.zona.y - st.dy);
    for (r, pieza) in &d.piezas {
        let r = Rect::new(r.x + ox, r.y + oy, r.w, r.h);
        if r.abajo() < st.zona.y || r.y > st.zona.abajo() || r.x > st.zona.derecha() || r.derecha() < st.zona.x {
            continue;
        }
        match pieza {
            Pieza::Titulo(t, n) => {
                let e = Estilo::new(14.0);
                let texto = format!("{t} ({n})");
                l.texto(&texto, r, e, Color::rgb(0x003399));
                let x = r.x + l.ancho_texto(&texto, e) + 10.0;
                l.rellenar(Rect::new(x, r.y + r.h / 2.0, (r.derecha() - x).max(0.0), 1.0), Color::rgb(0xE2E2E2));
            }
            Pieza::Elemento(i) => {
                let e = &v[*i];
                let marcado = s.marcados.contains(i);
                let sobre = st.encima == Some(*i);
                let fondo = match (marcado, sobre) {
                    (true, true) => Some(p.marcado_encima),
                    (true, false) => Some(p.marcado),
                    (false, true) => Some(p.encima),
                    _ => None,
                };
                if let Some(f) = fondo {
                    l.redondo(r, 3.0, f);
                }
                if marcado {
                    l.contorno(r, 3.0, p.borde);
                } else if s.foco == Some(*i) && s.marcados.len() > 1 {
                    l.contorno(r, 3.0, p.suave);
                }
                let opacidad = if e.oculto || st.cortadas.contains(&e.ruta) { 0.45 } else { 1.0 };
                elemento(l, e, r, forma.ver, iconos, st, st.renombrando != Some(*i), opacidad);
            }
        }
    }
}

/// Dónde se escribe el nombre al renombrar (dentro del rectángulo de la entrada).
pub fn caja_nombre(r: Rect, ver: Ver, columnas: &[f32; 4]) -> Rect {
    match ver {
        Ver::MuyGrandes => Rect::new(r.x + 4.0, r.y + 264.0, r.w - 8.0, 22.0),
        Ver::Grandes => Rect::new(r.x - 4.0, r.y + 102.0, r.w + 8.0, 22.0),
        Ver::Medianos => Rect::new(r.x - 8.0, r.y + 56.0, r.w + 16.0, 22.0),
        Ver::Pequenos | Ver::Lista => Rect::new(r.x + 24.0, r.y + 1.0, r.w - 26.0, 22.0),
        Ver::Detalles => Rect::new(r.x + 24.0, r.y + 1.0, (columnas[0] - 30.0).max(120.0), 22.0),
        Ver::Mosaicos => Rect::new(r.x + 60.0, r.y + 6.0, r.w - 66.0, 22.0),
        Ver::Contenido => Rect::new(r.x + 48.0, r.y + 4.0, r.w.min(500.0), 22.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn elemento(l: &Lienzo, e: &Entrada, r: Rect, ver: Ver, iconos: &mut Iconos, st: &Estado, con_nombre: bool, opacidad: f32) {
    let p = &CLARO;
    let nombre = if con_nombre { e.visible(st.extensiones) } else { "" };
    let normal = Estilo::new(12.0).tabla();
    let tamano = e.tamano.map(tamano_texto).unwrap_or_default();
    match ver {
        Ver::Detalles => {
            iconos.entrada(l, e, Rect::new(r.x + 6.0, r.y + 4.0, 16.0, 16.0), false, opacidad);
            let c = st.columnas;
            // La primera columna empieza en el borde del contenido.
            let x0 = r.x - 12.0;
            l.texto(nombre, Rect::new(r.x + 26.0, r.y, c[0] - 42.0, r.h), normal, p.texto);
            let fecha = fecha_texto(e.modificado);
            l.texto(&fecha, Rect::new(x0 + c[0] + 6.0, r.y, c[1] - 12.0, r.h), normal, p.suave);
            l.texto(e.origen.as_deref().unwrap_or(&e.tipo), Rect::new(x0 + c[0] + c[1] + 6.0, r.y, c[2] - 12.0, r.h), normal, p.suave);
            // En detalles el tamaño va en KB enteros, como el original.
            let kb = e.tamano.filter(|_| e.espacio.is_none()).map(tamano_texto).unwrap_or_default();
            l.texto(&kb, Rect::new(x0 + c[0] + c[1] + c[2] + 6.0, r.y, c[3] - 14.0, r.h), normal.der(), p.suave);
        }
        Ver::MuyGrandes | Ver::Grandes | Ver::Medianos => {
            let (lado, texto_y) = match ver {
                Ver::MuyGrandes => (256.0, 264.0),
                Ver::Grandes => (96.0, 102.0),
                _ => (48.0, 56.0),
            };
            iconos.entrada(l, e, Rect::new(r.x + (r.w - lado) / 2.0, r.y + 4.0, lado, lado), true, opacidad);
            let alto = (r.h - texto_y).max(16.0);
            l.texto(nombre, Rect::new(r.x + 2.0, r.y + texto_y, r.w - 4.0, alto.min(34.0)), normal.envuelto().centro(), p.texto);
        }
        Ver::Pequenos | Ver::Lista => {
            iconos.entrada(l, e, Rect::new(r.x + 4.0, r.y + 4.0, 16.0, 16.0), false, opacidad);
            l.texto(nombre, Rect::new(r.x + 26.0, r.y, r.w - 30.0, r.h), normal, p.texto);
        }
        Ver::Mosaicos => {
            iconos.entrada(l, e, Rect::new(r.x + 6.0, r.y + 6.0, 48.0, 48.0), true, opacidad);
            let x = r.x + 62.0;
            let w = r.w - 66.0;
            l.texto(nombre, Rect::new(x, r.y + 6.0, w, 18.0), normal, p.texto);
            l.texto(&e.tipo, Rect::new(x, r.y + 22.0, w, 18.0), normal, p.suave);
            l.texto(&tamano, Rect::new(x, r.y + 38.0, w, 18.0), normal, p.suave);
        }
        Ver::Contenido => {
            iconos.entrada(l, e, Rect::new(r.x + 8.0, r.y + 9.0, 32.0, 32.0), true, opacidad);
            l.texto(nombre, Rect::new(r.x + 48.0, r.y + 4.0, r.w * 0.5, 22.0), Estilo::new(14.0), p.texto);
            let debajo = if st.rutas { e.ruta.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() } else { e.tipo.clone() };
            l.texto(&debajo, Rect::new(r.x + 48.0, r.y + 26.0, r.w * 0.5, 20.0), normal, p.suave);
            let fecha = format!("Fecha de modificación: {}", fecha_texto(e.modificado));
            l.texto(&fecha, Rect::new(r.derecha() - 290.0, r.y + 4.0, 280.0, 22.0), normal.der(), p.suave);
            if !tamano.is_empty() {
                l.texto(&format!("Tamaño: {tamano}"), Rect::new(r.derecha() - 290.0, r.y + 26.0, 280.0, 20.0), normal.der(), p.suave);
            }
            l.rellenar(Rect::new(r.x, r.abajo() + 1.0, r.w, 1.0), Color::rgb(0xF0F0F0));
        }
    }
}

/// "12.345".
pub fn miles(n: u64) -> String {
    let t = n.to_string();
    let mut s = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(c);
    }
    s
}

/// Cabecera de la vista de detalles; devuelve el borde derecho de cada columna.
pub fn pintar_cabecera(l: &Lienzo, zona: Rect, dx: f32, columnas: &[f32; 4], forma: Forma, encima: Option<usize>, papelera: bool) -> [f32; 4] {
    let p = &CLARO;
    let mut bordes = [0.0; 4];
    let mut x = zona.x - dx;
    let titulos = if papelera { ["Nombre", "Fecha de eliminación", "Ubicación original", "Tamaño"] } else { COLUMNAS };
    for (i, titulo) in titulos.iter().enumerate() {
        let w = columnas[i];
        if encima == Some(i) {
            l.rellenar(Rect::new(x, zona.y, w, CABECERA - 1.0), Color::rgb(0xF2F2F2));
        }
        let e = Estilo::new(12.0).tabla();
        l.texto(titulo, Rect::new(x + if i == 0 { 30.0 } else { 7.0 }, zona.y + 1.0, w - if i == 0 { 34.0 } else { 12.0 }, CABECERA - 2.0), e, p.suave);
        if forma.orden as usize == i {
            l.icono(if forma.ascendente { '\u{E70E}' } else { '\u{E70D}' }, Rect::new(x + if i == 0 { 12.0 } else { 0.0 } + w / 2.0 - 6.0, zona.y - 3.0, 12.0, 10.0), 8.0, p.suave);
        }
        x += w;
        bordes[i] = x;
        l.rellenar(Rect::new(x - 1.0, zona.y, 1.0, CABECERA - 1.0), Color::rgb(0xE5E5E5));
    }
    bordes
}

/// Para qué sirve el archivo (qué botones extra muestra la barra).
pub fn todo_imagenes(v: &[Entrada], s: &Seleccion) -> bool {
    !s.marcados.is_empty() && s.marcados.iter().all(|&i| v.get(i).is_some_and(|e| !e.carpeta && es_imagen(&e.ruta)))
}

pub fn es_multimedia(p: &Path) -> bool {
    es_imagen(p) || es_video(p) || matches!(extension(p).as_str(), "mp3" | "wav" | "flac" | "m4a" | "wma" | "ogg" | "aac")
}

/// Desplaza para que la entrada quede a la vista.
pub fn mostrar(d: &Disposicion, i: usize, zona: Rect, barra: &mut Desplazamiento, horizontal: &mut f32) {
    if let Some(r) = d.rect(i) {
        barra.mostrar(r.y, r.h + 4.0);
        if r.x < *horizontal {
            *horizontal = r.x - 4.0;
        } else if r.derecha() > *horizontal + zona.w && r.w < zona.w {
            *horizontal = r.derecha() - zona.w + 8.0;
        }
        *horizontal = horizontal.clamp(0.0, (d.ancho - zona.w).max(0.0));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn e(nombre: &str, carpeta: bool, tamano: u64) -> Entrada {
        Entrada { nombre: nombre.into(), carpeta, tamano: (!carpeta).then_some(tamano), ..Default::default() }
    }

    #[test]
    fn las_carpetas_van_primero_y_se_invierten() {
        let mut v = vec![e("b10", false, 1), e("b2", false, 9), e("z", true, 0)];
        ordenar(&mut v, 0, true, 0, 0);
        assert_eq!(v.iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["z", "b2", "b10"]);
        ordenar(&mut v, 3, false, 0, 0);
        assert_eq!(v.iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["b2", "b10", "z"]);
    }

    #[test]
    fn seleccion_con_teclas() {
        let mut s = Seleccion::default();
        s.pulsar(2, false, false);
        s.pulsar(5, false, true);
        assert_eq!(s.marcados.len(), 4);
        s.pulsar(3, true, false);
        assert_eq!(s.marcados.len(), 3);
        s.invertir(6);
        assert_eq!(s.marcados, HashSet::from([0, 1, 3]));
    }

    #[test]
    fn rejilla_y_lista() {
        let v: Vec<Entrada> = (0..10).map(|i| e(&i.to_string(), false, 1)).collect();
        let forma = Forma { ver: Ver::Grandes, ..Default::default() };
        let d = disponer(&v, forma, Rect::new(0.0, 0.0, 400.0, 500.0), &[200.0; 4], 0);
        assert_eq!(d.columnas, 3);
        // Celdas de 124x148 desde (12, 8): la quinta es la del medio de la segunda fila.
        assert_eq!(d.en(140.0, 160.0), Some(4));
        let d = disponer(&v, Forma { ver: Ver::Lista, ..Default::default() }, Rect::new(0.0, 0.0, 400.0, 120.0), &[200.0; 4], 0);
        assert_eq!(d.filas, 4);
        assert!(d.rect(4).unwrap().x > d.rect(3).unwrap().x);
    }
}
