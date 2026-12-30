//! La misma fuente de datos para los tres prototipos, así la comparación solo mide la interfaz.
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, PartialEq)]
pub struct Fila {
    pub pid: u32,
    pub nombre: String,
    pub cpu: f32,
    pub mb: f64,
}

pub struct Datos {
    sys: System,
    nucleos: f32,
}

pub struct Foto {
    pub filas: Vec<Fila>,
    pub cpu: f32,
    pub memoria: f32,
}

impl Datos {
    pub fn nuevo() -> Self {
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        Self { sys: System::new().expect("no se pueden leer los procesos"), nucleos }
    }

    /// Procesos ordenados por memoria.
    pub fn leer(&mut self) -> Foto {
        self.sys.refresh_memory();
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        let mut filas: Vec<Fila> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| Fila {
                pid: pid.as_u32(),
                nombre: p.name().to_string_lossy().into_owned(),
                cpu: p.cpu_usage() / self.nucleos,
                mb: p.memory() as f64 / 1048576.0,
            })
            .collect();
        filas.sort_by(|a, b| b.mb.total_cmp(&a.mb));
        let cpu = filas.iter().filter(|f| f.pid != 0).map(|f| f.cpu).sum::<f32>().min(100.0);
        let memoria = self.sys.used_memory() as f32 * 100.0 / self.sys.total_memory().max(1) as f32;
        Foto { filas, cpu, memoria }
    }
}
