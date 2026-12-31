//! Leer y guardar respetando la codificación, y la sesión que se recupera al volver a abrir.
//! La sesión va en `%LOCALAPPDATA%\SuiteRust\Bloc` (o donde diga `SUITE_DATOS`, para las pruebas).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{FALSE, TRUE};
use windows::Win32::Globalization::{GetACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte};
use windows::Win32::Storage::FileSystem::{REPLACE_FILE_FLAGS, ReplaceFileW};
use windows::core::{BOOL, HSTRING, PCSTR};

