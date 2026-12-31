//! Red e Internet: Wi-Fi, Ethernet, VPN, zona con cobertura, modo avión, proxy y adaptadores.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use crate::{fondo, radios};
use kit::shell;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Mutex;
use windows::Devices::Radios::RadioKind;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::{NetworkOperatorTetheringManager, TetheringOperationalState};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_INCLUDE_PREFIX, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH};
use windows::Win32::NetworkManagement::Rras::{RASCONNW, RASENTRYNAMEW, RasEnumConnectionsW, RasEnumEntriesW};
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED, NLM_NETWORK_CATEGORY_PRIVATE, NetworkListManager};
use windows::Win32::Networking::WinInet::{INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED, InternetSetOptionW};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{BOOL, HSTRING, PCWSTR};

const INTERNET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "red" => estado(),
        "red/wifi" => wifi(),
        "red/ethernet" => ethernet(),
        "red/vpn" => vpn(),
        "red/cobertura" => cobertura(),
        "red/avion" => avion(),
        "red/proxy" => proxy(),
        "red/avanzada" => avanzada(),
        _ => Vec::new(),
    }
}

// ---------- adaptadores ----------

struct Adaptador {
    /// El identificador `{…}`.
    id: String,
    nombre: String,
    descripcion: String,
    tipo: u32,
    conectado: bool,
    mac: String,
    ips: Vec<IpAddr>,
    puertas: Vec<IpAddr>,
    dns: Vec<IpAddr>,
    velocidad: u64,
}

const ETHERNET: u32 = 6;
const WIFI: u32 = 71;

unsafe fn ip(a: &SOCKET_ADDRESS) -> Option<IpAddr> {
    let s = unsafe { a.lpSockaddr.as_ref() }?;
    if s.sa_family == AF_INET {
        let v4 = unsafe { &*a.lpSockaddr.cast::<SOCKADDR_IN>() };
        Some(IpAddr::V4(Ipv4Addr::from(unsafe { v4.sin_addr.S_un.S_addr }.to_ne_bytes())))
    } else if s.sa_family == AF_INET6 {
        let v6 = unsafe { &*a.lpSockaddr.cast::<SOCKADDR_IN6>() };
        Some(IpAddr::V6(Ipv6Addr::from(unsafe { v6.sin6_addr.u.Byte })))
    } else {
        None
    }
}

fn adaptadores() -> Vec<Adaptador> {
    let banderas = GAA_FLAG_INCLUDE_PREFIX | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut bytes = 16 * 1024u32;
    let mut memoria;
    loop {
        memoria = vec![0u64; bytes.div_ceil(8) as usize];
        let r = unsafe { GetAdaptersAddresses(AF_UNSPEC.0.into(), banderas, None, Some(memoria.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()), &mut bytes) };
        match r {
            0 => break,
            111 => continue, // hacía falta más lugar
            _ => return Vec::new(),
        }
    }
    let mut v = Vec::new();
    let mut p = memoria.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    while let Some(a) = unsafe { p.as_ref() } {
        p = a.Next;
        // El de bucle y los túneles no le importan a nadie.
        if a.IfType != ETHERNET && a.IfType != WIFI && a.IfType != 23 {
            continue;
        }
        let mac = a.PhysicalAddress[..a.PhysicalAddressLength.min(8) as usize].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join("-");
        let mut ips = Vec::new();
        let mut u = a.FirstUnicastAddress;
        while let Some(x) = unsafe { u.as_ref() } {
            ips.extend(unsafe { ip(&x.Address) });
            u = x.Next;
        }
        let mut puertas = Vec::new();
        let mut g = a.FirstGatewayAddress;
        while let Some(x) = unsafe { g.as_ref() } {
            puertas.extend(unsafe { ip(&x.Address) });
            g = x.Next;
        }
        let mut dns = Vec::new();
        let mut d = a.FirstDnsServerAddress;
        while let Some(x) = unsafe { d.as_ref() } {
            dns.extend(unsafe { ip(&x.Address) });
            d = x.Next;
        }
        v.push(Adaptador {
            id: unsafe { a.AdapterName.to_string() }.unwrap_or_default(),
            nombre: unsafe { a.FriendlyName.to_string() }.unwrap_or_default(),
            descripcion: unsafe { a.Description.to_string() }.unwrap_or_default(),
            tipo: a.IfType,
            conectado: a.OperStatus.0 == 1,
            mac,
            ips,
            puertas,
            dns,
            velocidad: a.ReceiveLinkSpeed,
        });
    }
    v.sort_by_key(|a| (!a.conectado, a.nombre.to_lowercase()));
    v
}

