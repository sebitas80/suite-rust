//! Lectura de procesos con una sola llamada al núcleo, sin abrir cada proceso.
use std::ffi::c_void;
use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows::core::PCWSTR;

#[repr(C)]
#[derive(Clone, Copy)]
struct Unicode {
    largo: u16,
    maximo: u16,
    datos: *const u16,
}

#[repr(C)]
struct Proceso {
    siguiente: u32,
    hilos: u32,
    privada: i64,
    fallos_duros: u32,
    hilos_maximo: u32,
    ciclos: u64,
    creado: i64,
    usuario: i64,
    nucleo: i64,
    nombre: Unicode,
    prioridad: i32,
    pid: usize,
    padre: usize,
    manejadores: u32,
    sesion: u32,
    clave: usize,
    virtual_maximo: usize,
    virtual_actual: usize,
    fallos: u32,
    conjunto_maximo: usize,
    conjunto: usize,
    cuota_paginada_maxima: usize,
    cuota_paginada: usize,
    cuota_no_paginada_maxima: usize,
    cuota_no_paginada: usize,
    archivo_paginacion: usize,
    archivo_paginacion_maximo: usize,
    paginas_privadas: usize,
    lecturas: i64,
    escrituras: i64,
    otras: i64,
    bytes_leidos: i64,
    bytes_escritos: i64,
    bytes_otros: i64,
}

#[repr(C)]
struct Hilo {
    nucleo: i64,
    usuario: i64,
    creado: i64,
    espera: u32,
    inicio: usize,
    pid: usize,
    tid: usize,
    prioridad: i32,
    prioridad_base: i32,
    cambios: u32,
    estado: u32,
    motivo: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Procesador {
    inactivo: i64,
    nucleo: i64,
    usuario: i64,
    dpc: i64,
    interrupcion: i64,
    interrupciones: u32,
}

const _: () = assert!(size_of::<Proceso>() == 0x100 && size_of::<Hilo>() == 0x50 && size_of::<Procesador>() == 0x30);

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(clase: u32, datos: *mut c_void, largo: u32, devuelto: *mut u32) -> i32;
}

const DESAJUSTE_DE_LARGO: i32 = 0xC000_0004u32 as i32;

pub struct Muestra {
    pub pid: u32,
    pub padre: u32,
    pub exe: String,
    pub creado: i64,
    /// Tiempo de CPU acumulado, en unidades de 100 ns.
    pub cpu: u64,
    /// Memoria privada en uso, la misma que muestra la columna "Memoria" de Windows.
    pub memoria: u64,
    /// Bytes leídos y escritos acumulados.
    pub disco: u64,
    pub suspendido: bool,
    pub sesion: u32,
    pub hilos: u32,
    pub manejadores: u32,
    pub prioridad_base: i32,
    pub ciclos: u64,
    /// Espacio de trabajo, su máximo y lo comprometido, en bytes.
    pub conjunto: u64,
    pub conjunto_maximo: u64,
    pub asignado: u64,
    pub paginado: u64,
    pub no_paginado: u64,
    pub fallos: u32,
    /// Lecturas, escrituras y otras operaciones de E/S, y sus bytes.
    pub es: [u64; 6],
    // Cambios desde la lectura anterior (los completa el modelo).
    pub cambio_conjunto: i64,
    pub cambio_fallos: u32,
    pub cambio_ciclos: u64,
}

/// `buffer` se reutiliza entre lecturas.
pub fn procesos(buffer: &mut Vec<u64>) -> Vec<Muestra> {
    if buffer.is_empty() {
        buffer.resize(64 * 1024, 0);
    }
    for _ in 0..8 {
        let mut pedido = 0u32;
        let estado = unsafe { NtQuerySystemInformation(5, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut pedido) };
        if estado == DESAJUSTE_DE_LARGO {
            buffer.resize(pedido as usize / 8 + 8192, 0);
            continue;
        }
        if estado < 0 {
            break;
        }
        return unsafe { interpretar(buffer.as_ptr().cast()) };
    }
    Vec::new()
}

