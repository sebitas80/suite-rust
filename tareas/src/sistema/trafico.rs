//! Tráfico de red de cada proceso, sumado a partir de los eventos del núcleo (ETW).
//! Abrir la sesión necesita permisos de administrador.
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS};
use windows::Win32::System::Diagnostics::Etw::*;
use windows::core::{GUID, PCWSTR, PWSTR, w};

const SESION: PCWSTR = w!("SuiteTareas-Red");
/// Microsoft-Windows-Kernel-Network.
const PROVEEDOR: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
const IPV4_E_IPV6: u64 = 0x30;

type Cuenta = Mutex<HashMap<u32, u64>>;

pub struct Trafico {
    sesion: CONTROLTRACE_HANDLE,
    consumidor: PROCESSTRACE_HANDLE,
    hilo: Option<JoinHandle<()>>,
    cuenta: Arc<Cuenta>,
}

/// Lo que piden las funciones de control: las opciones y, detrás, el nombre de la sesión.
#[repr(C)]
struct Propiedades {
    p: EVENT_TRACE_PROPERTIES,
    nombre: [u16; 64],
}

fn propiedades() -> Propiedades {
    let mut b: Propiedades = unsafe { std::mem::zeroed() };
    b.p.Wnode.BufferSize = size_of::<Propiedades>() as u32;
    b.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    b.p.Wnode.ClientContext = 1; // reloj de alta resolución
    b.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    b.p.BufferSize = 64; // KB
    b.p.MaximumBuffers = 32;
    b.p.FlushTimer = 1;
    b.p.LoggerNameOffset = std::mem::offset_of!(Propiedades, nombre) as u32;
    b
}

fn parar(sesion: CONTROLTRACE_HANDLE) {
    let mut p = propiedades();
    unsafe {
        let _ = ControlTraceW(sesion, SESION, &mut p.p, EVENT_TRACE_CONTROL_STOP);
    }
}

unsafe extern "system" fn evento(e: *mut EVENT_RECORD) {
    unsafe {
        let e = &*e;
        // Envíos y recepciones de TCP y UDP. Todos empiezan con PID, tamaño y dirección de destino.
        let ipv6 = match e.EventHeader.EventDescriptor.Id {
            10 | 11 | 42 | 43 => false,
            26 | 27 | 58 | 59 => true,
            _ => return,
        };
        if e.EventHeader.ProviderId != PROVEEDOR || e.UserDataLength < if ipv6 { 24 } else { 12 } {
            return;
        }
        let datos = std::slice::from_raw_parts(e.UserData as *const u8, e.UserDataLength as usize);
        // Lo que no sale del equipo (127.x y ::1) no es tráfico de red.
        let local = if ipv6 { datos[8..23].iter().all(|&b| b == 0) && datos[23] == 1 } else { datos[8] == 127 };
        if local {
            return;
        }
        let numero = |i: usize| u32::from_le_bytes([datos[i], datos[i + 1], datos[i + 2], datos[i + 3]]);
        let cuenta = &*(e.UserContext as *const Cuenta);
        if let Ok(mut c) = cuenta.lock() {
            *c.entry(numero(0)).or_default() += numero(4) as u64;
        }
    }
}

impl Trafico {
    /// `None` si no se puede (sin permisos de administrador).
    pub fn abrir() -> Option<Trafico> {
        let mut sesion = CONTROLTRACE_HANDLE::default();
        let mut p = propiedades();
        unsafe {
            let mut r = StartTraceW(&mut sesion, SESION, &mut p.p);
            if r == ERROR_ALREADY_EXISTS {
                // Quedó abierta de una vez que la app se cerró mal.
                parar(CONTROLTRACE_HANDLE::default());
                p = propiedades();
                r = StartTraceW(&mut sesion, SESION, &mut p.p);
            }
            if r != ERROR_SUCCESS {
                return None;
            }
            let cuenta = Arc::new(Cuenta::default());
            let mut lectura = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(SESION.0 as *mut u16), Context: Arc::as_ptr(&cuenta) as *mut c_void, ..Default::default() };
            lectura.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            lectura.Anonymous2.EventRecordCallback = Some(evento);
            let consumidor = OpenTraceW(&mut lectura);
            let activado = EnableTraceEx2(sesion, &PROVEEDOR, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, TRACE_LEVEL_INFORMATION as u8, IPV4_E_IPV6, 0, 0, None);
            if consumidor.Value == u64::MAX || activado != ERROR_SUCCESS {
                parar(sesion);
                return None;
            }
            // ProcessTrace no vuelve hasta que se cierra la sesión: va en su propio hilo.
            let hilo = std::thread::spawn(move || {
                let _ = ProcessTrace(&[consumidor], None, None);
            });
            Some(Trafico { sesion, consumidor, hilo: Some(hilo), cuenta })
        }
    }

    /// Bytes enviados y recibidos por cada PID desde la lectura anterior.
    pub fn leer(&self) -> HashMap<u32, u64> {
        self.cuenta.lock().map(|mut c| std::mem::take(&mut *c)).unwrap_or_default()
    }
}

impl Drop for Trafico {
    fn drop(&mut self) {
        parar(self.sesion);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
        unsafe {
            let _ = CloseTrace(self.consumidor);
        }
    }
}