fn velocidad(bits: u64) -> String {
    if bits == 0 || bits == u64::MAX {
        "—".into()
    } else if bits >= 1_000_000_000 {
        format!("{:.1} Gbps", bits as f64 / 1e9).replace('.', ",").replace(",0 ", " ")
    } else {
        format!("{} Mbps", bits / 1_000_000)
    }
}

fn juntar(v: &[IpAddr], filtro: impl Fn(&&IpAddr) -> bool) -> String {
    let t = v.iter().filter(filtro).map(IpAddr::to_string).collect::<Vec<_>>().join(", ");
    if t.is_empty() { "—".into() } else { t }
}

/// Las filas con los datos de un adaptador.
fn propiedades(a: &Adaptador) -> Vec<Fila> {
    let datos = [
        ("Estado", if a.conectado { "Conectado".to_string() } else { "Desconectado".to_string() }),
        ("Velocidad del vínculo", velocidad(if a.conectado { a.velocidad } else { 0 })),
        ("Dirección IPv4", juntar(&a.ips, |i| i.is_ipv4())),
        ("Dirección IPv6", juntar(&a.ips, |i| i.is_ipv6())),
        ("Puerta de enlace", juntar(&a.puertas, |_| true)),
        ("Servidores DNS", juntar(&a.dns, |i| i.is_ipv4())),
        ("Dirección física (MAC)", if a.mac.is_empty() { "—".into() } else { a.mac.clone() }),
        ("Adaptador", a.descripcion.clone()),
    ];
    let copiar = datos.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\r\n");
    let mut f: Vec<Fila> = datos.into_iter().map(|(k, v)| valor('\u{E946}', k, v)).collect();
    f.push(boton('\u{E8C8}', "Copiar las propiedades", "", "Copiar", move || {
        cambios::aplicar("portapapeles", "red", || {
            kit::campo::copiar(&copiar, crate::hwnd());
            true
        });
    }));
    f
}

/// (nombre de la red, categoría) de la conexión de un adaptador.
fn perfil_de_red(id: &str) -> Option<(String, i32)> {
    let m: INetworkListManager = unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }.ok()?;
    let lista = unsafe { m.GetNetworkConnections() }.ok()?;
    loop {
        let mut uno = [None];
        unsafe { lista.Next(&mut uno, None) }.ok()?;
        let c = uno[0].take()?;
        let guid = unsafe { c.GetAdapterId() }.ok()?;
        if format!("{{{guid:?}}}").eq_ignore_ascii_case(id) {
            let red = unsafe { c.GetNetwork() }.ok()?;
            let nombre = unsafe { red.GetName() }.ok()?.to_string();
            let categoria = unsafe { red.GetCategory() }.ok()?.0;
            return Some((nombre, categoria));
        }
    }
}

fn fila_de_perfil(a: &Adaptador) -> Option<Fila> {
    let (red, categoria) = perfil_de_red(&a.id)?;
    if categoria == NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED.0 {
        return Some(valor('\u{E774}', format!("Perfil de \"{red}\""), "Dominio"));
    }
    let privada = cambios::falso(&format!("perfil:{}", a.id)).map_or(categoria == NLM_NETWORK_CATEGORY_PRIVATE.0, |v| v == "true");
    let (id, nombre) = (a.id.clone(), a.nombre.replace('\'', "''"));
    Some(lista('\u{E774}', format!("Tipo de perfil de \"{red}\""), "Privada: el equipo se ve en tu red (pide permiso)", textos(&["Pública", "Privada"]), Some(usize::from(privada)), move |i| {
        let tipo = if i == 1 { "Private" } else { "Public" };
        cambios::aplicar(&format!("perfil:{id}"), i == 1, || {
            cambios::como_admin("powershell.exe", &format!("-NoProfile -WindowStyle Hidden -Command \"Set-NetConnectionProfile -InterfaceAlias '{nombre}' -NetworkCategory {tipo}\""))
        });
    }))
}

