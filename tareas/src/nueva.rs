//! "Crear nueva tarea": el cuadro Ejecutar del Administrador de tareas, con la casilla de administrador.
use crate::acciones;
use crate::sistema::info::{ancha, pcwstr};
use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::{BST_CHECKED, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

// Controles del cuadro (ver app.rc).
const ICONO: i32 = 101;
const TEXTO: i32 = 102;
const ADMINISTRADOR: i32 = 103;
const EXAMINAR: i32 = 104;
/// Alto de la franja blanca, en unidades de diálogo.
const BLANCO: i32 = 72;
/// Donde Windows guarda lo último que se escribió en "Ejecutar".
const HISTORIAL: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU");

pub fn mostrar(dueno: HWND) {
    unsafe {
        let Ok(modulo) = GetModuleHandleW(None) else { return };
        DialogBoxParamW(Some(modulo.into()), PCWSTR(100 as *const u16), Some(dueno), Some(dialogo), LPARAM(0));
    }
}

fn leer_registro(nombre: &str) -> Option<String> {
    let mut texto = [0u16; 1024];
    let mut bytes = size_of_val(&texto) as u32;
    let nombre = ancha(nombre);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, HISTORIAL, pcwstr(&nombre), RRF_RT_REG_SZ, None, Some(texto.as_mut_ptr().cast()), Some(&mut bytes)) };
    r.is_ok().then(|| String::from_utf16_lossy(&texto[..(bytes as usize / 2).saturating_sub(1)]))
}

fn escribir_registro(nombre: &str, valor: &str) {
    let (nombre, valor) = (ancha(nombre), ancha(valor));
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, HISTORIAL, pcwstr(&nombre), REG_SZ.0, Some(valor.as_ptr().cast()), (valor.len() * 2) as u32);
    }
}

/// Lo escrito antes, del más nuevo al más viejo, con la letra bajo la que está guardado.
fn historial() -> Vec<(char, String)> {
    let orden = leer_registro("MRUList").unwrap_or_default();
    orden.chars().filter_map(|c| leer_registro(&c.to_string()).map(|s| (c, s.trim_end_matches(r"\1").to_string()))).collect()
}

fn recordar(comando: &str) {
    let h = historial();
    let letra = h
        .iter()
        .find(|(_, s)| s.eq_ignore_ascii_case(comando))
        .map(|(c, _)| *c)
        .or_else(|| ('a'..='z').find(|c| !h.iter().any(|(l, _)| l == c)))
        .or_else(|| h.last().map(|(c, _)| *c))
        .unwrap_or('a');
    let orden: String = std::iter::once(letra).chain(h.iter().map(|(c, _)| *c).filter(|&c| c != letra)).collect();
    escribir_registro(&letra.to_string(), &format!(r"{comando}\1"));
    escribir_registro("MRUList", &orden);
}

fn expandir(texto: &str) -> String {
    let origen = ancha(texto);
    let mut destino = [0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(pcwstr(&origen), Some(&mut destino)) } as usize;
    if n == 0 || n > destino.len() { texto.to_string() } else { String::from_utf16_lossy(&destino[..n - 1]) }
}

/// Separa "programa parámetros" como el cuadro Ejecutar.
fn separar(linea: &str) -> (&str, &str) {
    let linea = linea.trim();
    if let Some(resto) = linea.strip_prefix('"') {
        return match resto.split_once('"') {
            Some((archivo, parametros)) => (archivo, parametros.trim()),
            None => (resto, ""),
        };
    }
    let existe = |s: &str| Path::new(s).exists() || Path::new(&format!("{s}.exe")).is_file();
    if linea.contains("://") || existe(linea) {
        return (linea, "");
    }
    // Rutas con espacios y sin comillas: el tramo más largo que exista; si no, la primera palabra.
    let cortes = || linea.match_indices(' ').map(|(i, _)| i);
    match cortes().rfind(|&i| linea[..i].contains('\\') && existe(&linea[..i])).or_else(|| cortes().next()) {
        Some(i) => (&linea[..i], linea[i + 1..].trim()),
        None => (linea, ""),
    }
}

fn texto_de(v: HWND) -> String {
    let mut texto = [0u16; 1024];
    let n = unsafe { GetDlgItemTextW(v, TEXTO, &mut texto) } as usize;
    String::from_utf16_lossy(&texto[..n])
}

fn habilitar_aceptar(v: HWND, si: bool) {
    unsafe {
        if let Ok(boton) = GetDlgItem(Some(v), IDOK.0) {
            let _ = EnableWindow(boton, si);
        }
    }
}

