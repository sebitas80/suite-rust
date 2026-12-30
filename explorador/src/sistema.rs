//! Lo que se le pide a Windows con el ratón: menú clásico, arrastrar y soltar y vigilar carpetas.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, POINTL, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IBindCtx, IDataObject};
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropSource, IDropTarget, IDropTarget_Impl, RegisterDragDrop};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCSTR, PCWSTR, PSTR, implement};

/// Los identificadores de Windows de unas rutas (se liberan al soltarse).
struct Ids(Vec<*mut ITEMIDLIST>);

impl Ids {
    fn de(rutas: &[PathBuf]) -> Ids {
        let mut v = Vec::new();
        for r in rutas {
            let mut id = std::ptr::null_mut();
            if unsafe { SHParseDisplayName(&HSTRING::from(r.as_path()), None::<&IBindCtx>, &mut id, 0, None) }.is_ok() {
                v.push(id);
            }
        }
        Ids(v)
    }

    fn lista(&self) -> windows::core::Result<IShellItemArray> {
        let v: Vec<*const ITEMIDLIST> = self.0.iter().map(|p| *p as *const _).collect();
        unsafe { SHCreateShellItemArrayFromIDLists(&v) }
    }
}

impl Drop for Ids {
    fn drop(&mut self) {
        for id in &self.0 {
            unsafe { CoTaskMemFree(Some(*id as *const _)) };
        }
    }
}

/// Archivos del disco, o elementos de una carpeta virtual (papelera, zip, teléfono).
#[derive(Default, Clone)]
pub struct Objetos {
    pub dentro: Option<String>,
    pub rutas: Vec<PathBuf>,
}

impl Objetos {
    pub fn nuevos(dentro: Option<&str>, rutas: &[PathBuf]) -> Objetos {
        Objetos { dentro: dentro.map(str::to_owned), rutas: rutas.to_vec() }
    }

    fn ids(&self) -> Ids {
        let Some(carpeta) = &self.dentro else { return Ids::de(&self.rutas) };
        // Los de una carpeta virtual solo se reconocen recorriéndola.
        let v = crate::lugar::hijos_shell(carpeta)
            .unwrap_or_default()
            .iter()
            .filter(|h| {
                [SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH].into_iter().any(|forma| crate::lugar::nombre_shell(h, forma).is_some_and(|n| self.rutas.iter().any(|r| r.as_os_str() == n.as_str())))
            })
            .filter_map(|h| unsafe { SHGetIDListFromObject(h).ok() })
            .collect();
        Ids(v)
    }
}

// ---------- Menú clásico ----------

thread_local! {
    static MENU: RefCell<Option<IContextMenu>> = const { RefCell::new(None) };
}

/// Los submenús dibujados por cada programa ("Abrir con", "Enviar a") necesitan estos mensajes.
unsafe extern "system" fn del_menu(v: HWND, m: u32, w: WPARAM, l: LPARAM, _id: usize, _dato: usize) -> LRESULT {
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
        let hecho = MENU.with_borrow(|cm| {
            let cm = cm.as_ref()?;
            if let Ok(c3) = cm.cast::<IContextMenu3>() {
                let mut r = LRESULT(0);
                unsafe { c3.HandleMenuMsg2(m, w, l, Some(&mut r)).ok()? };
                Some(r)
            } else if m != WM_MENUCHAR {
                unsafe { cm.cast::<IContextMenu2>().ok()?.HandleMenuMsg(m, w, l).ok()? };
                Some(LRESULT(0))
            } else {
                None
            }
        });
        if let Some(r) = hecho {
            return r;
        }
    }
    unsafe { DefSubclassProc(v, m, w, l) }
}

fn menu_de(ventana: HWND, carpeta: Option<&Path>, objetos: &Objetos) -> windows::core::Result<IContextMenu> {
    unsafe {
        if objetos.rutas.is_empty() {
            // El fondo de la carpeta: Ver, Pegar, Nuevo...
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(carpeta.unwrap_or(Path::new(""))), None::<&IBindCtx>)?;
            let f: IShellFolder = item.BindToHandler(None::<&IBindCtx>, &BHID_SFObject)?;
            f.CreateViewObject::<IContextMenu>(ventana)
        } else {
            objetos.ids().lista()?.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject)
        }
    }
}