fn estado() -> Vec<Fila> {
    let todos = adaptadores();
    let activo = todos.iter().find(|a| a.conectado && !a.puertas.is_empty()).or_else(|| todos.iter().find(|a| a.conectado));
    match activo {
        Some(a) => {
            let glifo = if a.tipo == WIFI { '\u{E701}' } else { '\u{E839}' };
            let red = perfil_de_red(&a.id).map(|p| p.0).unwrap_or_else(|| a.nombre.clone());
            vec![barra_de_estado(glifo, red, format!("{} · Conectado", a.nombre))]
        }
        None => vec![barra_de_estado('\u{EB55}', "Sin conexión".into(), "No estás conectado a ninguna red".into())],
    }
}

fn barra_de_estado(glifo: char, titulo: String, detalle: String) -> Fila {
    Fila { icono: glifo, titulo, detalle, control: Control::Valor(String::new()) }
}

// ---------- Wi-Fi ----------

struct Red {
    ssid: String,
    perfil: String,
    senal: u32,
    segura: bool,
    conectada: bool,
    wpa3: bool,
}

struct Wlan {
    h: HANDLE,
    interfaz: windows::core::GUID,
}

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.h, None);
        }
    }
}

fn abrir_wlan() -> Option<Wlan> {
    unsafe {
        let (mut h, mut version) = (HANDLE::default(), 0u32);
        if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
            return None;
        }
        let mut lista: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut lista) != 0 || lista.is_null() {
            WlanCloseHandle(h, None);
            return None;
        }
        let primera = ((*lista).dwNumberOfItems > 0).then(|| (*lista).InterfaceInfo[0].InterfaceGuid);
        WlanFreeMemory(lista.cast());
        match primera {
            Some(interfaz) => Some(Wlan { h, interfaz }),
            None => {
                WlanCloseHandle(h, None);
                None
            }
        }
    }
}

fn ssid(s: &DOT11_SSID) -> String {
    String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned()
}

/// Las redes a la vista, una por nombre. El error es el código de Windows.
fn redes(w: &Wlan) -> Result<Vec<Red>, u32> {
    unsafe {
        let mut lista: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        let r = WlanGetAvailableNetworkList(w.h, &w.interfaz, 0, None, &mut lista);
        if r != 0 || lista.is_null() {
            return Err(r);
        }
        let todas = std::slice::from_raw_parts((*lista).Network.as_ptr(), (*lista).dwNumberOfItems as usize);
        let mut v: Vec<Red> = Vec::new();
        for n in todas {
            let nombre = ssid(&n.dot11Ssid);
            if nombre.is_empty() {
                continue;
            }
            let conectada = n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
            let perfil = de_ancho(&n.strProfileName);
            match v.iter_mut().find(|r| r.ssid == nombre) {
                Some(r) => {
                    r.senal = r.senal.max(n.wlanSignalQuality);
                    r.conectada |= conectada;
                    if r.perfil.is_empty() {
                        r.perfil = perfil;
                    }
                }
                None => v.push(Red { ssid: nombre, perfil, senal: n.wlanSignalQuality, segura: n.bSecurityEnabled.as_bool(), conectada, wpa3: n.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_WPA3_SAE }),
            }
        }
        WlanFreeMemory(lista.cast());
        v.sort_by_key(|r| (!r.conectada, std::cmp::Reverse(r.senal)));
        Ok(v)
    }
}

/// Las redes guardadas en este equipo.
fn perfiles(w: &Wlan) -> Vec<String> {
    unsafe {
        let mut lista: *mut WLAN_PROFILE_INFO_LIST = std::ptr::null_mut();
        if WlanGetProfileList(w.h, &w.interfaz, None, &mut lista) != 0 || lista.is_null() {
            return Vec::new();
        }
        let v = std::slice::from_raw_parts((*lista).ProfileInfo.as_ptr(), (*lista).dwNumberOfItems as usize).iter().map(|p| de_ancho(&p.strProfileName)).collect();
        WlanFreeMemory(lista.cast());
        v
    }
}

