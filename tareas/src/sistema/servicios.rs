//! Servicios activos y el proceso que aloja a cada uno.
use std::collections::HashMap;
use windows::Win32::System::Services::*;
use windows::core::PCWSTR;

/// pid → nombres visibles de sus servicios.
pub fn por_proceso() -> HashMap<u32, Vec<String>> {
    let mut mapa: HashMap<u32, Vec<String>> = HashMap::new();
    unsafe {
        let Ok(gestor) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE) else { return mapa };
        // u64 para que las estructuras queden alineadas.
        let mut buffer = vec![0u64; 32 * 1024];
        let mut continuar = 0u32;
        loop {
            let (mut falta, mut cuantos) = (0u32, 0u32);
            let bytes = std::slice::from_raw_parts_mut(buffer.as_mut_ptr() as *mut u8, buffer.len() * 8);
            let r = EnumServicesStatusExW(gestor, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(bytes), &mut falta, &mut cuantos, Some(&mut continuar), PCWSTR::null());
            let lista = std::slice::from_raw_parts(buffer.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, cuantos as usize);
            for s in lista {
                if let Ok(nombre) = s.lpDisplayName.to_string() {
                    mapa.entry(s.ServiceStatusProcess.dwProcessId).or_default().push(nombre);
                }
            }
            // Ok = ya está todo; si falta y no llegó nada, se corta para no quedar en bucle.
            if r.is_ok() || cuantos == 0 {
                break;
            }
        }
        let _ = CloseServiceHandle(gestor);
    }
    mapa
}
