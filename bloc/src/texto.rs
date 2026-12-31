//! El contenido: renglones con su propio salto de línea (se respetan aunque estén mezclados),
//! deshacer y búsqueda. Las posiciones son (renglón, byte dentro del renglón).

use std::sync::atomic::{AtomicU64, Ordering};

/// Uno para todos los documentos: así lo dibujado de uno nunca se confunde con lo de otro.
fn nuevo_id() -> u64 {
    static ID: AtomicU64 = AtomicU64::new(0);
    ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Salto {
    #[default]
    CrLf,
    Lf,
    Cr,
    /// El último renglón no lleva salto.
    Nada,
}

impl Salto {
    pub fn texto(self) -> &'static str {
        match self {
            Salto::CrLf => "\r\n",
            Salto::Lf => "\n",
            Salto::Cr => "\r",
            Salto::Nada => "",
        }
    }
    pub fn nombre(self) -> &'static str {
        match self {
            Salto::Lf => "Unix (LF)",
            Salto::Cr => "Macintosh (CR)",
            _ => "Windows (CRLF)",
        }
    }
}

pub struct Linea {
    pub texto: String,
    pub salto: Salto,
    /// Cambia cada vez que cambia el texto: sirve para no rearmar lo que ya está dibujado.
    pub id: u64,
}

/// Un pedazo de texto partido en renglones; el último va sin salto.
pub type Trozo = Vec<(String, Salto)>;

pub fn partir(s: &str) -> Trozo {
    let mut t = Vec::new();
    let mut resto = s;
    while let Some(i) = resto.find(['\r', '\n']) {
        let salto = if resto[i..].starts_with("\r\n") {
            Salto::CrLf
        } else if resto[i..].starts_with('\n') {
            Salto::Lf
        } else {
            Salto::Cr
        };
        t.push((resto[..i].to_string(), salto));
        resto = &resto[i + salto.texto().len()..];
    }
    t.push((resto.to_string(), Salto::Nada));
    t
}

pub fn unir(t: &Trozo) -> String {
    t.iter().flat_map(|(s, fin)| [s.as_str(), fin.texto()]).collect()
}

/// Todos los saltos pasan a ser `salto` (lo pegado toma el del documento).
pub fn con_salto(mut t: Trozo, salto: Salto) -> Trozo {
    for (_, s) in t.iter_mut().filter(|p| p.1 != Salto::Nada) {
        *s = salto;
    }
    t
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Pos {
    pub linea: usize,
    pub col: usize,
}

fn fin_de(inicio: Pos, t: &Trozo) -> Pos {
    match t.len() {
        1 => Pos { linea: inicio.linea, col: inicio.col + t[0].0.len() },
        n => Pos { linea: inicio.linea + n - 1, col: t[n - 1].0.len() },
    }
}

fn letras_de(t: &Trozo) -> usize {
    t.iter().map(|(s, fin)| s.chars().count() + usize::from(*fin != Salto::Nada)).sum()
}

/// Qué clase de cambio es, para juntar en uno solo lo que se escribe o se borra seguido.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Escribir,
    Borrar,
    Otro,
}

struct Cambio {
    inicio: Pos,
    quitado: Trozo,
    puesto: Trozo,
    /// Selección que había antes (ancla, cursor).
    antes: (Pos, Pos),
    tipo: Tipo,
}

pub struct Texto {
    lineas: Vec<Linea>,
    /// El de los renglones nuevos: el primero que tenía el archivo.
    pub salto: Salto,
    letras: usize,
    hechos: Vec<Cambio>,
    deshechos: Vec<Cambio>,
    /// Cuántos cambios había al guardar; `None` si ya no se puede volver a lo guardado.
    guardado: Option<usize>,
    cortado: bool,
    /// Sube con cada cambio.
    pub version: u64,
}

fn combinante(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36F | 0x1AB0..=0x1AFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0x200D | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F)
}

fn clase(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || c == '_' {
        1
    } else {
        2
    }
}

