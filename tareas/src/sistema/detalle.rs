//! Lo que la pestaña "Detalles" pregunta de cada proceso, una sola vez por proceso.
use std::collections::HashMap;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::*;
use windows::Win32::Storage::Packaging::Appx::GetPackageFullName;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::GetProcessDpiAwareness;
use windows::core::{PCWSTR, PWSTR};

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(proceso: HANDLE, clase: u32, datos: *mut std::ffi::c_void, largo: u32, devuelto: *mut u32) -> i32;
}

#[derive(Default)]
pub struct Detalle {
    pub arquitectura: &'static str,
    pub plataforma: &'static str,
    pub elevado: &'static str,
    pub virtualizacion: &'static str,
    pub dep: &'static str,
    pub ppp: &'static str,
    pub paquete: String,
}

fn arquitectura_de(maquina: u16) -> &'static str {
    match maquina {
        0x8664 => "x64",
        0x014C => "x86",
        0xAA64 => "ARM64",
        0x01C4 => "ARM",
        _ => "",
    }
}

pub fn de_proceso(pid: u32) -> Detalle {
    let mut d = Detalle::default();
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return d };

        let mut maquina = PROCESS_MACHINE_INFORMATION::default();
        if GetProcessInformation(h, ProcessMachineTypeInfo, (&raw mut maquina).cast(), size_of_val(&maquina) as u32).is_ok() {
            d.arquitectura = arquitectura_de(maquina.ProcessMachine.0);
        } else {
            // Windows 10: no existe la consulta anterior.
            let (mut propia, mut nativa) = (Default::default(), Default::default());
            if IsWow64Process2(h, &mut propia, Some(&mut nativa)).is_ok() {
                d.arquitectura = arquitectura_de(if propia.0 == 0 { nativa.0 } else { propia.0 });
            }
        }
        d.plataforma = match d.arquitectura {
            "x86" | "ARM" => "32 bits",
            "" => "",
            _ => "64 bits",
        };

        let mut token = HANDLE::default();
        if OpenProcessToken(h, TOKEN_QUERY, &mut token).is_ok() {
            let dato = |clase: TOKEN_INFORMATION_CLASS| -> Option<u32> {
                let mut v = 0u32;
                let mut largo = 0;
                GetTokenInformation(token, clase, Some((&raw mut v).cast()), 4, &mut largo).ok().map(|_| v)
            };
            d.elevado = match dato(TokenElevation) {
                Some(0) => "No",
                Some(_) => "Sí",
                None => "",
            };
            d.virtualizacion = match (dato(TokenVirtualizationAllowed), dato(TokenVirtualizationEnabled)) {
                (Some(0), _) => "No permitida",
                (Some(_), Some(0)) => "Deshabilitada",
                (Some(_), Some(_)) => "Habilitada",
                _ => "",
            };
            let _ = CloseHandle(token);
        }

        // En 64 bits la prevención de ejecución de datos no se puede desactivar.
        d.dep = if d.plataforma == "32 bits" {
            let mut banderas = PROCESS_DEP_FLAGS(0);
            let mut permanente = Default::default();
            match GetProcessDEPPolicy(h, &mut banderas.0, &mut permanente) {
                Ok(()) if banderas.0 == 0 => "Deshabilitada",
                Ok(()) if permanente.as_bool() => "Habilitada (permanente)",
                Ok(()) => "Habilitada",
                Err(_) => "",
            }
        } else if d.plataforma.is_empty() {
            ""
        } else {
            "Habilitada (permanente)"
        };

        d.ppp = match GetProcessDpiAwareness(Some(h)) {
            Ok(a) if a.0 == 0 => "No compatible",
            Ok(a) if a.0 == 1 => "Sistema",
            Ok(_) => "Por monitor",
            Err(_) => "",
        };

        let mut texto = [0u16; 256];
        let mut n = texto.len() as u32;
        if GetPackageFullName(h, &mut n, Some(PWSTR(texto.as_mut_ptr()))).0 == 0 && n > 1 {
            d.paquete = String::from_utf16_lossy(&texto[..n as usize - 1]);
        }
        let _ = CloseHandle(h);
    }
    d
}

pub fn linea_de_comandos(pid: u32) -> String {
    #[repr(C)]
    struct Unicode {
        largo: u16,
        maximo: u16,
        datos: *const u16,
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buffer = vec![0u64; 8 * 1024];
        let mut largo = 0u32;
        // 60 = ProcessCommandLineInformation
        let estado = NtQueryInformationProcess(h, 60, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut largo);
        let _ = CloseHandle(h);
        if estado < 0 {
            return String::new();
        }
        let u = &*(buffer.as_ptr() as *const Unicode);
        if u.datos.is_null() {
            return String::new();
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(u.datos, u.largo as usize / 2))
    }
}

/// Objetos de interfaz (USER o GDI) que tiene abiertos el proceso.
pub fn objetos(pid: u32, gdi: bool) -> u32 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let n = GetGuiResources(h, if gdi { GR_GDIOBJECTS } else { GR_USEROBJECTS });
        let _ = CloseHandle(h);
        n
    }
}

/// Nombre de cuenta de cada proceso, con una sola consulta a Windows. `cuentas` guarda los ya traducidos.
pub fn usuarios(cuentas: &mut HashMap<Vec<u8>, String>) -> HashMap<u32, String> {
    let mut mapa = HashMap::new();
    unsafe {
        let mut nivel = 1u32;
        let mut datos = PWSTR::null();
        let mut cuantos = 0u32;
        // 0xFFFFFFFE = todas las sesiones.
        if WTSEnumerateProcessesExW(None, &mut nivel, 0xFFFF_FFFE, &mut datos, &mut cuantos).is_err() {
            return mapa;
        }
        let lista = std::slice::from_raw_parts(datos.0 as *const WTS_PROCESS_INFO_EXW, cuantos as usize);
        for p in lista {
            if p.pUserSid.is_invalid() {
                continue;
            }
            let largo = GetLengthSid(p.pUserSid) as usize;
            let clave = std::slice::from_raw_parts(p.pUserSid.0 as *const u8, largo).to_vec();
            let nombre = cuentas.entry(clave).or_insert_with(|| nombre_de_cuenta(p.pUserSid)).clone();
            mapa.insert(p.ProcessId, nombre);
        }
        let _ = WTSFreeMemoryExW(WTSTypeProcessInfoLevel1, datos.0.cast(), cuantos);
    }
    mapa
}

fn nombre_de_cuenta(sid: PSID) -> String {
    let mut nombre = [0u16; 256];
    let mut dominio = [0u16; 256];
    let (mut n, mut d) = (nombre.len() as u32, dominio.len() as u32);
    let mut tipo = SID_NAME_USE(0);
    let r = unsafe { LookupAccountSidW(PCWSTR::null(), sid, Some(PWSTR(nombre.as_mut_ptr())), &mut n, Some(PWSTR(dominio.as_mut_ptr())), &mut d, &mut tipo) };
    if r.is_ok() { String::from_utf16_lossy(&nombre[..n as usize]) } else { String::new() }
}
