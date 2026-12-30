//! Red usada por cada programa, del mismo registro que alimenta el "Historial de aplicaciones".
use std::collections::HashMap;
use windows::Foundation::DateTime;
use windows::Networking::Connectivity::{NetworkInformation, NetworkUsageStates, TriStates};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::core::Result;

pub const DIA: u64 = 24 * 3600 * 10_000_000;

/// La hora actual en unidades de 100 ns desde 1601.
pub fn ahora() -> u64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

/// "18/12/2026" en la hora del equipo.
pub fn fecha(cuando: u64) -> String {
    let t = FILETIME { dwLowDateTime: cuando as u32, dwHighDateTime: (cuando >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&t, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
    }
    format!("{}/{:02}/{}", local.wDay, local.wMonth, local.wYear)
}

/// Bytes enviados y recibidos por cada programa (ruta del núcleo en minúsculas) desde `desde`.
/// Windows tarda uno o dos segundos en contestar: se llama desde otro hilo.
pub fn red_por_programa(desde: u64) -> Result<HashMap<String, u64>> {
    let inicio = DateTime { UniversalTime: desde as i64 };
    let fin = DateTime { UniversalTime: ahora() as i64 };
    let todo = NetworkUsageStates { Roaming: TriStates::DoNotCare, Shared: TriStates::DoNotCare };
    let mut mapa = HashMap::new();
    for perfil in NetworkInformation::GetConnectionProfiles()? {
        let Ok(consulta) = perfil.GetAttributedNetworkUsageAsync(inicio, fin, todo) else { continue };
        let Ok(lista) = consulta.join() else { continue };
        for uso in lista {
            let id = uso.AttributionId()?.to_string_lossy().to_lowercase();
            if !id.is_empty() {
                *mapa.entry(id).or_default() += uso.BytesSent()? + uso.BytesReceived()?;
            }
        }
    }
    Ok(mapa)
}