/// Cuántos bytes de `resto` ocupa `aguja` si empieza ahí.
fn coincide(resto: &str, aguja: &[char], mayusculas: bool) -> Option<usize> {
    let mut letras = resto.chars();
    let mut n = 0;
    for &a in aguja {
        let c = letras.next()?;
        if c != a && (mayusculas || !c.to_lowercase().eq(a.to_lowercase())) {
            return None;
        }
        n += c.len_utf8();
    }
    Some(n)
}

/// Apariciones (sin pisarse) en un renglón.
fn en_renglon(s: &str, aguja: &[char], mayusculas: bool) -> Vec<(usize, usize)> {
    let mut salida = Vec::new();
    let mut libre = 0;
    for (i, _) in s.char_indices() {
        if i >= libre
            && let Some(n) = coincide(&s[i..], aguja, mayusculas)
        {
            salida.push((i, i + n));
            libre = i + n;
        }
    }
    salida
}

impl Texto {
    pub fn de(s: &str) -> Texto {
        let t = partir(s);
        let salto = t.first().map_or(Salto::CrLf, |p| if p.1 == Salto::Nada { Salto::CrLf } else { p.1 });
        let letras = letras_de(&t);
        let lineas: Vec<Linea> = t.into_iter().map(|(texto, salto)| Linea { texto, salto, id: nuevo_id() }).collect();
        Texto { lineas, salto, letras, hechos: Vec::new(), deshechos: Vec::new(), guardado: Some(0), cortado: false, version: 0 }
    }

    pub fn lineas(&self) -> &[Linea] {
        &self.lineas
    }
    pub fn linea(&self, i: usize) -> &str {
        &self.lineas[i].texto
    }
    pub fn fin(&self) -> Pos {
        let i = self.lineas.len() - 1;
        Pos { linea: i, col: self.lineas[i].texto.len() }
    }
    /// Caracteres del documento; cada salto cuenta uno.
    pub fn letras(&self) -> usize {
        self.letras
    }
    pub fn todo(&self) -> String {
        self.lineas.iter().flat_map(|l| [l.texto.as_str(), l.salto.texto()]).collect()
    }

    /// La posición válida más cercana (dentro del texto y al principio de una letra).
    pub fn valida(&self, p: Pos) -> Pos {
        let linea = p.linea.min(self.lineas.len() - 1);
        let s = &self.lineas[linea].texto;
        let mut col = p.col.min(s.len());
        while !s.is_char_boundary(col) {
            col -= 1;
        }
        Pos { linea, col }
    }

    pub fn trozo(&self, a: Pos, b: Pos) -> Trozo {
        if a.linea == b.linea {
            return vec![(self.lineas[a.linea].texto[a.col..b.col].to_string(), Salto::Nada)];
        }
        let mut t = vec![(self.lineas[a.linea].texto[a.col..].to_string(), self.lineas[a.linea].salto)];
        t.extend(self.lineas[a.linea + 1..b.linea].iter().map(|l| (l.texto.clone(), l.salto)));
        t.push((self.lineas[b.linea].texto[..b.col].to_string(), Salto::Nada));
        t
    }

    pub fn rango(&self, a: Pos, b: Pos) -> String {
        unir(&self.trozo(a, b))
    }

    /// Caracteres entre dos posiciones, contados sin copiar nada.
    pub fn letras_entre(&self, a: Pos, b: Pos) -> usize {
        if a.linea == b.linea {
            return self.lineas[a.linea].texto[a.col..b.col].chars().count();
        }
        let medio: usize = self.lineas[a.linea + 1..b.linea].iter().map(|l| l.texto.chars().count() + 1).sum();
        self.lineas[a.linea].texto[a.col..].chars().count() + 1 + medio + self.lineas[b.linea].texto[..b.col].chars().count()
    }

    fn sacar(&mut self, a: Pos, b: Pos) -> Trozo {
        let t = self.trozo(a, b);
        self.letras -= letras_de(&t);
        let id = nuevo_id();
        if a.linea == b.linea {
            self.lineas[a.linea].texto.replace_range(a.col..b.col, "");
        } else {
            let cola = self.lineas[b.linea].texto.split_off(b.col);
            let salto = self.lineas[b.linea].salto;
            let l = &mut self.lineas[a.linea];
            l.texto.truncate(a.col);
            l.texto.push_str(&cola);
            l.salto = salto;
            self.lineas.drain(a.linea + 1..=b.linea);
        }
        self.lineas[a.linea].id = id;
        self.version += 1;
        t
    }

