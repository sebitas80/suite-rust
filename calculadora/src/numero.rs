//! Números decimales de 40 cifras, como la calculadora de Windows: 0,1 + 0,2 da 0,3 y 1 ÷ 3 × 3 da 1.
use std::cmp::Ordering;

pub const PRECISION: usize = 40;
/// Más allá de 10^10000 la calculadora dice "Desbordamiento".
const MAX_EXP: i32 = 10_000;

const PI: &str = "3.141592653589793238462643383279502884197169399375105820975";
const E: &str = "2.718281828459045235360287471352662497757247093699959574966";
const LN10: &str = "2.302585092994045684017991454684364207601101488628772976033";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    DivisionPorCero,
    Invalida,
    Desbordamiento,
}

impl Error {
    pub fn mensaje(self) -> &'static str {
        match self {
            Error::DivisionPorCero => "No se puede dividir por cero",
            Error::Invalida => "Entrada no válida",
            Error::Desbordamiento => "Desbordamiento",
        }
    }
}

pub type Resultado = Result<Num, Error>;

/// Valor = ±`cifras` × 10^`exp`. Las cifras van de la menos a la más significativa, sin ceros en las
/// puntas; vacío es cero.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Num {
    neg: bool,
    d: Vec<u8>,
    exp: i32,
}

/// Suma de dos enteros escritos con la cifra menos significativa primero.
fn sumar_cifras(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut salida = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut lleva = 0;
    for i in 0..a.len().max(b.len()) {
        let s = a.get(i).copied().unwrap_or(0) + b.get(i).copied().unwrap_or(0) + lleva;
        salida.push(s % 10);
        lleva = s / 10;
    }
    if lleva > 0 {
        salida.push(lleva);
    }
    salida
}

/// `a - b` con `a >= b`.
fn restar_cifras(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut salida = Vec::with_capacity(a.len());
    let mut presta = 0i8;
    for (i, &x) in a.iter().enumerate() {
        let mut r = x as i8 - b.get(i).copied().unwrap_or(0) as i8 - presta;
        presta = 0;
        if r < 0 {
            r += 10;
            presta = 1;
        }
        salida.push(r as u8);
    }
    while salida.last() == Some(&0) {
        salida.pop();
    }
    salida
}

