//! Bluetooth y dispositivos: Bluetooth, impresoras, cámaras, mouse, teclado, reproducción automática y USB.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use crate::{fondo, radios};
use kit::shell;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceClass, DeviceInformation, DeviceUnpairingResultStatus};
use windows::Devices::Radios::RadioKind;
use windows::Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W, SetDefaultPrinterW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, GetKeyboardLayoutList};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const IMPRESION: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Windows";
const REPRODUCCION: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "dispositivos" => vec![
            boton('\u{E710}', "Agregar dispositivo", "Bluetooth, pantallas inalámbricas y otros", "Agregar", || {
                cambios::abrir_programa("ms-settings-connectabledevices:devicediscovery", "");
            }),
            boton('\u{E950}', "Administrador de dispositivos", "Controladores y hardware", "Abrir", || {
                cambios::abrir_programa("devmgmt.msc", "");
            }),
            original('\u{E8EA}', "Teléfono móvil", "Vincular el teléfono con este equipo", "ms-settings:mobile-devices"),
            original('\u{EDFB}', "Lápiz y Windows Ink", "Si el equipo tiene lápiz", "ms-settings:pen"),
        ],
        "dispositivos/bluetooth" => bluetooth(),
        "dispositivos/impresoras" => impresoras(),
        "dispositivos/camaras" => camaras(),
        "dispositivos/mouse" => mouse(),
        "dispositivos/paneltactil" => vec![original('\u{EFA5}', "Panel táctil", "Toques, gestos de tres y cuatro dedos, sensibilidad", "ms-settings:devices-touchpad")],
        "dispositivos/teclado" => teclado(),
        "dispositivos/autoplay" => reproduccion_automatica(),
        "dispositivos/usb" => vec![
            reg('\u{E7BA}', "Avisar si hay problemas al conectar dispositivos USB", "", r"Software\Microsoft\Windows\Shell\USB", "NotifyOnUsbErrors", true),
            reg('\u{E945}', "Avisar si el equipo se carga despacio por USB", "", r"Software\Microsoft\Windows\Shell\USB", "NotifyOnWeakCharger", true),
            original('\u{ECF0}', "Ahorro de energía de USB", "Qué dispositivos pueden suspenderse", "ms-settings:usb"),
        ],
        _ => Vec::new(),
    }
}

// ---------- Bluetooth ----------

#[derive(Clone)]
struct Emparejado {
    id: String,
    nombre: String,
    conectado: bool,
}