    fn meter(&mut self, a: Pos, t: &Trozo) {
        self.letras += letras_de(t);
        self.version += 1;
        let id = nuevo_id();
        self.lineas[a.linea].id = id;
        if t.len() == 1 {
            self.lineas[a.linea].texto.insert_str(a.col, &t[0].0);
            return;
        }
        let l = &mut self.lineas[a.linea];
        let cola = l.texto.split_off(a.col);
        let salto = l.salto;
        l.texto.push_str(&t[0].0);
        l.salto = t[0].1;
        let mut nuevas = Vec::with_capacity(t.len() - 1);
        for (texto, fin) in &t[1..] {
            nuevas.push(Linea { texto: texto.clone(), salto: *fin, id: nuevo_id() });
        }
        if let Some(ultima) = nuevas.last_mut() {
            ultima.texto.push_str(&cola);
            ultima.salto = salto;
        }
        self.lineas.splice(a.linea + 1..a.linea + 1, nuevas);
    }

    /// Cambia lo que hay entre `a` y `b` por `nuevo`. `antes` es la selección que había (para deshacer).
    /// Devuelve dónde termina lo puesto.
    pub fn reemplazar(&mut self, a: Pos, b: Pos, nuevo: Trozo, tipo: Tipo, antes: (Pos, Pos)) -> Pos {
        let fin = fin_de(a, &nuevo);
        if a == b && nuevo.len() == 1 && nuevo[0].0.is_empty() {
            return fin;
        }
        if self.guardado.is_some_and(|g| g > self.hechos.len()) {
            self.guardado = None;
        }
        self.deshechos.clear();
        let quitado = self.sacar(a, b);
        self.meter(a, &nuevo);
        let cortado = std::mem::take(&mut self.cortado);
        if !cortado
            && tipo != Tipo::Otro
            && let Some(u) = self.hechos.last_mut()
            && u.tipo == tipo
            && u.puesto.len() == 1
            && u.quitado.len() == 1
            && nuevo.len() == 1
            && quitado.len() == 1
        {
            let (previo, escrito) = (&u.puesto[0].0, &nuevo[0].0);
            // Cada palabra se deshace por separado.
            let otra_palabra = escrito.starts_with(' ') && !previo.ends_with(' ');
            if tipo == Tipo::Escribir && quitado[0].0.is_empty() && a == fin_de(u.inicio, &u.puesto) && !otra_palabra {
                u.puesto[0].0.push_str(escrito);
                return fin;
            }
            if tipo == Tipo::Borrar && escrito.is_empty() && previo.is_empty() {
                if b == u.inicio {
                    u.quitado[0].0.insert_str(0, &quitado[0].0);
                    u.inicio = a;
                    return fin;
                }
                if a == u.inicio {
                    u.quitado[0].0.push_str(&quitado[0].0);
                    return fin;
                }
            }
        }
        self.hechos.push(Cambio { inicio: a, quitado, puesto: nuevo, antes, tipo });
        fin
    }

    /// Deshace el último cambio y devuelve la selección a restaurar.
    pub fn deshacer(&mut self) -> Option<(Pos, Pos)> {
        let c = self.hechos.pop()?;
        self.sacar(c.inicio, fin_de(c.inicio, &c.puesto));
        self.meter(c.inicio, &c.quitado);
        let antes = c.antes;
        self.deshechos.push(c);
        self.cortado = true;
        Some(antes)
    }

    pub fn rehacer(&mut self) -> Option<Pos> {
        let c = self.deshechos.pop()?;
        self.sacar(c.inicio, fin_de(c.inicio, &c.quitado));
        self.meter(c.inicio, &c.puesto);
        let fin = fin_de(c.inicio, &c.puesto);
        self.hechos.push(c);
        self.cortado = true;
        Some(fin)
    }