fn comparar_cifras(a: &[u8], b: &[u8]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

impl Num {
    pub fn cero() -> Num {
        Num::default()
    }

    /// Redondea a la precisión, quita ceros de las puntas y vigila el tamaño.
    fn crear(neg: bool, mut d: Vec<u8>, mut exp: i32) -> Resultado {
        while d.last() == Some(&0) {
            d.pop();
        }
        if d.len() > PRECISION {
            let sobran = d.len() - PRECISION;
            let sube = d[sobran - 1] >= 5;
            d.drain(..sobran);
            exp += sobran as i32;
            if sube {
                d = sumar_cifras(&d, &[1]);
            }
        }
        let ceros = d.iter().take_while(|&&c| c == 0).count();
        d.drain(..ceros);
        exp += ceros as i32;
        if d.is_empty() {
            return Ok(Num::cero());
        }
        let magnitud = exp.saturating_add(d.len() as i32 - 1);
        if magnitud > MAX_EXP {
            return Err(Error::Desbordamiento);
        }
        if magnitud < -MAX_EXP {
            return Ok(Num::cero());
        }
        Ok(Num { neg, d, exp })
    }

    pub fn entero(v: i64) -> Num {
        Self::leer(&v.to_string()).unwrap_or_default()
    }

    /// Entiende "-12.5", "3e-7" y "1.e+20" (punto decimal).
    pub fn leer(s: &str) -> Option<Num> {
        let s = s.trim();
        let (neg, s) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let (mantisa, exponente) = match s.split_once(['e', 'E']) {
            Some((m, e)) => (m, if e.is_empty() || e == "+" || e == "-" { 0 } else { e.trim_start_matches('+').parse::<i32>().ok()? }),
            None => (s, 0),
        };
        let (entera, decimal) = mantisa.split_once('.').unwrap_or((mantisa, ""));
        if entera.is_empty() && decimal.is_empty() {
            return None;
        }
        let mut d = Vec::with_capacity(entera.len() + decimal.len());
        for c in entera.chars().chain(decimal.chars()) {
            d.push(c.to_digit(10)? as u8);
        }
        d.reverse();
        Num::crear(neg, d, exponente.saturating_sub(decimal.len() as i32)).ok()
    }

    pub fn pi() -> Num {
        Self::leer(PI).unwrap_or_default()
    }
    pub fn e() -> Num {
        Self::leer(E).unwrap_or_default()
    }
    fn ln10() -> Num {
        Self::leer(LN10).unwrap_or_default()
    }

    pub fn es_cero(&self) -> bool {
        self.d.is_empty()
    }
    pub fn es_negativo(&self) -> bool {
        self.neg
    }
    /// Potencia de diez de la cifra más significativa.
    pub fn magnitud(&self) -> i32 {
        if self.es_cero() { 0 } else { self.exp + self.d.len() as i32 - 1 }
    }
    pub fn es_entero(&self) -> bool {
        self.es_cero() || self.exp >= 0
    }

    pub fn negado(&self) -> Num {
        Num { neg: !self.neg && !self.es_cero(), ..self.clone() }
    }
    pub fn abs(&self) -> Num {
        Num { neg: false, ..self.clone() }
    }

    /// Multiplica por 10^k.
    fn correr(&self, k: i32) -> Resultado {
        Num::crear(self.neg, self.d.clone(), self.exp.saturating_add(k))
    }

    pub fn comparar(&self, o: &Num) -> Ordering {
        let signo = |n: &Num| if n.es_cero() { 0 } else if n.neg { -1 } else { 1 };
        let (a, b) = (signo(self), signo(o));
        if a != b || a == 0 {
            return a.cmp(&b);
        }
        let tamano = self.magnitud().cmp(&o.magnitud()).then_with(|| self.d.iter().rev().cmp(o.d.iter().rev()));
        if a < 0 { tamano.reverse() } else { tamano }
    }

    pub fn sumar(&self, o: &Num) -> Resultado {
        if self.es_cero() {
            return Ok(o.clone());
        }
        if o.es_cero() {
            return Ok(self.clone());
        }
        // Lo que queda por debajo de la precisión no cambia nada.
        let margen = PRECISION as i32 + 2;
        if self.magnitud() - o.magnitud() > margen {
            return Ok(self.clone());
        }
        if o.magnitud() - self.magnitud() > margen {
            return Ok(o.clone());
        }
        let exp = self.exp.min(o.exp);
        let alinear = |n: &Num| {
            let mut d = vec![0; (n.exp - exp) as usize];
            d.extend_from_slice(&n.d);
            d
        };
        let (a, b) = (alinear(self), alinear(o));
        if self.neg == o.neg {
            return Num::crear(self.neg, sumar_cifras(&a, &b), exp);
        }
        match comparar_cifras(&a, &b) {
            Ordering::Equal => Ok(Num::cero()),
            Ordering::Greater => Num::crear(self.neg, restar_cifras(&a, &b), exp),
            Ordering::Less => Num::crear(o.neg, restar_cifras(&b, &a), exp),
        }
    }

    pub fn restar(&self, o: &Num) -> Resultado {
        self.sumar(&o.negado())
    }

    pub fn por(&self, o: &Num) -> Resultado {
        if self.es_cero() || o.es_cero() {
            return Ok(Num::cero());
        }
        let mut acumulado = vec![0u32; self.d.len() + o.d.len()];
        for (i, &a) in self.d.iter().enumerate() {
            for (j, &b) in o.d.iter().enumerate() {
                acumulado[i + j] += a as u32 * b as u32;
            }
        }
        let mut lleva = 0;
        let mut d: Vec<u8> = acumulado
            .iter()
            .map(|&v| {
                let s = v + lleva;
                lleva = s / 10;
                (s % 10) as u8
            })
            .collect();
        while lleva > 0 {
            d.push((lleva % 10) as u8);
            lleva /= 10;
        }
        Num::crear(self.neg != o.neg, d, self.exp.saturating_add(o.exp))
    }

    pub fn entre(&self, o: &Num) -> Resultado {
        if o.es_cero() {
            return Err(Error::DivisionPorCero);
        }
        if self.es_cero() {
            return Ok(Num::cero());
        }
        // División larga, con cifras de sobra para redondear.
        let extra = (PRECISION + 2 + o.d.len()).saturating_sub(self.d.len());
        let mut resto: Vec<u8> = Vec::new();
        let mut cociente = Vec::with_capacity(self.d.len() + extra);
        for c in self.d.iter().rev().copied().chain(std::iter::repeat_n(0, extra)) {
            resto.insert(0, c);
            while resto.last() == Some(&0) {
                resto.pop();
            }
            let mut q = 0;
            while comparar_cifras(&resto, &o.d) != Ordering::Less {
                resto = restar_cifras(&resto, &o.d);
                q += 1;
            }
            cociente.push(q);
        }
        cociente.reverse();
        Num::crear(self.neg != o.neg, cociente, self.exp.saturating_sub(o.exp).saturating_sub(extra as i32))
    }

    pub fn a_f64(&self) -> f64 {
        let mantisa: String = self.d.iter().rev().take(20).map(|c| (b'0' + c) as char).collect();
        let corte = self.d.len().saturating_sub(20) as i32;
        format!("{}{}e{}", if self.neg { "-" } else { "" }, if mantisa.is_empty() { "0" } else { &mantisa }, self.exp + corte).parse().unwrap_or(0.0)
    }

    pub fn de_f64(v: f64) -> Resultado {
        if !v.is_finite() {
            return Err(Error::Desbordamiento);
        }
        Num::leer(&format!("{v:.16e}")).ok_or(Error::Invalida)
    }

    /// Sin la parte decimal (hacia cero).
    pub fn truncado(&self) -> Num {
        if self.es_entero() {
            return self.clone();
        }
        let quitar = (-self.exp) as usize;
        if quitar >= self.d.len() {
            return Num::cero();
        }
        Num::crear(self.neg, self.d[quitar..].to_vec(), 0).unwrap_or_default()
    }

    /// El entero, si lo es y cabe.
    pub fn como_i128(&self) -> Option<i128> {
        if !self.es_entero() || self.magnitud() > 37 {
            return None;
        }
        let mut v: i128 = 0;
        for &c in self.d.iter().rev() {
            v = v * 10 + c as i128;
        }
        v *= 10i128.pow(self.exp as u32);
        Some(if self.neg { -v } else { v })
    }

    pub fn piso(&self) -> Resultado {
        let t = self.truncado();
        if self.neg && t != *self { t.restar(&Num::entero(1)) } else { Ok(t) }
    }
    pub fn techo(&self) -> Resultado {
        Ok(self.negado().piso()?.negado())
    }

    pub fn raiz(&self) -> Resultado {
        if self.neg {
            return Err(Error::Invalida);
        }
        if self.es_cero() {
            return Ok(Num::cero());
        }
        // Se arranca con la raíz aproximada y Newton dobla las cifras buenas en cada vuelta.
        let par = self.magnitud().div_euclid(2) * 2;
        let chico = self.correr(-par)?;
        let mut x = Num::de_f64(chico.a_f64().sqrt())?.correr(par / 2)?;
        let medio = Num::leer("0.5").unwrap_or_default();
        for _ in 0..3 {
            x = x.sumar(&self.entre(&x)?)?.por(&medio)?;
        }
        Ok(x)
    }

    pub fn exp(&self) -> Resultado {
        if self.es_cero() {
            return Ok(Num::entero(1));
        }
        if self.magnitud() > 5 {
            return if self.neg { Ok(Num::cero()) } else { Err(Error::Desbordamiento) };
        }
        // e^x = 10^k · (e^(r/256))^256, con r chico.
        let k = (self.a_f64() / std::f64::consts::LN_10).round() as i64;
        if k > MAX_EXP as i64 {
            return Err(Error::Desbordamiento);
        }
        if k < -(MAX_EXP as i64) {
            return Ok(Num::cero());
        }
        let r = self.restar(&Num::entero(k).por(&Num::ln10())?)?.entre(&Num::entero(256))?;
        let (mut suma, mut termino) = (Num::entero(1), Num::entero(1));
        for n in 1..60 {
            termino = termino.por(&r)?.entre(&Num::entero(n))?;
            if termino.es_cero() || termino.magnitud() < -(PRECISION as i32) - 3 {
                break;
            }
            suma = suma.sumar(&termino)?;
        }
        for _ in 0..8 {
            suma = suma.por(&suma.clone())?;
        }
        suma.correr(k as i32)
    }

    pub fn ln(&self) -> Resultado {
        if self.neg || self.es_cero() {
            return Err(Error::Invalida);
        }
        if *self == Num::entero(1) {
            return Ok(Num::cero());
        }
        let grado = self.magnitud();
        let m = self.correr(-grado)?;
        let mut y = Num::de_f64(m.a_f64().ln())?;
        for _ in 0..3 {
            let e = y.exp()?;
            y = y.sumar(&m.restar(&e)?.entre(&m.sumar(&e)?)?.por(&Num::entero(2))?)?;
        }
        y.sumar(&Num::entero(grado as i64).por(&Num::ln10())?)
    }

    pub fn log10(&self) -> Resultado {
        // Las potencias exactas de diez dan un entero exacto.
        if !self.neg && self.d == [1] {
            return Ok(Num::entero(self.exp as i64));
        }
        self.ln()?.entre(&Num::ln10())
    }

    fn potencia_entera(&self, n: i64) -> Resultado {
        let (mut base, mut k, mut r) = (self.clone(), n.unsigned_abs(), Num::entero(1));
        while k > 0 {
            if k & 1 == 1 {
                r = r.por(&base)?;
            }
            k >>= 1;
            if k > 0 {
                base = base.por(&base.clone())?;
            }
        }
        if n < 0 { Num::entero(1).entre(&r) } else { Ok(r) }
    }

    pub fn elevado(&self, y: &Num) -> Resultado {
        if y.es_entero()
            && let Some(n) = y.como_i128().and_then(|n| i64::try_from(n).ok())
            && n.unsigned_abs() <= 1_000_000
        {
            return self.potencia_entera(n);
        }
        if self.es_cero() {
            return if y.neg { Err(Error::DivisionPorCero) } else { Ok(Num::cero()) };
        }
        if self.neg {
            return Err(Error::Invalida);
        }
        y.por(&self.ln()?)?.exp()
    }

    /// La raíz `n` de este número; las impares aceptan negativos.
    pub fn raiz_n(&self, n: &Num) -> Resultado {
        if n.es_cero() {
            return Err(Error::Invalida);
        }
        if *n == Num::entero(2) {
            return self.raiz();
        }
        if self.neg {
            let impar = n.es_entero() && n.como_i128().is_some_and(|n| n % 2 != 0);
            return if impar { Ok(self.abs().raiz_n(n)?.negado()) } else { Err(Error::Invalida) };
        }
        let r = self.elevado(&Num::entero(1).entre(n)?)?;
        // Si la raíz es un entero exacto, sin colas de nueves.
        let cerca = r.sumar(&Num::leer("0.5").unwrap_or_default())?.truncado();
        if n.es_entero() && cerca.elevado(n)? == *self {
            return Ok(cerca);
        }
        Ok(r)
    }

    /// Un resultado que solo es ruido de redondeo es cero (seno de 180°).
    fn limpio(self) -> Num {
        if !self.es_cero() && self.magnitud() < -(PRECISION as i32) + 4 { Num::cero() } else { self }
    }

    /// El mismo ángulo entre -π y π.
    fn reducido(&self) -> Resultado {
        if self.magnitud() > 30 {
            return Err(Error::Invalida);
        }
        let vuelta = Num::pi().por(&Num::entero(2))?;
        let n = self.entre(&vuelta)?.sumar(&Num::leer("0.5").unwrap_or_default())?.piso()?;
        self.restar(&n.por(&vuelta)?)
    }

    /// Serie de seno o coseno: cada término es el anterior por -x²/(k·(k+1)).
    fn serie(x2: &Num, primero: Num, mut k: i64) -> Resultado {
        let (mut suma, mut termino) = (primero.clone(), primero);
        for _ in 0..80 {
            termino = termino.por(x2)?.entre(&Num::entero(k * (k + 1)))?.negado();
            k += 2;
            if termino.es_cero() || termino.magnitud() < -(PRECISION as i32) - 3 {
                break;
            }
            suma = suma.sumar(&termino)?;
        }
        Ok(suma)
    }

    pub fn seno(&self) -> Resultado {
        let x = self.reducido()?;
        Ok(Num::serie(&x.por(&x)?, x.clone(), 2)?.limpio())
    }
    pub fn coseno(&self) -> Resultado {
        let x = self.reducido()?;
        Ok(Num::serie(&x.por(&x)?, Num::entero(1), 1)?.limpio())
    }
    pub fn tangente(&self) -> Resultado {
        let c = self.coseno()?;
        if c.es_cero() {
            return Err(Error::Invalida);
        }
        Ok(self.seno()?.entre(&c)?.limpio())
    }

    pub fn arcotangente(&self) -> Resultado {
        if self.es_cero() {
            return Ok(Num::cero());
        }
        let medio_pi = Num::pi().entre(&Num::entero(2))?;
        if self.abs().comparar(&Num::entero(1)) == Ordering::Greater {
            let r = medio_pi.restar(&Num::entero(1).entre(&self.abs())?.arcotangente()?)?;
            return Ok(if self.neg { r.negado() } else { r });
        }
        // Se achica el ángulo a un octavo para que la serie converja rápido.
        let mut x = self.clone();
        for _ in 0..3 {
            x = x.entre(&Num::entero(1).sumar(&Num::entero(1).sumar(&x.por(&x.clone())?)?.raiz()?)?)?;
        }
        let x2 = x.por(&x.clone())?;
        let (mut suma, mut potencia) = (x.clone(), x);
        for n in 1..80 {
            potencia = potencia.por(&x2)?.negado();
            if potencia.es_cero() || potencia.magnitud() < -(PRECISION as i32) - 3 {
                break;
            }
            suma = suma.sumar(&potencia.entre(&Num::entero(2 * n + 1))?)?;
        }
        suma.por(&Num::entero(8))
    }

    pub fn arcoseno(&self) -> Resultado {
        let uno = Num::entero(1);
        match self.abs().comparar(&uno) {
            Ordering::Greater => Err(Error::Invalida),
            Ordering::Equal => {
                let r = Num::pi().entre(&Num::entero(2))?;
                Ok(if self.neg { r.negado() } else { r })
            }
            Ordering::Less => self.entre(&uno.restar(&self.por(self)?)?.raiz()?)?.arcotangente(),
        }
    }
    pub fn arcocoseno(&self) -> Resultado {
        Ok(Num::pi().entre(&Num::entero(2))?.restar(&self.arcoseno()?)?.limpio())
    }

    /// (e^x ± e^-x) / 2
    fn hiperbolica(&self, signo: i64) -> Resultado {
        let a = self.exp()?;
        let b = Num::entero(1).entre(&a)?;
        a.sumar(&b.por(&Num::entero(signo))?)?.entre(&Num::entero(2))
    }
    pub fn senh(&self) -> Resultado {
        self.hiperbolica(-1)
    }
    pub fn cosh(&self) -> Resultado {
        self.hiperbolica(1)
    }
    pub fn tanh(&self) -> Resultado {
        if self.magnitud() > 3 {
            return Ok(Num::entero(if self.neg { -1 } else { 1 }));
        }
        self.senh()?.entre(&self.cosh()?)
    }
    pub fn arcsenh(&self) -> Resultado {
        let r = self.abs().sumar(&self.por(self)?.sumar(&Num::entero(1))?.raiz()?)?.ln()?;
        Ok(if self.neg { r.negado() } else { r })
    }
    pub fn arccosh(&self) -> Resultado {
        if self.comparar(&Num::entero(1)) == Ordering::Less {
            return Err(Error::Invalida);
        }
        self.sumar(&self.por(self)?.restar(&Num::entero(1))?.raiz()?)?.ln()
    }
    pub fn arctanh(&self) -> Resultado {
        let uno = Num::entero(1);
        if self.abs().comparar(&uno) != Ordering::Less {
            return Err(Error::Invalida);
        }
        uno.sumar(self)?.entre(&uno.restar(self)?)?.ln()?.entre(&Num::entero(2))
    }

    pub fn factorial(&self) -> Resultado {
        if self.es_entero() {
            let n = self.como_i128().ok_or(Error::Desbordamiento)?;
            if n < 0 {
                return Err(Error::Invalida);
            }
            if n > 3248 {
                return Err(Error::Desbordamiento);
            }
            let mut r = Num::entero(1);
            for k in 2..=n as i64 {
                r = r.por(&Num::entero(k))?;
            }
            return Ok(r);
        }
        // Con decimales es la función gamma (aproximación de Lanczos).
        let x = self.a_f64();
        if x > 170.0 {
            return Err(Error::Desbordamiento);
        }
        Num::de_f64(gamma(x + 1.0))
    }

    /// Con como mucho `cifras` cifras significativas (para mostrar).
    fn redondeado(&self, cifras: usize) -> Num {
        if self.d.len() <= cifras {
            return self.clone();
        }
        let sobran = self.d.len() - cifras;
        let mut d = self.d[sobran..].to_vec();
        if self.d[sobran - 1] >= 5 {
            d = sumar_cifras(&d, &[1]);
        }
        Num::crear(self.neg, d, self.exp + sobran as i32).unwrap_or_else(|_| self.clone())
    }

    /// Como lo muestra la calculadora. `miles` puede ser `None`; `cientifica` fuerza la notación.
    pub fn mostrar(&self, cifras: usize, coma: char, miles: Option<char>, cientifica: bool) -> String {
        let n = self.redondeado(cifras);
        if n.es_cero() {
            return "0".into();
        }
        let letras: String = n.d.iter().rev().map(|c| (b'0' + c) as char).collect();
        let grado = n.magnitud();
        let signo = if n.neg { "-" } else { "" };
        if cientifica || grado >= cifras as i32 || (grado < 0 && (-grado - 1) as usize + letras.len() > cifras) {
            let (primera, resto) = letras.split_at(1);
            return format!("{signo}{primera}{coma}{resto}e{}{}", if grado < 0 { '-' } else { '+' }, grado.abs());
        }
        let (entera, decimal) = if grado < 0 {
            ("0".to_string(), "0".repeat((-grado - 1) as usize) + &letras)
        } else {
            let corte = grado as usize + 1;
            match letras.len() > corte {
                true => (letras[..corte].to_string(), letras[corte..].to_string()),
                false => (letras.clone() + &"0".repeat(corte - letras.len()), String::new()),
            }
        };
        let entera = agrupar(&entera, 3, miles);
        if decimal.is_empty() { format!("{signo}{entera}") } else { format!("{signo}{entera}{coma}{decimal}") }
    }

    /// Para volver a leerlo tal cual (portapapeles e historial).
    pub fn texto(&self) -> String {
        self.mostrar(PRECISION, '.', None, false)
    }
}

/// Separa las cifras de a `n` desde la derecha.
pub fn agrupar(cifras: &str, n: usize, separador: Option<char>) -> String {
    let Some(sep) = separador else { return cifras.to_string() };
    let mut salida = String::with_capacity(cifras.len() + cifras.len() / n);
    for (i, c) in cifras.chars().enumerate() {
        if i > 0 && (cifras.len() - i) % n == 0 {
            salida.push(sep);
        }
        salida.push(c);
    }
    salida
}

fn gamma(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    let x = x - 1.0;
    let t = x + G + 0.5;
    let a = C.iter().enumerate().skip(1).fold(C[0], |a, (i, c)| a + c / (x + i as f64));
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn n(s: &str) -> Num {
        Num::leer(s).unwrap()
    }

    fn ver(r: Resultado) -> String {
        r.unwrap().mostrar(32, '.', None, false)
    }

    #[test]
    fn leer_y_mostrar() {
        for s in ["0", "1", "-12.5", "1000000", "0.000001", "123456789.987654321"] {
            assert_eq!(n(s).mostrar(32, '.', None, false), s);
        }
        assert_eq!(n("1234567.5").mostrar(16, ',', Some('.'), false), "1.234.567,5");
        assert_eq!(n("1e16").mostrar(16, ',', Some('.'), false), "1,e+16");
        assert_eq!(n("-2.5e-20").mostrar(16, ',', None, false), "-2,5e-20");
        assert_eq!(n("12345").mostrar(16, '.', None, true), "1.2345e+4");
        assert_eq!(Num::leer("1.e+3"), Num::leer("1000"));
        assert_eq!(Num::leer("x"), None);
    }

    #[test]
    fn cuentas_exactas() {
        assert_eq!(ver(n("0.1").sumar(&n("0.2"))), "0.3");
        assert_eq!(ver(n("1").entre(&n("3")).and_then(|t| t.por(&n("3")))), "1");
        assert_eq!(ver(n("10").restar(&n("10.5"))), "-0.5");
        assert_eq!(ver(n("99999999999999999999").por(&n("99999999999999999999"))), "9.9999999999999999998e+39");
        assert_eq!(ver(n("1").entre(&n("7"))), "0.14285714285714285714285714285714");
        assert_eq!(n("1").entre(&n("0")), Err(Error::DivisionPorCero));
        assert_eq!(ver(n("1e30").sumar(&n("1")).and_then(|t| t.restar(&n("1e30")))), "1");
        assert_eq!(n("-3").comparar(&n("2")), std::cmp::Ordering::Less);
        assert_eq!(n("-30").comparar(&n("-4")), std::cmp::Ordering::Less);
    }

    #[test]
    fn raices_y_potencias() {
        assert_eq!(ver(n("2").raiz()), "1.4142135623730950488016887242097");
        assert_eq!(ver(n("144").raiz()), "12");
        assert_eq!(ver(n("27").raiz_n(&n("3"))), "3");
        assert_eq!(ver(n("-8").raiz_n(&n("3"))), "-2");
        assert_eq!(ver(n("2").elevado(&n("10"))), "1024");
        assert_eq!(ver(n("2").elevado(&n("-2"))), "0.25");
        assert_eq!(ver(n("2").elevado(&n("0.5"))), "1.4142135623730950488016887242097");
        assert_eq!(n("-4").raiz(), Err(Error::Invalida));
        assert_eq!(n("10").elevado(&n("20000")), Err(Error::Desbordamiento));
    }

    #[test]
    fn exponencial_y_logaritmos() {
        assert_eq!(ver(n("1").exp()), "2.7182818284590452353602874713527");
        assert_eq!(ver(n("10").ln()), "2.3025850929940456840179914546844");
        assert_eq!(ver(n("1000").log10()), "3");
        assert_eq!(ver(n("2").log10()), "0.30102999566398119521373889472449");
        assert_eq!(ver(Num::e().ln()), "1");
        assert_eq!(n("0").ln(), Err(Error::Invalida));
    }

    #[test]
    fn trigonometria() {
        let grados = |g: &str| n(g).por(&Num::pi()).unwrap().entre(&n("180")).unwrap();
        assert_eq!(ver(grados("30").seno()), "0.5");
        assert_eq!(ver(grados("180").seno()), "0");
        assert_eq!(ver(grados("90").coseno()), "0");
        assert_eq!(ver(grados("45").tangente()), "1");
        assert_eq!(grados("90").tangente(), Err(Error::Invalida));
        assert_eq!(ver(n("1").seno()), "0.8414709848078965066525023216303");
        assert_eq!(ver(n("1").arcotangente().and_then(|a| a.por(&n("4")))), ver(Ok(Num::pi())));
        assert_eq!(ver(n("0.5").arcoseno().and_then(|a| a.por(&n("6")))), ver(Ok(Num::pi())));
        assert_eq!(n("2").arcoseno(), Err(Error::Invalida));
    }

    #[test]
    fn factorial_y_redondeos() {
        assert_eq!(ver(n("5").factorial()), "120");
        assert_eq!(ver(n("30").factorial()), "2.6525285981219105863630848e+32");
        assert!(ver(n("0.5").factorial()).starts_with("0.88622692545275"));
        assert_eq!(n("-1").factorial(), Err(Error::Invalida));
        assert_eq!(n("10000").factorial(), Err(Error::Desbordamiento));
        assert_eq!(ver(n("-2.5").piso()), "-3");
        assert_eq!(ver(n("-2.5").techo()), "-2");
        assert_eq!(n("-12345").como_i128(), Some(-12345));
        assert_eq!(n("1.5").como_i128(), None);
    }
}