/// El menú de Windows (con lo que agregan otros programas) en un punto de la pantalla.
/// Devuelve el nombre de la orden si la tiene que hacer quien llama ("rename").
pub fn menu_clasico(ventana: HWND, carpeta: Option<&Path>, objetos: &Objetos, x: i32, y: i32, ampliado: bool) -> Option<String> {
    let cm = menu_de(ventana, carpeta, objetos).ok()?;
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let banderas = CMF_EXPLORE | if objetos.rutas.is_empty() { 0 } else { CMF_CANRENAME } | if ampliado { CMF_EXTENDEDVERBS } else { 0 };
        let _ = cm.QueryContextMenu(menu, 0, 1, 0x7FFF, banderas);
        MENU.set(Some(cm.clone()));
        let _ = SetWindowSubclass(ventana, Some(del_menu), 1, 0);
        let orden = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, ventana, None).0;
        let _ = RemoveWindowSubclass(ventana, Some(del_menu), 1);
        MENU.set(None);
        let _ = DestroyMenu(menu);
        if orden <= 0 {
            return None;
        }
        let indice = orden as usize - 1;
        let mut verbo = [0u16; 128];
        let _ = cm.GetCommandString(indice, GCS_VERBW, None, PSTR(verbo.as_mut_ptr().cast()), 128);
        let verbo = String::from_utf16_lossy(&verbo[..verbo.iter().position(|&c| c == 0).unwrap_or(0)]);
        if verbo == "rename" {
            return Some(verbo);
        }
        let directorio = carpeta.map(|c| HSTRING::from(c));
        let info = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE,
            hwnd: ventana,
            lpVerb: PCSTR(indice as *const u8),
            lpVerbW: PCWSTR(indice as *const u16),
            lpDirectoryW: directorio.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            nShow: SW_SHOWNORMAL.0,
            ptInvoke: POINT { x, y },
            ..Default::default()
        };
        let _ = cm.InvokeCommand(&info as *const _ as *const CMINVOKECOMMANDINFO);
        Some(verbo)
    }
}

/// Ejecuta una orden de Windows por su nombre sobre unas rutas (o el fondo de la carpeta).
pub fn invocar(ventana: HWND, carpeta: Option<&Path>, objetos: &Objetos, verbo: &str) -> bool {
    let Ok(cm) = menu_de(ventana, carpeta, objetos) else { return false };
    let c: Vec<u8> = verbo.bytes().chain([0]).collect();
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return false };
        let _ = cm.QueryContextMenu(menu, 0, 1, 0x7FFF, CMF_NORMAL);
        let info = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, hwnd: ventana, lpVerb: PCSTR(c.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        let r = cm.InvokeCommand(&info).is_ok();
        let _ = DestroyMenu(menu);
        r
    }
}

// ---------- Arrastrar hacia fuera ----------

/// Arrastra los archivos hasta soltarlos (en esta u otra ventana). Bloquea mientras dura.
pub fn arrastrar(ventana: HWND, objetos: &Objetos) {
    let ids = objetos.ids();
    let Ok(lista) = ids.lista() else { return };
    unsafe {
        let Ok(datos) = lista.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject) else { return };
        let _ = SHDoDragDrop(Some(ventana), &datos, None::<&IDropSource>, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
    }
}

// ---------- Extraer y restaurar ----------

/// Copia lo que hay dentro de un .zip a una carpeta, con el progreso de Windows.
pub fn extraer(ventana: HWND, zip: &Path, destino: &Path) {
    let Ok(hijos) = crate::lugar::hijos_shell(&zip.to_string_lossy()) else { return };
    let Some(carpeta) = kit::shell::elemento(destino) else { return };
    unsafe {
        let Ok(op) = CoCreateInstance::<_, IFileOperation>(&FileOperation, None, windows::Win32::System::Com::CLSCTX_ALL) else { return };
        let _ = op.SetOwnerWindow(ventana);
        for h in &hijos {
            let _ = op.CopyItem(h, &carpeta, PCWSTR::null(), None);
        }
        let _ = op.PerformOperations();
    }
}