fn conectar(perfil: String) {
    cambios::aplicar(&format!("wifi:conectar:{perfil}"), 1, || {
        let Some(w) = abrir_wlan() else { return false };
        let nombre = HSTRING::from(perfil.as_str());
        let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(nombre.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() };
        unsafe { WlanConnect(w.h, &w.interfaz, &p, None) == 0 }
    });
}

fn xml(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// El perfil de una red nueva: abierta, WPA2 o WPA3 con contraseña.
pub fn perfil_xml(nombre: &str, clave: &str, wpa3: bool) -> String {
    let seguridad = if clave.is_empty() {
        "<authEncryption><authentication>open</authentication><encryption>none</encryption><useOneX>false</useOneX></authEncryption>".to_string()
    } else {
        let auth = if wpa3 { "WPA3SAE" } else { "WPA2PSK" };
        format!("<authEncryption><authentication>{auth}</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption><sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", xml(clave))
    };
    let n = xml(nombre);
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{n}</name><SSIDConfig><SSID><name>{n}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security>{seguridad}</security></MSM></WLANProfile>")
}

/// Guarda el perfil de una red nueva y se conecta. La contraseña no se anota en ningún lado.
fn conectar_nueva(nombre: String, clave: String, wpa3: bool) {
    let bien = cambios::aplicar(&format!("wifi:perfil:{nombre}"), 1, || {
        let Some(w) = abrir_wlan() else { return false };
        let perfil = HSTRING::from(perfil_xml(&nombre, &clave, wpa3));
        let mut motivo = 0;
        unsafe { WlanSetProfile(w.h, &w.interfaz, 0, &perfil, PCWSTR::null(), BOOL(1).as_bool(), None, &mut motivo) == 0 }
    });
    if bien {
        conectar(nombre);
    } else {
        shell::avisar_error(crate::hwnd(), "Configuración", "No se pudo agregar la red", "Revisá la contraseña (al menos 8 letras).");
    }
}

/// La red para la que se está escribiendo la contraseña.
static PIDIENDO: Mutex<String> = Mutex::new(String::new());

fn pidiendo() -> String {
    PIDIENDO.lock().map(|p| p.clone()).unwrap_or_default()
}

fn pedir_clave(red: String) {
    if let Ok(mut p) = PIDIENDO.lock() {
        *p = red;
    }
}

fn glifo_de_senal(s: u32) -> char {
    match s {
        0..30 => '\u{E872}',
        30..55 => '\u{E873}',
        55..80 => '\u{E874}',
        _ => '\u{E701}',
    }
}

fn wifi() -> Vec<Fila> {
    let radio = radios::buscar(RadioKind::WiFi);
    let w = abrir_wlan();
    if radio.is_none() && w.is_none() {
        return vec![valor('\u{E701}', "Este equipo no tiene Wi-Fi", "")];
    }
    let encendida = radio.as_ref().is_none_or(|a| a.encendida);
    let mut f = vec![interruptor('\u{E701}', "Wi-Fi", "", encendida, |si| {
        radios::poner(RadioKind::WiFi, si);
    })];
    let Some(w) = w else { return f };
    if encendida {
        match redes(&w) {
            Err(5) => {
                f.push(valor('\u{E81D}', "Windows necesita la ubicación activada para listar las redes", ""));
                f.push(crate::filas::pagina('\u{E81D}', "Permisos de ubicación", "En Privacidad", "privacidad/permisos/location"));
            }
            Err(e) => f.push(valor('\u{E783}', format!("No se pudieron leer las redes (error {e})"), "")),
            Ok(v) => {
                f.push(grupo("Redes disponibles"));
                if v.is_empty() {
                    f.push(valor('\u{E701}', "No se ve ninguna red", ""));
                }
                for r in v {
                    let conectada = cambios::falso("wifi:conectada").map_or(r.conectada, |x| x == r.ssid);
                    let detalle = format!("{}{}", if r.segura { "Segura" } else { "Abierta" }, if conectada { " · Conectada" } else if !r.perfil.is_empty() { " · Conocida" } else { "" });
                    let glifo = glifo_de_senal(r.senal);
                    let nombre = r.ssid.clone();
                    f.push(if conectada {
                        boton(glifo, r.ssid.clone(), detalle, "Desconectar", || {
                            cambios::aplicar("wifi:conectada", "", || abrir_wlan().is_some_and(|w| unsafe { WlanDisconnect(w.h, &w.interfaz, None) } == 0));
                        })
                    } else if !r.perfil.is_empty() {
                        let p = r.perfil.clone();
                        boton(glifo, r.ssid.clone(), detalle, "Conectar", move || conectar(p.clone()))
                    } else if !r.segura {
                        let n = nombre.clone();
                        boton(glifo, r.ssid.clone(), detalle, "Conectar", move || conectar_nueva(n.clone(), String::new(), false))
                    } else {
                        let n = nombre.clone();
                        boton(glifo, r.ssid.clone(), detalle, "Conectar", move || pedir_clave(n.clone()))
                    });
                    if pidiendo() == nombre && r.perfil.is_empty() {
                        let wpa3 = r.wpa3;
                        f.push(texto('\u{E72E}', "Contraseña de la red", "Escribila y apretá Entrar", "", move |clave| {
                            pedir_clave(String::new());
                            conectar_nueva(nombre.clone(), clave, wpa3);
                        }));
                    }
                }
            }
        }
        f.push(boton('\u{E72C}', "Buscar redes de nuevo", "", "Buscar", || {
            if let Some(w) = abrir_wlan() {
                unsafe {
                    WlanScan(w.h, &w.interfaz, None, None, None);
                }
            }
        }));
    }
    let guardadas = perfiles(&w);
    if !guardadas.is_empty() {
        f.push(grupo("Redes conocidas"));
        for p in guardadas {
            if cambios::falso(&format!("wifi:olvidar:{p}")).is_some() {
                continue;
            }
            let n = p.clone();
            f.push(boton('\u{E701}', p, "", "Olvidar", move || {
                if shell::preguntar(crate::hwnd(), "Configuración", &format!("¿Olvidar la red \"{n}\"?"), "Para volver a conectarte vas a necesitar la contraseña.", "Olvidar") {
                    let n2 = n.clone();
                    cambios::aplicar(&format!("wifi:olvidar:{n}"), 1, || {
                        abrir_wlan().is_some_and(|w| unsafe { WlanDeleteProfile(w.h, &w.interfaz, &HSTRING::from(n2), None) } == 0)
                    });
                }
            }));
        }
    }
    f.push(original('\u{E713}', "Más opciones de Wi-Fi", "Direcciones aleatorias, propiedades, uso de datos", "ms-settings:network-wifi"));
    f
}

// ---------- Ethernet ----------

fn ethernet() -> Vec<Fila> {
    let todos = adaptadores();
    let mut f = Vec::new();
    for a in todos.iter().filter(|a| a.tipo == ETHERNET) {
        f.push(grupo(a.nombre.clone()));
        f.extend(fila_de_perfil(a));
        f.extend(propiedades(a));
    }
    if f.is_empty() {
        f.push(valor('\u{E839}', "No hay adaptadores Ethernet", ""));
    }
    f.push(boton('\u{E90F}', "Asignar IP y DNS a mano", "En las propiedades del adaptador", "Abrir", || {
        cambios::abrir_programa("ncpa.cpl", "");
    }));
    f
}

// ---------- VPN ----------

fn vpns() -> Vec<String> {
    unsafe {
        let (mut bytes, mut cuantas) = (0u32, 0u32);
        RasEnumEntriesW(PCWSTR::null(), PCWSTR::null(), None, &mut bytes, &mut cuantas);
        if bytes == 0 {
            return Vec::new();
        }
        let n = (bytes as usize).div_ceil(size_of::<RASENTRYNAMEW>());
        let mut v = vec![RASENTRYNAMEW::default(); n.max(1)];
        v[0].dwSize = size_of::<RASENTRYNAMEW>() as u32;
        bytes = (v.len() * size_of::<RASENTRYNAMEW>()) as u32;
        if RasEnumEntriesW(PCWSTR::null(), PCWSTR::null(), Some(v.as_mut_ptr()), &mut bytes, &mut cuantas) != 0 {
            return Vec::new();
        }
        v.iter().take(cuantas as usize).map(|e| {
            let nombre = e.szEntryName;
            de_ancho(&nombre)
        }).collect()
    }
}

fn vpns_conectadas() -> Vec<String> {
    unsafe {
        let mut v = vec![RASCONNW::default(); 16];
        v[0].dwSize = size_of::<RASCONNW>() as u32;
        let mut bytes = (v.len() * size_of::<RASCONNW>()) as u32;
        let mut cuantas = 0;
        if RasEnumConnectionsW(Some(v.as_mut_ptr()), &mut bytes, &mut cuantas) != 0 {
            return Vec::new();
        }
        v.iter().take(cuantas as usize).map(|c| {
            let nombre = c.szEntryName;
            de_ancho(&nombre)
        }).collect()
    }
}

fn vpn() -> Vec<Fila> {
    let mut f = vec![boton('\u{E710}', "Agregar una VPN", "Con el asistente de Windows", "Agregar", || {
        cambios::abrir_programa("ms-settings:network-vpn", "");
    })];
    let conectadas = vpns_conectadas();
    for n in vpns() {
        let conectada = conectadas.contains(&n);
        f.push(grupo(n.clone()));
        let m = n.clone();
        f.push(if conectada {
            boton('\u{E705}', "Conectada", "", "Desconectar", move || {
                cambios::consola("rasdial.exe", &[&m, "/disconnect"]);
            })
        } else {
            boton('\u{E705}', "Sin conectar", "", "Conectar", move || {
                cambios::abrir_programa("rasphone.exe", &format!("-d \"{m}\""));
            })
        });
        let m = n.clone();
        f.push(boton('\u{E713}', "Propiedades", "Servidor, tipo y seguridad", "Abrir", move || {
            cambios::abrir_programa("rasphone.exe", &format!("-e \"{m}\""));
        }));
        f.push(boton('\u{E74D}', "Quitar", "", "Quitar", move || {
            if shell::preguntar(crate::hwnd(), "Configuración", &format!("¿Quitar la VPN \"{n}\"?"), "", "Quitar") {
                cambios::consola("rasphone.exe", &["-r", &n]);
            }
        }));
    }
    f
}

// ---------- zona con cobertura móvil ----------

#[derive(Clone)]
struct Zona {
    encendida: bool,
    nombre: String,
    clave: String,
}

fn manejador_de_zona() -> windows::core::Result<NetworkOperatorTetheringManager> {
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&NetworkInformation::GetInternetConnectionProfile()?)
}

