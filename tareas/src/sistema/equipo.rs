//! Datos fijos del equipo: procesador, módulos de memoria, discos y adaptadores de red.
use super::recursos::abrir_dispositivo;
use windows::Win32::Foundation::{CloseHandle, ERROR_BUFFER_OVERFLOW, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount, IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED};
use windows::core::HSTRING;

#[derive(Default)]
pub struct Procesador {
    pub nombre: String,
    pub mhz_base: u32,
    pub sockets: u32,
    pub nucleos: u32,
    pub logicos: u32,
    pub l1: u64,
    pub l2: u64,
    pub l3: u64,
    pub virtualizacion: bool,
}

#[derive(Default)]
pub struct Modulos {
    pub instalada: u64,
    pub mts: u32,
    pub usadas: u32,
    pub ranuras: u32,
    pub formato: &'static str,
    pub tipo: &'static str,
}

pub struct Disco {
    pub numero: u32,
    pub modelo: String,
    pub letras: Vec<char>,
    /// "SSD (NVMe)", "HDD (SATA)", ...
    pub tipo: String,
    pub capacidad: u64,
    pub formateado: u64,
    pub del_sistema: bool,
    pub paginacion: bool,
}

pub struct Red {
    pub luid: u64,
    pub nombre: String,
    pub descripcion: String,
    pub wifi: bool,
    pub ipv4: String,
    pub ipv6: String,
    pub ssid: String,
    pub conexion: String,
    /// 0..100
    pub senal: u32,
}

fn texto_del_registro(clave: &str, valor: &str) -> Option<String> {
    let mut t = [0u16; 256];
    let mut largo = size_of_val(&t) as u32;
    unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(clave), &HSTRING::from(valor), RRF_RT_REG_SZ, None, Some(t.as_mut_ptr().cast()), Some(&mut largo)).ok().ok()?;
    }
    let fin = t.iter().position(|&c| c == 0).unwrap_or(t.len());
    Some(String::from_utf16_lossy(&t[..fin]).trim().to_string())
}

fn numero_del_registro(clave: &str, valor: &str) -> Option<u32> {
    let mut n = 0u32;
    let mut largo = 4u32;
    unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(clave), &HSTRING::from(valor), RRF_RT_REG_DWORD, None, Some((&raw mut n).cast()), Some(&mut largo)).ok().ok()?;
    }
    Some(n)
}

/// PROCESSOR_POWER_INFORMATION de Windows.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Energia {
    numero: u32,
    mhz_maximo: u32,
    mhz_actual: u32,
    mhz_limite: u32,
    estado_maximo: u32,
    estado_actual: u32,
}

#[link(name = "powrprof")]
unsafe extern "system" {
    fn CallNtPowerInformation(nivel: i32, entrada: *const std::ffi::c_void, largo_entrada: u32, salida: *mut std::ffi::c_void, largo_salida: u32) -> i32;
}

pub fn procesador() -> Procesador {
    const CPU: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let mut p = Procesador {
        nombre: texto_del_registro(CPU, "ProcessorNameString").unwrap_or_default(),
        mhz_base: numero_del_registro(CPU, "~MHz").unwrap_or(0),
        ..Default::default()
    };
    unsafe {
        p.logicos = GetActiveProcessorCount(ALL_PROCESSOR_GROUPS);
        // La velocidad de base nominal; la del registro es la medida al arrancar. Nivel 11: información de los procesadores.
        let mut energia = vec![Energia::default(); p.logicos.max(1) as usize];
        if CallNtPowerInformation(11, std::ptr::null(), 0, energia.as_mut_ptr().cast(), (energia.len() * size_of::<Energia>()) as u32) == 0 && energia[0].mhz_maximo > 0 {
            p.mhz_base = energia[0].mhz_maximo;
        }
        p.virtualizacion = IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED).as_bool() || std::arch::x86_64::__cpuid(1).ecx & (1 << 31) != 0;
        let mut largo = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationAll, None, &mut largo);
        let mut buffer = vec![0u64; largo as usize / 8 + 1];
        if GetLogicalProcessorInformationEx(RelationAll, Some(buffer.as_mut_ptr().cast()), &mut largo).is_ok() {
            let base = buffer.as_ptr() as *const u8;
            let mut desde = 0usize;
            while desde < largo as usize {
                let e = &*(base.add(desde) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
                if e.Relationship == RelationProcessorCore {
                    p.nucleos += 1;
                } else if e.Relationship == RelationProcessorPackage {
                    p.sockets += 1;
                } else if e.Relationship == RelationCache {
                    let c = &e.Anonymous.Cache;
                    match c.Level {
                        1 => p.l1 += c.CacheSize as u64,
                        2 => p.l2 += c.CacheSize as u64,
                        3 => p.l3 += c.CacheSize as u64,
                        _ => {}
                    }
                }
                desde += e.Size as usize;
            }
        }
    }
    p
}

