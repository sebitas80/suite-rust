//! Imprimir y configurar página, con los cuadros de Windows.
use kit::parrafo::Fuente;
use windows::Win32::Foundation::{GlobalFree, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::core::{HSTRING, PCWSTR};

/// Márgenes en centésimas de milímetro: izquierdo, arriba, derecho, abajo.
pub type Margenes = [i32; 4];
pub const MARGENES: Margenes = [2000, 2500, 2000, 2500];

pub fn configurar_pagina(v: HWND, m: Margenes) -> Option<Margenes> {
    let mut d = PAGESETUPDLGW {
        lStructSize: size_of::<PAGESETUPDLGW>() as u32,
        hwndOwner: v,
        Flags: PSD_MARGINS | PSD_INHUNDREDTHSOFMILLIMETERS,
        rtMargin: RECT { left: m[0], top: m[1], right: m[2], bottom: m[3] },
        ..Default::default()
    };
    let hecho = unsafe { PageSetupDlgW(&mut d) }.as_bool();
    unsafe { soltar(d.hDevMode, d.hDevNames) };
    hecho.then(|| [d.rtMargin.left, d.rtMargin.top, d.rtMargin.right, d.rtMargin.bottom])
}

unsafe fn soltar(modo: windows::Win32::Foundation::HGLOBAL, nombres: windows::Win32::Foundation::HGLOBAL) {
    unsafe {
        for h in [modo, nombres] {
            if !h.is_invalid() {
                let _ = GlobalFree(Some(h));
            }
        }
    }
}
