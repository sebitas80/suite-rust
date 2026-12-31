//! Imprimir y configurar página, con los cuadros de Windows.
use kit::parrafo::Fuente;
use windows::Win32::Foundation::{GlobalFree, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::core::{HSTRING, PCWSTR};

