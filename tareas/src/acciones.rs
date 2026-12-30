//! Lo que se puede hacer con un proceso: las opciones del menú y los botones.
use crate::sistema::info::{ancha, pcwstr};
use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE, HWND, LUID};
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, IDispatch, IServiceProvider};
use windows::Win32::System::Diagnostics::Debug::{MiniDumpWithFullMemory, MiniDumpWriteDump};
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, HSTRING, Interface, PCWSTR, Result, w};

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

/// ¿Corre con permisos de administrador?
pub fn elevado() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut largo = 0;
        let ok = GetTokenInformation(token, TokenElevation, Some((&raw mut e).cast()), size_of_val(&e) as u32, &mut largo).is_ok();
        let _ = CloseHandle(token);
        ok && e.TokenIsElevated != 0
    }
}

/// Permite ver y finalizar procesos de otras cuentas, como hace el Administrador de tareas.
pub fn activar_depuracion() {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token).is_err() {
            return;
        }
        let mut luid = LUID::default();
        if LookupPrivilegeValueW(None, SE_DEBUG_NAME, &mut luid).is_ok() {
            let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
            let _ = AdjustTokenPrivileges(token, false, Some(&p), 0, None, None);
        }
        let _ = CloseHandle(token);
    }
}

/// Abre con los mismos permisos que la app (o pidiendo administrador). Si falla, Windows avisa.
pub fn con_mis_permisos(archivo: &str, parametros: &str, pedir_administrador: bool, ventana: HWND) -> bool {
    let (a, p) = (ancha(archivo), ancha(parametros));
    let mut s = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd: ventana,
        lpVerb: if pedir_administrador { w!("runas") } else { PCWSTR::null() },
        lpFile: pcwstr(&a),
        lpParameters: pcwstr(&p),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut s).is_ok() }
}

/// Se lo pide al escritorio (Explorer), que no es administrador: así lo que abre tampoco lo es.
fn desde_el_escritorio(archivo: &str, parametros: &str) -> Result<()> {
    unsafe {
        let ventanas: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut hwnd = 0;
        let vacio = VARIANT::default();
        let escritorio = ventanas.FindWindowSW(&VARIANT::from(0i32), &vacio, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let navegador: IShellBrowser = escritorio.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let fondo: IDispatch = navegador.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = fondo.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        shell.ShellExecute(&BSTR::from(archivo), &VARIANT::from(BSTR::from(parametros)), &vacio, &vacio, &VARIANT::from(SW_SHOWNORMAL.0))
    }
}

/// Abre como lo haría el usuario, sin pasarle los permisos de administrador de la app.
pub fn como_usuario(archivo: &str, parametros: &str, ventana: HWND) -> bool {
    // Sin escritorio, explorer.exe se abre directo: él mismo vuelve a arrancar sin permisos.
    let es_explorer = std::path::Path::new(archivo).file_stem().is_some_and(|n| n.eq_ignore_ascii_case("explorer"));
    if !elevado() || (es_explorer && unsafe { GetShellWindow() }.is_invalid()) {
        return con_mis_permisos(archivo, parametros, false, ventana);
    }
    desde_el_escritorio(archivo, parametros).is_ok()
}

pub fn buscar_en_linea(exe: &str, nombre: &str) {
    let consulta: String = format!("{exe} {nombre}")
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    como_usuario(&format!("https://www.bing.com/search?q={consulta}"), "", HWND::default());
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
