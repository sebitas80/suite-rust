//! Cuadros de "Detalles": elegir columnas, afinidad y cadena de espera (ver app.rc).
use crate::sistema::info::ancha;
use std::cell::Cell;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const LISTA: i32 = 201;
const TEXTO: i32 = 202;

struct Casillas<'a> {
    texto: Option<&'a str>,
    elementos: &'a [(String, bool)],
    /// La primera casilla marca o desmarca todas las demás.
    todas: bool,
    marcas: Vec<bool>,
    ocupado: Cell<bool>,
}

fn abrir(dueno: HWND, plantilla: u16, procedimiento: DLGPROC, dato: isize) -> isize {
    unsafe {
        let clases = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES | ICC_TREEVIEW_CLASSES };
        let _ = InitCommonControlsEx(&clases);
        let Ok(modulo) = GetModuleHandleW(None) else { return 0 };
        DialogBoxParamW(Some(modulo.into()), PCWSTR(plantilla as usize as *const u16), Some(dueno), procedimiento, LPARAM(dato))
    }
}

fn enviar(lista: HWND, mensaje: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(lista, mensaje, Some(WPARAM(w)), Some(LPARAM(l))).0 }
}

fn marcar(lista: HWND, i: usize, si: bool) {
    let estado = LVITEMW { stateMask: LVIS_STATEIMAGEMASK, state: LIST_VIEW_ITEM_STATE_FLAGS(if si { 2 << 12 } else { 1 << 12 }), ..Default::default() };
    enviar(lista, LVM_SETITEMSTATE, i, &raw const estado as isize);
}

fn marcada(lista: HWND, i: usize) -> bool {
    enviar(lista, LVM_GETITEMSTATE, i, LVIS_STATEIMAGEMASK.0 as isize) >> 12 == 2
}

unsafe extern "system" fn de_casillas(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if m == WM_INITDIALOG {
            SetWindowLongPtrW(v, GWLP_USERDATA, l.0);
        }
        let datos = GetWindowLongPtrW(v, GWLP_USERDATA) as *mut Casillas;
        if datos.is_null() {
            return 0;
        }
        let Ok(lista) = GetDlgItem(Some(v), LISTA) else { return 0 };
        match m {
            WM_INITDIALOG => {
                let d = &*datos;
                if let Some(t) = d.texto {
                    let _ = SetDlgItemTextW(v, TEXTO, &HSTRING::from(t));
                }
                d.ocupado.set(true);
                enviar(lista, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
                let mut r = Default::default();
                let _ = GetClientRect(lista, &mut r);
                let columna = LVCOLUMNW { mask: LVCF_WIDTH, cx: r.right - GetSystemMetrics(SM_CXVSCROLL), ..Default::default() };
                enviar(lista, LVM_INSERTCOLUMNW, 0, &raw const columna as isize);
                for (i, (texto, si)) in d.elementos.iter().enumerate() {
                    let mut t = ancha(texto);
                    let item = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
                    enviar(lista, LVM_INSERTITEMW, 0, &raw const item as isize);
                    marcar(lista, i, *si);
                }
                d.ocupado.set(false);
                1
            }
            WM_NOTIFY => {
                let aviso = &*(l.0 as *const NMLISTVIEW);
                let d = &*datos;
                let cambio_de_casilla = aviso.hdr.code == LVN_ITEMCHANGED && aviso.hdr.idFrom == LISTA as usize && (aviso.uNewState ^ aviso.uOldState) & LVIS_STATEIMAGEMASK.0 != 0;
                if d.todas && cambio_de_casilla && !d.ocupado.get() {
                    d.ocupado.set(true);
                    let n = d.elementos.len();
                    if aviso.iItem == 0 {
                        let si = marcada(lista, 0);
                        (1..n).for_each(|i| marcar(lista, i, si));
                    } else {
                        marcar(lista, 0, (1..n).all(|i| marcada(lista, i)));
                    }
                    d.ocupado.set(false);
                }
                0
            }
            WM_COMMAND => {
                let control = (w.0 & 0xffff) as i32;
                if control == IDOK.0 {
                    let d = &mut *datos;
                    d.marcas = (0..d.elementos.len()).map(|i| marcada(lista, i)).collect();
                    // En la afinidad hace falta al menos un procesador.
                    if d.todas && !d.marcas.iter().any(|&m| m) {
                        crate::acciones::aviso(v, "Afinidad del procesador", "Elija al menos un procesador.");
                        return 1;
                    }
                    let _ = EndDialog(v, 1);
                    1
                } else if control == IDCANCEL.0 {
                    let _ = EndDialog(v, 0);
                    1
                } else {
                    0
                }
            }
            _ => 0,
        }
    }
}