fn leer_zona() -> Option<Zona> {
    let zona = fondo::en_otro_hilo(|| {
        let m = manejador_de_zona()?;
        let c = m.GetCurrentAccessPointConfiguration()?;
        windows::core::Result::Ok(Zona { encendida: m.TetheringOperationalState()? == TetheringOperationalState::On, nombre: c.Ssid()?.to_string(), clave: c.Passphrase()?.to_string() })
    })?
    .ok()?;
    // En modo de prueba no se muestran el nombre ni la contraseña de verdad.
    if cambios::en_prueba() {
        return Some(Zona { nombre: "PC-DE-PRUEBA".into(), clave: "contraseña de prueba".into(), ..zona });
    }
    Some(zona)
}

/// Cambia el nombre o la contraseña de la zona.
fn configurar_zona(nombre: Option<String>, clave: Option<String>) {
    let anotado = nombre.clone().unwrap_or_else(|| "(clave)".into());
    cambios::aplicar("zona:configuracion", anotado, || {
        let cambiar = move || -> windows::core::Result<()> {
            let m = manejador_de_zona()?;
            let c = m.GetCurrentAccessPointConfiguration()?;
            if let Some(n) = nombre {
                c.SetSsid(&HSTRING::from(n))?;
            }
            if let Some(k) = clave {
                c.SetPassphrase(&HSTRING::from(k))?;
            }
            m.ConfigureAccessPointAsync(&c)?.join()
        };
        fondo::en_otro_hilo(move || cambiar().is_ok()) == Some(true)
    });
}

