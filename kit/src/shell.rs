//! Lo que se le pide a Windows sobre archivos: cuadros de diálogo, papelera, copiar y portapapeles.
use crate::imagenes::Pixeles;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, IBindCtx};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Controls::{TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDCBF_CANCEL_BUTTON, TDCBF_OK_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW, TaskDialogIndirect};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNORMAL, SendMessageW};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;

pub fn elemento(ruta: &Path) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(ruta), None::<&IBindCtx>).ok() }
}

fn ruta_de(e: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let p: PWSTR = e.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let ruta = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        ruta
    }
}

fn operacion(ventana: HWND, banderas: FILEOPERATION_FLAGS, armar: impl FnOnce(&IFileOperation) -> windows::core::Result<()>) -> bool {
    unsafe {
        let Ok(op) = CoCreateInstance::<_, IFileOperation>(&FileOperation, None, CLSCTX_ALL) else { return false };
        let _ = op.SetOwnerWindow(ventana);
        let _ = op.SetOperationFlags(banderas);
        armar(&op).and_then(|()| op.PerformOperations()).is_ok() && !op.GetAnyOperationsAborted().is_ok_and(|b| b.as_bool())
    }
}

/// A la papelera, con el cuadro de Windows si hace falta confirmar.
pub fn a_la_papelera(rutas: &[PathBuf], ventana: HWND) -> bool {
    operacion(ventana, FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_ADDUNDORECORD, |op| unsafe {
        for e in rutas.iter().filter_map(|r| elemento(r)) {
            op.DeleteItem(&e, None)?;
        }
        Ok(())
    })
}

/// Sin pasar por la papelera; Windows pide confirmación.
pub fn borrar_del_todo(rutas: &[PathBuf], ventana: HWND) -> bool {
    operacion(ventana, FILEOPERATION_FLAGS(0), |op| unsafe {
        for e in rutas.iter().filter_map(|r| elemento(r)) {
            op.DeleteItem(&e, None)?;
        }
        Ok(())
    })
}

/// Copia o mueve dentro de una carpeta, con el progreso y los conflictos de Windows.
pub fn trasladar(rutas: &[PathBuf], destino: &Path, mover: bool, ventana: HWND) -> bool {
    let Some(carpeta) = elemento(destino) else { return false };
    let mismo_sitio = rutas.iter().all(|r| r.parent() == Some(destino));
    if mover && mismo_sitio {
        return true;
    }
    // Copiar en la misma carpeta crea "nombre - copia", como el original.
    let extra = if mismo_sitio { FOF_RENAMEONCOLLISION } else { FILEOPERATION_FLAGS(0) };
    operacion(ventana, FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | extra, |op| unsafe {
        for e in rutas.iter().filter_map(|r| elemento(r)) {
            if mover {
                op.MoveItem(&e, &carpeta, PCWSTR::null(), None)?;
            } else {
                op.CopyItem(&e, &carpeta, PCWSTR::null(), None)?;
            }
        }
        Ok(())
    })
}

pub fn renombrar(ruta: &Path, nombre: &str, ventana: HWND) -> bool {
    let Some(e) = elemento(ruta) else { return false };
    operacion(ventana, FOF_ALLOWUNDO | FOFX_ADDUNDORECORD, |op| unsafe { op.RenameItem(&e, &HSTRING::from(nombre), None) })
}

/// Crea una carpeta o un archivo vacío; si el nombre existe, Windows le agrega un número.
pub fn crear(carpeta: &Path, nombre: &str, es_carpeta: bool, ventana: HWND) -> bool {
    let Some(e) = elemento(carpeta) else { return false };
    let atributos = if es_carpeta { 0x10 } else { 0x80 };
    operacion(ventana, FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION, |op| unsafe { op.NewItem(&e, atributos, &HSTRING::from(nombre), PCWSTR::null(), None) })
}