/// Módulos de memoria según la tabla SMBIOS del equipo.
pub fn modulos() -> Modulos {
    let mut m = Modulos { formato: "—", tipo: "", ..Default::default() };
    unsafe {
        let mut kb = 0u64;
        if GetPhysicallyInstalledSystemMemory(&mut kb).is_ok() {
            m.instalada = kb * 1024;
        }
        let firma = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));
        let largo = GetSystemFirmwareTable(firma, 0, None);
        let mut datos = vec![0u8; largo as usize];
        if largo < 8 || GetSystemFirmwareTable(firma, 0, Some(&mut datos)) == 0 {
            return m;
        }
        let t = &datos[8..];
        let mut i = 0;
        while i + 4 <= t.len() {
            let (tipo, largo) = (t[i], t[i + 1] as usize);
            if largo < 4 || i + largo > t.len() {
                break;
            }
            let s = &t[i..i + largo];
            let palabra = |d: usize| if d + 2 <= s.len() { u16::from_le_bytes([s[d], s[d + 1]]) as u32 } else { 0 };
            // Tipo 17: un zócalo de memoria.
            if tipo == 17 && largo > 0x15 {
                m.ranuras += 1;
                if palabra(0x0C) != 0 {
                    m.usadas += 1;
                    m.formato = match s[0x0E] {
                        0x09 => "DIMM",
                        0x0D => "SODIMM",
                        0x0F => "Fila de chips",
                        _ => m.formato,
                    };
                    m.tipo = match s[0x12] {
                        0x18 => "DDR3",
                        0x1A => "DDR4",
                        0x1E => "LPDDR4",
                        0x22 => "DDR5",
                        0x23 => "LPDDR5",
                        _ => m.tipo,
                    };
                    // Velocidad configurada (0x20); si no está, la nominal (0x15).
                    let v = if palabra(0x20) != 0 { palabra(0x20) } else { palabra(0x15) };
                    m.mts = m.mts.max(v);
                }
            }
            // Saltar la parte fija y las cadenas, que terminan en doble cero.
            let mut j = i + largo;
            while j + 1 < t.len() && (t[j] != 0 || t[j + 1] != 0) {
                j += 1;
            }
            i = j + 2;
        }
    }
    m
}

fn consultar<E, S: Default>(h: HANDLE, codigo: u32, entrada: Option<&E>, salida: &mut S) -> bool {
    let mut devuelto = 0u32;
    unsafe {
        DeviceIoControl(
            h,
            codigo,
            entrada.map(|e| std::ptr::from_ref(e).cast()),
            if entrada.is_some() { size_of::<E>() as u32 } else { 0 },
            Some(std::ptr::from_mut(salida).cast()),
            size_of::<S>() as u32,
            Some(&mut devuelto),
            None,
        )
        .is_ok()
    }
}

