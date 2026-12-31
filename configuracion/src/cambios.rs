//! Todo lo que cambia algo en Windows pasa por acá. En las pruebas (`SUITE_DATOS`,
//! `SUITE_DISCRETO` o `SUITE_PRUEBA`) no se toca nada: se anota lo que se habría hecho y se
//! recuerda el valor, para que la app muestre lo mismo que mostraría de verdad.
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

