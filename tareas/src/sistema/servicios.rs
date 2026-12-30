//! Servicios de Windows: la lista, quién aloja a cada uno y cómo iniciarlos o detenerlos.
use std::collections::HashMap;
use std::time::Duration;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Services::*;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

pub struct Servicio {
    pub nombre: String,
    pub descripcion: String,
    pub pid: u32,
    pub estado: SERVICE_STATUS_CURRENT_STATE,
    /// Admite que se lo detenga.
    pub detenible: bool,
    /// Grupo de svchost en el que corre.
    pub grupo: String,
}

/// Cierra la conexión al soltarse.
struct Manejador(SC_HANDLE);

impl Drop for Manejador {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn gestor(acceso: u32) -> Result<Manejador> {
    unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), acceso).map(Manejador) }
}

fn enumerar(estado: ENUM_SERVICE_STATE, mut cada: impl FnMut(&ENUM_SERVICE_STATUS_PROCESSW)) {
    unsafe {
        let Ok(gestor) = gestor(SC_MANAGER_ENUMERATE_SERVICE) else { return };
        // u64 para que las estructuras queden alineadas.
        let mut buffer = vec![0u64; 32 * 1024];
        let mut continuar = 0u32;
        loop {
            let (mut falta, mut cuantos) = (0u32, 0u32);
            let bytes = std::slice::from_raw_parts_mut(buffer.as_mut_ptr() as *mut u8, buffer.len() * 8);
            let r = EnumServicesStatusExW(gestor.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, estado, Some(bytes), &mut falta, &mut cuantos, Some(&mut continuar), PCWSTR::null());
            let lista = std::slice::from_raw_parts(buffer.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, cuantos as usize);
            lista.iter().for_each(&mut cada);
            // Ok = ya está todo; si falta y no llegó nada, se corta para no quedar en bucle.
            if r.is_ok() || cuantos == 0 {
                break;
            }
        }
    }
}

/// pid → nombres visibles de sus servicios.
pub fn por_proceso() -> HashMap<u32, Vec<String>> {
    let mut mapa: HashMap<u32, Vec<String>> = HashMap::new();
    enumerar(SERVICE_ACTIVE, |s| {
        if let Ok(nombre) = unsafe { s.lpDisplayName.to_string() } {
            mapa.entry(s.ServiceStatusProcess.dwProcessId).or_default().push(nombre);
        }
    });
    mapa
}

fn grupo_de(nombre: &str) -> String {
    let clave = HSTRING::from(format!(r"SYSTEM\CurrentControlSet\Services\{nombre}"));
    let mut texto = [0u16; 1024];
    let mut bytes = size_of_val(&texto) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &clave, w!("ImagePath"), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, None, Some(texto.as_mut_ptr().cast()), Some(&mut bytes)) };
    if r.is_err() {
        return String::new();
    }
    let linea = String::from_utf16_lossy(&texto[..(bytes as usize / 2).saturating_sub(1)]);
    let mut partes = linea.split_whitespace();
    if !linea.to_lowercase().contains("svchost") || !partes.any(|p| p.eq_ignore_ascii_case("-k")) {
        return String::new();
    }
    partes.next().unwrap_or_default().to_string()
}

/// Todos los servicios. `grupos` recuerda lo ya leído del registro.
pub fn todos(grupos: &mut HashMap<String, String>) -> Vec<Servicio> {
    let mut lista = Vec::with_capacity(360);
    enumerar(SERVICE_STATE_ALL, |s| unsafe {
        let Ok(nombre) = s.lpServiceName.to_string() else { return };
        let grupo = grupos.entry(nombre.clone()).or_insert_with(|| grupo_de(&nombre)).clone();
        let e = &s.ServiceStatusProcess;
        lista.push(Servicio {
            descripcion: s.lpDisplayName.to_string().unwrap_or_default(),
            nombre,
            pid: e.dwProcessId,
            estado: e.dwCurrentState,
            detenible: e.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
            grupo,
        });
    });
    lista
}

fn abrir(nombre: &str, acceso: u32) -> Result<Manejador> {
    let g = gestor(SC_MANAGER_CONNECT)?;
    unsafe { OpenServiceW(g.0, &HSTRING::from(nombre), acceso).map(Manejador) }
}

pub fn iniciar(nombre: &str) -> Result<()> {
    let s = abrir(nombre, SERVICE_START)?;
    unsafe { StartServiceW(s.0, None) }
}

/// Pide detener el servicio y espera (hasta 30 s) a que termine.
pub fn detener(nombre: &str) -> Result<()> {
    let s = abrir(nombre, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut estado = SERVICE_STATUS::default();
    unsafe {
        ControlService(s.0, SERVICE_CONTROL_STOP, &mut estado)?;
        for _ in 0..300 {
            if estado.dwCurrentState == SERVICE_STOPPED {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
            QueryServiceStatus(s.0, &mut estado)?;
        }
    }
    // 1053: el servicio no respondió a tiempo.
    Err(Error::from_hresult(windows::core::HRESULT(0x8007041Du32 as i32)))
}

/// Los servicios en marcha que dependen de este (hay que detenerlos antes).
pub fn dependientes(nombre: &str) -> Vec<String> {
    let Ok(s) = abrir(nombre, SERVICE_ENUMERATE_DEPENDENTS) else { return Vec::new() };
    let mut buffer = vec![0u64; 8 * 1024];
    let (mut falta, mut cuantos) = (0u32, 0u32);
    unsafe {
        if EnumDependentServicesW(s.0, SERVICE_ACTIVE, Some(buffer.as_mut_ptr().cast()), (buffer.len() * 8) as u32, &mut falta, &mut cuantos).is_err() {
            return Vec::new();
        }
        let lista = std::slice::from_raw_parts(buffer.as_ptr() as *const ENUM_SERVICE_STATUSW, cuantos as usize);
        lista.iter().filter_map(|s| s.lpServiceName.to_string().ok()).collect()
    }
}
