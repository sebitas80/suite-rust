//! Cuentas: tu información, el inicio de sesión y los demás usuarios.
use crate::cambios::{self, Raiz};
use crate::energia::{self, CONTRASENA_AL_DESPERTAR, SIN_SUBGRUPO};
use crate::filas::*;
use windows::Win32::NetworkManagement::NetManagement::*;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::WindowsProgramming::GetUserNameW;
use windows::core::{HSTRING, PCWSTR, PWSTR};

