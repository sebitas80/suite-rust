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