    pub fn puede_deshacer(&self) -> bool {
        !self.hechos.is_empty()
    }
    pub fn puede_rehacer(&self) -> bool {
        !self.deshechos.is_empty()
    }
    pub fn modificado(&self) -> bool {
        self.guardado != Some(self.hechos.len())
    }
    pub fn marcar_guardado(&mut self) {
        self.guardado = Some(self.hechos.len());
        self.cortado = true;
    }
    /// Recuperado de la sesión con cambios sin guardar.
    pub fn marcar_modificado(&mut self) {
        self.guardado = None;
    }
    /// Lo próximo que se escriba se deshace aparte (se movió el cursor).
    pub fn cortar_union(&mut self) {
        self.cortado = true;
    }

    pub fn anterior(&self, p: Pos) -> Pos {
        if p.col == 0 {
            return match p.linea {
                0 => p,
                n => Pos { linea: n - 1, col: self.lineas[n - 1].texto.len() },
            };
        }
        let s = &self.lineas[p.linea].texto;
        let mut letras = s[..p.col].char_indices().rev().peekable();
        let mut col = 0;
        while let Some((i, c)) = letras.next() {
            col = i;
            let unida = letras.peek().is_some_and(|&(_, a)| a == '\u{200D}');
            if !combinante(c) && !unida {
                break;
            }
        }
        Pos { linea: p.linea, col }
    }

    pub fn siguiente(&self, p: Pos) -> Pos {
        let s = &self.lineas[p.linea].texto;
        if p.col >= s.len() {
            return if p.linea + 1 < self.lineas.len() { Pos { linea: p.linea + 1, col: 0 } } else { p };
        }
        let mut letras = s[p.col..].chars();
        let mut col = p.col + letras.next().map_or(0, char::len_utf8);
        let mut unir = false;
        for c in letras {
            if !combinante(c) && !unir {
                break;
            }
            unir = c == '\u{200D}';
            col += c.len_utf8();
        }
        Pos { linea: p.linea, col }
    }

    /// Ctrl+Izquierda: al principio de la palabra.
    pub fn palabra_anterior(&self, p: Pos) -> Pos {
        if p.col == 0 {
            return self.anterior(p);
        }
        let s = &self.lineas[p.linea].texto[..p.col];
        let sin_espacios = s.trim_end();
        let Some(ultima) = sin_espacios.chars().next_back() else { return Pos { linea: p.linea, col: 0 } };
        let col = sin_espacios.trim_end_matches(|c| clase(c) == clase(ultima)).len();
        Pos { linea: p.linea, col }
    }

    /// Ctrl+Derecha: al principio de la siguiente.
    pub fn palabra_siguiente(&self, p: Pos) -> Pos {
        let s = &self.lineas[p.linea].texto[p.col..];
        let Some(primera) = s.chars().next() else { return self.siguiente(p) };
        let resto = s.trim_start_matches(|c| clase(c) == clase(primera)).trim_start();
        Pos { linea: p.linea, col: self.lineas[p.linea].texto.len() - resto.len() }
    }

    /// Doble clic: la palabra (o el grupo de signos o espacios) que hay en la posición.
    pub fn palabra_en(&self, p: Pos) -> (Pos, Pos) {
        let s = &self.lineas[p.linea].texto;
        let Some(c) = s[p.col..].chars().next().or_else(|| s.chars().next_back()) else { return (p, p) };
        let de = |x: char| clase(x) == clase(c);
        let a = s[..p.col].trim_end_matches(de).len();
        let b = s.len() - s[p.col..].trim_start_matches(de).len();
        (Pos { linea: p.linea, col: a }, Pos { linea: p.linea, col: b })
    }

