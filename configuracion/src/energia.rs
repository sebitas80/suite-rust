//! Sistema › Energía y batería: planes de energía, modo de energía, pantalla y suspensión.
use crate::cambios;
use crate::filas::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::*;
use windows::core::{GUID, s, w};