fn casillas(dueno: HWND, plantilla: u16, texto: Option<&str>, elementos: &[(String, bool)], todas: bool) -> Option<Vec<bool>> {
    let mut d = Casillas { texto, elementos, todas, marcas: Vec::new(), ocupado: Cell::new(false) };
    (abrir(dueno, plantilla, Some(de_casillas), &raw mut d as isize) == 1).then_some(d.marcas)
}

/// "Seleccionar columnas". Devuelve qué quedó marcado, en el mismo orden.
pub fn columnas(dueno: HWND, elementos: &[(String, bool)]) -> Option<Vec<bool>> {
    casillas(dueno, 101, None, elementos, false)
}

/// "Afinidad del procesador". Devuelve la máscara elegida.
pub fn afinidad(dueno: HWND, exe: &str, propia: usize, sistema: usize) -> Option<usize> {
    let cpus: Vec<usize> = (0..usize::BITS as usize).filter(|&i| sistema & (1 << i) != 0).collect();
    let mut elementos = vec![("<Todos los procesadores>".to_string(), propia == sistema)];
    elementos.extend(cpus.iter().map(|&i| (format!("CPU {i}"), propia & (1 << i) != 0)));
    let pregunta = format!("¿Qué procesadores tienen permiso para ejecutar \"{exe}\"?");
    let marcas = casillas(dueno, 102, Some(&pregunta), &elementos, true)?;
    Some(cpus.iter().zip(&marcas[1..]).filter(|(_, m)| **m).fold(0, |mascara, (&i, _)| mascara | 1 << i))
}

struct Cadena<'a> {
    texto: String,
    cadenas: &'a [Vec<String>],
}

unsafe extern "system" fn de_cadena(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        match m {
            WM_INITDIALOG => {
                let d = &*(l.0 as *const Cadena);
                let _ = SetDlgItemTextW(v, TEXTO, &HSTRING::from(d.texto.as_str()));
                let Ok(arbol) = GetDlgItem(Some(v), LISTA) else { return 0 };
                for cadena in d.cadenas {
                    let mut padre = TVI_ROOT;
                    let mut primero = HTREEITEM::default();
                    for eslabon in cadena {
                        let mut t = ancha(eslabon);
                        let nuevo = TVINSERTSTRUCTW {
                            hParent: padre,
                            hInsertAfter: TVI_LAST,
                            Anonymous: TVINSERTSTRUCTW_0 { item: TVITEMW { mask: TVIF_TEXT, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() } },
                        };
                        padre = HTREEITEM(enviar(arbol, TVM_INSERTITEMW, 0, &raw const nuevo as isize));
                        if primero.0 == 0 {
                            primero = padre;
                        }
                    }
                    // Todo desplegado, de la raíz hacia abajo.
                    let mut item = primero;
                    while item.0 != 0 {
                        enviar(arbol, TVM_EXPAND, TVE_EXPAND.0 as usize, item.0);
                        item = HTREEITEM(enviar(arbol, TVM_GETNEXTITEM, TVGN_CHILD as usize, item.0));
                    }
                }
                if d.cadenas.is_empty() {
                    let _ = ShowWindow(arbol, SW_HIDE);
                }
                1
            }
            WM_COMMAND => {
                let control = (w.0 & 0xffff) as i32;
                if control == IDOK.0 || control == IDCANCEL.0 {
                    let _ = EndDialog(v, (control == IDOK.0) as isize);
                    1
                } else {
                    0
                }
            }
            _ => 0,
        }
    }
}

/// "Analizar cadena de espera". Devuelve si se pidió finalizar el proceso.
pub fn cadena_de_espera(dueno: HWND, exe: &str, cadenas: &[Vec<String>]) -> bool {
    let texto = if cadenas.is_empty() {
        format!("{exe} se está ejecutando con normalidad.")
    } else {
        format!("Estos subprocesos de {exe} están esperando. Finalizar el proceso puede hacer perder datos.")
    };
    let d = Cadena { texto, cadenas };
    abrir(dueno, 103, Some(de_cadena), &raw const d as isize) == 1
}