unsafe fn interpretar(base: *const u8) -> Vec<Muestra> {
    let mut lista = Vec::with_capacity(400);
    let mut desde = 0usize;
    loop {
        unsafe {
            let p = &*(base.add(desde) as *const Proceso);
            let exe = if p.nombre.datos.is_null() {
                String::new()
            } else {
                String::from_utf16_lossy(std::slice::from_raw_parts(p.nombre.datos, p.nombre.largo as usize / 2))
            };
            let hilos = std::slice::from_raw_parts(base.add(desde + size_of::<Proceso>()) as *const Hilo, p.hilos as usize);
            // Estado 5 = en espera; motivo 5 = suspendido.
            let suspendido = !hilos.is_empty() && hilos.iter().all(|h| h.estado == 5 && h.motivo == 5);
            lista.push(Muestra {
                pid: p.pid as u32,
                padre: p.padre as u32,
                exe,
                creado: p.creado,
                cpu: (p.usuario + p.nucleo) as u64,
                memoria: p.privada as u64,
                disco: (p.bytes_leidos + p.bytes_escritos) as u64,
                suspendido,
                sesion: p.sesion,
                hilos: p.hilos,
                manejadores: p.manejadores,
                prioridad_base: p.prioridad,
                ciclos: p.ciclos,
                conjunto: p.conjunto as u64,
                conjunto_maximo: p.conjunto_maximo as u64,
                asignado: p.paginas_privadas as u64,
                paginado: p.cuota_paginada as u64,
                no_paginado: p.cuota_no_paginada as u64,
                fallos: p.fallos,
                es: [p.lecturas as u64, p.escrituras as u64, p.otras as u64, p.bytes_leidos as u64, p.bytes_escritos as u64, p.bytes_otros as u64],
                cambio_conjunto: 0,
                cambio_fallos: 0,
                cambio_ciclos: 0,
            });
            if p.siguiente == 0 {
                break;
            }
            desde += p.siguiente as usize;
        }
    }
    lista
}

/// Los hilos de un proceso (para analizar su cadena de espera).
pub fn hilos_de(pid: u32) -> Vec<u32> {
    let mut buffer = vec![0u64; 128 * 1024];
    for _ in 0..8 {
        let mut pedido = 0u32;
        let estado = unsafe { NtQuerySystemInformation(5, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut pedido) };
        if estado == DESAJUSTE_DE_LARGO {
            buffer.resize(pedido as usize / 8 + 8192, 0);
            continue;
        }
        if estado < 0 {
            break;
        }
        let base = buffer.as_ptr().cast::<u8>();
        let mut desde = 0usize;
        loop {
            unsafe {
                let p = &*(base.add(desde) as *const Proceso);
                if p.pid == pid as usize {
                    let hilos = std::slice::from_raw_parts(base.add(desde + size_of::<Proceso>()) as *const Hilo, p.hilos as usize);
                    return hilos.iter().map(|h| h.tid as u32).collect();
                }
                if p.siguiente == 0 {
                    return Vec::new();
                }
                desde += p.siguiente as usize;
            }
        }
    }
    Vec::new()
}

/// Tiempo acumulado atendiendo interrupciones (todos los núcleos), en unidades de 100 ns.
pub fn tiempo_de_interrupciones() -> u64 {
    let mut n = [Procesador::default(); 256];
    let mut largo = 0u32;
    let estado = unsafe { NtQuerySystemInformation(8, n.as_mut_ptr().cast(), size_of_val(&n) as u32, &mut largo) };
    if estado < 0 {
        return 0;
    }
    n.iter().take(largo as usize / size_of::<Procesador>()).map(|p| (p.dpc + p.interrupcion) as u64).sum()
}

/// Ruta del ejecutable sin abrir el proceso (sirve también para los del sistema).
pub fn ruta_de(pid: u32, unidades: &[(String, String)]) -> Option<String> {
    #[repr(C)]
    struct PorPid {
        pid: usize,
        nombre: Unicode,
    }
    let mut texto = [0u16; 1024];
    let mut info = PorPid { pid: pid as usize, nombre: Unicode { largo: 0, maximo: (texto.len() * 2) as u16, datos: texto.as_mut_ptr() } };
    let estado = unsafe { NtQuerySystemInformation(88, (&raw mut info).cast(), size_of::<PorPid>() as u32, std::ptr::null_mut()) };
    if estado < 0 || info.nombre.largo == 0 {
        return None;
    }
    let nt = String::from_utf16_lossy(&texto[..info.nombre.largo as usize / 2]);
    sin_dispositivo(&nt, unidades)
}

/// "\Device\HarddiskVolume4\x" → "C:\x".
pub fn sin_dispositivo(nt: &str, unidades: &[(String, String)]) -> Option<String> {
    unidades.iter().find_map(|(dispositivo, letra)| {
        let resto = nt.get(dispositivo.len()..).filter(|r| r.starts_with('\\'))?;
        nt[..dispositivo.len()].eq_ignore_ascii_case(dispositivo).then(|| format!("{letra}{resto}"))
    })
}

/// Pares (\Device\HarddiskVolumeN, C:).
pub fn unidades() -> Vec<(String, String)> {
    (b'A'..=b'Z')
        .filter_map(|l| {
            let letra = format!("{}:", l as char);
            let w: Vec<u16> = letra.encode_utf16().chain([0]).collect();
            let mut destino = [0u16; 512];
            let n = unsafe { QueryDosDeviceW(PCWSTR(w.as_ptr()), Some(&mut destino)) };
            if n == 0 {
                return None;
            }
            let fin = destino.iter().position(|&c| c == 0)?;
            Some((String::from_utf16_lossy(&destino[..fin]), letra))
        })
        .collect()
}