/// Saca de la papelera lo que se borró de esas rutas (para deshacer).
pub fn restaurar(ventana: HWND, rutas: &[PathBuf]) {
    let Ok(basura) = crate::lugar::hijos_shell(crate::lugar::PAPELERA) else { return };
    let mut elegidos = Vec::new();
    for r in rutas {
        let (Some(padre), Some(nombre)) = (r.parent(), r.file_name()) else { continue };
        let (padre, nombre) = (padre.to_string_lossy().to_lowercase(), nombre.to_string_lossy().to_lowercase());
        let sin_extension = r.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mejor = basura
            .iter()
            .filter_map(|h| {
                let h2 = h.cast::<IShellItem2>().ok()?;
                let de = unsafe { h2.GetString(&crate::lugar::DE_DONDE).ok().map(|p| crate::lugar::tomar(p))? };
                let n = crate::lugar::nombre_suelto(&crate::lugar::nombre_shell(h, SIGDN_NORMALDISPLAY)?).to_lowercase();
                if de.to_lowercase() != padre || (n != nombre && n != sin_extension) {
                    return None;
                }
                let cuando = crate::lugar::fecha_de(&h2, &crate::lugar::CUANDO);
                Some((cuando, crate::lugar::nombre_shell(h, SIGDN_DESKTOPABSOLUTEPARSING)?))
            })
            .max();
        elegidos.extend(mejor.map(|m| PathBuf::from(m.1)));
    }
    if !elegidos.is_empty() {
        invocar(ventana, None, &Objetos::nuevos(Some(crate::lugar::PAPELERA), &elegidos), "undelete");
    }
}

// ---------- Soltar dentro ----------

/// Sitios donde se puede soltar (en DIP de la ventana): los rellena quien pinta.
#[derive(Default)]
pub struct Sitios {
    pub carpetas: Vec<(kit::Rect, PathBuf)>,
    /// La carpeta abierta, si se suelta fuera de las anteriores.
    pub fondo: Option<(kit::Rect, PathBuf)>,
    /// Carpeta resaltada mientras se arrastra encima.
    pub encima: Option<PathBuf>,
}

impl Sitios {
    fn en(&self, x: f32, y: f32) -> Option<PathBuf> {
        let en = |p: &(kit::Rect, PathBuf)| p.0.contiene(x, y).then(|| p.1.clone());
        self.carpetas.iter().rev().find_map(en).or_else(|| self.fondo.as_ref().and_then(en))
    }
}

/// Reenvía lo que se suelta al destino de Windows de la carpeta que está debajo.
#[implement(IDropTarget)]
struct Destino {
    ventana: isize,
    aviso: u32,
    sitios: Rc<RefCell<Sitios>>,
    ayuda: Option<IDropTargetHelper>,
    datos: RefCell<Option<IDataObject>>,
    actual: RefCell<Option<(PathBuf, IDropTarget)>>,
}

impl Destino {
    fn hwnd(&self) -> HWND {
        HWND(self.ventana as *mut _)
    }

    fn cliente(&self, p: &POINTL) -> (POINT, f32, f32) {
        let pantalla = POINT { x: p.x, y: p.y };
        let mut c = pantalla;
        unsafe {
            let _ = ScreenToClient(self.hwnd(), &mut c);
        }
        let k = unsafe { GetDpiForWindow(self.hwnd()) } as f32 / 96.0;
        (pantalla, c.x as f32 / k, c.y as f32 / k)
    }

    fn salir(&self) {
        if let Some((_, t)) = self.actual.take() {
            unsafe {
                let _ = t.DragLeave();
            }
        }
    }

    /// Cambia de destino si el puntero pasó a otra carpeta.
    fn seguir(&self, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efecto: *mut DROPEFFECT) {
        let (_, x, y) = self.cliente(p);
        let carpeta = self.sitios.borrow().en(x, y);
        let anterior = self.actual.borrow().as_ref().map(|a| a.0.clone());
        if carpeta != anterior {
            self.salir();
            let nuevo = carpeta.as_deref().and_then(|c| unsafe {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(c), None::<&IBindCtx>).ok()?;
                item.BindToHandler::<_, IDropTarget>(None::<&IBindCtx>, &BHID_SFUIObject).ok()
            });
            if let (Some(c), Some(t)) = (carpeta.clone(), nuevo) {
                if let Some(d) = self.datos.borrow().as_ref() {
                    unsafe {
                        let _ = t.DragEnter(d, teclas, *p, efecto);
                    }
                }
                *self.actual.borrow_mut() = Some((c, t));
            }
            self.sitios.borrow_mut().encima = carpeta;
            kit::ventana::avisar(self.ventana, self.aviso);
        }
        match self.actual.borrow().as_ref() {
            Some((_, t)) => unsafe {
                let _ = t.DragOver(teclas, *p, efecto);
            },
            None => unsafe { *efecto = DROPEFFECT_NONE },
        }
    }
}

