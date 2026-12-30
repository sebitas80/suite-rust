//! Tarjetas gráficas (DXGI), temperatura (D3DKMT) y contadores de rendimiento de Windows (PDH).
use std::collections::HashMap;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, w};

/// PDH_FMT_DOUBLE sin recortar a 100 (PDH_FMT_NOCAP100): la velocidad del procesador puede superar la base.
const SIN_TOPE: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);

#[derive(Default)]
pub struct Tarjeta {
    pub nombre: String,
    /// Parte del nombre de instancia de los contadores: "luid_0x00000000_0x0000d1b3".
    clave: String,
    luid: (i32, u32),
    /// Memoria de fábrica de la tarjeta.
    pub dedicada: u64,
    /// Parte de la anterior que Windows no puede usar.
    pub reservada: u64,
    pub compartida: u64,
    pub controlador: String,
    pub fecha: String,
    /// "12 (FL 12.2)".
    pub directx: String,
    pub ubicacion: String,
}

#[derive(Default, Clone)]
pub struct Uso {
    /// Motor ("3D", "Copy", ...) → porcentaje.
    pub motores: Vec<(String, f32)>,
    pub total: f32,
    pub dedicada: u64,
    pub compartida: u64,
    /// Grados; 0 si el controlador no la informa.
    pub temperatura: f32,
}

#[repr(C)]
struct AbrirPorLuid {
    luid: LUID,
    adaptador: u32,
}

#[repr(C)]
struct Consulta {
    adaptador: u32,
    tipo: i32,
    datos: *mut std::ffi::c_void,
    largo: u32,
}

#[repr(C)]
#[derive(Default)]
struct DatosDeRendimiento {
    fisico: u32,
    frecuencia: u64,
    frecuencia_maxima: u64,
    frecuencia_maxima_oc: u64,
    ancho_memoria: u64,
    ancho_pcie: u64,
    ventilador: u32,
    consumo: u32,
    /// Décimas de grado.
    temperatura: u32,
    estado: u8,
}

#[repr(C)]
#[derive(Default)]
struct Direccion {
    bus: u32,
    dispositivo: u32,
    funcion: u32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTOpenAdapterFromLuid(a: *mut AbrirPorLuid) -> i32;
    fn D3DKMTQueryAdapterInfo(c: *const Consulta) -> i32;
    fn D3DKMTCloseAdapter(a: *const u32) -> i32;
}

fn preguntar<T: Default>(luid: (i32, u32), tipo: i32) -> Option<T> {
    unsafe {
        let mut a = AbrirPorLuid { luid: LUID { HighPart: luid.0, LowPart: luid.1 }, adaptador: 0 };
        if D3DKMTOpenAdapterFromLuid(&mut a) < 0 {
            return None;
        }
        let mut salida = T::default();
        let c = Consulta { adaptador: a.adaptador, tipo, datos: (&raw mut salida).cast(), largo: size_of::<T>() as u32 };
        let r = D3DKMTQueryAdapterInfo(&c);
        D3DKMTCloseAdapter(&a.adaptador);
        (r >= 0).then_some(salida)
    }
}

fn texto_del_registro(clave: &str, valor: &str) -> Option<String> {
    let mut t = [0u16; 256];
    let mut largo = size_of_val(&t) as u32;
    unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(clave), &HSTRING::from(valor), RRF_RT_REG_SZ, None, Some(t.as_mut_ptr().cast()), Some(&mut largo)).ok().ok()?;
    }
    let fin = t.iter().position(|&c| c == 0).unwrap_or(t.len());
    Some(String::from_utf16_lossy(&t[..fin]))
}

fn numero_del_registro(clave: &str, valor: &str) -> Option<u64> {
    let mut n = 0u64;
    let mut largo = 8u32;
    unsafe {
        // Vale tanto para un valor de 32 bits como de 64.
        RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(clave), &HSTRING::from(valor), RRF_RT_REG_DWORD | RRF_RT_REG_QWORD, None, Some((&raw mut n).cast()), Some(&mut largo))
            .ok()
            .ok()?;
    }
    Some(n)
}

struct Controlador {
    version: String,
    fecha: String,
    memoria: u64,
}

