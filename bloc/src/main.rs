//! Bloc de notas: pestañas, menús, buscar y reemplazar, sesión que se recupera y configuración.
//! `bloc.exe [--max] [--nueva] archivos`
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod ajustes;
mod archivo;
mod editor;
mod imprimir;
mod pagina;
mod texto;
mod dibujo;

use ajustes::Ajustes;
use archivo::{Anotada, Codificacion, Sesion};
use editor::{Editor, Vista};
use kit::campo::{self, Campo};
use kit::controles::{Desplazamiento, Zonas};
use kit::menu::{Clic, Elemento, Menu};
use kit::parrafo::Tipografo;
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Color, Evento, Lienzo, Respuesta, Ventana, shell, tema};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use texto::{Pos, Salto, Texto, Tipo};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND};
use windows::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
use windows::core::{HSTRING, PCWSTR};

