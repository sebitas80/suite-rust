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

}
