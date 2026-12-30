//! Números con los separadores que tenga configurados Windows.
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL, LOCALE_STHOUSAND};
use windows::core::PCWSTR;

pub struct Formato {
    decimal: char,
    miles: char,
}

fn separador(tipo: u32, defecto: char) -> char {
    let mut t = [0u16; 8];
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), tipo, Some(&mut t)) };
    if n > 1 { char::from_u32(t[0] as u32).unwrap_or(defecto) } else { defecto }
}

impl Formato {
    pub fn del_sistema() -> Formato {
        Formato { decimal: separador(LOCALE_SDECIMAL, ','), miles: separador(LOCALE_STHOUSAND, '.') }
    }

    /// Un decimal y separador de miles: 3.973,4
    pub fn un_decimal(&self, v: f64) -> String {
        let t = format!("{v:.1}");
        let (entero, decimal) = t.split_once('.').unwrap_or((&t, "0"));
        format!("{}{}{decimal}", self.agrupar(entero), self.decimal)
    }

    /// Entero con separador de miles: 196.680
    pub fn entero(&self, v: u64) -> String {
        self.agrupar(&v.to_string())
    }

    fn agrupar(&self, entero: &str) -> String {
        let mut grupos = String::new();
        for (i, c) in entero.chars().enumerate() {
            if i > 0 && (entero.len() - i) % 3 == 0 && c.is_ascii_digit() {
                grupos.push(self.miles);
            }
            grupos.push(c);
        }
        grupos
    }

    pub fn dos_decimales(&self, v: f64) -> String {
        format!("{v:.2}").replace('.', &self.decimal.to_string())
    }

    /// Como Windows: "0" a secas cuando redondea a cero.
    fn o_cero(&self, v: f64) -> String {
        if v < 0.05 { "0".into() } else { self.un_decimal(v) }
    }

    pub fn porcentaje(&self, v: f32) -> String {
        format!("{}%", self.o_cero(v as f64))
    }

    pub fn memoria(&self, bytes: u64) -> String {
        if bytes == 0 { "0 MB".into() } else { format!("{} MB", self.un_decimal(bytes as f64 / 1048576.0)) }
    }

    pub fn disco(&self, mbs: f32) -> String {
        format!("{} MB/s", self.o_cero(mbs as f64))
    }

    pub fn red(&self, mbps: f32) -> String {
        format!("{} Mbps", self.o_cero(mbps as f64))
    }
}
