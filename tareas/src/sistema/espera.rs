//! Cadena de espera: a qué está esperando cada hilo de un proceso.
use std::collections::HashMap;
use windows::Win32::System::Diagnostics::Debug::*;

/// Una línea por eslabón, para cada hilo que está esperando a algo. Vacío = nadie espera.
pub fn cadenas(pid: u32, nombres: &HashMap<u32, String>) -> Vec<Vec<String>> {
    let mut lista = Vec::new();
    unsafe {
        let sesion = OpenThreadWaitChainSession(OPEN_THREAD_WAIT_CHAIN_SESSION_FLAGS(0), None);
        if sesion.is_null() {
            return lista;
        }
        for hilo in crate::sistema::nt::hilos_de(pid) {
            let mut nodos = [WAITCHAIN_NODE_INFO::default(); 16];
            let mut n = nodos.len() as u32;
            let mut circular = Default::default();
            let banderas = WAIT_CHAIN_THREAD_OPTIONS(WCT_OUT_OF_PROC_FLAG.0 | WCT_OUT_OF_PROC_COM_FLAG.0 | WCT_OUT_OF_PROC_CS_FLAG.0);
            if GetThreadWaitChain(sesion, None, banderas, hilo, &mut n, nodos.as_mut_ptr(), &mut circular).is_err() || n < 2 {
                continue;
            }
            let mut eslabones: Vec<String> = nodos
                .iter()
                .take(n as usize)
                .map(|nodo| {
                    if nodo.ObjectType == WctThreadType {
                        let h = nodo.Anonymous.ThreadObject;
                        let quien = nombres.get(&h.ProcessId).map_or("proceso", String::as_str);
                        format!("Subproceso {} de {quien} (PID {})", h.ThreadId, h.ProcessId)
                    } else {
                        let que = match nodo.ObjectType {
                            t if t == WctCriticalSectionType => "una sección crítica",
                            t if t == WctSendMessageType => "la respuesta a un mensaje",
                            t if t == WctMutexType => "una exclusión mutua",
                            t if t == WctAlpcType => "una llamada entre procesos",
                            t if t == WctComType => "una llamada COM",
                            t if t == WctThreadWaitType => "que termine un subproceso",
                            t if t == WctProcessWaitType => "que termine un proceso",
                            t if t == WctComActivationType => "la activación COM",
                            _ => "un objeto desconocido",
                        };
                        format!("está esperando {que}")
                    }
                })
                .collect();
            if circular.as_bool() {
                eslabones.push("La espera es circular: es un bloqueo.".into());
            }
            lista.push(eslabones);
        }
        CloseThreadWaitChainSession(sesion);
    }
    lista
}
