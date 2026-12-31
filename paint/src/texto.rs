//! El texto se escribe con GDI en una máscara de cobertura, y así queda en la imagen como se ve.
use crate::mascara::Mascara;
use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::core::HSTRING;

