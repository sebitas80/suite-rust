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

