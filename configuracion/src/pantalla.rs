//! Sistema › Pantalla: cada monitor con su brillo, escala, resolución, frecuencia y orientación.
use crate::cambios::{self, de_ancho};
use crate::filas::*;
use crate::{energia, fondo};
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, S_OK, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
use windows::core::{BOOL, HRESULT, HSTRING, PCWSTR, w};

const ESCALAS: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
const ORIENTACIONES: [&str; 4] = ["Horizontal", "Vertical", "Horizontal (volteada)", "Vertical (volteada)"];

fn dispositivo(i: u32) -> Option<DISPLAY_DEVICEW> {
    let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut d, 0).as_bool().then_some(d) }
}

/// Las placas de video.
pub fn adaptadores() -> Vec<String> {
    let mut v: Vec<String> = (0..).map_while(dispositivo).map(|d| de_ancho(&d.DeviceString)).collect();
    v.dedup();
    v
}

/// Un camino de la configuración de pantallas: qué dispositivo de dibujo va a qué monitor.
struct Camino {
    dispositivo: String,
    monitor: String,
    fuente: (windows::Win32::Foundation::LUID, u32),
    interno: bool,
}

fn caminos() -> Vec<Camino> {
    unsafe {
        let (mut n, mut m) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m).0 != 0 {
            return Vec::new();
        }
        let mut rutas = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
        let mut modos = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, rutas.as_mut_ptr(), &mut m, modos.as_mut_ptr(), None).0 != 0 {
            return Vec::new();
        }
        rutas.truncate(n as usize);
        rutas
            .iter()
            .map(|r| {
                let mut fuente = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                fuente.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&fuente) as u32, adapterId: r.sourceInfo.adapterId, id: r.sourceInfo.id };
                DisplayConfigGetDeviceInfo(&mut fuente.header);
                let mut destino = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                destino.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of_val(&destino) as u32, adapterId: r.targetInfo.adapterId, id: r.targetInfo.id };
                DisplayConfigGetDeviceInfo(&mut destino.header);
                Camino {
                    dispositivo: de_ancho(&fuente.viewGdiDeviceName),
                    monitor: de_ancho(&destino.monitorFriendlyDeviceName),
                    fuente: (r.sourceInfo.adapterId, r.sourceInfo.id),
                    interno: r.targetInfo.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
                }
            })
            .collect()
    }
}

// ---------- escala (no está documentada: es lo que hace la propia Configuración) ----------

#[repr(C)]
struct PedirEscala {
    cabeza: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    minima: i32,
    actual: i32,
    maxima: i32,
}