fn cobertura() -> Vec<Fila> {
    let Some(z) = leer_zona() else {
        return vec![
            valor('\u{E704}', "No hay una conexión a Internet que compartir", ""),
            original('\u{E704}', "Zona con cobertura móvil", "", "ms-settings:network-mobilehotspot"),
        ];
    };
    let encendida = cambios::falso("zona").map_or(z.encendida, |v| v == "true");
    let clave = z.clave.clone();
    vec![
        interruptor('\u{E704}', "Zona con cobertura móvil", "Compartir la conexión de este equipo por Wi-Fi", encendida, |si| {
            cambios::aplicar("zona", si, || {
                fondo::en_otro_hilo(move || manejador_de_zona().and_then(|m| if si { m.StartTetheringAsync() } else { m.StopTetheringAsync() }).and_then(|o| o.join()).is_ok()) == Some(true)
            });
        }),
        texto('\u{E701}', "Nombre de la red", "Entrar para aplicarlo", z.nombre, |t| {
            if !t.is_empty() {
                configurar_zona(Some(t), None);
            }
        }),
        texto('\u{E72E}', "Contraseña", "Al menos 8 letras", clave, |t| {
            if t.len() >= 8 {
                configurar_zona(None, Some(t));
            }
        }),
        original('\u{E713}', "Más opciones", "Banda, apagado automático", "ms-settings:network-mobilehotspot"),
    ]
}

