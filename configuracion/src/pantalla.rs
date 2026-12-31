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

