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

fn compilacion() -> (u32, u32) {
    let b = equipo(CV, "CurrentBuild").parse().unwrap_or(0);
    (b, cambios::leer_u32(Raiz::Equipo, CV, "UBR").unwrap_or(0))
}

/// "Windows 11 Pro": el registro sigue diciendo 10 en Windows 11.
pub fn edicion() -> String {
    let n = equipo(CV, "ProductName");
    if compilacion().0 >= 22000 { n.replace("Windows 10", "Windows 11") } else { n }
}

fn modelo() -> String {
    let ruta = r"SYSTEM\CurrentControlSet\Control\SystemInformation";
    let m = format!("{} {}", equipo(ruta, "SystemManufacturer"), equipo(ruta, "SystemProductName"));
    m.replace("System manufacturer System Product Name", "PC de escritorio").replace("To Be Filled By O.E.M.", "").trim().to_string()
}

fn procesador() -> String {
    equipo(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
}

fn memoria() -> String {
    let mut kb = 0u64;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        let _ = GetPhysicallyInstalledSystemMemory(&mut kb);
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    let gib = |b: u64| format!("{:.1} GB", b as f64 / f64::from(1 << 30)).replace('.', ",").replace(",0 GB", " GB");
    format!("{} ({} utilizable)", gib(kb * 1024), gib(m.ullTotalPhys))
}

/// Lo de arriba de la portada.
pub fn resumen() -> Vec<Fila> {
    vec![
        valor('\u{E7F8}', nombre_del_equipo(), modelo()),
        crate::filas::pagina('\u{E946}', edicion(), format!("{} · {}", procesador(), memoria()), "sistema/acercade"),
        crate::filas::pagina('\u{E895}', "Windows Update", "Buscar actualizaciones", "update"),
    ]
}