// ---------- modo avión ----------

fn avion() -> Vec<Fila> {
    let todas = radios::leer();
    if todas.is_empty() {
        return vec![valor('\u{E709}', "Este equipo no tiene radios inalámbricas", "")];
    }
    let avion = todas.iter().all(|a| !a.encendida);
    let clases: Vec<_> = todas.iter().map(|a| a.clase).collect();
    let mut f = vec![interruptor('\u{E709}', "Modo avión", "Apaga Wi-Fi, Bluetooth y datos móviles", avion, move |si| {
        for &c in &clases {
            radios::poner(c, !si);
        }
    })];
    f.push(grupo("Dispositivos inalámbricos"));
    for a in todas {
        let clase = a.clase;
        f.push(interruptor(if clase == RadioKind::Bluetooth { '\u{E702}' } else { '\u{E701}' }, a.nombre, "", a.encendida, move |si| {
            radios::poner(clase, si);
        }));
    }
    f
}

// ---------- proxy ----------

fn avisar_proxy() {
    if !cambios::en_prueba() {
        unsafe {
            let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
            let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
        }
    }
}

const CONEXIONES: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings\Connections";

/// "Detectar automáticamente" es un bit dentro de un bloque binario con un contador.
fn detectar_automaticamente(si: bool) {
    let mut d = cambios::leer_bytes(Raiz::Usuario, CONEXIONES, "DefaultConnectionSettings").unwrap_or_default();
    if d.len() < 9 {
        return;
    }
    let cuenta = u32::from_le_bytes([d[4], d[5], d[6], d[7]]).wrapping_add(1);
    d[4..8].copy_from_slice(&cuenta.to_le_bytes());
    d[8] = if si { d[8] | 0x08 } else { d[8] & !0x08 };
    cambios::poner_bytes(Raiz::Usuario, CONEXIONES, "DefaultConnectionSettings", &d);
    avisar_proxy();
}

fn texto_del_proxy(titulo: &str, detalle: &str, nombre: &'static str) -> Fila {
    let v = cambios::leer_texto(Raiz::Usuario, INTERNET, nombre).unwrap_or_default();
    texto('\u{E968}', titulo, detalle, v, move |t| {
        cambios::poner_texto(Raiz::Usuario, INTERNET, nombre, t.trim());
        avisar_proxy();
    })
}

