//! La sección Sistema.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::{audio, energia, pantalla};
use kit::shell;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const CV: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const AVANZADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const NOTIFICACIONES: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const ALMACEN: &str = r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy";

fn equipo(ruta: &str, nombre: &str) -> String {
    cambios::leer_texto(Raiz::Equipo, ruta, nombre).unwrap_or_default().trim().to_string()
}

pub fn nombre_del_equipo() -> String {
    let mut n = [0u16; 256];
    let mut largo = n.len() as u32;
    unsafe {
        let _ = GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(n.as_mut_ptr())), &mut largo);
    }
    String::from_utf16_lossy(&n[..largo as usize])
}
