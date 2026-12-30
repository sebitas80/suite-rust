//! Lecturas de cada segundo: CPU, memoria, discos y red.
use std::collections::HashMap;
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::HSTRING;

#[derive(Default, Clone, Copy)]
pub struct LecturaDisco {
    /// Número de PhysicalDrive.
    pub numero: u32,
    /// Porcentaje de tiempo activo.
    pub activo: f32,
    /// Bytes por segundo.
    pub lectura: f64,
    pub escritura: f64,
    /// Tiempo medio de respuesta en milisegundos.
    pub respuesta: f32,
}

#[derive(Default, Clone, Copy)]
pub struct LecturaRed {
    pub luid: u64,
    /// Bits por segundo.
    pub envio: f64,
    pub recepcion: f64,
}

#[derive(Default, Clone)]
pub struct Totales {
    /// Porcentajes 0..100.
    pub cpu: f32,
    pub memoria: f32,
    pub disco: f32,
    pub red: f32,
    pub memoria_total: u64,
    pub memoria_libre: u64,
    pub discos: Vec<LecturaDisco>,
    pub redes: Vec<LecturaRed>,
}

struct Disco {
    numero: u32,
    manejador: HANDLE,
    antes: DISK_PERFORMANCE,
}

#[derive(Default)]
pub struct Recursos {
    cpu: (u64, u64),
    discos: Vec<Disco>,
    red: HashMap<u64, (u64, u64)>,
    instante: Option<std::time::Instant>,
}

fn a_u64(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn rendimiento_de(manejador: HANDLE) -> Option<DISK_PERFORMANCE> {
    let mut p = DISK_PERFORMANCE::default();
    let mut devuelto = 0u32;
    unsafe {
        DeviceIoControl(manejador, IOCTL_DISK_PERFORMANCE, None, 0, Some((&raw mut p).cast()), size_of_val(&p) as u32, Some(&mut devuelto), None).ok()?;
    }
    Some(p)
}

/// Abre un disco o un volumen solo para consultarlo (acceso 0: no hace falta ser administrador).
pub fn abrir_dispositivo(ruta: &str) -> Option<HANDLE> {
    unsafe { CreateFileW(&HSTRING::from(ruta), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok() }
}

impl Recursos {
    pub fn nuevo() -> Recursos {
        let discos = (0..32)
            .filter_map(|numero| {
                let manejador = abrir_dispositivo(&format!(r"\\.\PhysicalDrive{numero}"))?;
                Some(Disco { numero, manejador, antes: rendimiento_de(manejador)? })
            })
            .collect();
        Recursos { discos, ..Default::default() }
    }

    pub fn leer(&mut self) -> Totales {
        let mut t = Totales::default();
        let ahora = std::time::Instant::now();
        let segundos = self.instante.map(|i| ahora.duration_since(i).as_secs_f64()).filter(|s| *s > 0.0);
        self.instante = Some(ahora);
        unsafe {
            let (mut inactivo, mut nucleo, mut usuario) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut inactivo), Some(&mut nucleo), Some(&mut usuario)).is_ok() {
                // El tiempo de núcleo ya incluye el inactivo.
                let (i, total) = (a_u64(inactivo), a_u64(nucleo) + a_u64(usuario));
                let dt = total.saturating_sub(self.cpu.1);
                if self.cpu.1 != 0 && dt > 0 {
                    t.cpu = (100.0 * (1.0 - i.saturating_sub(self.cpu.0) as f64 / dt as f64)).clamp(0.0, 100.0) as f32;
                }
                self.cpu = (i, total);
            }
            let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                t.memoria = m.dwMemoryLoad as f32;
                t.memoria_total = m.ullTotalPhys;
                t.memoria_libre = m.ullAvailPhys;
            }
        }
        for d in &mut self.discos {
            let Some(p) = rendimiento_de(d.manejador) else { continue };
            let mut l = LecturaDisco { numero: d.numero, ..Default::default() };
            let dt = p.QueryTime - d.antes.QueryTime;
            if dt > 0 {
                l.activo = (100.0 * (1.0 - (p.IdleTime - d.antes.IdleTime) as f64 / dt as f64)).clamp(0.0, 100.0) as f32;
            }
            if let Some(s) = segundos {
                l.lectura = (p.BytesRead - d.antes.BytesRead).max(0) as f64 / s;
                l.escritura = (p.BytesWritten - d.antes.BytesWritten).max(0) as f64 / s;
            }
            let operaciones = p.ReadCount.wrapping_sub(d.antes.ReadCount) as u64 + p.WriteCount.wrapping_sub(d.antes.WriteCount) as u64;
            if operaciones > 0 {
                let ocupado = (p.ReadTime - d.antes.ReadTime) + (p.WriteTime - d.antes.WriteTime);
                // Unidades de 100 ns.
                l.respuesta = (ocupado.max(0) as f64 / operaciones as f64 / 10_000.0) as f32;
            }
            d.antes = p;
            t.disco = t.disco.max(l.activo);
            t.discos.push(l);
        }
        unsafe {
            let mut tabla: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut tabla).is_ok() && !tabla.is_null() {
                let filas = std::slice::from_raw_parts((*tabla).Table.as_ptr(), (*tabla).NumEntries as usize);
                for f in filas {
                    // Solo adaptadores físicos conectados (bit 0 = hardware).
                    if f.OperStatus != IfOperStatusUp || f.InterfaceAndOperStatusFlags._bitfield & 1 == 0 || f.ReceiveLinkSpeed == 0 {
                        continue;
                    }
                    let luid = f.InterfaceLuid.Value;
                    let mut l = LecturaRed { luid, ..Default::default() };
                    if let (Some((entrada, salida)), Some(s)) = (self.red.insert(luid, (f.InOctets, f.OutOctets)), segundos) {
                        l.recepcion = f.InOctets.saturating_sub(entrada) as f64 * 8.0 / s;
                        l.envio = f.OutOctets.saturating_sub(salida) as f64 * 8.0 / s;
                        let uso = (l.recepcion + l.envio) / f.ReceiveLinkSpeed as f64 * 100.0;
                        t.red = t.red.max(uso.clamp(0.0, 100.0) as f32);
                    }
                    t.redes.push(l);
                }
                FreeMibTable(tabla as *const _);
            }
        }
        t
    }
}