fn ejecutar_verbo(ventana: HWND, verbo: PCWSTR, ruta: &Path) {
    let ruta = HSTRING::from(ruta);
    unsafe {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_INVOKEIDLIST,
            hwnd: ventana,
            lpVerb: verbo,
            lpFile: PCWSTR(ruta.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let _ = ShellExecuteExW(&mut info);
    }
}

/// Con el programa predeterminado.
pub fn abrir(ventana: HWND, ruta: &Path) {
    ejecutar_verbo(ventana, PCWSTR::null(), ruta);
}

pub fn imprimir(ventana: HWND, ruta: &Path) {
    ejecutar_verbo(ventana, w!("print"), ruta);
}

pub fn editar(ventana: HWND, ruta: &Path) {
    ejecutar_verbo(ventana, w!("edit"), ruta);
}

pub fn propiedades(ventana: HWND, ruta: &Path) {
    ejecutar_verbo(ventana, w!("properties"), ruta);
}

/// El cuadro "¿Cómo quieres abrir este archivo?".
pub fn abrir_con(ventana: HWND, ruta: &Path) {
    let ruta = HSTRING::from(ruta);
    let info = OPENASINFO { pcszFile: PCWSTR(ruta.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC };
    unsafe {
        let _ = SHOpenWithDialog(Some(ventana), &info);
    }
}

/// Abre el Explorador con el archivo seleccionado.
pub fn mostrar_en_carpeta(ruta: &Path) {
    unsafe {
        let mut id = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(ruta), None::<&IBindCtx>, &mut id, 0, None).is_ok() {
            let _ = SHOpenFolderAndSelectItems(id, None, 0);
            CoTaskMemFree(Some(id as *const _));
        }
    }
}

/// Filtros como pares (nombre, "*.jpg;*.png").
fn filtros(pares: &[(&str, &str)]) -> (Vec<(HSTRING, HSTRING)>, Vec<COMDLG_FILTERSPEC>) {
    let textos: Vec<(HSTRING, HSTRING)> = pares.iter().map(|(a, b)| (HSTRING::from(*a), HSTRING::from(*b))).collect();
    let specs = textos.iter().map(|(a, b)| COMDLG_FILTERSPEC { pszName: PCWSTR(a.as_ptr()), pszSpec: PCWSTR(b.as_ptr()) }).collect();
    (textos, specs)
}

pub fn elegir_archivos(ventana: HWND, pares: &[(&str, &str)], varios: bool) -> Vec<PathBuf> {
    unsafe {
        let Ok(d) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_ALL) else { return Vec::new() };
        let (_textos, specs) = filtros(pares);
        if !specs.is_empty() {
            let _ = d.SetFileTypes(&specs);
        }
        if varios {
            let _ = d.SetOptions(d.GetOptions().unwrap_or_default() | FOS_ALLOWMULTISELECT);
        }
        if d.Show(Some(ventana)).is_err() {
            return Vec::new();
        }
        let Ok(lista) = d.GetResults() else { return Vec::new() };
        (0..lista.GetCount().unwrap_or(0)).filter_map(|i| lista.GetItemAt(i).ok()).filter_map(|e| ruta_de(&e)).collect()
    }
}

pub fn elegir_carpeta(ventana: HWND, titulo: &str) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let _ = d.SetOptions(d.GetOptions().unwrap_or_default() | FOS_PICKFOLDERS);
        let _ = d.SetTitle(&HSTRING::from(titulo));
        d.Show(Some(ventana)).ok()?;
        ruta_de(&d.GetResult().ok()?)
    }
}

/// El primer filtro es el elegido; `nombre` es el nombre propuesto, con su extensión.
pub fn guardar_como(ventana: HWND, carpeta: Option<&Path>, nombre: &str, pares: &[(&str, &str)]) -> Option<PathBuf> {
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL).ok()?;
        let (_textos, specs) = filtros(pares);
        let _ = d.SetFileTypes(&specs);
        let _ = d.SetFileName(&HSTRING::from(nombre));
        if let Some(ext) = Path::new(nombre).extension().and_then(|e| e.to_str()) {
            let _ = d.SetDefaultExtension(&HSTRING::from(ext));
        }
        if let Some(c) = carpeta.and_then(elemento) {
            let _ = d.SetFolder(&c);
        }
        d.Show(Some(ventana)).ok()?;
        ruta_de(&d.GetResult().ok()?)
    }
}

/// Cuadro de confirmación de Windows con un botón propio y "Cancelar".
pub fn preguntar(ventana: HWND, titulo: &str, principal: &str, texto: &str, boton: &str) -> bool {
    let (titulo, principal, texto, boton) = (HSTRING::from(titulo), HSTRING::from(principal), HSTRING::from(texto), HSTRING::from(boton));
    let botones = [TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: PCWSTR(boton.as_ptr()) }];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: ventana,
        dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(titulo.as_ptr()),
        pszMainInstruction: PCWSTR(principal.as_ptr()),
        pszContent: PCWSTR(texto.as_ptr()),
        cButtons: 1,
        pButtons: botones.as_ptr(),
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        nDefaultButton: 100,
        ..Default::default()
    };
    let mut elegido = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut elegido), None, None).is_ok() && elegido == 100 }
}

