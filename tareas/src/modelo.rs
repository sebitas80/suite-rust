//! Junta las lecturas del sistema y arma la lista agrupada de la pestaña "Procesos".
use crate::sistema::{info, nt, recursos, servicios, trafico, ventanas};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_UNKNOWN;
use windows::Win32::System::Threading::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Categoria {
    Aplicacion,
    SegundoPlano,
    Windows,
}

#[derive(Default, Clone, Copy)]
pub struct Valores {
    pub cpu: f32,
    pub memoria: u64,
    /// MB por segundo.
    pub disco: f32,
    /// Mbit por segundo.
    pub red: f32,
}

impl Valores {
    fn sumar(&mut self, o: Valores) {
        self.cpu += o.cpu;
        self.memoria += o.memoria;
        self.disco += o.disco;
        self.red += o.red;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Estado {
    #[default]
    Normal,
    Suspendido,
    Eficiencia,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Proceso,
    Ventana,
    Servicio,
}

pub struct Hijo {
    /// La ventana (HWND), si la fila es una ventana; si no, 0.
    pub ventana: isize,
    pub pid: u32,
    pub tipo: Tipo,
    pub nombre: String,
    pub icono: Rc<str>,
    pub valores: Valores,
    pub estado: Estado,
    pub exe: String,
    pub ruta: Option<String>,
}

pub struct Entrada {
    pub clave: u64,
    pub nombre: String,
    pub editor: String,
    pub exe: String,
    pub ruta: Option<String>,
    pub icono: Rc<str>,
    pub pid: u32,
    pub pids: Vec<u32>,
    pub categoria: Categoria,
    pub valores: Valores,
    pub estado: Estado,
    pub hijos: Vec<Hijo>,
}

/// Lo que no cambia durante la vida de un proceso.
struct Fijo {
    ruta: Option<String>,
    nombre: String,
    editor: String,
    familia: Rc<str>,
    icono: Rc<str>,
    empaquetado: bool,
    eficiencia: bool,
}

pub struct Modelo {
    pub entradas: Vec<Entrada>,
    pub totales: recursos::Totales,
    pub iconos: HashMap<Rc<str>, Option<info::Pixeles>>,
    infos: HashMap<Rc<str>, (Option<String>, String)>,
    recursos: recursos::Recursos,
    /// Solo con permisos de administrador.
    trafico: Option<trafico::Trafico>,
    buffer: Vec<u64>,
    anterior: HashMap<u32, Anterior>,
    /// La última lectura de cada proceso, para "Detalles".
    pub muestras: Vec<nt::Muestra>,
    /// pid → consumo (incluye el proceso inactivo, pid 0).
    pub por_proceso: HashMap<u32, Valores>,
    pub cpu_interrupciones: f32,
    fijos: HashMap<(u32, i64), Fijo>,
    interrupciones: u64,
    instante: Option<Instant>,
    unidades: Vec<(String, String)>,
    nucleos: f64,
    lado_icono: u32,
    vuelta: u32,
    windows: String,
}

/// Lo acumulado en la lectura anterior, para calcular cuánto cambió.
struct Anterior {
    creado: i64,
    cpu: u64,
    disco: u64,
    conjunto: u64,
    fallos: u32,
    ciclos: u64,
}

/// Procesos auxiliares que Windows muestra dentro del programa que los abrió.
const ADOPTADOS: [&str; 3] = ["conhost.exe", "openconsole.exe", "msedgewebview2.exe"];

const DE_WINDOWS: [&str; 14] = [
    "system", "registry", "secure system", "memory compression", "smss.exe", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe",
    "lsaiso.exe", "winlogon.exe", "svchost.exe", "fontdrvhost.exe", "dwm.exe",
];

const GENERICO: &str = "";

/// Algunas apps de la tienda traen el icono vacío o blanco (pensado para fondo oscuro).
fn para_tema_claro(mut p: info::Pixeles) -> Option<info::Pixeles> {
    let (mut claro, mut total) = (0u64, 0u64);
    for c in p.datos.chunks_exact(4) {
        claro += c[..3].iter().map(|&v| v as u64).sum::<u64>() / 3;
        total += c[3] as u64;
    }
    if total == 0 {
        return None;
    }
    if claro * 100 > total * 92 {
        for c in p.datos.chunks_exact_mut(4) {
            for v in &mut c[..3] {
                *v = (*v as u16 * 45 / 100) as u8;
            }
        }
    }
    Some(p)
}

fn es_de_32_bits(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut maquina = IMAGE_FILE_MACHINE_UNKNOWN;
        let ok = IsWow64Process2(h, &mut maquina, None).is_ok();
        let _ = CloseHandle(h);
        ok && maquina != IMAGE_FILE_MACHINE_UNKNOWN
    }
}

fn en_eficiencia(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut e = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
        let ok = GetProcessInformation(h, ProcessPowerThrottling, (&raw mut e).cast(), size_of_val(&e) as u32).is_ok();
        let eco = ok && e.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0 && GetPriorityClass(h) == IDLE_PRIORITY_CLASS.0;
        let _ = CloseHandle(h);
        eco
    }
}

