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