/// "¿Guardar los cambios?": `Some(true)` guardar, `Some(false)` no guardar, `None` cancelar.
pub fn preguntar_guardar(ventana: HWND, titulo: &str, principal: &str) -> Option<bool> {
    let (titulo, principal) = (HSTRING::from(titulo), HSTRING::from(principal));
    let botones = [TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: w!("Guardar") }, TASKDIALOG_BUTTON { nButtonID: 101, pszButtonText: w!("No guardar") }];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: ventana,
        dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(titulo.as_ptr()),
        pszMainInstruction: PCWSTR(principal.as_ptr()),
        cButtons: 2,
        pButtons: botones.as_ptr(),
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        nDefaultButton: 100,
        ..Default::default()
    };
    let mut elegido = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut elegido), None, None).ok()? };
    match elegido {
        100 => Some(true),
        101 => Some(false),
        _ => None,
    }
}

/// Un aviso con "Aceptar".
pub fn avisar_error(ventana: HWND, titulo: &str, principal: &str, texto: &str) {
    let (titulo, principal, texto) = (HSTRING::from(titulo), HSTRING::from(principal), HSTRING::from(texto));
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: ventana,
        dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(titulo.as_ptr()),
        pszMainInstruction: PCWSTR(principal.as_ptr()),
        pszContent: PCWSTR(texto.as_ptr()),
        dwCommonButtons: TDCBF_OK_BUTTON,
        ..Default::default()
    };
    unsafe {
        let _ = TaskDialogIndirect(&config, None, None, None);
    }
}

unsafe fn poner(formato: u32, datos: &[u8]) {
    unsafe {
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, datos.len()) {
            let p = GlobalLock(h) as *mut u8;
            if !p.is_null() {
                p.copy_from_nonoverlapping(datos.as_ptr(), datos.len());
                let _ = GlobalUnlock(h);
                let _ = SetClipboardData(formato, Some(HANDLE(h.0)));
            }
        }
    }
}

/// Copia una imagen al portapapeles (sobre fondo blanco si tiene transparencia).
pub fn copiar_imagen(px: &Pixeles, ventana: HWND) {
    let cabecera = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: px.ancho as i32,
        biHeight: px.alto as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let cabecera = unsafe { std::slice::from_raw_parts(&cabecera as *const _ as *const u8, size_of::<BITMAPINFOHEADER>()) };
    let mut dib = cabecera.to_vec();
    // Un DIB va de abajo arriba.
    for fila in px.datos.chunks_exact(px.ancho as usize * 4).rev() {
        for p in fila.chunks_exact(4) {
            let resto = 255 - p[3];
            dib.extend_from_slice(&[p[0].saturating_add(resto), p[1].saturating_add(resto), p[2].saturating_add(resto), 255]);
        }
    }
    unsafe {
        if OpenClipboard(Some(ventana)).is_ok() {
            let _ = EmptyClipboard();
            poner(CF_DIB, &dib);
            let _ = CloseClipboard();
        }
    }
}

/// La imagen del portapapeles, si hay una.
pub fn pegar_imagen(ventana: HWND) -> Option<Pixeles> {
    unsafe {
        OpenClipboard(Some(ventana)).ok()?;
        let datos = GetClipboardData(CF_DIB).ok().and_then(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u8;
            let copia = (!p.is_null()).then(|| std::slice::from_raw_parts(p, GlobalSize(h)).to_vec());
            let _ = GlobalUnlock(h);
            copia
        });
        let _ = CloseClipboard();
        de_dib(&datos?)
    }
}