/// En qué disco físico está cada letra.
fn letras_por_disco() -> Vec<(u32, char)> {
    (b'A'..=b'Z')
        .filter_map(|l| {
            let letra = l as char;
            let h = abrir_dispositivo(&format!(r"\\.\{letra}:"))?;
            let mut e = VOLUME_DISK_EXTENTS::default();
            let ok = consultar::<u8, _>(h, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, None, &mut e);
            unsafe {
                let _ = CloseHandle(h);
            }
            (ok && e.NumberOfDiskExtents > 0).then_some((e.Extents[0].DiskNumber, letra))
        })
        .collect()
}

pub fn discos(numeros: &[u32]) -> Vec<Disco> {
    let letras = letras_por_disco();
    let sistema = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).chars().next().unwrap_or('C');
    numeros
        .iter()
        .filter_map(|&numero| {
            let h = abrir_dispositivo(&format!(r"\\.\PhysicalDrive{numero}"))?;
            #[repr(C, align(8))]
            struct Descripcion([u8; 1024]);
            impl Default for Descripcion {
                fn default() -> Self {
                    Descripcion([0; 1024])
                }
            }
            let mut d = Descripcion::default();
            let consulta = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
            let (mut modelo, mut bus) = (String::new(), "");
            if consultar(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&consulta), &mut d) {
                let info = unsafe { &*(d.0.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
                let cadena = |desde: u32| -> String {
                    let desde = desde as usize;
                    if desde == 0 || desde >= d.0.len() {
                        return String::new();
                    }
                    let fin = d.0[desde..].iter().position(|&c| c == 0).unwrap_or(0);
                    String::from_utf8_lossy(&d.0[desde..desde + fin]).trim().to_string()
                };
                modelo = format!("{} {}", cadena(info.VendorIdOffset), cadena(info.ProductIdOffset)).trim().to_string();
                bus = match info.BusType {
                    t if t == BusTypeNvme => "NVMe",
                    t if t == BusTypeSata || t == BusTypeAta => "SATA",
                    t if t == BusTypeUsb => "USB",
                    t if t == BusTypeSd || t == BusTypeMmc => "SD",
                    t if t == BusTypeSas || t == BusTypeScsi => "SCSI",
                    t if t == BusTypeRAID => "RAID",
                    _ => "",
                };
            }
            let consulta = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
            let mut busqueda = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
            // Algunos discos no contestan: Windows toma los SATA por HDD.
            let clase = if !consultar(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&consulta), &mut busqueda) {
                match bus {
                    "SATA" => "HDD",
                    "NVMe" => "SSD",
                    _ => "Disco",
                }
            } else if busqueda.IncursSeekPenalty {
                "HDD"
            } else {
                "SSD"
            };
            let mut geometria = DISK_GEOMETRY_EX::default();
            consultar::<u8, _>(h, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, None, &mut geometria);
            unsafe {
                let _ = CloseHandle(h);
            }
            let mias: Vec<char> = letras.iter().filter(|l| l.0 == numero).map(|l| l.1).collect();
            let mut formateado = 0u64;
            let mut paginacion = false;
            for l in &mias {
                let mut total = 0u64;
                unsafe {
                    if GetDiskFreeSpaceExW(&HSTRING::from(format!(r"{l}:\")), None, Some(&mut total), None).is_ok() {
                        formateado += total;
                    }
                    paginacion |= GetFileAttributesW(&HSTRING::from(format!(r"{l}:\pagefile.sys"))) != INVALID_FILE_ATTRIBUTES;
                }
            }
            Some(Disco {
                numero,
                modelo,
                tipo: if bus.is_empty() { clase.to_string() } else { format!("{clase} ({bus})") },
                capacidad: geometria.DiskSize as u64,
                formateado,
                del_sistema: mias.contains(&sistema),
                paginacion,
                letras: mias,
            })
        })
        .collect()
}

fn texto(p: windows::core::PWSTR) -> String {
    unsafe { p.to_string().unwrap_or_default() }
}

/// Adaptadores de los que hay lecturas (físicos y conectados).
pub fn redes(luids: &[u64]) -> Vec<Red> {
    let mut lista = Vec::new();
    unsafe {
        let banderas = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut largo = 32 * 1024u32;
        let mut buffer: Vec<u64> = Vec::new();
        for _ in 0..3 {
            buffer.resize(largo as usize / 8 + 1, 0);
            let r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, banderas, None, Some(buffer.as_mut_ptr().cast()), &mut largo);
            if r != ERROR_BUFFER_OVERFLOW.0 {
                if r != 0 {
                    return lista;
                }
                break;
            }
        }
        let mut a = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !a.is_null() {
            let x = &*a;
            let luid = x.Luid.Value;
            if luids.contains(&luid) {
                let (mut ipv4, mut ipv6) = (String::new(), String::new());
                let mut u = x.FirstUnicastAddress;
                while !u.is_null() {
                    let dir = (*u).Address.lpSockaddr;
                    if !dir.is_null() && (*dir).sa_family == AF_INET && ipv4.is_empty() {
                        let v = &*(dir as *const SOCKADDR_IN);
                        ipv4 = std::net::Ipv4Addr::from(v.sin_addr.S_un.S_addr.to_ne_bytes()).to_string();
                    } else if !dir.is_null() && (*dir).sa_family == AF_INET6 {
                        let v = &*(dir as *const SOCKADDR_IN6);
                        let ip = std::net::Ipv6Addr::from(v.sin6_addr.u.Byte);
                        // Se prefiere una dirección global a la de enlace local.
                        let local = ip.segments()[0] & 0xffc0 == 0xfe80;
                        if ipv6.is_empty() || (!local && ipv6.starts_with("fe80")) {
                            ipv6 = ip.to_string();
                        }
                    }
                    u = (*u).Next;
                }
                lista.push(Red {
                    luid,
                    nombre: texto(x.FriendlyName),
                    descripcion: texto(x.Description),
                    wifi: x.IfType == IF_TYPE_IEEE80211,
                    ipv4,
                    ipv6,
                    ssid: String::new(),
                    conexion: if x.IfType == IF_TYPE_IEEE80211 { String::new() } else { "Ethernet".into() },
                    senal: 0,
                });
            }
            a = x.Next;
        }
    }
    for r in lista.iter_mut().filter(|r| r.wifi) {
        datos_wifi(r);
    }
    lista
}