    /// La siguiente aparición desde `desde` (o la anterior, con `atras`); `envolver` sigue por el otro extremo.
    pub fn buscar(&self, desde: Pos, aguja: &str, mayusculas: bool, atras: bool, envolver: bool) -> Option<(Pos, Pos)> {
        let letras: Vec<char> = aguja.chars().collect();
        if letras.is_empty() {
            return None;
        }
        let n = self.lineas.len();
        let par = |i: usize, (a, b): (usize, usize)| (Pos { linea: i, col: a }, Pos { linea: i, col: b });
        for k in 0..=n {
            let i = if atras { (desde.linea + n - k % n) % n } else { (desde.linea + k) % n };
            let dio_vuelta = if atras { k > desde.linea } else { desde.linea + k >= n };
            if dio_vuelta && !envolver {
                break;
            }
            let hallados = en_renglon(&self.lineas[i].texto, &letras, mayusculas);
            let sirve = |h: &(usize, usize)| match (k == 0, k == n, atras) {
                (true, _, false) => h.0 >= desde.col,
                (true, _, true) => h.1 <= desde.col,
                // La vuelta completa: lo que quedó del otro lado en el primer renglón.
                (_, true, false) => h.0 < desde.col,
                (_, true, true) => h.1 > desde.col,
                _ => true,
            };
            let elegido = if atras { hallados.into_iter().rev().find(sirve) } else { hallados.into_iter().find(sirve) };
            if let Some(h) = elegido {
                return Some(par(i, h));
            }
        }
        None
    }