/// Datos del controlador instalado para ese nombre de tarjeta.
fn controlador(nombre: &str) -> Controlador {
    for n in 0..16 {
        let clave = format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{n:04}");
        if texto_del_registro(&clave, "DriverDesc").as_deref() == Some(nombre) {
            // La fecha viene como mes-día-año.
            let fecha = texto_del_registro(&clave, "DriverDate").unwrap_or_default();
            let p: Vec<&str> = fecha.split('-').collect();
            return Controlador {
                version: texto_del_registro(&clave, "DriverVersion").unwrap_or_default(),
                fecha: if p.len() == 3 { format!("{}/{}/{}", p[1], p[0], p[2]) } else { fecha },
                memoria: numero_del_registro(&clave, "HardwareInformation.qwMemorySize").unwrap_or(0),
            };
        }
    }
    Controlador { version: String::new(), fecha: String::new(), memoria: 0 }
}

/// Versión de DirectX y nivel de funciones, según lo que anotó Windows para ese adaptador.
fn directx(luid: (i32, u32)) -> String {
    let buscado = ((luid.0 as u64) << 32) | luid.1 as u64;
    const RAIZ: &str = r"SOFTWARE\Microsoft\DirectX";
    unsafe {
        let mut raiz = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(RAIZ), None, KEY_READ, &mut raiz).is_err() {
            return String::new();
        }
        let mut salida = String::new();
        for i in 0..64 {
            let mut nombre = [0u16; 128];
            let mut largo = nombre.len() as u32;
            if RegEnumKeyExW(raiz, i, Some(windows::core::PWSTR(nombre.as_mut_ptr())), &mut largo, None, None, None, None).is_err() {
                break;
            }
            let clave = format!(r"{RAIZ}\{}", String::from_utf16_lossy(&nombre[..largo as usize]));
            if numero_del_registro(&clave, "AdapterLuid") == Some(buscado) {
                if let Some(n) = numero_del_registro(&clave, "MaxD3D12FeatureLevel") {
                    // 0xc200 es el nivel 12.2.
                    salida = format!("12 (FL {}.{})", n >> 12, (n >> 8) & 0xf);
                }
                break;
            }
        }
        let _ = RegCloseKey(raiz);
        salida
    }
}

pub fn tarjetas() -> Vec<Tarjeta> {
    let mut lista = Vec::new();
    unsafe {
        let Ok(fabrica) = CreateDXGIFactory1::<IDXGIFactory1>() else { return lista };
        let mut n = 0;
        while let Ok(a) = fabrica.EnumAdapters1(n) {
            n += 1;
            let Ok(d) = a.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let fin = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
            let nombre = String::from_utf16_lossy(&d.Description[..fin]);
            let luid = (d.AdapterLuid.HighPart, d.AdapterLuid.LowPart);
            let c = controlador(&nombre);
            // Tipo 6: dirección en el bus PCI.
            let ubicacion = preguntar::<Direccion>(luid, 6).map_or_else(String::new, |d| format!("Bus PCI {}, dispositivo {}, función {}", d.bus, d.dispositivo, d.funcion));
            let visible = d.DedicatedVideoMemory as u64;
            // El controlador informa algo menos que la memoria de fábrica de la tarjeta (8151 MB en una de 8 GB);
            // la de fábrica es siempre múltiplo de 512 MB, y es la que muestra Windows.
            let dedicada = c.memoria.div_ceil(512 << 20).saturating_mul(512 << 20).max(visible);
            lista.push(Tarjeta {
                clave: format!("luid_0x{:08x}_0x{:08x}", luid.0 as u32, luid.1),
                luid,
                dedicada,
                reservada: dedicada - visible,
                compartida: d.SharedSystemMemory as u64,
                nombre,
                controlador: c.version,
                fecha: c.fecha,
                directx: directx(luid),
                ubicacion,
            });
        }
    }
    lista
}

/// Consulta de contadores de rendimiento (los mismos que usa el Administrador de tareas).
pub struct Contadores {
    consulta: PDH_HQUERY,
    motores: PDH_HCOUNTER,
    dedicada: PDH_HCOUNTER,
    compartida: PDH_HCOUNTER,
    /// "% Processor Performance": velocidad actual respecto de la base.
    cpu: PDH_HCOUNTER,
    /// Lista de páginas modificadas y las tres listas en espera.
    memoria: [PDH_HCOUNTER; 4],
}

#[derive(Default)]
pub struct Lectura {
    pub tarjetas: Vec<Uso>,
    /// Velocidad del procesador en porcentaje de la base.
    pub rendimiento_cpu: f64,
    /// Bytes modificados y bytes "En caché" (modificados más en espera).
    pub modificada: u64,
    pub en_cache: u64,
}