impl IDropTarget_Impl for Destino_Impl {
    fn DragEnter(&self, datos: windows::core::Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efecto: *mut DROPEFFECT) -> windows::core::Result<()> {
        *self.datos.borrow_mut() = datos.cloned();
        self.actual.take();
        self.seguir(teclas, p, efecto);
        if let (Some(a), Some(d)) = (&self.ayuda, self.datos.borrow().as_ref()) {
            let (pantalla, ..) = self.cliente(p);
            unsafe {
                let _ = a.DragEnter(self.hwnd(), d, &pantalla, *efecto);
            }
        }
        Ok(())
    }

    fn DragOver(&self, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efecto: *mut DROPEFFECT) -> windows::core::Result<()> {
        self.seguir(teclas, p, efecto);
        if let Some(a) = &self.ayuda {
            let (pantalla, ..) = self.cliente(p);
            unsafe {
                let _ = a.DragOver(&pantalla, *efecto);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.salir();
        self.datos.take();
        self.sitios.borrow_mut().encima = None;
        if let Some(a) = &self.ayuda {
            unsafe {
                let _ = a.DragLeave();
            }
        }
        kit::ventana::avisar(self.ventana, self.aviso);
        Ok(())
    }

    fn Drop(&self, datos: windows::core::Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efecto: *mut DROPEFFECT) -> windows::core::Result<()> {
        if let (Some(a), Some(d)) = (&self.ayuda, datos.as_ref()) {
            let (pantalla, ..) = self.cliente(p);
            unsafe {
                let _ = a.Drop(d, &pantalla, *efecto);
            }
        }
        self.seguir(teclas, p, efecto);
        if let (Some((_, t)), Some(d)) = (self.actual.take(), datos.as_ref()) {
            unsafe {
                let _ = t.Drop(d, teclas, *p, efecto);
            }
        }
        self.datos.take();
        self.sitios.borrow_mut().encima = None;
        kit::ventana::avisar(self.ventana, self.aviso);
        Ok(())
    }
}

pub fn registrar_destino(ventana: HWND, aviso: u32, sitios: Rc<RefCell<Sitios>>) {
    let ayuda = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok();
    let destino: IDropTarget = Destino { ventana: ventana.0 as isize, aviso, sitios, ayuda, datos: RefCell::new(None), actual: RefCell::new(None) }.into();
    unsafe {
        let _ = RegisterDragDrop(ventana, &destino);
    }
}

// ---------- Vigilar la carpeta abierta ----------

/// Avisa cuando cambia algo dentro de una carpeta, hasta que se suelta.
pub struct Vigia {
    parar: isize,
}

impl Vigia {
    pub fn nuevo(ruta: &Path, ventana: isize, aviso: u32) -> Option<Vigia> {
        let filtro = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        unsafe {
            let cambio = FindFirstChangeNotificationW(&HSTRING::from(ruta), false, filtro).ok()?;
            let parar = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
            let (cambio, parar_h) = (cambio.0 as isize, parar.0 as isize);
            std::thread::spawn(move || {
                let cambio = HANDLE(cambio as *mut _);
                let parar = HANDLE(parar_h as *mut _);
                loop {
                    if WaitForMultipleObjects(&[cambio, parar], false, INFINITE) != WAIT_OBJECT_0 {
                        break;
                    }
                    // Varios cambios seguidos (una copia) se juntan en un aviso.
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    let _ = FindNextChangeNotification(cambio);
                    kit::ventana::avisar(ventana, aviso);
                }
                let _ = FindCloseChangeNotification(cambio);
                let _ = CloseHandle(parar);
            });
            Some(Vigia { parar: parar.0 as isize })
        }
    }
}

impl Drop for Vigia {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.parar as *mut _));
        }
    }
}
