//! Windows Update: buscar actualizaciones, el historial y las opciones.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::fondo;
use std::sync::Mutex;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::UpdateAgent::{IUpdateSession, UpdateSession};
use windows::core::BSTR;