fn proxy() -> Vec<Fila> {
    let detectar = cambios::leer_bytes(Raiz::Usuario, CONEXIONES, "DefaultConnectionSettings").is_none_or(|d| d.get(8).is_none_or(|b| b & 0x08 != 0));
    let manual = cambios::leer_u32(Raiz::Usuario, INTERNET, "ProxyEnable") == Some(1);
    let exceptuados = cambios::leer_texto(Raiz::Usuario, INTERNET, "ProxyOverride").unwrap_or_default();
    let locales = exceptuados.contains("<local>");
    vec![
        grupo("Configuración automática"),
        interruptor('\u{E968}', "Detectar la configuración automáticamente", "", detectar, detectar_automaticamente),
        texto_del_proxy("Dirección del script de configuración", "Vacío para no usar uno. Entrar para aplicar", "AutoConfigURL"),
        grupo("Proxy manual"),
        interruptor('\u{E968}', "Usar un servidor proxy", "Para Ethernet y Wi-Fi", manual, |si| {
            cambios::poner_u32(Raiz::Usuario, INTERNET, "ProxyEnable", u32::from(si));
            avisar_proxy();
        }),
        texto_del_proxy("Dirección y puerto", "Por ejemplo 192.168.0.10:8080", "ProxyServer"),
        texto_del_proxy("Excepciones", "Separadas con punto y coma", "ProxyOverride"),
        interruptor('\u{E80F}', "No usar el proxy para direcciones de la intranet", "", locales, move |si| {
            let mut partes: Vec<&str> = exceptuados.split(';').filter(|p| !p.is_empty() && *p != "<local>").collect();
            if si {
                partes.push("<local>");
            }
            cambios::poner_texto(Raiz::Usuario, INTERNET, "ProxyOverride", &partes.join(";"));
            avisar_proxy();
        }),
    ]
}

// ---------- avanzada ----------

fn avanzada() -> Vec<Fila> {
    let mut f = vec![grupo("Adaptadores de red")];
    for a in adaptadores() {
        let glifo = match a.tipo {
            WIFI => '\u{E701}',
            ETHERNET => '\u{E839}',
            _ => '\u{E968}',
        };
        let nombre = a.nombre.clone();
        let activo = cambios::falso(&format!("adaptador:{nombre}")).is_none_or(|v| v == "true");
        let estado = if a.conectado { format!("{} · {}", a.descripcion, velocidad(a.velocidad)) } else { format!("{} · Desconectado", a.descripcion) };
        f.push(interruptor(glifo, a.nombre, estado, activo, move |si| {
            let estado = if si { "enabled" } else { "disabled" };
            cambios::aplicar(&format!("adaptador:{nombre}"), si, || cambios::como_admin("netsh.exe", &format!("interface set interface \"{nombre}\" admin={estado}")));
        }));
    }
    f.push(grupo("Más"));
    f.push(boton('\u{E72C}', "Vaciar la caché de DNS", "Si una página no carga y debería", "Vaciar", || {
        cambios::como_admin("ipconfig.exe", "/flushdns");
    }));
    f.push(boton('\u{E90F}', "Todos los adaptadores", "La ventana clásica de conexiones", "Abrir", || {
        cambios::abrir_programa("ncpa.cpl", "");
    }));
    f.push(boton('\u{E8A9}', "Uso compartido avanzado", "Detección de redes y archivos compartidos", "Abrir", || {
        cambios::abrir_programa("control.exe", "/name Microsoft.NetworkAndSharingCenter /page Advanced");
    }));
    f.push(original('\u{E9D9}', "Uso de datos", "Cuánto consumió cada aplicación", "ms-settings:datausage"));
    f.push(original('\u{E777}', "Restablecer la red", "Reinstala los adaptadores", "ms-settings:network-status"));
    f
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn el_perfil_escapa_lo_raro() {
        let x = super::perfil_xml("Casa & <Familia>", "a\"b'c1234", false);
        assert!(x.contains("<name>Casa &amp; &lt;Familia&gt;</name>"));
        assert!(x.contains("<keyMaterial>a&quot;b&apos;c1234</keyMaterial>"));
        assert!(x.contains("WPA2PSK"));
        assert!(super::perfil_xml("abierta", "", false).contains("<authentication>open</authentication>"));
    }
}
