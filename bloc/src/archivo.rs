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
