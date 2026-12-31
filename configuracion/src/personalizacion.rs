//! Personalización: fondo, colores, temas, pantalla de bloqueo, protector, Inicio, barra de tareas y fuentes.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use kit::shell;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{AddFontResourceW, COLOR_DESKTOP, RemoveFontResourceW, SetSysColors};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage, SHLoadIndirectString};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

