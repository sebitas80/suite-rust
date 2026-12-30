//! Lanzador sin permisos del Administrador de tareas: pide a Windows que corra la tarea programada
//! que instaló el instalador (con privilegios altos, así no sale la pregunta de permisos).
//! Recibe y descarta argumentos: con IFEO, Windows le pasa la ruta de taskmgr.exe.
#![windows_subsystem = "windows"]

use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, w};

const TAREA: &str = "SuiteRustAdministradorDeTareas";
const SIN_VENTANA: u32 = 0x0800_0000; // CREATE_NO_WINDOW

fn main() {
    // Este proceso lo abrió la persona: le pasa a la ventana que viene el derecho a quedar adelante.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let mut b = [0u16; 260];
    let largo = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    let system32 = String::from_utf16_lossy(&b[..largo]);
    let corrio = Command::new(format!(r"{system32}\schtasks.exe"))
        .args(["/run", "/tn", TAREA])
        .creation_flags(SIN_VENTANA)
        .status()
        .is_ok_and(|s| s.success());
    // Sin la tarea (instalación rota) se abre igual, preguntando: que nunca falte un administrador.
    if !corrio
        && let Ok(yo) = std::env::current_exe()
        && let Some(carpeta) = yo.parent()
    {
        let destino = HSTRING::from(carpeta.join("tareas.exe").as_os_str());
        unsafe {
            ShellExecuteW(None, w!("open"), &destino, None, None, SW_SHOWNORMAL);
        }
    }
}
