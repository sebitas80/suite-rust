//! Cuentas con fechas (calendario gregoriano).

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Fecha {
    pub anio: i32,
    pub mes: u32,
    pub dia: u32,
}

pub const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
pub const SEMANA: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];

pub fn dias_del_mes(anio: i32, mes: u32) -> u32 {
    match mes {
        2 if anio % 4 == 0 && (anio % 100 != 0 || anio % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Fecha {
    pub fn nueva(anio: i32, mes: u32, dia: u32) -> Fecha {
        Fecha { anio, mes, dia }
    }

    /// Días desde el 1/1/1970 (algoritmo de Howard Hinnant).
    pub fn numero(self) -> i64 {
        let a = i64::from(self.anio) - i64::from(self.mes <= 2);
        let era = a.div_euclid(400);
        let ae = a - era * 400;
        let m = i64::from(self.mes);
        let da = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.dia) - 1;
        let de = ae * 365 + ae / 4 - ae / 100 + da;
        era * 146_097 + de - 719_468
    }

    pub fn de_numero(n: i64) -> Fecha {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let de = z - era * 146_097;
        let ae = (de - de / 1460 + de / 36_524 - de / 146_096) / 365;
        let a = ae + era * 400;
        let da = de - (365 * ae + ae / 4 - ae / 100);
        let mp = (5 * da + 2) / 153;
        let dia = (da - (153 * mp + 2) / 5 + 1) as u32;
        let mes = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Fecha::nueva((a + i64::from(mes <= 2)) as i32, mes, dia)
    }

    /// 0 = lunes.
    pub fn dia_de_semana(self) -> usize {
        (self.numero() + 3).rem_euclid(7) as usize
    }

    /// Suma meses; si el día no existe en el mes destino, queda el último.
    pub fn mas_meses(self, n: i64) -> Fecha {
        let total = i64::from(self.anio) * 12 + i64::from(self.mes - 1) + n;
        let (anio, mes) = (total.div_euclid(12) as i32, total.rem_euclid(12) as u32 + 1);
        Fecha::nueva(anio, mes, self.dia.min(dias_del_mes(anio, mes)))
    }

    pub fn mas_dias(self, n: i64) -> Fecha {
        Fecha::de_numero(self.numero() + n)
    }

    /// "miércoles, 30 de diciembre de 2026"
    pub fn larga(self) -> String {
        format!("{}, {} de {} de {}", SEMANA[self.dia_de_semana()], self.dia, MESES[self.mes as usize - 1], self.anio)
    }

    pub fn corta(self) -> String {
        format!("{}/{}/{}", self.dia, self.mes, self.anio)
    }
}

/// Años, meses, semanas y días completos entre dos fechas (en cualquier orden).
pub fn diferencia(a: Fecha, b: Fecha) -> (i64, i64, i64, i64) {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let mut meses = i64::from(b.anio - a.anio) * 12 + i64::from(b.mes) - i64::from(a.mes);
    if a.mas_meses(meses) > b {
        meses -= 1;
    }
    let resto = b.numero() - a.mas_meses(meses).numero();
    (meses / 12, meses % 12, resto / 7, resto % 7)
}

fn plural(n: i64, uno: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { varios })
}

/// El resultado como lo escribe la calculadora, y el total de días (si no es lo mismo).
pub fn texto_diferencia(a: Fecha, b: Fecha) -> (String, Option<String>) {
    let total = (b.numero() - a.numero()).abs();
    if total == 0 {
        return ("Fechas iguales".into(), None);
    }
    let (anios, meses, semanas, dias) = diferencia(a, b);
    let partes: Vec<String> = [(anios, "año", "años"), (meses, "mes", "meses"), (semanas, "semana", "semanas"), (dias, "día", "días")]
        .iter()
        .filter(|p| p.0 > 0)
        .map(|p| plural(p.0, p.1, p.2))
        .collect();
    let detalle = partes.join(", ");
    let en_dias = plural(total, "día", "días");
    if detalle == en_dias { (detalle, None) } else { (detalle, Some(en_dias)) }
}

/// Primero los años, después los meses y por último los días, como la de Windows.
pub fn sumar(f: Fecha, signo: i64, anios: i64, meses: i64, dias: i64) -> Fecha {
    f.mas_meses(signo * anios * 12).mas_meses(signo * meses).mas_dias(signo * dias)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn f(a: i32, m: u32, d: u32) -> Fecha {
        Fecha::nueva(a, m, d)
    }

    #[test]
    fn numeros_y_dia_de_semana() {
        assert_eq!(f(1970, 1, 1).numero(), 0);
        assert_eq!(f(2026, 12, 30).dia_de_semana(), 2);
        for n in [-800_000, -1, 0, 59, 365, 19_000, 2_932_896] {
            assert_eq!(Fecha::de_numero(n).numero(), n);
        }
        assert_eq!(f(2024, 2, 28).mas_dias(1), f(2024, 2, 29));
        assert_eq!(f(2024, 1, 31).mas_meses(1), f(2024, 2, 29));
        assert_eq!(f(2025, 1, 15).mas_meses(-2), f(2024, 11, 15));
        assert_eq!(f(2026, 12, 30).larga(), "miércoles, 30 de diciembre de 2026");
    }

    #[test]
    fn diferencias() {
        assert_eq!(diferencia(f(2025, 1, 1), f(2026, 3, 9)), (1, 2, 1, 1));
        assert_eq!(diferencia(f(2026, 3, 9), f(2025, 1, 1)), (1, 2, 1, 1));
        assert_eq!(diferencia(f(2024, 1, 31), f(2024, 3, 1)), (0, 1, 0, 1));
        assert_eq!(texto_diferencia(f(2026, 1, 1), f(2026, 1, 1)).0, "Fechas iguales");
        assert_eq!(texto_diferencia(f(2026, 1, 1), f(2026, 1, 3)), ("2 días".into(), None));
        assert_eq!(texto_diferencia(f(2026, 1, 1), f(2026, 2, 2)), ("1 mes, 1 día".into(), Some("32 días".into())));
    }

    #[test]
    fn sumas() {
        assert_eq!(sumar(f(2024, 2, 29), 1, 1, 0, 1), f(2025, 3, 1));
        assert_eq!(sumar(f(2026, 3, 15), -1, 0, 1, 20), f(2026, 1, 26));
    }
}
