//! Leer y guardar respetando la codificación, y la sesión que se recupera al volver a abrir.
//! La sesión va en `%LOCALAPPDATA%\SuiteRust\Bloc` (o donde diga `SUITE_DATOS`, para las pruebas).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{FALSE, TRUE};
use windows::Win32::Globalization::{GetACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte};
use windows::Win32::Storage::FileSystem::{REPLACE_FILE_FLAGS, ReplaceFileW};
use windows::core::{BOOL, HSTRING, PCSTR};

/// Más grande que esto no se abre: entero en memoria dejaría la app sin responder.
const MAXIMO: u64 = 256 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Codificacion {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Ansi,
}

impl Codificacion {
    const TODAS: [Codificacion; 5] = [Codificacion::Utf8, Codificacion::Utf8Bom, Codificacion::Utf16Le, Codificacion::Utf16Be, Codificacion::Ansi];

    pub fn nombre(self) -> &'static str {
        match self {
            Codificacion::Utf8 => "UTF-8",
            Codificacion::Utf8Bom => "UTF-8 con BOM",
            Codificacion::Utf16Le => "UTF-16 LE",
            Codificacion::Utf16Be => "UTF-16 BE",
            Codificacion::Ansi => "ANSI",
        }
    }
    fn numero(self) -> usize {
        Self::TODAS.iter().position(|&c| c == self).unwrap_or(0)
    }
}

/// La página de códigos "ANSI" del sistema; si Windows usa UTF-8, la occidental de siempre.
fn pagina() -> u32 {
    match unsafe { GetACP() } {
        65001 => 1252,
        p => p,
    }
}
