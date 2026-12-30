//! Lo que se puede hacer con un proceso: las opciones del menú y los botones.
use crate::sistema::info::{ancha, pcwstr};
use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE, HWND};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::Debug::{MiniDumpWithFullMemory, MiniDumpWriteDump};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Result, w};

struct Proceso(HANDLE);

impl Drop for Proceso {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn abrir(pid: u32, acceso: PROCESS_ACCESS_RIGHTS) -> Result<Proceso> {
    unsafe { OpenProcess(acceso, false, pid).map(Proceso) }
}

/// Si es crítico, terminarlo cuelga Windows.
pub fn es_critico(pid: u32) -> bool {
    let Ok(p) = abrir(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return false };
    let mut si = BOOL(0);
    unsafe { IsProcessCritical(p.0, &mut si).is_ok() && si.as_bool() }
}

pub fn terminar(pid: u32) -> Result<()> {
    let p = abrir(pid, PROCESS_TERMINATE)?;
    unsafe { TerminateProcess(p.0, 1) }
}

pub fn eficiencia(pid: u32, activar: bool) -> Result<()> {
    let p = abrir(pid, PROCESS_SET_INFORMATION)?;
    let estado = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if activar { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    unsafe {
        SetProcessInformation(p.0, ProcessPowerThrottling, (&raw const estado).cast(), size_of_val(&estado) as u32)?;
        SetPriorityClass(p.0, if activar { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS })
    }
}

/// Volcado completo de memoria en la carpeta temporal. Devuelve la ruta.
pub fn volcado(pid: u32, exe: &str) -> Result<std::path::PathBuf> {
    let p = abrir(pid, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_DUP_HANDLE)?;
    let base = std::path::Path::new(exe).file_stem().and_then(|s| s.to_str()).unwrap_or("proceso");
    let carpeta = std::env::temp_dir();
    let mut ruta = carpeta.join(format!("{base}.DMP"));
    let mut n = 2;
    while ruta.exists() {
        ruta = carpeta.join(format!("{base} ({n}).DMP"));
        n += 1;
    }
    unsafe {
        let archivo = CreateFileW(&HSTRING::from(ruta.as_os_str()), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, None)?;
        let r = MiniDumpWriteDump(p.0, pid, archivo, MiniDumpWithFullMemory, None, None, None);
        let _ = CloseHandle(archivo);
        if r.is_err() {
            let _ = std::fs::remove_file(&ruta);
        }
        r?;
    }
    Ok(ruta)
}

pub fn abrir_ubicacion(ruta: &str) {
    let w = ancha(ruta);
    unsafe {
        let lista = ILCreateFromPathW(pcwstr(&w));
        if !lista.is_null() {
            let _ = SHOpenFolderAndSelectItems(lista, None, 0);
            ILFree(Some(lista));
        }
    }
}

/// Abre un programa de Windows; a diferencia de `Command`, deja que pida permisos si los necesita.
pub fn lanzar(programa: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(programa), None, None, SW_SHOWNORMAL);
    }
}

pub fn buscar_en_linea(exe: &str, nombre: &str) {
    let consulta: String = format!("{exe} {nombre}")
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    let url = HSTRING::from(format!("https://www.bing.com/search?q={consulta}"));
    unsafe {
        ShellExecuteW(None, w!("open"), &url, None, None, SW_SHOWNORMAL);
    }
}

pub fn propiedades(ruta: &str, ventana: HWND) {
    let archivo = ancha(ruta);
    let mut s = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_INVOKEIDLIST,
        hwnd: ventana,
        lpVerb: w!("properties"),
        lpFile: pcwstr(&archivo),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        let _ = ShellExecuteExW(&mut s);
    }
}

pub fn aviso(ventana: HWND, titulo: &str, texto: &str) {
    unsafe {
        MessageBoxW(Some(ventana), &HSTRING::from(texto), &HSTRING::from(titulo), MB_OK | MB_ICONINFORMATION);
    }
}

pub fn confirmar(ventana: HWND, titulo: &str, texto: &str) -> bool {
    unsafe { MessageBoxW(Some(ventana), &HSTRING::from(texto), &HSTRING::from(titulo), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES }
}

/// El cuadro "Ejecutar" de Windows (el mismo que abre Win+R).
pub fn ejecutar_tarea(ventana: HWND) {
    #[link(name = "shell32", kind = "raw-dylib")]
    unsafe extern "system" {
        // RunFileDlg no está documentada; se exporta por número desde Windows 95.
        #[link_ordinal(61)]
        fn RunFileDlg(owner: HWND, icon: HICON, dir: *const u16, title: *const u16, desc: *const u16, flags: u32);
    }
    let titulo = ancha("Crear nueva tarea");
    let texto = ancha("Escriba el nombre del programa, carpeta, documento o recurso de Internet que desea abrir con Windows.");
    unsafe {
        RunFileDlg(ventana, HICON::default(), std::ptr::null(), titulo.as_ptr(), texto.as_ptr(), 0);
    }
}
