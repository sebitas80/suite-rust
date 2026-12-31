//! La lógica de las teclas, como la calculadora de Windows: la estándar encadena de izquierda a
//! derecha; la científica y la de programador respetan la precedencia y los paréntesis.
use crate::numero::{Error, Num, Resultado, agrupar};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    Estandar,
    Cientifica,
    Programador,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Sumar,
    Restar,
    Multiplicar,
    Dividir,
    Mod,
    Potencia,
    Raiz,
    Log,
    Y,
    O,
    Oex,
    Noy,
    Noo,
    Izquierda,
    Derecha,
}

impl Op {
    pub fn simbolo(self) -> &'static str {
        match self {
            Op::Sumar => "+",
            Op::Restar => "−",
            Op::Multiplicar => "×",
            Op::Dividir => "÷",
            Op::Mod => "Mod",
            Op::Potencia => "^",
            Op::Raiz => "yroot",
            Op::Log => "log base",
            Op::Y => "AND",
            Op::O => "OR",
            Op::Oex => "XOR",
            Op::Noy => "NAND",
            Op::Noo => "NOR",
            Op::Izquierda => "Lsh",
            Op::Derecha => "Rsh",
        }
    }
    fn precedencia(self) -> u8 {
        match self {
            Op::O | Op::Noo => 1,
            Op::Oex => 2,
            Op::Y | Op::Noy => 3,
            Op::Izquierda | Op::Derecha => 4,
            Op::Sumar | Op::Restar => 5,
            Op::Multiplicar | Op::Dividir | Op::Mod => 6,
            Op::Potencia | Op::Raiz | Op::Log => 7,
        }
    }
}

/// Operaciones sobre lo que está en pantalla.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unaria {
    Inverso,
    Cuadrado,
    Cubo,
    Raiz,
    RaizCubica,
    DiezA,
    DosA,
    EA,
    Ln,
    Log,
    Factorial,
    Absoluto,
    Piso,
    Techo,
    Sen,
    Cos,
    Tan,
    Sec,
    Csc,
    Cot,
    ArcSen,
    ArcCos,
    ArcTan,
    ArcSec,
    ArcCsc,
    ArcCot,
    Senh,
    Cosh,
    Tanh,
    Sech,
    Csch,
    Coth,
    ArcSenh,
    ArcCosh,
    ArcTanh,
    ArcSech,
    ArcCsch,
    ArcCoth,
    AGms,
    AGrados,
    No,
}

