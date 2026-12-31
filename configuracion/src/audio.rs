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

/// El dispositivo predeterminado de un flujo: cuál usar, volumen y silencio.
fn bloque(flujo: EDataFlow, titulo_lista: &str, icono: char) -> Vec<Fila> {
    let todos = dispositivos(flujo);
    let Some(actual) = predeterminado(flujo) else {
        return vec![valor(icono, "No hay ningún dispositivo", "")];
    };
    let id = id_de(&actual);
    let elegida = todos.iter().position(|d| d.0 == id);
    let nombres = todos.iter().map(|d| d.1.clone()).collect();
    let ids: Vec<String> = todos.into_iter().map(|d| d.0).collect();
    let mut f = vec![lista(icono, titulo_lista, "", nombres, elegida, move |i| hacer_predeterminado(flujo, &ids[i]))];
    let Ok(v) = (unsafe { actual.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }) else { return f };
    let clave = format!("audio:{}", flujo.0);
    let nivel = cambios::falso(&format!("{clave}:volumen")).and_then(|x| x.parse().ok()).unwrap_or_else(|| (unsafe { v.GetMasterVolumeLevelScalar() }.unwrap_or(0.0) * 100.0).round() as i32);
    let mudo = cambios::falso(&format!("{clave}:mudo")).map_or_else(|| unsafe { v.GetMute() }.is_ok_and(|m| m.as_bool()), |x| x == "true");
    let (v2, c2) = (v.clone(), clave.clone());
    f.push(deslizador(if mudo { '\u{E74F}' } else { '\u{E767}' }, "Volumen", "", (0, 100), nivel, "", move |n| {
        cambios::aplicar(&format!("{c2}:volumen"), n, || unsafe { v2.SetMasterVolumeLevelScalar(n as f32 / 100.0, std::ptr::null()).is_ok() });
    }));
    f.push(interruptor('\u{E74F}', "Silenciar", "", mudo, move |si| {
        cambios::aplicar(&format!("{clave}:mudo"), si, || unsafe { v.SetMute(si, std::ptr::null()).is_ok() });
    }));
    f
}

pub fn pagina() -> Vec<Fila> {
    let mut f = vec![grupo("Salida")];
    f.extend(bloque(eRender, "Dónde reproducir el sonido", '\u{E7F5}'));
    f.push(grupo("Entrada"));
    f.extend(bloque(eCapture, "Con qué micrófono hablar o grabar", '\u{E720}'));
    f.push(grupo("Opciones"));
    f.push(reg_con('\u{E767}', "Audio mono", "Junta el canal izquierdo y el derecho", r"Software\Microsoft\Multimedia\Audio", "AccessibilityMonoMixState", (1, 0), false, "Audio"));
    f.push(boton('\u{E7F5}', "Todos los dispositivos de sonido", "Desactivar, probar y configurar cada uno", "Abrir", || {
        cambios::abrir_programa("control.exe", "mmsys.cpl,,0");
    }));
    f.push(boton('\u{E8D6}', "Sonidos de Windows", "Qué suena en cada aviso", "Abrir", || {
        cambios::abrir_programa("control.exe", "mmsys.cpl,,2");
    }));
    f.push(original('\u{E713}', "Más en la Configuración de Windows", "Mejoras de audio, formato y sonido espacial", "ms-settings:sound"));
    f
}

fn nombre_del_proceso(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut ruta = [0u16; 1024];
        let mut n = ruta.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(ruta.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        let ruta = String::from_utf16_lossy(&ruta[..n as usize]);
        Some(std::path::Path::new(&ruta).file_stem()?.to_string_lossy().into_owned())
    }
}

fn sesiones() -> Option<Vec<Fila>> {
    let d = predeterminado(eRender)?;
    let manejador = unsafe { d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }.ok()?;
    let lista = unsafe { manejador.GetSessionEnumerator() }.ok()?;
    let mut f = Vec::new();
    let mut vistos = Vec::new();
    for i in 0..unsafe { lista.GetCount() }.unwrap_or(0) {
        let Ok(control) = (unsafe { lista.GetSession(i) }) else { continue };
        let Ok(c2) = control.cast::<IAudioSessionControl2>() else { continue };
        let Ok(v) = control.cast::<ISimpleAudioVolume>() else { continue };
        if unsafe { control.GetState() } == Ok(AudioSessionStateExpired) {
            continue;
        }
        let pid = unsafe { c2.GetProcessId() }.unwrap_or(0);
        let de_sistema = unsafe { c2.IsSystemSoundsSession() } == S_OK;
        let nombre = if de_sistema {
            "Sonidos del sistema".to_string()
        } else {
            let puesto = unsafe { c2.GetDisplayName() }.map(tomar).unwrap_or_default();
            if puesto.is_empty() || puesto.starts_with('@') { nombre_del_proceso(pid).unwrap_or_else(|| "Aplicación".into()) } else { puesto }
        };
        if vistos.contains(&nombre) {
            continue;
        }
        vistos.push(nombre.clone());
        let clave = format!("sesion:{pid}");
        let nivel = cambios::falso(&format!("{clave}:volumen")).and_then(|x| x.parse().ok()).unwrap_or_else(|| (unsafe { v.GetMasterVolume() }.unwrap_or(0.0) * 100.0).round() as i32);
        let mudo = cambios::falso(&format!("{clave}:mudo")).map_or_else(|| unsafe { v.GetMute() }.is_ok_and(|m| m.as_bool()), |x| x == "true");
        f.push(grupo(nombre));
        let (v2, c) = (v.clone(), clave.clone());
        f.push(deslizador('\u{E767}', "Volumen", "", (0, 100), nivel, "", move |n| {
            cambios::aplicar(&format!("{c}:volumen"), n, || unsafe { v2.SetMasterVolume(n as f32 / 100.0, std::ptr::null()).is_ok() });
        }));
        f.push(interruptor('\u{E74F}', "Silenciar", "", mudo, move |si| {
            cambios::aplicar(&format!("{clave}:mudo"), si, || unsafe { v.SetMute(si, std::ptr::null()).is_ok() });
        }));
    }
    Some(f)
}

pub fn mezclador() -> Vec<Fila> {
    let mut f = sesiones().unwrap_or_default();
    if f.is_empty() {
        f.push(valor('\u{E74F}', "Ninguna aplicación está usando el sonido", ""));
    }
    f.push(boton('\u{E72C}', "Actualizar la lista", "", "Actualizar", || {}));
    f
}
