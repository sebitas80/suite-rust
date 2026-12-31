//! Hora e idioma: fecha y zona horaria, región y formatos, escritura y voz.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use std::cell::RefCell;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, GetDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTime};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