impl Modelo {
    pub fn nuevo(lado_icono: u32) -> Modelo {
        let mut iconos = HashMap::new();
        iconos.insert(Rc::from(GENERICO), info::icono_generico(lado_icono));
        Modelo {
            entradas: Vec::new(),
            totales: Default::default(),
            iconos,
            infos: HashMap::new(),
            recursos: recursos::Recursos::nuevo(),
            trafico: trafico::Trafico::abrir(),
            buffer: Vec::new(),
            anterior: HashMap::new(),
            muestras: Vec::new(),
            por_proceso: HashMap::new(),
            cpu_interrupciones: 0.0,
            fijos: HashMap::new(),
            interrupciones: 0,
            instante: None,
            unidades: nt::unidades(),
            nucleos: std::thread::available_parallelism().map_or(1, |n| n.get()) as f64,
            lado_icono,
            vuelta: 0,
            windows: std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase(),
        }
    }

    pub fn hay_red(&self) -> bool {
        self.trafico.is_some()
    }

    /// Ruta del ejecutable y si está en modo de eficiencia.
    pub fn datos_de(&self, pid: u32, creado: i64) -> (Option<&str>, bool) {
        self.fijos.get(&(pid, creado)).map_or((None, false), |f| (f.ruta.as_deref(), f.eficiencia))
    }

    /// Descripción (la del archivo) e icono de un ejecutable.
    pub fn archivo(&mut self, ruta: &str) -> (String, Rc<str>) {
        let k: Rc<str> = Rc::from(ruta.to_lowercase());
        if !self.infos.contains_key(&k) {
            let i = info::de_ruta(ruta, self.lado_icono);
            self.infos.insert(k.clone(), (i.nombre, i.editor));
            self.iconos.insert(k.clone(), i.icono);
        }
        let descripcion = self.infos.get(&k).and_then(|i| i.0.clone()).unwrap_or_default();
        let icono = if self.iconos.get(&k).is_some_and(|i| i.is_some()) { k } else { Rc::from(GENERICO) };
        (descripcion, icono)
    }

    /// Icono de una app de la tienda, el mismo del menú Inicio.
    pub fn icono_de_aplicacion(&mut self, aumid: &str) -> Rc<str> {
        let k: Rc<str> = Rc::from(format!("app:{aumid}"));
        if !self.infos.contains_key(&k)
            && let Some(i) = info::de_aplicacion(aumid, self.lado_icono)
        {
            self.infos.insert(k.clone(), (i.nombre, i.editor));
            self.iconos.insert(k.clone(), i.icono.and_then(para_tema_claro));
        }
        if self.iconos.get(&k).is_some_and(|i| i.is_some()) { k } else { Rc::from(GENERICO) }
    }

    /// El icono genérico de programa.
    pub fn icono_generico() -> Rc<str> {
        Rc::from(GENERICO)
    }

    fn identificar(&mut self, m: &nt::Muestra) -> Fijo {
        let mut ruta = nt::ruta_de(m.pid, &self.unidades);
        if ruta.is_none() && m.exe.to_lowercase().ends_with(".exe") {
            let r = format!(r"{}\system32\{}", self.windows, m.exe);
            ruta = std::path::Path::new(&r).exists().then_some(r);
        }
        let id = info::id_de_aplicacion(m.pid);
        let mut clave: Option<Rc<str>> = None;
        if let Some(id) = &id {
            let k: Rc<str> = Rc::from(format!("app:{id}"));
            if !self.infos.contains_key(&k)
                && let Some(i) = info::de_aplicacion(id, self.lado_icono)
            {
                self.infos.insert(k.clone(), (i.nombre, i.editor));
                self.iconos.insert(k.clone(), i.icono.and_then(para_tema_claro));
            }
            if self.infos.contains_key(&k) {
                clave = Some(k);
            }
        }
        if clave.is_none()
            && let Some(r) = &ruta
        {
            let k: Rc<str> = Rc::from(r.to_lowercase());
            if !self.infos.contains_key(&k) {
                let i = info::de_ruta(r, self.lado_icono);
                self.infos.insert(k.clone(), (i.nombre, i.editor));
                self.iconos.insert(k.clone(), i.icono);
            }
            clave = Some(k);
        }
        let (visible, editor) = clave.as_ref().and_then(|k| self.infos.get(k)).cloned().unwrap_or_default();
        let mut nombre = visible.unwrap_or_else(|| m.exe.trim_end_matches(".exe").to_string());
        if es_de_32_bits(m.pid) {
            nombre.push_str(" (32 bits)");
        }
        let icono = clave
            .filter(|k| self.iconos.get(k).is_some_and(|i| i.is_some()))
            .unwrap_or_else(|| Rc::from(GENERICO));
        // La familia decide qué procesos se agrupan bajo una misma fila.
        let familia: Rc<str> = match (&id, &ruta) {
            (Some(id), _) => Rc::from(id.as_str()),
            (None, Some(r)) => Rc::from(r.to_lowercase()),
            _ => Rc::from(m.exe.to_lowercase()),
        };
        Fijo { ruta, nombre, editor, familia, icono, empaquetado: id.is_some(), eficiencia: en_eficiencia(m.pid) }
    }

