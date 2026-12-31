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