impl Unaria {
    fn nombre(self, angulo: Angulo) -> String {
        use Unaria::*;
        let unidad = match angulo {
            Angulo::Grados => "₀",
            Angulo::Radianes => "ᵣ",
            Angulo::Gradianes => "₉",
        };
        let base = match self {
            Inverso => "1/",
            Cuadrado => "sqr",
            Cubo => "cube",
            Raiz => "√",
            RaizCubica => "cuberoot",
            DiezA => "10^",
            DosA => "2^",
            EA => "e^",
            Ln => "ln",
            Log => "log",
            Factorial => "fact",
            Absoluto => "abs",
            Piso => "floor",
            Techo => "ceil",
            Sen => "sin",
            Cos => "cos",
            Tan => "tan",
            Sec => "sec",
            Csc => "csc",
            Cot => "cot",
            ArcSen => "sin⁻¹",
            ArcCos => "cos⁻¹",
            ArcTan => "tan⁻¹",
            ArcSec => "sec⁻¹",
            ArcCsc => "csc⁻¹",
            ArcCot => "cot⁻¹",
            Senh => "sinh",
            Cosh => "cosh",
            Tanh => "tanh",
            Sech => "sech",
            Csch => "csch",
            Coth => "coth",
            ArcSenh => "sinh⁻¹",
            ArcCosh => "cosh⁻¹",
            ArcTanh => "tanh⁻¹",
            ArcSech => "sech⁻¹",
            ArcCsch => "csch⁻¹",
            ArcCoth => "coth⁻¹",
            AGms => "dms",
            AGrados => "degrees",
            No => "NOT",
        };
        match self {
            Sen | Cos | Tan | Sec | Csc | Cot => format!("{base}{unidad}"),
            _ => base.to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Angulo {
    #[default]
    Grados,
    Radianes,
    Gradianes,
}

impl Angulo {
    pub fn texto(self) -> &'static str {
        match self {
            Angulo::Grados => "DEG",
            Angulo::Radianes => "RAD",
            Angulo::Gradianes => "GRAD",
        }
    }
    pub fn siguiente(self) -> Angulo {
        match self {
            Angulo::Grados => Angulo::Radianes,
            Angulo::Radianes => Angulo::Gradianes,
            Angulo::Gradianes => Angulo::Grados,
        }
    }
    /// Cuánto es media vuelta.
    fn media_vuelta(self) -> Option<Num> {
        match self {
            Angulo::Grados => Some(Num::entero(180)),
            Angulo::Radianes => None,
            Angulo::Gradianes => Some(Num::entero(200)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tecla {
    Digito(u8),
    Coma,
    Signo,
    Borrar,
    Ce,
    C,
    Igual,
    Operador(Op),
    Unaria(Unaria),
    Porcentaje,
    Abrir,
    Cerrar,
    Pi,
    E,
    AlAzar,
    /// Escribir el exponente (notación científica).
    Exp,
}

/// Una cuenta terminada, para el historial.
#[derive(Clone, PartialEq, Debug)]
pub struct Registro {
    pub cuenta: String,
    pub resultado: Num,
}

pub struct Calc {
    pub modo: Modo,
    /// Lo que se está tecleando (con punto decimal).
    entrada: Option<String>,
    valor: Num,
    /// Operandos con su operador, esperando.
    pila: Vec<(Num, Op)>,
    /// Altura de la pila en cada paréntesis abierto.
    niveles: Vec<usize>,
    /// La cuenta que se muestra arriba.
    partes: Vec<String>,
    /// Cómo se escribe el operando actual si no es un número suelto ("√(9)"); vacío = ya está arriba.
    operando: Option<String>,
    /// Hay un operando nuevo desde el último operador.
    listo: bool,
    /// Se acaba de pulsar "=".
    terminado: bool,
    repetir: Option<(Op, Num)>,
    pub error: Option<Error>,
    pub memoria: Vec<Num>,
    pub historial: Vec<Registro>,
    pub angulo: Angulo,
    pub cientifica: bool,
    pub base: u32,
    pub bits: u32,
    pub coma: char,
    pub miles: Option<char>,
    semilla: u64,
}

impl Calc {
    pub fn nueva() -> Calc {
        Calc {
            modo: Modo::Estandar,
            entrada: None,
            valor: Num::cero(),
            pila: Vec::new(),
            niveles: Vec::new(),
            partes: Vec::new(),
            operando: None,
            listo: true,
            terminado: false,
            repetir: None,
            error: None,
            memoria: Vec::new(),
            historial: Vec::new(),
            angulo: Angulo::Grados,
            cientifica: false,
            base: 10,
            bits: 64,
            coma: ',',
            miles: Some('.'),
            semilla: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 | 1),
        }
    }

    /// Cambiar de modo deja la cuenta en cero (la memoria y el historial quedan).
    pub fn cambiar_modo(&mut self, m: Modo) {
        if self.modo != m {
            self.borrar_todo();
            self.modo = m;
            self.base = 10;
        }
    }

    /// Cuántas cifras se ven y se pueden teclear.
    fn cifras(&self) -> usize {
        match self.modo {
            Modo::Estandar => 16,
            _ => 32,
        }
    }

    fn mascara(&self) -> u128 {
        (1u128 << self.bits) - 1
    }

    /// Lo que queda al guardar un entero en el tamaño de palabra (con signo).
    fn envolver(&self, v: i128) -> i128 {
        let v = v as u128 & self.mascara();
        if v >> (self.bits - 1) == 1 { v as i128 - (1i128 << self.bits) } else { v as i128 }
    }

    fn a_entero(&self, n: &Num) -> i128 {
        self.envolver(n.truncado().como_i128().unwrap_or(0))
    }

    /// El valor del operando actual.
    pub fn actual(&self) -> Num {
        let Some(e) = &self.entrada else { return self.valor.clone() };
        if self.modo == Modo::Programador {
            let v = i128::from_str_radix(e, self.base).unwrap_or(0);
            return Num::entero(self.envolver(v) as i64);
        }
        Num::leer(e).unwrap_or_default()
    }

    /// Un número escrito en la base actual, con separadores.
    pub fn en_base(&self, n: &Num, base: u32) -> String {
        let v = self.a_entero(n);
        let sin_signo = v as u128 & self.mascara();
        match base {
            16 => agrupar(&format!("{sin_signo:X}"), 4, Some(' ')),
            8 => agrupar(&format!("{sin_signo:o}"), 3, Some(' ')),
            2 => agrupar(&format!("{sin_signo:b}"), 4, Some(' ')),
            _ => format!("{}{}", if v < 0 { "-" } else { "" }, agrupar(&v.unsigned_abs().to_string(), 3, self.miles)),
        }
    }

    pub fn formatear(&self, n: &Num) -> String {
        if self.modo == Modo::Programador {
            return self.en_base(n, self.base);
        }
        n.mostrar(self.cifras(), self.coma, self.miles, self.cientifica)
    }

    /// El número grande de la pantalla.
    pub fn pantalla(&self) -> String {
        if let Some(e) = self.error {
            return e.mensaje().into();
        }
        let Some(e) = &self.entrada else { return self.formatear(&self.valor) };
        if self.modo == Modo::Programador {
            return match self.base {
                10 => agrupar(e, 3, self.miles),
                8 => agrupar(e, 3, Some(' ')),
                _ => agrupar(e, 4, Some(' ')),
            };
        }
        // Lo tecleado se ve tal cual: con sus ceros y su coma al final.
        let (signo, e) = e.strip_prefix('-').map_or(("", e.as_str()), |r| ("-", r));
        let (mantisa, exponente) = e.split_once('e').map_or((e, None), |(m, x)| (m, Some(x)));
        let (entera, decimal) = mantisa.split_once('.').map_or((mantisa, None), |(a, b)| (a, Some(b)));
        let mut salida = format!("{signo}{}", agrupar(entera, 3, self.miles));
        if let Some(d) = decimal {
            salida.push(self.coma);
            salida += d;
        }
        if let Some(x) = exponente {
            salida += "e";
            salida += x;
        }
        salida
    }

    /// La cuenta de arriba.
    pub fn expresion(&self) -> String {
        let mut partes = self.partes.clone();
        if let Some(o) = self.operando.as_ref().filter(|o| !o.is_empty()) {
            partes.push(o.clone());
        }
        partes.join(" ")
    }

    pub fn parentesis(&self) -> usize {
        self.niveles.len()
    }

    fn borrar_todo(&mut self) {
        self.entrada = None;
        self.valor = Num::cero();
        self.pila.clear();
        self.niveles.clear();
        self.partes.clear();
        self.operando = None;
        self.listo = true;
        self.terminado = false;
        self.repetir = None;
        self.error = None;
    }

    fn aplicar(&self, op: Op, a: &Num, b: &Num) -> Resultado {
        if self.modo == Modo::Programador {
            let (x, y) = (self.a_entero(a), self.a_entero(b));
            let r = match op {
                Op::Sumar => x.wrapping_add(y),
                Op::Restar => x.wrapping_sub(y),
                Op::Multiplicar => x.wrapping_mul(y),
                Op::Dividir => x.checked_div(y).ok_or(Error::DivisionPorCero)?,
                Op::Mod => x.checked_rem(y).ok_or(Error::DivisionPorCero)?,
                Op::Y => x & y,
                Op::O => x | y,
                Op::Oex => x ^ y,
                Op::Noy => !(x & y),
                Op::Noo => !(x | y),
                Op::Izquierda | Op::Derecha => {
                    if y < 0 || y >= self.bits as i128 {
                        return Err(Error::Invalida);
                    }
                    if op == Op::Izquierda { x << y } else { x >> y }
                }
                Op::Potencia | Op::Raiz | Op::Log => return Err(Error::Invalida),
            };
            return Ok(Num::entero(self.envolver(r) as i64));
        }
        match op {
            Op::Sumar => a.sumar(b),
            Op::Restar => a.restar(b),
            Op::Multiplicar => a.por(b),
            Op::Dividir => a.entre(b),
            // El resto toma el signo del divisor, como el de Windows.
            Op::Mod => {
                if b.es_cero() {
                    return Ok(a.clone());
                }
                a.restar(&b.por(&a.entre(b)?.piso()?)?)
            }
            Op::Potencia => a.elevado(b),
            Op::Raiz => a.raiz_n(b),
            Op::Log => a.ln()?.entre(&b.ln()?),
            _ => Err(Error::Invalida),
        }
    }

    fn a_radianes(&self, x: &Num) -> Resultado {
        match self.angulo.media_vuelta() {
            Some(m) => x.por(&Num::pi())?.entre(&m),
            None => Ok(x.clone()),
        }
    }

    fn desde_radianes(&self, x: Num) -> Resultado {
        match self.angulo.media_vuelta() {
            Some(m) => x.por(&m)?.entre(&Num::pi()),
            None => Ok(x),
        }
    }

    fn calcular(&self, u: Unaria, x: &Num) -> Resultado {
        use Unaria::*;
        let uno = Num::entero(1);
        match u {
            Inverso => uno.entre(x),
            Cuadrado => x.por(x),
            Cubo => x.por(x)?.por(x),
            Raiz => x.raiz(),
            RaizCubica => x.raiz_n(&Num::entero(3)),
            DiezA => Num::entero(10).elevado(x),
            DosA => Num::entero(2).elevado(x),
            EA => x.exp(),
            Ln => x.ln(),
            Log => x.log10(),
            Factorial => x.factorial(),
            Absoluto => Ok(x.abs()),
            Piso => x.piso(),
            Techo => x.techo(),
            Sen => self.a_radianes(x)?.seno(),
            Cos => self.a_radianes(x)?.coseno(),
            Tan => self.a_radianes(x)?.tangente(),
            Sec => uno.entre(&self.a_radianes(x)?.coseno()?),
            Csc => uno.entre(&self.a_radianes(x)?.seno()?),
            Cot => {
                let r = self.a_radianes(x)?;
                r.coseno()?.entre(&r.seno()?)
            }
            ArcSen => self.desde_radianes(x.arcoseno()?),
            ArcCos => self.desde_radianes(x.arcocoseno()?),
            ArcTan => self.desde_radianes(x.arcotangente()?),
            ArcSec => self.desde_radianes(uno.entre(x)?.arcocoseno()?),
            ArcCsc => self.desde_radianes(uno.entre(x)?.arcoseno()?),
            ArcCot => self.desde_radianes(Num::pi().entre(&Num::entero(2))?.restar(&x.arcotangente()?)?),
            Senh => x.senh(),
            Cosh => x.cosh(),
            Tanh => x.tanh(),
            Sech => uno.entre(&x.cosh()?),
            Csch => uno.entre(&x.senh()?),
            Coth => uno.entre(&x.tanh()?),
            ArcSenh => x.arcsenh(),
            ArcCosh => x.arccosh(),
            ArcTanh => x.arctanh(),
            ArcSech => uno.entre(x)?.arccosh(),
            ArcCsch => uno.entre(x)?.arcsenh(),
            ArcCoth => uno.entre(x)?.arctanh(),
            // Grados, minutos y segundos: 1,5° = 1,30 (1° 30′).
            AGms => {
                let (g, resto) = (x.truncado(), x.restar(&x.truncado())?);
                let sesenta = Num::entero(60);
                let m = resto.por(&sesenta)?;
                let s = m.restar(&m.truncado())?.por(&sesenta)?;
                g.sumar(&m.truncado().entre(&Num::entero(100))?)?.sumar(&s.entre(&Num::entero(10_000))?)
            }
            AGrados => {
                let cien = Num::entero(100);
                let g = x.truncado();
                let m = x.restar(&g)?.por(&cien)?;
                let s = m.restar(&m.truncado())?.por(&cien)?;
                g.sumar(&m.truncado().entre(&Num::entero(60))?)?.sumar(&s.entre(&Num::entero(3600))?)
            }
            No => Ok(Num::entero(self.envolver(!self.a_entero(x)) as i64)),
        }
    }

    /// El operando tal como va en la cuenta de arriba.
    fn texto_operando(&self) -> String {
        self.operando.clone().unwrap_or_else(|| self.formatear(&self.actual()))
    }

    fn poner_operando(&mut self, v: Num, texto: Option<String>) {
        if self.terminado {
            self.partes.clear();
            self.terminado = false;
        }
        self.valor = v;
        self.entrada = None;
        self.operando = texto;
        self.listo = true;
    }

    /// Deja escribir en un operando nuevo.
    fn empezar_entrada(&mut self) {
        if self.terminado {
            self.partes.clear();
            self.terminado = false;
            self.pila.clear();
        }
        if self.entrada.is_none() {
            // Escribir después de un paréntesis o de una función reemplaza ese operando.
            if self.operando.as_deref() == Some("") {
                self.quitar_grupo();
            }
            self.operando = None;
            self.entrada = Some("0".into());
        }
        self.listo = true;
    }

    /// Saca de la cuenta de arriba el último grupo entre paréntesis.
    fn quitar_grupo(&mut self) {
        let mut nivel = 0;
        while let Some(p) = self.partes.pop() {
            match p.as_str() {
                ")" => nivel += 1,
                "(" => nivel -= 1,
                _ => {}
            }
            if nivel == 0 {
                break;
            }
        }
    }

    fn digito(&mut self, d: u8) {
        if d as u32 >= self.base {
            return;
        }
        let nueva = self.entrada.is_none();
        self.empezar_entrada();
        let letra = char::from_digit(d as u32, 16).unwrap_or('0').to_ascii_uppercase();
        let mut e = self.entrada.clone().unwrap_or_default();
        if nueva || e == "0" {
            e = letra.to_string();
        } else if e == "-0" {
            e = format!("-{letra}");
        } else {
            e.push(letra);
        }
        let cabe = match self.modo {
            Modo::Programador => i128::from_str_radix(&e, self.base).is_ok_and(|v| {
                let v = v.unsigned_abs();
                // En decimal entra con signo; en las otras bases, todos los bits.
                if self.base == 10 { v <= self.mascara() >> 1 } else { v <= self.mascara() }
            }),
            _ => match e.split_once('e') {
                Some((_, x)) => x.trim_start_matches(['+', '-']).len() <= 4,
                None => e.chars().filter(char::is_ascii_digit).count() - usize::from(e.trim_start_matches('-').starts_with("0.")) <= self.cifras(),
            },
        };
        if cabe {
            self.entrada = Some(e);
        }
    }

    fn operador(&mut self, o: Op) {
        if self.terminado {
            self.partes.clear();
            self.terminado = false;
            self.listo = true;
        }
        let base = self.niveles.last().copied().unwrap_or(0);
        if !self.listo && self.pila.len() > base {
            // Se cambió de idea: reemplaza el operador anterior.
            if let Some(p) = self.pila.last_mut() {
                p.1 = o;
            }
            if let Some(t) = self.partes.last_mut() {
                *t = o.simbolo().into();
            }
            return;
        }
        let texto = self.texto_operando();
        let mut valor = self.actual();
        if !texto.is_empty() {
            self.partes.push(texto);
        }
        if self.modo == Modo::Estandar {
            if let Some((a, p)) = self.pila.pop() {
                valor = match self.aplicar(p, &a, &valor) {
                    Ok(v) => v,
                    Err(e) => return self.fallar(e),
                };
                self.partes = vec![self.formatear(&valor)];
            }
        } else {
            while self.pila.len() > base
                && self.pila.last().is_some_and(|p| p.1.precedencia() >= o.precedencia())
                && let Some((a, p)) = self.pila.pop()
            {
                valor = match self.aplicar(p, &a, &valor) {
                    Ok(v) => v,
                    Err(e) => return self.fallar(e),
                };
            }
        }
        self.pila.push((valor.clone(), o));
        self.partes.push(o.simbolo().into());
        self.valor = valor;
        self.entrada = None;
        self.operando = None;
        self.listo = false;
    }

    fn fallar(&mut self, e: Error) {
        self.error = Some(e);
        self.entrada = None;
    }

    fn anotar(&mut self, resultado: Num) {
        let cuenta = format!("{} =", self.partes.iter().filter(|p| *p != "=").cloned().collect::<Vec<_>>().join(" "));
        self.historial.insert(0, Registro { cuenta, resultado });
        self.historial.truncate(100);
    }

    fn igual(&mut self) {
        if self.terminado {
            // "=" otra vez repite la última operación sobre el resultado.
            if let Some((o, b)) = self.repetir.clone() {
                let a = self.valor.clone();
                let r = match self.aplicar(o, &a, &b) {
                    Ok(r) => r,
                    Err(e) => return self.fallar(e),
                };
                self.partes = vec![self.formatear(&a), o.simbolo().into(), self.formatear(&b), "=".into()];
                self.anotar(r.clone());
                self.valor = r;
            }
            return;
        }
        let mut b = match self.pila.last() {
            Some(p) if !self.listo => p.0.clone(),
            _ => self.actual(),
        };
        let texto = if self.listo { self.texto_operando() } else { self.formatear(&b) };
        if !texto.is_empty() {
            self.partes.push(texto);
        }
        for _ in 0..self.niveles.len() {
            self.partes.push(")".into());
        }
        self.niveles.clear();
        self.repetir = self.pila.last().map(|p| (p.1, b.clone()));
        while let Some((a, o)) = self.pila.pop() {
            b = match self.aplicar(o, &a, &b) {
                Ok(v) => v,
                Err(e) => return self.fallar(e),
            };
        }
        self.anotar(b.clone());
        self.partes.push("=".into());
        self.valor = b;
        self.entrada = None;
        self.operando = None;
        self.listo = true;
        self.terminado = true;
    }

    fn porcentaje(&mut self) {
        let x = self.actual();
        let cien = Num::entero(100);
        let r = match self.pila.last() {
            Some((a, Op::Sumar | Op::Restar)) => a.por(&x).and_then(|p| p.entre(&cien)),
            Some(_) => x.entre(&cien),
            None => Ok(Num::cero()),
        };
        match r {
            Ok(r) => {
                let texto = self.formatear(&r);
                self.poner_operando(r, Some(texto));
            }
            Err(e) => self.fallar(e),
        }
    }

    fn al_azar(&mut self) -> Num {
        // xorshift: alcanza para "número al azar".
        self.semilla ^= self.semilla << 13;
        self.semilla ^= self.semilla >> 7;
        self.semilla ^= self.semilla << 17;
        Num::leer(&format!("0.{:018}", self.semilla % 1_000_000_000_000_000_000)).unwrap_or_default()
    }

    pub fn pulsar(&mut self, t: Tecla) {
        if self.error.is_some() {
            let sigue = matches!(t, Tecla::Digito(_) | Tecla::Coma | Tecla::Pi | Tecla::E);
            self.borrar_todo();
            if !sigue {
                return;
            }
        }
        match t {
            Tecla::Digito(d) => self.digito(d),
            Tecla::Coma => {
                if self.modo != Modo::Programador {
                    self.empezar_entrada();
                    if let Some(e) = &mut self.entrada
                        && !e.contains(['.', 'e'])
                    {
                        e.push('.');
                    }
                }
            }
            Tecla::Exp => {
                if self.modo == Modo::Cientifica
                    && let Some(e) = &mut self.entrada
                    && !e.contains('e')
                {
                    e.push_str("e+");
                }
            }
            Tecla::Signo => self.cambiar_signo(),
            Tecla::Borrar => match &mut self.entrada {
                Some(e) => {
                    e.pop();
                    if let Some(sin) = e.strip_suffix("e+").or_else(|| e.strip_suffix("e-")).or_else(|| e.strip_suffix('e')) {
                        *e = sin.to_string();
                    }
                    if e.is_empty() || e == "-" {
                        *e = "0".into();
                    }
                }
                None if self.terminado => self.partes.clear(),
                None => {}
            },
            Tecla::Ce => {
                if self.terminado {
                    self.borrar_todo();
                } else {
                    if self.operando.as_deref() == Some("") {
                        self.quitar_grupo();
                    }
                    self.poner_operando(Num::cero(), None);
                }
            }
            Tecla::C => self.borrar_todo(),
            Tecla::Igual => self.igual(),
            Tecla::Operador(o) => self.operador(o),
            Tecla::Unaria(u) => {
                let x = self.actual();
                let previo = match &self.operando {
                    // El grupo entre paréntesis pasa adentro de la función.
                    Some(o) if o.is_empty() => {
                        let antes = self.partes.len();
                        let mut copia = self.partes.clone();
                        self.quitar_grupo();
                        copia.drain(..self.partes.len().min(antes));
                        copia.join(" ")
                    }
                    Some(o) => o.clone(),
                    None => self.formatear(&x),
                };
                match self.calcular(u, &x) {
                    Ok(r) => {
                        let texto = format!("{}({previo})", u.nombre(self.angulo));
                        self.poner_operando(r, Some(texto));
                    }
                    Err(e) => self.fallar(e),
                }
            }
            Tecla::Porcentaje => self.porcentaje(),
            Tecla::Abrir => {
                if self.modo == Modo::Estandar {
                    return;
                }
                if self.terminado {
                    self.borrar_todo();
                }
                // "2 (" es "2 × (".
                if self.listo && self.entrada.is_some() {
                    self.operador(Op::Multiplicar);
                }
                if self.operando.as_deref() == Some("") {
                    self.quitar_grupo();
                }
                self.niveles.push(self.pila.len());
                self.partes.push("(".into());
                self.entrada = None;
                self.operando = None;
                self.valor = Num::cero();
                self.listo = true;
            }
            Tecla::Cerrar => {
                let Some(base) = self.niveles.pop() else { return };
                let mut valor = match self.pila.last() {
                    Some(p) if !self.listo && self.pila.len() > base => p.0.clone(),
                    _ => self.actual(),
                };
                let texto = if self.listo { self.texto_operando() } else { self.formatear(&valor) };
                if !texto.is_empty() {
                    self.partes.push(texto);
                }
                while self.pila.len() > base
                    && let Some((a, o)) = self.pila.pop()
                {
                    valor = match self.aplicar(o, &a, &valor) {
                        Ok(v) => v,
                        Err(e) => return self.fallar(e),
                    };
                }
                self.partes.push(")".into());
                self.poner_operando(valor, Some(String::new()));
            }
            Tecla::Pi => self.poner_operando(Num::pi(), None),
            Tecla::E => self.poner_operando(Num::e(), None),
            Tecla::AlAzar => {
                let n = self.al_azar();
                self.poner_operando(n, None);
            }
        }
    }

    fn cambiar_signo(&mut self) {
        if let Some(e) = &mut self.entrada {
            // Escribiendo el exponente, cambia el signo del exponente.
            if let Some(i) = e.find('e') {
                let signo = if e[i + 1..].starts_with('-') { "+" } else { "-" };
                let resto = e[i + 1..].trim_start_matches(['+', '-']).to_string();
                *e = format!("{}e{signo}{resto}", &e[..i]);
            } else if e != "0" {
                *e = e.strip_prefix('-').map_or_else(|| format!("-{e}"), str::to_string);
            }
            return;
        }
        if self.valor.es_cero() {
            return;
        }
        let x = self.actual();
        let negado = if self.modo == Modo::Programador { Num::entero(self.envolver(-self.a_entero(&x)) as i64) } else { x.negado() };
        let texto = format!("negate({})", self.texto_operando());
        self.poner_operando(negado, Some(texto));
    }

    /// Lo pegado desde el portapapeles; devuelve si era un número.
    pub fn pegar(&mut self, s: &str) -> bool {
        let limpio: String = s.trim().chars().filter(|c| !c.is_whitespace() && Some(*c) != self.miles).map(|c| if c == self.coma { '.' } else { c }).collect();
        if self.modo == Modo::Programador {
            let Ok(v) = i128::from_str_radix(&limpio, self.base) else { return false };
            let v = self.envolver(v) as i64;
            self.error = None;
            self.poner_operando(Num::entero(v), None);
            return true;
        }
        let Some(n) = Num::leer(&limpio) else { return false };
        self.error = None;
        self.poner_operando(n, None);
        true
    }

    /// Poner la pantalla desde el historial o la memoria.
    pub fn usar(&mut self, n: Num) {
        self.error = None;
        self.poner_operando(n, None);
    }

    pub fn memoria_guardar(&mut self) {
        if self.error.is_none() {
            let v = self.actual();
            self.memoria.insert(0, v);
            self.entrada = None;
            self.valor = self.memoria[0].clone();
        }
    }

    /// M+ y M-: sobre la posición `i` de la memoria (si está vacía, se crea).
    pub fn memoria_sumar(&mut self, i: usize, signo: i64) {
        if self.error.is_some() {
            return;
        }
        let v = self.actual();
        let v = if signo < 0 { v.negado() } else { v };
        match self.memoria.get(i) {
            Some(m) => match m.sumar(&v) {
                Ok(r) => self.memoria[i] = r,
                Err(e) => self.fallar(e),
            },
            None => self.memoria.push(v),
        }
        self.valor = self.actual();
        self.entrada = None;
    }

    pub fn memoria_usar(&mut self, i: usize) {
        if let Some(m) = self.memoria.get(i).cloned() {
            self.usar(m);
        }
    }

    pub fn cambiar_base(&mut self, base: u32) {
        let v = self.actual();
        self.base = base;
        if self.entrada.take().is_some() {
            self.valor = v;
        }
    }

    pub fn cambiar_bits(&mut self, bits: u32) {
        let v = self.actual();
        self.bits = bits;
        self.valor = Num::entero(self.envolver(v.como_i128().unwrap_or(0)) as i64);
        self.entrada = None;
        for p in &mut self.pila {
            let n = p.0.como_i128().unwrap_or(0) as u128 & ((1u128 << bits) - 1);
            p.0 = Num::entero(if n >> (bits - 1) == 1 { (n as i128 - (1i128 << bits)) as i64 } else { n as i64 });
        }
    }

    /// El teclado de bits del programador.
    pub fn alternar_bit(&mut self, bit: u32) {
        let v = self.a_entero(&self.actual()) ^ (1i128 << bit);
        let v = Num::entero(self.envolver(v) as i64);
        self.poner_operando(v, None);
    }

    pub fn bits_actuales(&self) -> u64 {
        (self.a_entero(&self.actual()) as u128 & self.mascara()) as u64
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use Tecla::*;

    /// Teclea una secuencia: dígitos, + - * /, = y algunas letras.
    fn teclas(c: &mut Calc, s: &str) {
        for k in s.chars() {
            let t = match k {
                '0'..='9' => Digito(k as u8 - b'0'),
                'A'..='F' => Digito(k as u8 - b'A' + 10),
                ',' => Coma,
                '+' => Operador(Op::Sumar),
                '-' => Operador(Op::Restar),
                '*' => Operador(Op::Multiplicar),
                '/' => Operador(Op::Dividir),
                '^' => Operador(Op::Potencia),
                '&' => Operador(Op::Y),
                '|' => Operador(Op::O),
                '<' => Operador(Op::Izquierda),
                '=' => Igual,
                '%' => Porcentaje,
                '(' => Abrir,
                ')' => Cerrar,
                's' => Unaria(super::Unaria::Raiz),
                'n' => Signo,
                'c' => C,
                'e' => Ce,
                'b' => Borrar,
                ' ' => continue,
                _ => panic!("tecla {k}"),
            };
            c.pulsar(t);
        }
    }

    fn de(modo: Modo, s: &str) -> (String, String) {
        let mut c = Calc::nueva();
        c.modo = modo;
        teclas(&mut c, s);
        (c.pantalla(), c.expresion())
    }

    fn p(s: &str) -> (&'static str, &'static str) {
        let (a, b) = s.split_once(" | ").unwrap_or((s, ""));
        (a.to_string().leak(), b.to_string().leak())
    }

    fn espera(modo: Modo, teclas_: &str, pantalla: &str, expresion: &str) {
        let (a, b) = de(modo, teclas_);
        assert_eq!((a.as_str(), b.as_str()), (pantalla, expresion), "{teclas_}");
    }

    #[test]
    fn estandar_encadena_y_repite() {
        let e = Modo::Estandar;
        espera(e, "2+3*", "5", "5 ×");
        espera(e, "2+3*4=", "20", "5 × 4 =");
        espera(e, "5*4==", "80", "20 × 4 =");
        espera(e, "2+=", "4", "2 + 2 =");
        espera(e, "2+*3=", "6", "2 × 3 =");
        espera(e, "5=", "5", "5 =");
        espera(e, "5=+2=", "7", "5 + 2 =");
        espera(e, "0,1+0,2=", "0,3", "0,1 + 0,2 =");
        espera(e, "1234567", "1.234.567", "");
        espera(e, "1,500", "1,500", "");
        espera(e, "7/0=", "No se puede dividir por cero", "7 ÷ 0");
        espera(e, "7/0=4", "4", "");
        assert_eq!(p("a | b"), ("a", "b"));
    }

    #[test]
    fn estandar_porcentaje_signo_y_borrar() {
        let e = Modo::Estandar;
        espera(e, "200+10%", "20", "200 + 20");
        espera(e, "200+10%=", "220", "200 + 20 =");
        espera(e, "50*10%=", "5", "50 × 0,1 =");
        espera(e, "9s", "3", "√(9)");
        espera(e, "9s+1=", "4", "√(9) + 1 =");
        espera(e, "5+2e3=", "8", "5 + 3 =");
        espera(e, "12b", "1", "");
        espera(e, "12n", "-12", "");
        espera(e, "2+3=n", "-5", "negate(5)");
        espera(e, "9+9c", "0", "");
        espera(e, "1234567890123456789", "1.234.567.890.123.456", "");
    }

    #[test]
    fn cientifica_con_precedencia_y_parentesis() {
        let c = Modo::Cientifica;
        espera(c, "2+3*4=", "14", "2 + 3 × 4 =");
        espera(c, "2+3*4+", "14", "2 + 3 × 4 +");
        espera(c, "2*3+", "6", "2 × 3 +");
        espera(c, "(2+3)*4=", "20", "( 2 + 3 ) × 4 =");
        espera(c, "2*(3+4)=", "14", "2 × ( 3 + 4 ) =");
        espera(c, "2(3+4)=", "14", "2 × ( 3 + 4 ) =");
        espera(c, "2^3^2=", "64", "2 ^ 3 ^ 2 =");
        espera(c, "1-(2+3=", "-4", "1 − ( 2 + 3 ) =");
        espera(c, "(9)s", "3", "√(( 9 ))");
    }

    #[test]
    fn programador() {
        let mut c = Calc::nueva();
        c.cambiar_modo(Modo::Programador);
        c.cambiar_base(16);
        teclas(&mut c, "FF&F=");
        assert_eq!(c.pantalla(), "F");
        teclas(&mut c, "c1<4=");
        assert_eq!(c.pantalla(), "10");
        c.cambiar_base(10);
        teclas(&mut c, "c0");
        c.pulsar(Unaria(super::Unaria::No));
        assert_eq!(c.pantalla(), "-1");
        assert_eq!(c.en_base(&c.actual(), 16), "FFFF FFFF FFFF FFFF");
        c.cambiar_bits(8);
        assert_eq!((c.pantalla().as_str(), c.en_base(&c.actual(), 2).as_str()), ("-1", "1111 1111"));
        teclas(&mut c, "c127+1=");
        assert_eq!(c.pantalla(), "-128");
        // No deja pasarse del tamaño de palabra.
        teclas(&mut c, "c999");
        assert_eq!(c.pantalla(), "99");
        c.cambiar_bits(32);
        teclas(&mut c, "c7/2=");
        assert_eq!(c.pantalla(), "3");
        c.alternar_bit(4);
        assert_eq!((c.pantalla().as_str(), c.bits_actuales()), ("19", 0b10011));
        teclas(&mut c, "c2+3*4=");
        assert_eq!(c.pantalla(), "14");
    }

    #[test]
    fn memoria_historial_y_pegar() {
        let mut c = Calc::nueva();
        teclas(&mut c, "7");
        c.memoria_guardar();
        teclas(&mut c, "c3");
        c.memoria_sumar(0, 1);
        teclas(&mut c, "c");
        c.memoria_usar(0);
        assert_eq!(c.pantalla(), "10");
        c.memoria_sumar(0, -1);
        assert_eq!(c.memoria, [Num::cero()]);
        teclas(&mut c, "c2+2=");
        assert_eq!(c.historial[0], Registro { cuenta: "2 + 2 =".into(), resultado: Num::entero(4) });
        assert!(c.pegar(" 1.234,5 "));
        assert_eq!(c.pantalla(), "1.234,5");
        assert!(!c.pegar("hola"));
    }

    #[test]
    fn angulos_y_exponente() {
        let mut c = Calc::nueva();
        c.cambiar_modo(Modo::Cientifica);
        teclas(&mut c, "30");
        c.pulsar(Unaria(super::Unaria::Sen));
        assert_eq!((c.pantalla().as_str(), c.expresion().as_str()), ("0,5", "sin₀(30)"));
        teclas(&mut c, "c1");
        c.pulsar(Exp);
        teclas(&mut c, "3+1=");
        assert_eq!(c.pantalla(), "1.001");
    }
}
