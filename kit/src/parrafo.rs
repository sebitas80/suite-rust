//! Texto de varias filas con cursor y selección (DirectWrite). Las posiciones van en unidades UTF-16.
use crate::lienzo::Rect;
use std::cell::RefCell;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Fuente {
    pub familia: String,
    pub tam: f32,
    pub negrita: bool,
    pub cursiva: bool,
}

/// Arma párrafos sin necesitar la ventana: sirve tanto al pintar como al mover el cursor.
pub struct Tipografo {
    dw: IDWriteFactory,
    formato: RefCell<Option<(Fuente, IDWriteTextFormat, f32)>>,
}

pub struct Parrafo {
    pub(crate) d: IDWriteTextLayout,
    /// Ancho de la fila más larga.
    pub ancho: f32,
    pub alto: f32,
    /// Posición donde empieza cada fila.
    filas: Vec<usize>,
}

impl Tipografo {
    pub fn nuevo() -> Result<Tipografo> {
        Ok(Tipografo { dw: unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? }, formato: RefCell::new(None) })
    }

    fn formato(&self, f: &Fuente) -> Result<(IDWriteTextFormat, f32)> {
        if let Some((de, formato, espacio)) = self.formato.borrow().as_ref()
            && de == f
        {
            return Ok((formato.clone(), *espacio));
        }
        unsafe {
            let peso = if f.negrita { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let estilo = if f.cursiva { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
            let formato = self.dw.CreateTextFormat(&HSTRING::from(&f.familia), None, peso, estilo, DWRITE_FONT_STRETCH_NORMAL, f.tam, w!("es-es"))?;
            let espacio = self.medir(&[b' ' as u16], &formato)?.widthIncludingTrailingWhitespace;
            // Los tabuladores de Windows: cada 8 espacios.
            let _ = formato.SetIncrementalTabStop((espacio * 8.0).max(1.0));
            *self.formato.borrow_mut() = Some((f.clone(), formato.clone(), espacio));
            Ok((formato, espacio))
        }
    }

    unsafe fn medir(&self, texto: &[u16], f: &IDWriteTextFormat) -> Result<DWRITE_TEXT_METRICS> {
        unsafe {
            let d = self.dw.CreateTextLayout(texto, f, 100_000.0, 100_000.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            d.GetMetrics(&mut m)?;
            Ok(m)
        }
    }

    /// Ancho de un carácter típico: para calcular cuántas filas ocupa un renglón sin armarlo.
    pub fn ancho_medio(&self, f: &Fuente) -> f32 {
        let Ok((formato, espacio)) = self.formato(f) else { return f.tam / 2.0 };
        let muestra: Vec<u16> = "abcdefghij klmnopqrst uvwxyz 0123".encode_utf16().collect();
        unsafe { self.medir(&muestra, &formato).map_or(espacio, |m| m.widthIncludingTrailingWhitespace / muestra.len() as f32) }
    }

    /// `ancho`: dónde cortar las filas; `None` = sin ajuste de línea.
    pub fn parrafo(&self, texto: &str, f: &Fuente, ancho: Option<f32>) -> Option<Parrafo> {
        let (formato, _) = self.formato(f).ok()?;
        let w: Vec<u16> = texto.encode_utf16().collect();
        unsafe {
            let d = self.dw.CreateTextLayout(&w, &formato, ancho.unwrap_or(100_000.0).max(1.0), 100_000.0).ok()?;
            d.SetWordWrapping(if ancho.is_some() { DWRITE_WORD_WRAPPING_EMERGENCY_BREAK } else { DWRITE_WORD_WRAPPING_NO_WRAP }).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            d.GetMetrics(&mut m).ok()?;
            let mut filas = vec![0];
            if m.lineCount > 1 {
                let mut medidas = vec![DWRITE_LINE_METRICS::default(); m.lineCount as usize];
                let mut n = 0;
                d.GetLineMetrics(Some(&mut medidas), &mut n).ok()?;
                let mut pos = 0;
                for fila in medidas.iter().take(n as usize - 1) {
                    pos += fila.length as usize;
                    filas.push(pos);
                }
            }
            Some(Parrafo { d, ancho: m.widthIncludingTrailingWhitespace, alto: m.height, filas })
        }
    }

    /// Las familias de letra instaladas, ordenadas.
    pub fn familias(&self) -> Vec<String> {
        let mut salida = Vec::new();
        unsafe {
            let mut coleccion = None;
            if self.dw.GetSystemFontCollection(&mut coleccion, false).is_err() {
                return salida;
            }
            let Some(coleccion) = coleccion else { return salida };
            for i in 0..coleccion.GetFontFamilyCount() {
                let Ok(nombres) = coleccion.GetFontFamily(i).and_then(|f| f.GetFamilyNames()) else { continue };
                let (mut indice, mut existe) = (0, false.into());
                let _ = nombres.FindLocaleName(w!("en-us"), &mut indice, &mut existe);
                if !existe.as_bool() {
                    indice = 0;
                }
                let Ok(largo) = nombres.GetStringLength(indice) else { continue };
                let mut texto = vec![0u16; largo as usize + 1];
                if nombres.GetString(indice, &mut texto).is_ok() {
                    salida.push(String::from_utf16_lossy(&texto[..largo as usize]));
                }
            }
        }
        salida.sort_by_key(|n| n.to_lowercase());
        salida.dedup();
        salida
    }
}

impl Parrafo {
    pub fn filas(&self) -> usize {
        self.filas.len()
    }

    /// Rectángulo (sin ancho) del cursor puesto antes de `i`. `atras`: si `i` cae justo en un corte de
    /// fila, se muestra al final de la anterior en vez de al principio de la siguiente.
    pub fn cursor(&self, i: usize, atras: bool) -> Rect {
        let (pos, detras) = if atras && i > 0 && self.filas.contains(&i) { (i - 1, true) } else { (i, false) };
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.d.HitTestTextPosition(pos as u32, detras, &mut x, &mut y, &mut m) };
        Rect::new(x, y, 0.0, m.height)
    }

    /// La posición más cercana al punto, y si quedó pegada al final de una fila.
    pub fn en(&self, x: f32, y: f32) -> (usize, bool) {
        let (mut detras, mut dentro, mut m) = (false.into(), false.into(), DWRITE_HIT_TEST_METRICS::default());
        let y = y.clamp(0.0, (self.alto - 1.0).max(0.0));
        if unsafe { self.d.HitTestPoint(x, y, &mut detras, &mut dentro, &mut m) }.is_err() {
            return (0, false);
        }
        let detras: windows::core::BOOL = detras;
        let pos = m.textPosition as usize + if detras.as_bool() { m.length as usize } else { 0 };
        (pos, detras.as_bool() && self.filas.contains(&pos))
    }

    /// Los rectángulos que cubren de `a` a `b` (uno por fila).
    pub fn rects(&self, a: usize, b: usize) -> Vec<Rect> {
        if b <= a {
            return Vec::new();
        }
        let mut medidas = vec![DWRITE_HIT_TEST_METRICS::default(); self.filas.len() + 2];
        let mut n = 0;
        let mut r = unsafe { self.d.HitTestTextRange(a as u32, (b - a) as u32, 0.0, 0.0, Some(&mut medidas), &mut n) };
        // Con texto de derecha a izquierda puede haber más de un trozo por fila.
        if r.is_err() && n as usize > medidas.len() {
            medidas.resize(n as usize, DWRITE_HIT_TEST_METRICS::default());
            r = unsafe { self.d.HitTestTextRange(a as u32, (b - a) as u32, 0.0, 0.0, Some(&mut medidas), &mut n) };
        }
        if r.is_err() {
            return Vec::new();
        }
        medidas.iter().take(n as usize).map(|m| Rect::new(m.left, m.top, m.width, m.height)).collect()
    }
}