fn abrir(v: HWND, linea: &str, administrador: bool) -> bool {
    let linea = expandir(linea);
    let (archivo, parametros) = separar(&linea);
    if administrador {
        // Windows muestra sus propios avisos de error.
        return acciones::con_mis_permisos(archivo, parametros, !acciones::elevado(), v);
    }
    let abierto = acciones::como_usuario(archivo, parametros, v);
    if !abierto && acciones::elevado() {
        acciones::aviso(v, archivo, &format!("Windows no puede abrir '{archivo}'. Compruebe que el nombre esté bien escrito.\n\nSi el Explorador está cerrado, escriba explorer o marque la casilla de privilegios administrativos."));
    }
    abierto
}

fn examinar(v: HWND) -> Option<String> {
    let mut ruta = [0u16; 1024];
    let filtro: Vec<u16> = "Programas\0*.exe;*.pif;*.com;*.bat;*.cmd\0Todos los archivos\0*.*\0\0".encode_utf16().collect();
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: v,
        lpstrFilter: PCWSTR(filtro.as_ptr()),
        lpstrFile: PWSTR(ruta.as_mut_ptr()),
        nMaxFile: ruta.len() as u32,
        lpstrTitle: w!("Examinar"),
        Flags: OFN_HIDEREADONLY | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut o) }.as_bool().then(|| {
        let ruta = String::from_utf16_lossy(&ruta[..ruta.iter().position(|&c| c == 0).unwrap_or(0)]);
        if ruta.contains(' ') { format!("\"{ruta}\"") } else { ruta }
    })
}

fn preparar(v: HWND) {
    unsafe {
        // El icono de "Ejecutar" sale de la biblioteca de iconos del PC.
        let mut chico = HICON::default();
        ExtractIconExW(w!("shell32.dll"), 24, None, Some(&mut chico), 1);
        SendMessageW(v, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(chico.0 as isize)));
        if let Some(logo) = crate::logo::icono(32 * GetDpiForWindow(v) / 96) {
            SendDlgItemMessageW(v, ICONO, STM_SETICON, WPARAM(logo.0 as usize), LPARAM(0));
        }
        let h = historial();
        for (_, comando) in &h {
            let c = ancha(comando);
            SendDlgItemMessageW(v, TEXTO, CB_ADDSTRING, WPARAM(0), LPARAM(c.as_ptr() as isize));
        }
        SendDlgItemMessageW(v, TEXTO, CB_SETCURSEL, WPARAM(0), LPARAM(0));
        habilitar_aceptar(v, !h.is_empty());
    }
}

unsafe extern "system" fn dialogo(v: HWND, m: u32, w: WPARAM, _l: LPARAM) -> isize {
    unsafe {
        match m {
            WM_INITDIALOG => {
                preparar(v);
                1
            }
            WM_ERASEBKGND => {
                let dc = HDC(w.0 as *mut c_void);
                let mut todo = RECT::default();
                let _ = GetClientRect(v, &mut todo);
                let mut franja = RECT { bottom: BLANCO, ..Default::default() };
                let _ = MapDialogRect(v, &mut franja);
                franja.right = todo.right;
                FillRect(dc, &todo, GetSysColorBrush(COLOR_BTNFACE));
                FillRect(dc, &franja, GetSysColorBrush(COLOR_WINDOW));
                1
            }
            // Los textos y la casilla están sobre la franja blanca.
            WM_CTLCOLORSTATIC => {
                SetBkMode(HDC(w.0 as *mut c_void), TRANSPARENT);
                GetSysColorBrush(COLOR_WINDOW).0 as isize
            }
            WM_COMMAND => {
                let (control, aviso) = ((w.0 & 0xffff) as i32, (w.0 >> 16) as u32);
                match control {
                    c if c == IDOK.0 => {
                        let linea = texto_de(v);
                        let administrador = IsDlgButtonChecked(v, ADMINISTRADOR) == BST_CHECKED.0;
                        if !linea.trim().is_empty() && abrir(v, &linea, administrador) {
                            recordar(linea.trim());
                            let _ = EndDialog(v, 1);
                        }
                    }
                    c if c == IDCANCEL.0 => {
                        let _ = EndDialog(v, 0);
                    }
                    EXAMINAR => {
                        if let Some(ruta) = examinar(v) {
                            let r = ancha(&ruta);
                            let _ = SetDlgItemTextW(v, TEXTO, pcwstr(&r));
                            habilitar_aceptar(v, true);
                        }
                    }
                    TEXTO if aviso == CBN_EDITCHANGE => habilitar_aceptar(v, !texto_de(v).trim().is_empty()),
                    TEXTO if aviso == CBN_SELCHANGE => habilitar_aceptar(v, true),
                    _ => return 0,
                }
                1
            }
            _ => 0,
        }
    }
}