fn agregar(consulta: PDH_HQUERY, ruta: PCWSTR) -> PDH_HCOUNTER {
    let mut c = PDH_HCOUNTER::default();
    unsafe { PdhAddEnglishCounterW(consulta, ruta, 0, &mut c) };
    c
}

/// (instancia, valor) de un contador con comodín.
fn valores(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let (mut largo, mut cuantos) = (0u32, 0u32);
        PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut largo, &mut cuantos, None);
        if largo == 0 {
            return Vec::new();
        }
        let mut buffer = vec![0u64; largo as usize / 8 + 1];
        let p = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut largo, &mut cuantos, Some(p)) != 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(p, cuantos as usize)
            .iter()
            .map(|i| (i.szName.to_string().unwrap_or_default().to_lowercase(), i.FmtValue.Anonymous.doubleValue))
            .collect()
    }
}

impl Contadores {
    pub fn nuevos() -> Option<Contadores> {
        unsafe {
            let mut consulta = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut consulta) != 0 {
                return None;
            }
            let c = Contadores {
                consulta,
                motores: agregar(consulta, w!(r"\GPU Engine(*)\Utilization Percentage")),
                dedicada: agregar(consulta, w!(r"\GPU Adapter Memory(*)\Dedicated Usage")),
                compartida: agregar(consulta, w!(r"\GPU Adapter Memory(*)\Shared Usage")),
                cpu: agregar(consulta, w!(r"\Processor Information(_Total)\% Processor Performance")),
                memoria: [
                    agregar(consulta, w!(r"\Memory\Modified Page List Bytes")),
                    agregar(consulta, w!(r"\Memory\Standby Cache Core Bytes")),
                    agregar(consulta, w!(r"\Memory\Standby Cache Normal Priority Bytes")),
                    agregar(consulta, w!(r"\Memory\Standby Cache Reserve Bytes")),
                ],
            };
            PdhCollectQueryData(consulta);
            Some(c)
        }
    }

    pub fn leer(&self, tarjetas: &[Tarjeta]) -> Lectura {
        let mut l = Lectura::default();
        unsafe {
            if PdhCollectQueryData(self.consulta) != 0 {
                return l;
            }
            let valor = |c: PDH_HCOUNTER| {
                let mut v = PDH_FMT_COUNTERVALUE::default();
                (PdhGetFormattedCounterValue(c, SIN_TOPE, None, &mut v) == 0).then(|| v.Anonymous.doubleValue)
            };
            l.rendimiento_cpu = valor(self.cpu).unwrap_or(0.0);
            let memoria = self.memoria.map(|c| valor(c).unwrap_or(0.0) as u64);
            l.modificada = memoria[0];
            l.en_cache = memoria.iter().sum();
        }
        let (motores, dedicada, compartida) = (valores(self.motores), valores(self.dedicada), valores(self.compartida));
        for t in tarjetas {
            // Cada proceso aporta una instancia por motor: se suman por motor físico y se agrupa por tipo.
            let mut por_motor: HashMap<(&str, &str), f64> = HashMap::new();
            for (nombre, valor) in motores.iter().filter(|m| m.0.contains(&t.clave)) {
                let Some((_, resto)) = nombre.split_once("_eng_") else { continue };
                let Some((numero, tipo)) = resto.split_once("_engtype_") else { continue };
                *por_motor.entry((tipo, numero)).or_default() += valor;
            }
            let mut por_tipo: HashMap<&str, f64> = HashMap::new();
            for ((tipo, _), v) in &por_motor {
                let e = por_tipo.entry(tipo).or_default();
                *e = e.max(*v);
            }
            let sumar = |lista: &[(String, f64)]| lista.iter().filter(|x| x.0.contains(&t.clave)).map(|x| x.1).sum::<f64>() as u64;
            let mut uso = Uso {
                total: por_tipo.values().fold(0.0f64, |a, &b| a.max(b)).min(100.0) as f32,
                motores: por_tipo.iter().map(|(n, v)| (n.to_string(), v.min(100.0) as f32)).collect(),
                dedicada: sumar(&dedicada),
                compartida: sumar(&compartida),
                temperatura: 0.0,
            };
            // Tipo 62: datos de rendimiento del adaptador.
            if let Some(d) = preguntar::<DatosDeRendimiento>(t.luid, 62) {
                uso.temperatura = d.temperatura as f32 / 10.0;
            }
            l.tarjetas.push(uso);
        }
        l
    }
}

impl Drop for Contadores {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.consulta);
        }
    }
}