    pub fn actualizar(&mut self) {
        let mut muestras = nt::procesos(&mut self.buffer);
        let ahora = Instant::now();
        let segundos = self.instante.map(|i| ahora.duration_since(i).as_secs_f64()).filter(|s| *s > 0.0);
        self.instante = Some(ahora);
        self.totales = self.recursos.leer();
        let trafico = self.trafico.as_ref().map(|t| t.leer()).unwrap_or_default();
        self.vuelta = self.vuelta.wrapping_add(1);
        let titulos = ventanas::listar();
        let servicios = servicios::por_proceso();

        let vivos: HashMap<u32, i64> = muestras.iter().map(|m| (m.pid, m.creado)).collect();
        self.fijos.retain(|(pid, creado), _| vivos.get(pid) == Some(creado));

        let mut valores: HashMap<u32, Valores> = HashMap::with_capacity(muestras.len());
        let mut anterior = HashMap::with_capacity(muestras.len());
        for m in muestras.iter_mut() {
            let mut v = Valores { memoria: m.memoria, ..Default::default() };
            if let (Some(a), Some(s)) = (self.anterior.get(&m.pid), segundos)
                && a.creado == m.creado
            {
                v.cpu = (m.cpu.saturating_sub(a.cpu) as f64 / (s * 1e7 * self.nucleos) * 100.0) as f32;
                v.disco = (m.disco.saturating_sub(a.disco) as f64 / s / 1048576.0) as f32;
                v.red = (trafico.get(&m.pid).copied().unwrap_or(0) as f64 * 8.0 / s / 1e6) as f32;
                m.cambio_conjunto = m.conjunto as i64 - a.conjunto as i64;
                m.cambio_fallos = m.fallos.wrapping_sub(a.fallos);
                m.cambio_ciclos = m.ciclos.saturating_sub(a.ciclos);
            }
            anterior.insert(m.pid, Anterior { creado: m.creado, cpu: m.cpu, disco: m.disco, conjunto: m.conjunto, fallos: m.fallos, ciclos: m.ciclos });
            // El proceso inactivo no es un programa: solo interesa cuánta CPU sobra.
            if m.pid == 0 {
                valores.insert(0, v);
                continue;
            }
            match self.fijos.get_mut(&(m.pid, m.creado)) {
                Some(f) => {
                    // Abrir cada proceso cuesta: el modo de eficiencia se revisa cada tres vueltas.
                    if self.vuelta % 3 == 0 {
                        f.eficiencia = en_eficiencia(m.pid);
                    }
                }
                None => {
                    let f = self.identificar(m);
                    self.fijos.insert((m.pid, m.creado), f);
                }
            }
            if m.suspendido && self.fijos.get(&(m.pid, m.creado)).is_some_and(|f| f.empaquetado) {
                v.memoria = 0;
            }
            valores.insert(m.pid, v);
        }
        self.anterior = anterior;

        // Agrupar: cada proceso sube hasta su ancestro de la misma familia.
        let por_pid: HashMap<u32, &nt::Muestra> = muestras.iter().filter(|m| m.pid != 0).map(|m| (m.pid, m)).collect();
        let fijo = |m: &nt::Muestra| &self.fijos[&(m.pid, m.creado)];
        let raiz = |m: &nt::Muestra| -> u32 {
            let mut actual = m;
            for _ in 0..32 {
                let Some(p) = por_pid.get(&actual.padre) else { break };
                let adoptado = ADOPTADOS.contains(&actual.exe.to_lowercase().as_str());
                if p.creado > actual.creado || p.pid == actual.pid || !(adoptado || fijo(p).familia == fijo(actual).familia) {
                    break;
                }
                actual = p;
            }
            actual.pid
        };
        let mut grupos: HashMap<u32, Vec<&nt::Muestra>> = HashMap::new();
        for m in por_pid.values() {
            grupos.entry(raiz(m)).or_default().push(m);
        }

        let nombre_de = |m: &nt::Muestra| -> String {
            if m.exe.eq_ignore_ascii_case("svchost.exe") {
                match servicios.get(&m.pid).map(Vec::as_slice) {
                    Some([uno]) => format!("Host de servicio: {uno}"),
                    Some([uno, ..]) => format!("Host de servicio: {uno} ({})", servicios[&m.pid].len()),
                    _ => "Host de servicio".into(),
                }
            } else {
                fijo(m).nombre.clone()
            }
        };
        let estado_de = |m: &nt::Muestra| {
            if m.suspendido {
                Estado::Suspendido
            } else if fijo(m).eficiencia {
                Estado::Eficiencia
            } else {
                Estado::Normal
            }
        };

        let mut entradas = Vec::with_capacity(grupos.len() + 1);
        for (pid_raiz, mut miembros) in grupos {
            let r = por_pid[&pid_raiz];
            let f = fijo(r);
            miembros.sort_by_key(|m| (m.pid != pid_raiz, m.creado, m.pid));
            let mut total = Valores::default();
            for m in &miembros {
                total.sumar(valores[&m.pid]);
            }
            let exe = r.exe.to_lowercase();
            let del_sistema = f.ruta.as_ref().is_none_or(|p| p.to_lowercase().starts_with(&self.windows));
            let categoria = if miembros.iter().any(|m| titulos.contains_key(&m.pid)) {
                Categoria::Aplicacion
            } else if del_sistema && (DE_WINDOWS.contains(&exe.as_str()) || exe == "explorer.exe" || exe == "sihost.exe") {
                Categoria::Windows
            } else {
                Categoria::SegundoPlano
            };
            let estado = if r.suspendido {
                Estado::Suspendido
            } else if miembros.iter().any(|m| fijo(m).eficiencia) {
                Estado::Eficiencia
            } else {
                Estado::Normal
            };
            let nombre = nombre_de(r);
            let simple = |tipo: Tipo, nombre: String| Hijo {
                ventana: 0,
                pid: pid_raiz,
                tipo,
                nombre,
                icono: f.icono.clone(),
                valores: Valores::default(),
                estado: Estado::Normal,
                exe: r.exe.clone(),
                ruta: f.ruta.clone(),
            };
            let hijos: Vec<Hijo> = if miembros.len() > 1 {
                miembros
                    .iter()
                    .map(|m| Hijo {
                        ventana: 0,
                        pid: m.pid,
                        tipo: Tipo::Proceso,
                        nombre: nombre_de(m),
                        icono: fijo(m).icono.clone(),
                        valores: valores[&m.pid],
                        estado: estado_de(m),
                        exe: m.exe.clone(),
                        ruta: fijo(m).ruta.clone(),
                    })
                    .collect()
            } else if let Some(t) = titulos.get(&pid_raiz) {
                t.iter().map(|(ventana, t)| Hijo { ventana: *ventana, ..simple(Tipo::Ventana, t.clone()) }).collect()
            } else {
                servicios.get(&pid_raiz).map(|s| s.iter().map(|s| simple(Tipo::Servicio, s.clone())).collect()).unwrap_or_default()
            };
            entradas.push(Entrada {
                clave: ((pid_raiz as u64) << 32) | (r.creado as u64 & 0xffff_ffff),
                nombre: if miembros.len() > 1 { format!("{nombre} ({})", miembros.len()) } else { nombre },
                editor: f.editor.clone(),
                exe: r.exe.clone(),
                ruta: f.ruta.clone(),
                icono: f.icono.clone(),
                pid: pid_raiz,
                pids: miembros.iter().map(|m| m.pid).collect(),
                categoria,
                valores: total,
                estado,
                hijos,
            });
        }

        let interrupciones = nt::tiempo_de_interrupciones();
        let cpu = segundos.filter(|_| self.interrupciones != 0).map_or(0.0, |s| {
            (interrupciones.saturating_sub(self.interrupciones) as f64 / (s * 1e7 * self.nucleos) * 100.0) as f32
        });
        self.interrupciones = interrupciones;
        self.cpu_interrupciones = cpu;
        entradas.push(Entrada {
            clave: 1,
            nombre: "Interrupciones del sistema".into(),
            editor: String::new(),
            exe: String::new(),
            ruta: None,
            icono: Rc::from(GENERICO),
            pid: 0,
            pids: Vec::new(),
            categoria: Categoria::Windows,
            valores: Valores { cpu, ..Default::default() },
            estado: Estado::Normal,
            hijos: Vec::new(),
        });
        self.entradas = entradas;
        self.muestras = muestras;
        self.por_proceso = valores;
    }
}