/// SSID, norma y señal. En Windows 11 puede pedir permiso de ubicación: entonces queda vacío.
fn datos_wifi(r: &mut Red) {
    unsafe {
        let (mut version, mut h) = (0u32, HANDLE::default());
        if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
            return;
        }
        let mut interfaces: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut interfaces) == 0 && !interfaces.is_null() {
            let lista = std::slice::from_raw_parts((*interfaces).InterfaceInfo.as_ptr(), (*interfaces).dwNumberOfItems as usize);
            for i in lista {
                let fin = i.strInterfaceDescription.iter().position(|&c| c == 0).unwrap_or(0);
                if String::from_utf16_lossy(&i.strInterfaceDescription[..fin]) != r.descripcion {
                    continue;
                }
                let (mut largo, mut datos) = (0u32, std::ptr::null_mut());
                if WlanQueryInterface(h, &i.InterfaceGuid, wlan_intf_opcode_current_connection, None, &mut largo, &mut datos, None) == 0 {
                    let a = &(*(datos as *const WLAN_CONNECTION_ATTRIBUTES)).wlanAssociationAttributes;
                    let n = (a.dot11Ssid.uSSIDLength as usize).min(a.dot11Ssid.ucSSID.len());
                    r.ssid = String::from_utf8_lossy(&a.dot11Ssid.ucSSID[..n]).into_owned();
                    r.senal = a.wlanSignalQuality;
                    r.conexion = match a.dot11PhyType.0 {
                        4 => "802.11a",
                        5 => "802.11b",
                        6 => "802.11g",
                        7 => "802.11n",
                        8 => "802.11ac",
                        10 => "802.11ax",
                        11 => "802.11be",
                        _ => "Wi-Fi",
                    }
                    .into();
                    WlanFreeMemory(datos);
                }
            }
            WlanFreeMemory(interfaces as *const _);
        }
        WlanCloseHandle(h, None);
    }
}
