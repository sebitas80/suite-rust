//! Sistema › Sonido y el mezclador de volumen.
use crate::cambios;
use crate::filas::*;
use std::ffi::c_void;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR};

fn enumerador() -> Option<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}

fn tomar(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

fn id_de(d: &IMMDevice) -> String {
    unsafe { d.GetId().map(tomar).unwrap_or_default() }
}

fn nombre_de(d: &IMMDevice) -> String {
    unsafe { d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default() }
}

/// (id, nombre) de los dispositivos conectados.
fn dispositivos(flujo: EDataFlow) -> Vec<(String, String)> {
    let Some(e) = enumerador() else { return Vec::new() };
    let Ok(c) = (unsafe { e.EnumAudioEndpoints(flujo, DEVICE_STATE_ACTIVE) }) else { return Vec::new() };
    let n = unsafe { c.GetCount() }.unwrap_or(0);
    (0..n).filter_map(|i| unsafe { c.Item(i) }.ok()).map(|d| (id_de(&d), nombre_de(&d))).collect()
}

fn predeterminado(flujo: EDataFlow) -> Option<IMMDevice> {
    let e = enumerador()?;
    if let Some(id) = cambios::falso(&format!("audio:predeterminado:{}", flujo.0)) {
        return unsafe { e.GetDevice(&HSTRING::from(id)) }.ok();
    }
    unsafe { e.GetDefaultAudioEndpoint(flujo, eMultimedia) }.ok()
}

/// Elegir el dispositivo predeterminado no está documentado: es lo que usa el panel de sonido.
fn hacer_predeterminado(flujo: EDataFlow, id: &str) {
    const CLASE: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLITICA: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    cambios::aplicar(&format!("audio:predeterminado:{}", flujo.0), id, || unsafe {
        let Ok(u) = CoCreateInstance::<_, IUnknown>(&CLASE, None, CLSCTX_ALL) else { return false };
        let mut p = std::ptr::null_mut();
        if u.query(&POLITICA, &mut p).is_err() {
            return false;
        }
        let politica = IUnknown::from_raw(p);
        // IUnknown son tres métodos y SetDefaultEndpoint es el undécimo de IPolicyConfig.
        let tabla = *(politica.as_raw() as *const *const usize);
        // SAFETY: `HRESULT SetDefaultEndpoint(PCWSTR id, ERole rol)`.
        let poner: unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*tabla.add(13));
        let id = HSTRING::from(id);
        // Para todo: consola, multimedia y comunicaciones.
        (0..3).all(|rol| poner(politica.as_raw(), PCWSTR(id.as_ptr()), rol).is_ok())
    });
}