    /// Reemplaza todas las apariciones; se deshace de una vez. Devuelve cuántas fueron.
    pub fn reemplazar_todo(&mut self, aguja: &str, nuevo: &str, mayusculas: bool, antes: (Pos, Pos)) -> usize {
        let letras: Vec<char> = aguja.chars().collect();
        if letras.is_empty() {
            return 0;
        }
        let hallados: Vec<(usize, Vec<(usize, usize)>)> = self
            .lineas
            .iter()
            .enumerate()
            .map(|(i, l)| (i, en_renglon(&l.texto, &letras, mayusculas)))
            .filter(|(_, h)| !h.is_empty())
            .collect();
        let (Some(primero), Some(ultimo)) = (hallados.first().map(|h| h.0), hallados.last().map(|h| h.0)) else { return 0 };
        let a = Pos { linea: primero, col: 0 };
        let b = Pos { linea: ultimo, col: self.lineas[ultimo].texto.len() };
        let mut t = self.trozo(a, b);
        let mut cuantos = 0;
        for (i, h) in hallados {
            let s = &mut t[i - primero].0;
            for (x, y) in h.into_iter().rev() {
                s.replace_range(x..y, nuevo);
                cuantos += 1;
            }
        }
        self.cortado = true;
        self.reemplazar(a, b, t, Tipo::Otro, antes);
        cuantos
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const fn p(linea: usize, col: usize) -> Pos {
        Pos { linea, col }
    }

    fn escribir(t: &mut Texto, en: Pos, s: &str) -> Pos {
        t.reemplazar(en, en, partir(s), Tipo::Escribir, (en, en))
    }

    #[test]
    fn ida_y_vuelta_con_saltos_mezclados() {
        for s in ["", "a", "a\r\nb\nc\rd", "\n\n", "x\r\n", "\r\n\r\n"] {
            assert_eq!(Texto::de(s).todo(), s);
        }
        assert_eq!(Texto::de("a\nb").salto, Salto::Lf);
        assert_eq!(Texto::de("a").salto, Salto::CrLf);
        assert_eq!(Texto::de("a\r\nb").letras(), 3);
    }

    #[test]
    fn insertar_borrar_deshacer_y_rehacer() {
        let original = "uno\ndos\r\ntres";
        let mut t = Texto::de(original);
        let fin = t.reemplazar(p(0, 1), p(2, 2), partir("X\nY"), Tipo::Otro, (p(0, 1), p(2, 2)));
        assert_eq!(t.todo(), "uX\nYes");
        assert_eq!(fin, p(1, 1));
        assert_eq!(t.letras(), t.todo().replace("\r\n", "\n").chars().count());
        assert_eq!(t.deshacer(), Some((p(0, 1), p(2, 2))));
        assert_eq!(t.todo(), original);
        assert!(!t.modificado());
        assert_eq!(t.rehacer(), Some(p(1, 1)));
        assert_eq!(t.todo(), "uX\nYes");
        assert!(t.modificado());
    }

    #[test]
    fn lo_escrito_seguido_se_deshace_por_palabras() {
        let mut t = Texto::de("");
        let mut c = p(0, 0);
        for letra in "hola que".chars() {
            c = escribir(&mut t, c, &letra.to_string());
        }
        t.deshacer();
        assert_eq!(t.todo(), "hola");
        t.deshacer();
        assert_eq!(t.todo(), "");
        assert!(!t.modificado());
    }

    #[test]
    fn borrar_seguido_se_deshace_junto() {
        let mut t = Texto::de("abcdef");
        for col in (3..6).rev() {
            t.reemplazar(p(0, col), p(0, col + 1), partir(""), Tipo::Borrar, (p(0, col + 1), p(0, col + 1)));
        }
        assert_eq!(t.todo(), "abc");
        assert_eq!(t.deshacer(), Some((p(0, 6), p(0, 6))));
        assert_eq!(t.todo(), "abcdef");
    }

    #[test]
    fn guardar_corta_la_union_y_volver_atras_se_nota() {
        let mut t = Texto::de("");
        let c = escribir(&mut t, p(0, 0), "a");
        t.marcar_guardado();
        escribir(&mut t, c, "b");
        assert!(t.modificado());
        t.deshacer();
        assert!(!t.modificado());
        t.deshacer();
        assert!(t.modificado());
        // Otro cambio desde antes de lo guardado: ya no se puede volver a ello.
        escribir(&mut t, p(0, 0), "z");
        assert!(t.modificado());
        t.deshacer();
        assert!(t.modificado());
    }

    #[test]
    fn moverse_por_letras_y_palabras() {
        let t = Texto::de("año  e\u{301}x.y\nfin");
        assert_eq!(t.siguiente(p(0, 1)), p(0, 3));
        assert_eq!(t.anterior(p(0, 3)), p(0, 1));
        let e = "año  ".len();
        assert_eq!(t.siguiente(p(0, e)), p(0, e + 3));
        assert_eq!(t.anterior(p(0, e + 3)), p(0, e));
        assert_eq!(t.palabra_siguiente(p(0, 0)), p(0, e));
        assert_eq!(t.palabra_anterior(p(0, e)), p(0, 0));
        assert_eq!(t.palabra_en(p(0, 1)), (p(0, 0), p(0, 4)));
        assert_eq!(t.anterior(p(1, 0)), p(0, t.linea(0).len()));
    }

    #[test]
    fn buscar_hacia_los_dos_lados_y_dar_la_vuelta() {
        let t = Texto::de("Casa casa\notra CASA");
        let b = |desde, atras, envolver| t.buscar(desde, "casa", false, atras, envolver).map(|h| h.0);
        assert_eq!(b(p(0, 1), false, true), Some(p(0, 5)));
        assert_eq!(b(p(1, 9), false, true), Some(p(0, 0)));
        assert_eq!(b(p(1, 9), false, false), None);
        assert_eq!(b(p(0, 5), true, true), Some(p(0, 0)));
        assert_eq!(b(p(0, 0), true, true), Some(p(1, 5)));
        assert_eq!(b(p(0, 0), true, false), None);
        assert_eq!(t.buscar(p(0, 1), "casa", true, false, true).map(|h| h.0), Some(p(0, 5)));
        // Una sola aparición y el cursor en medio de ella: la vuelta completa la encuentra.
        assert_eq!(Texto::de("xabcx").buscar(p(0, 3), "abc", false, false, true).map(|h| h.0), Some(p(0, 1)));
    }

    #[test]
    fn reemplazar_todo_es_un_solo_paso() {
        let mut t = Texto::de("aa aa\nbb\r\naa");
        assert_eq!(t.reemplazar_todo("AA", "c", false, (p(0, 0), p(0, 0))), 3);
        assert_eq!(t.todo(), "c c\nbb\r\nc");
        t.deshacer();
        assert_eq!(t.todo(), "aa aa\nbb\r\naa");
        assert_eq!(t.reemplazar_todo("zz", "c", false, (p(0, 0), p(0, 0))), 0);
    }
}
