//! Lo que se puede hacer con un proceso: las opciones del menú y los botones.
use crate::sistema::info::{ancha, pcwstr};
use crate::sistema::nt;
use windows::Win32::UI::Controls::*;
use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE, HWND, LUID};
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, IDispatch, IServiceProvider};
use windows::Win32::System::Diagnostics::Debug::{MiniDumpWithFullMemory, MiniDumpWriteDump};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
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

/// Ruta completa de un archivo de System32. Por el nombre solo, Windows miraría antes ajustes del
/// usuario (App Paths, asociaciones) que otro programa puede cambiar, y esta app suele correr con permisos.
pub fn del_sistema(nombre: &str) -> String {
    let mut b = [0u16; 260];
    let largo = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    format!(r"{}\{nombre}", String::from_utf16_lossy(&b[..largo]))
}

/// Abre un programa de Windows; a diferencia de `Command`, deja que pida permisos si los necesita.
pub fn lanzar(programa: &str, parametros: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(del_sistema(programa)), &HSTRING::from(parametros), None, SW_SHOWNORMAL);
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
        // El segundo hace falta para poner un programa en "Tiempo real".
        for privilegio in [SE_DEBUG_NAME, SE_INC_BASE_PRIORITY_NAME] {
            let mut luid = LUID::default();
            if LookupPrivilegeValueW(None, privilegio, &mut luid).is_ok() {
                let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
                let _ = AdjustTokenPrivileges(token, false, Some(&p), 0, None, None);
            }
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

pub const PRIORIDADES: [(&str, PROCESS_CREATION_FLAGS); 6] = [
    ("Tiempo real", REALTIME_PRIORITY_CLASS),
    ("Alta", HIGH_PRIORITY_CLASS),
    ("Por encima de lo normal", ABOVE_NORMAL_PRIORITY_CLASS),
    ("Normal", NORMAL_PRIORITY_CLASS),
    ("Por debajo de lo normal", BELOW_NORMAL_PRIORITY_CLASS),
    ("Baja", IDLE_PRIORITY_CLASS),
];

pub fn prioridad(pid: u32) -> Option<PROCESS_CREATION_FLAGS> {
    let p = abrir(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let clase = unsafe { GetPriorityClass(p.0) };
    (clase != 0).then_some(PROCESS_CREATION_FLAGS(clase))
}

pub fn cambiar_prioridad(pid: u32, clase: PROCESS_CREATION_FLAGS) -> Result<()> {
    let p = abrir(pid, PROCESS_SET_INFORMATION)?;
    unsafe { SetPriorityClass(p.0, clase) }
}

/// (procesadores que puede usar, procesadores que hay), como máscaras de bits.
pub fn afinidad(pid: u32) -> Option<(usize, usize)> {
    let p = abrir(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let (mut propia, mut sistema) = (0usize, 0usize);
    unsafe { GetProcessAffinityMask(p.0, &mut propia, &mut sistema).ok()? };
    (propia != 0).then_some((propia, sistema))
}

pub fn cambiar_afinidad(pid: u32, mascara: usize) -> Result<()> {
    let p = abrir(pid, PROCESS_SET_INFORMATION)?;
    unsafe { SetProcessAffinityMask(p.0, mascara) }
}

fn dato_de_token(token: HANDLE, clase: TOKEN_INFORMATION_CLASS) -> Option<u32> {
    let mut v = 0u32;
    let mut largo = 0;
    unsafe { GetTokenInformation(token, clase, Some((&raw mut v).cast()), 4, &mut largo).ok()? };
    Some(v)
}

/// `Some(activada)` si el programa admite la virtualización de UAC.
pub fn virtualizacion(pid: u32) -> Option<bool> {
    let p = abrir(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(p.0, TOKEN_QUERY, &mut token).ok()?;
        let admite = dato_de_token(token, TokenVirtualizationAllowed);
        let activada = dato_de_token(token, TokenVirtualizationEnabled);
        let _ = CloseHandle(token);
        (admite? != 0).then_some(activada? != 0)
    }
}

pub fn cambiar_virtualizacion(pid: u32, activar: bool) -> Result<()> {
    let p = abrir(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(p.0, TOKEN_QUERY | TOKEN_ADJUST_DEFAULT, &mut token)?;
        let v = activar as u32;
        let r = SetTokenInformation(token, TokenVirtualizationEnabled, (&raw const v).cast(), 4);
        let _ = CloseHandle(token);
        r
    }
}

/// El proceso y todos los que salieron de él. Un hijo nunca es anterior a su padre: así no engaña un PID reutilizado.
pub fn arbol(muestras: &[nt::Muestra], pid: u32) -> Vec<u32> {
    let mut lista: Vec<(u32, i64)> = muestras.iter().filter(|m| m.pid == pid).map(|m| (m.pid, m.creado)).collect();
    let mut i = 0;
    while i < lista.len() {
        let (padre, creado) = lista[i];
        for m in muestras {
            if m.padre == padre && m.creado >= creado && m.pid != 0 && !lista.iter().any(|x| x.0 == m.pid) {
                lista.push((m.pid, m.creado));
            }
        }
        i += 1;
    }
    lista.into_iter().map(|x| x.0).collect()
}

/// Pregunta antes de algo delicado, con el botón nombrado como la acción.
pub fn preguntar(ventana: HWND, pregunta: &str, detalle: &str, accion: &str) -> bool {
    let (pregunta, detalle, accion) = (HSTRING::from(pregunta), HSTRING::from(detalle), HSTRING::from(accion));
    let boton = TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: PCWSTR(accion.as_ptr()) };
    let c = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: ventana,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: w!("Administrador de tareas"),
        pszMainInstruction: PCWSTR(pregunta.as_ptr()),
        pszContent: PCWSTR(detalle.as_ptr()),
        cButtons: 1,
        pButtons: &boton,
        nDefaultButton: IDCANCEL.0,
        ..Default::default()
    };
    let mut pulsado = 0;
    unsafe { TaskDialogIndirect(&c, Some(&mut pulsado), None, None).is_ok() && pulsado == 100 }
}

pub fn aviso(ventana: HWND, titulo: &str, texto: &str) {
    unsafe {
        MessageBoxW(Some(ventana), &HSTRING::from(texto), &HSTRING::from(titulo), MB_OK | MB_ICONINFORMATION);
    }
}

pub fn confirmar(ventana: HWND, titulo: &str, texto: &str) -> bool {
    unsafe { MessageBoxW(Some(ventana), &HSTRING::from(texto), &HSTRING::from(titulo), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES }
}
