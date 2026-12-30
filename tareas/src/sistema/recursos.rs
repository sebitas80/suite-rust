//! Totales del equipo: CPU, memoria, disco y red.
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
pub struct Totales {
    /// Porcentajes 0..100.
    pub cpu: f32,
    pub memoria: f32,
    pub disco: f32,
    pub red: f32,
    pub memoria_total: u64,
}

struct Disco {
    manejador: HANDLE,
    inactivo: i64,
    reloj: i64,
}

#[derive(Default)]
pub struct Recursos {
    cpu: (u64, u64),
    discos: Vec<Disco>,
    red: HashMap<u64, u64>,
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

impl Recursos {
    pub fn nuevo() -> Recursos {
        // Con acceso 0 se pueden leer los contadores sin ser administrador.
        let discos = (0..32)
            .filter_map(|n| unsafe {
                let ruta = HSTRING::from(format!(r"\\.\PhysicalDrive{n}"));
                let manejador = CreateFileW(&ruta, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
                let p = rendimiento_de(manejador)?;
                Some(Disco { manejador, inactivo: p.IdleTime, reloj: p.QueryTime })
            })
            .collect();
        Recursos { discos, ..Default::default() }
    }

    pub fn leer(&mut self) -> Totales {
        let mut t = Totales::default();
        let ahora = std::time::Instant::now();
        let segundos = self.instante.map(|i| ahora.duration_since(i).as_secs_f64());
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
            }
        }
        for d in &mut self.discos {
            let Some(p) = rendimiento_de(d.manejador) else { continue };
            let dt = p.QueryTime - d.reloj;
            if dt > 0 {
                let activo = 100.0 * (1.0 - (p.IdleTime - d.inactivo) as f64 / dt as f64);
                t.disco = t.disco.max(activo.clamp(0.0, 100.0) as f32);
            }
            d.inactivo = p.IdleTime;
            d.reloj = p.QueryTime;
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
                    let bytes = f.InOctets + f.OutOctets;
                    if let (Some(antes), Some(s)) = (self.red.insert(f.InterfaceLuid.Value, bytes), segundos.filter(|s| *s > 0.0)) {
                        let uso = bytes.saturating_sub(antes) as f64 * 8.0 / s / f.ReceiveLinkSpeed as f64 * 100.0;
                        t.red = t.red.max(uso.clamp(0.0, 100.0) as f32);
                    }
                }
                FreeMibTable(tabla as *const _);
            }
        }
        t
    }
}