/// Un DIB (el formato de imagen del portapapeles) de 24 o 32 bits a nuestros píxeles.
fn de_dib(dib: &[u8]) -> Option<Pixeles> {
    let numero = |i: usize| dib.get(i..i + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let cabecera = numero(0)? as usize;
    let (ancho, alto) = (numero(4)?, numero(8)?);
    let bits = u16::from_le_bytes([*dib.get(14)?, *dib.get(15)?]) as usize;
    let compresion = numero(16)?;
    // Con máscaras de color (3) y la cabecera corta, las tres van antes de los píxeles.
    let desde = cabecera + if compresion == 3 && cabecera == 40 { 12 } else { 0 };
    let (w, h) = (ancho.unsigned_abs() as usize, alto.unsigned_abs() as usize);
    if !(bits == 24 || bits == 32) || !(compresion == 0 || compresion == 3) || w == 0 || h == 0 || w > 32768 || h > 32768 {
        return None;
    }
    let paso = (w * bits / 8).next_multiple_of(4);
    let filas = dib.get(desde..desde + paso * h)?;
    let mut datos = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        // Con alto positivo, la primera fila guardada es la de abajo.
        let fila = &filas[paso * if alto > 0 { h - 1 - y } else { y }..];
        for x in 0..w {
            let p = &fila[x * bits / 8..];
            datos.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    Some(Pixeles { ancho: w as u32, alto: h as u32, datos })
}

/// Copia archivos para pegar en cualquier programa; `cortar` los marca para mover.
pub fn copiar_archivos(rutas: &[PathBuf], cortar: bool, ventana: HWND) {
    // DROPFILES: desplazamiento a la lista, punto, "área no cliente" y "nombres anchos".
    let mut datos: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    for r in rutas {
        datos.extend(HSTRING::from(r.as_path()).iter().chain(&[0]).flat_map(|c| c.to_le_bytes()));
    }
    datos.extend([0, 0]);
    unsafe {
        if OpenClipboard(Some(ventana)).is_ok() {
            let _ = EmptyClipboard();
            poner(CF_HDROP, &datos);
            let efecto: u32 = if cortar { 2 } else { 5 };
            poner(RegisterClipboardFormatW(w!("Preferred DropEffect")), &efecto.to_le_bytes());
            let _ = CloseClipboard();
        }
    }
}

/// Los archivos del portapapeles y si había que moverlos.
pub fn archivos_del_portapapeles(ventana: HWND) -> (Vec<PathBuf>, bool) {
    let mut rutas = Vec::new();
    let mut cortar = false;
    unsafe {
        if OpenClipboard(Some(ventana)).is_err() {
            return (rutas, cortar);
        }
        if let Ok(h) = GetClipboardData(CF_HDROP) {
            let soltado = HDROP(h.0);
            for i in 0..DragQueryFileW(soltado, u32::MAX, None) {
                let mut texto = vec![0u16; DragQueryFileW(soltado, i, None) as usize + 1];
                let n = DragQueryFileW(soltado, i, Some(&mut texto)) as usize;
                rutas.push(PathBuf::from(String::from_utf16_lossy(&texto[..n])));
            }
        }
        if let Ok(h) = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect"))) {
            let g = HGLOBAL(h.0);
            if GlobalSize(g) >= 4 {
                let p = GlobalLock(g) as *const u32;
                if !p.is_null() {
                    cortar = *p & 2 != 0;
                    let _ = GlobalUnlock(g);
                }
            }
        }
        let _ = CloseClipboard();
    }
    (rutas, cortar)
}

pub fn hay_archivos_en_portapapeles() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP).is_ok() }
}

/// Carpeta conocida (Descargas, Imágenes...) por su identificador.
pub fn carpeta_conocida(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let ruta = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        ruta
    }
}

/// Abre el panel "Compartir" de Windows con esos archivos.
pub fn compartir(ventana: HWND, rutas: &[PathBuf]) -> windows::core::Result<()> {
    use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
    use windows::Foundation::TypedEventHandler;
    use windows::Storage::{IStorageItem, StorageFile};
    use windows::Win32::UI::Shell::IDataTransferManagerInterop;
    use windows::core::Interface;
    let mut archivos = Vec::new();
    for r in rutas {
        let archivo = StorageFile::GetFileFromPathAsync(&HSTRING::from(r.as_path()))?.join()?;
        archivos.push(Some(archivo.cast::<IStorageItem>()?));
    }
    let titulo = HSTRING::from(rutas.first().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    unsafe {
        let puente = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
        let gestor: DataTransferManager = puente.GetForWindow(ventana)?;
        let lista: windows_collections::IIterable<IStorageItem> = archivos.into();
        let lista = windows::core::AgileReference::new(&lista)?;
        gestor.DataRequested(&TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, e| {
            if let Some(e) = e.as_ref() {
                let datos = e.Request()?.Data()?;
                datos.Properties()?.SetTitle(&titulo)?;
                datos.SetStorageItemsReadOnly(&lista.resolve()?)?;
            }
            Ok(())
        }))?;
        puente.ShowShareUIForWindow(ventana)
    }
}

/// Cierra la ventana como si se pulsara la X.
pub fn cerrar(ventana: HWND) {
    unsafe {
        SendMessageW(ventana, windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
    }
}
