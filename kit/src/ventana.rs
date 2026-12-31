//! Ventana con Mica y barra de título propia; los botones minimizar/maximizar/cerrar los dibuja Windows.
use crate::lienzo::{Lienzo, Rect};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient, UpdateWindow, ValidateRect};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy)]
pub struct Ventana {
    pub hwnd: HWND,
    pub ancho: f32,
    pub alto: f32,
    pub escala: f32,
    pub maximizada: bool,
    pub activa: bool,
    /// Sin Mica (Windows 10) la app tiene que pintar su propio fondo.
    pub mica: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Evento {
    Mover { x: f32, y: f32 },
    Salio,
    Pulsar { x: f32, y: f32 },
    Soltar { x: f32, y: f32 },
    DobleClic { x: f32, y: f32 },
    Derecho { x: f32, y: f32 },
    Rueda { x: f32, y: f32, pasos: f32 },
    Tecla { vk: u16, ctrl: bool, mayus: bool },
    Caracter(char),
    Temporizador,
    Activada(bool),
    /// Se ejecutó una acción diferida: conviene releer los datos.
    Refrescar,
    /// El menú de una aplicación dejó de estar activo (se cambió de ventana).
    Desactivada,
    /// Lo que mandó otro hilo con `avisar`.
    Aviso(u32),
    /// Flechas, Intro o una letra con Alt (Alt+F4 y Alt+Espacio siguen siendo de Windows).
    TeclaAlt(u16),
    /// Clic con la rueda.
    Central { x: f32, y: f32 },
    /// Se apretó el botón derecho (al soltarlo llega `Derecho`): para arrastrar con él.
    PulsarDerecho { x: f32, y: f32 },
}

/// Forma del puntero sobre la ventana.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Flecha,
    Texto,
    /// Flecha doble, para ensanchar.
    Ancho,
    /// Para elegir una zona.
    Cruz,
}

type Accion = Box<dyn FnOnce(HWND)>;

#[derive(Default)]
pub struct Respuesta {
    pub repintar: bool,
    /// Se ejecuta con la app liberada: para diálogos y todo lo que abra un bucle de mensajes.
    pub despues: Option<Accion>,
}

impl Respuesta {
    pub fn nada() -> Self {
        Self::default()
    }
    pub fn pintar() -> Self {
        Self { repintar: true, despues: None }
    }
    pub fn si(cambio: bool) -> Self {
        Self { repintar: cambio, despues: None }
    }
    pub fn luego(f: impl FnOnce(HWND) + 'static) -> Self {
        Self { repintar: true, despues: Some(Box::new(f)) }
    }
}

pub trait App {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana);
    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta;
    /// ¿Este punto de la franja superior arrastra la ventana?
    fn es_arrastre(&self, x: f32, y: f32) -> bool;
    /// Milisegundos entre actualizaciones; 0 = en pausa.
    fn intervalo(&self) -> u32;
    fn cursor(&self, _x: f32, _y: f32) -> Cursor {
        Cursor::Flecha
    }
    /// Archivos arrastrados sobre la ventana.
    fn soltar_archivos(&mut self, _rutas: Vec<PathBuf>) -> Respuesta {
        Respuesta::nada()
    }
    /// Se pidió cerrar la ventana. `None`: se cierra. Con una respuesta no se cierra, y la app decide
    /// qué hacer (preguntar si guardar, y después `destruir`).
    fn al_cerrar(&mut self) -> Option<Respuesta> {
        None
    }
    /// Lo que mandó otra instancia de la app con `enviar`.
    fn recibir(&mut self, _texto: String) -> Respuesta {
        Respuesta::nada()
    }
}

pub struct Opciones<'a> {
    pub titulo: &'a str,
    pub ancho: f32,
    pub alto: f32,
    pub alto_titulo: f32,
    pub maximizada: bool,
    pub gpu: bool,
    pub icono: Option<HICON>,
    /// Botones de la ventana en blanco, para las apps de fondo oscuro.
    pub oscura: bool,
    /// Dispositivo compartido con la reproducción de video.
    pub dispositivo: Option<ID3D11Device>,
}

impl Default for Opciones<'_> {
    fn default() -> Self {
        Opciones { titulo: "", ancho: 1000.0, alto: 680.0, alto_titulo: 48.0, maximizada: false, gpu: false, icono: None, oscura: false, dispositivo: None }
    }
}

struct Estado {
    app: RefCell<Box<dyn App>>,
    lienzo: RefCell<Option<Lienzo>>,
    activa: Cell<bool>,
    siguiendo: Cell<bool>,
    intervalo: Cell<u32>,
    alto_titulo: f32,
    gpu: bool,
    mica: bool,
    oscura: bool,
    dispositivo: Option<ID3D11Device>,
}

pub fn ejecutar(op: Opciones, crear: impl FnOnce(HWND) -> Box<dyn App>) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let modulo = GetModuleHandleW(None)?;
        let clase = w!("SuiteKit");
        let icono = op.icono.unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedimiento),
            hInstance: modulo.into(),
            lpszClassName: clase,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icono,
            hIconSm: icono,
            ..Default::default()
        });
        let ppp = GetDpiForSystem() as f32 / 96.0;
        let titulo = HSTRING::from(op.titulo);
        let ventana = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            clase,
            &titulo,
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            (op.ancho * ppp) as i32,
            (op.alto * ppp) as i32,
            None,
            None,
            Some(modulo.into()),
            None,
        )?;
        let mica = DWMSBT_MAINWINDOW;
        // En Windows 10 no existe Mica: falla y la app pinta un fondo liso.
        let hay_mica = DwmSetWindowAttribute(ventana, DWMWA_SYSTEMBACKDROP_TYPE, &mica as *const _ as _, size_of_val(&mica) as u32).is_ok();
        DwmExtendFrameIntoClientArea(ventana, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 })?;
        if op.oscura {
            let si = BOOL::from(true);
            let _ = DwmSetWindowAttribute(ventana, DWMWA_USE_IMMERSIVE_DARK_MODE, &si as *const _ as _, size_of_val(&si) as u32);
        }
        DragAcceptFiles(ventana, true);

        let estado = Rc::new(Estado {
            app: RefCell::new(crear(ventana)),
            lienzo: RefCell::new(None),
            activa: Cell::new(true),
            siguiendo: Cell::new(false),
            intervalo: Cell::new(0),
            alto_titulo: op.alto_titulo,
            gpu: op.gpu,
            mica: hay_mica,
            oscura: op.oscura,
            dispositivo: op.dispositivo,
        });
        SetWindowLongPtrW(ventana, GWLP_USERDATA, Rc::into_raw(estado.clone()) as isize);
        ajustar_temporizador(ventana, &estado);
        SetWindowPos(ventana, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)?;
        if std::env::var_os("SUITE_DISCRETO").is_some() {
            // Para las pruebas: se abre detrás de todo y sin quitarle el foco a lo que se esté usando.
            let _ = ShowWindow(ventana, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(ventana, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        } else {
            let _ = ShowWindow(ventana, if op.maximizada { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
            // Abierta por una tarea programada no queda adelante sola (el lanzador le cede el derecho).
            let _ = SetForegroundWindow(ventana);
        }
        let _ = UpdateWindow(ventana);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

fn info(v: HWND, estado: &Estado) -> Ventana {
    unsafe {
        let escala = GetDpiForWindow(v) as f32 / 96.0;
        let mut r = RECT::default();
        let _ = GetClientRect(v, &mut r);
        Ventana {
            hwnd: v,
            ancho: r.right as f32 / escala,
            alto: r.bottom as f32 / escala,
            escala,
            maximizada: IsZoomed(v).as_bool(),
            activa: estado.activa.get(),
            mica: estado.mica,
        }
    }
}

fn ajustar_temporizador(v: HWND, estado: &Estado) {
    let Ok(app) = estado.app.try_borrow() else { return };
    let ms = app.intervalo();
    if ms != estado.intervalo.get() {
        estado.intervalo.set(ms);
        unsafe {
            if ms == 0 {
                let _ = KillTimer(Some(v), 1);
            } else {
                SetTimer(Some(v), 1, ms, None);
            }
        }
    }
}

fn despachar(v: HWND, estado: &Estado, e: Evento) {
    let ventana = info(v, estado);
    // try_borrow: Windows puede reentrar mientras ya estamos dentro
    let r = match estado.app.try_borrow_mut() {
        Ok(mut app) => app.evento(e, &ventana),
        Err(_) => return,
    };
    ajustar_temporizador(v, estado);
    if r.repintar {
        unsafe {
            let _ = InvalidateRect(Some(v), None, false);
        }
    }
    accion(v, estado, r);
}

/// Ejecuta lo diferido de una respuesta (con la app libre) y avisa para releer.
fn accion(v: HWND, estado: &Estado, r: Respuesta) {
    if let Some(f) = r.despues {
        f(v);
        if unsafe { IsWindow(Some(v)) }.as_bool() {
            despachar(v, estado, Evento::Refrescar);
        }
    }
}

fn pintar(v: HWND, estado: &Estado) {
    let ventana = info(v, estado);
    let (Ok(mut app), Ok(mut lienzo)) = (estado.app.try_borrow_mut(), estado.lienzo.try_borrow_mut()) else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(v, &mut r);
    }
    let (ancho, alto, ppp) = (r.right as u32, r.bottom as u32, ventana.escala * 96.0);
    if ancho == 0 || alto == 0 {
        return;
    }
    let listo = match lienzo.as_mut() {
        Some(l) => l.redimensionar(ancho, alto, ppp).is_ok(),
        None => false,
    };
    if !listo {
        *lienzo = None;
        *lienzo = Lienzo::nuevo(v, ancho, alto, ppp, estado.gpu, estado.dispositivo.as_ref()).ok();
    }
    let Some(l) = lienzo.as_ref() else { return };
    l.empezar();
    app.pintar(l, &ventana);
    if estado.oscura {
        descubrir_botones(v, l, ventana.escala);
    }
    if l.terminar().is_err() {
        *lienzo = None;
    }
}

/// Minimizar, maximizar y cerrar los dibuja Windows por debajo de la app: su rectángulo se deja
/// transparente para que un fondo opaco no los tape.
fn descubrir_botones(v: HWND, l: &Lienzo, escala: f32) {
    if es_pantalla_completa(v) {
        return;
    }
    let (mut b, mut ventana, mut cliente) = (RECT::default(), RECT::default(), POINT::default());
    unsafe {
        if DwmGetWindowAttribute(v, DWMWA_CAPTION_BUTTON_BOUNDS, (&raw mut b).cast(), size_of::<RECT>() as u32).is_err()
            || GetWindowRect(v, &mut ventana).is_err()
            || !ClientToScreen(v, &mut cliente).as_bool()
        {
            return;
        }
    }
    // Los botones vienen medidos desde la esquina de la ventana, no del área de dibujo.
    let (dx, dy) = (cliente.x - ventana.left, cliente.y - ventana.top);
    let (x, y) = ((b.left - dx) as f32 / escala, (b.top - dy) as f32 / escala);
    l.vaciar(Rect::new(x, y, (b.right - b.left) as f32 / escala, (b.bottom - b.top) as f32 / escala));
}

thread_local! {
    static ANTES_DE_COMPLETA: Cell<Option<WINDOWPLACEMENT>> = const { Cell::new(None) };
}

/// Sin marco es que está en pantalla completa.
pub fn es_pantalla_completa(v: HWND) -> bool {
    unsafe { GetWindowLongPtrW(v, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 }
}

/// Conviene llamarlo desde una acción diferida (`Respuesta::luego`).
pub fn pantalla_completa(v: HWND, si: bool) {
    unsafe {
        if es_pantalla_completa(v) == si {
            return;
        }
        let estilo = GetWindowLongPtrW(v, GWL_STYLE) as u32;
        if si {
            let mut antes = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(v, &mut antes);
            ANTES_DE_COMPLETA.set(Some(antes));
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST), &mut m);
            let r = m.rcMonitor;
            SetWindowLongPtrW(v, GWL_STYLE, (estilo & !WS_OVERLAPPEDWINDOW.0) as isize);
            let _ = SetWindowPos(v, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
        } else {
            SetWindowLongPtrW(v, GWL_STYLE, (estilo | WS_OVERLAPPEDWINDOW.0) as isize);
            if let Some(antes) = ANTES_DE_COMPLETA.take() {
                let _ = SetWindowPlacement(v, &antes);
            }
            let _ = SetWindowPos(v, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        }
    }
}

thread_local! {
    static MINIMO: Cell<(f32, f32)> = const { Cell::new((560.0, 380.0)) };
    static ANTES_DE_MINI: Cell<Option<WINDOWPLACEMENT>> = const { Cell::new(None) };
    static MINIMO_ANTES: Cell<(f32, f32)> = const { Cell::new((560.0, 380.0)) };
}

/// El tamaño más chico al que se puede achicar la ventana (por defecto 560×380).
pub fn minimo(ancho: f32, alto: f32) {
    MINIMO.set((ancho, alto));
}

/// Ventanita siempre visible (minirreproductor): solo con el botón de cerrar.
/// Conviene llamarlo desde una acción diferida (`Respuesta::luego`).
pub fn ventanita(v: HWND, si: bool, ancho: f32, alto: f32) {
    unsafe {
        let cajas = WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
        if si {
            let mut antes = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(v, &mut antes);
            ANTES_DE_MINI.set(Some(antes));
            MINIMO_ANTES.set(MINIMO.get());
            MINIMO.set((ancho.min(360.0), alto.min(220.0)));
            let _ = ShowWindow(v, SW_RESTORE);
            // El estilo se lee después de restaurar: si conserva WS_MAXIMIZE, luego no vuelve a maximizar.
            let estilo = GetWindowLongPtrW(v, GWL_STYLE) as u32;
            SetWindowLongPtrW(v, GWL_STYLE, (estilo & !cajas) as isize);
            let ppp = GetDpiForWindow(v) as f32 / 96.0;
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST), &mut m);
            let (w, h) = ((ancho * ppp) as i32, (alto * ppp) as i32);
            // Abajo a la derecha, sin tapar la barra de tareas.
            let _ = SetWindowPos(v, Some(HWND_TOPMOST), m.rcWork.right - w - 16, m.rcWork.bottom - h - 16, w, h, SWP_FRAMECHANGED);
        } else {
            MINIMO.set(MINIMO_ANTES.get());
            let estilo = GetWindowLongPtrW(v, GWL_STYLE) as u32;
            SetWindowLongPtrW(v, GWL_STYLE, (estilo | cajas) as isize);
            let _ = SetWindowPos(v, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED);
            if let Some(antes) = ANTES_DE_MINI.take() {
                let _ = SetWindowPlacement(v, &antes);
            }
        }
    }
}

thread_local! {
    static LUGAR: Cell<Option<WINDOWPLACEMENT>> = const { Cell::new(None) };
}

fn recordar_lugar(v: HWND) {
    let mut antes = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if LUGAR.get().is_none() && unsafe { GetWindowPlacement(v, &mut antes) }.is_ok() {
        LUGAR.set(Some(antes));
    }
}

/// Esconde la ventana (para capturar la pantalla sin ella) recordando dónde estaba.
pub fn ocultar(v: HWND) {
    recordar_lugar(v);
    unsafe {
        let _ = ShowWindow(v, SW_HIDE);
    }
}

/// Sin marco y encima de todo, ocupando ese rectángulo en píxeles (la capa para recortar).
pub fn cubrir(v: HWND, x: i32, y: i32, ancho: i32, alto: i32) {
    recordar_lugar(v);
    unsafe {
        let estilo = GetWindowLongPtrW(v, GWL_STYLE) as u32;
        SetWindowLongPtrW(v, GWL_STYLE, ((estilo & !(WS_OVERLAPPEDWINDOW.0 | WS_MAXIMIZE.0)) | WS_POPUP.0) as isize);
        if discreto() {
            let _ = SetWindowPos(v, Some(HWND_BOTTOM), x, y, ancho, alto, SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE);
        } else {
            let _ = SetWindowPos(v, Some(HWND_TOPMOST), x, y, ancho, alto, SWP_FRAMECHANGED | SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(v);
        }
    }
}

/// En las pruebas las ventanas quedan detrás y no toman el foco.
fn discreto() -> bool {
    std::env::var_os("SUITE_DISCRETO").is_some()
}

/// Cambia el tamaño (en DIP) sin mover la esquina de arriba más de lo necesario para que quepa
/// en la pantalla. No hace nada si está maximizada.
pub fn tamano(v: HWND, ancho: f32, alto: f32) {
    unsafe {
        if IsZoomed(v).as_bool() || es_pantalla_completa(v) {
            return;
        }
        let ppp = GetDpiForWindow(v) as f32 / 96.0;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut r = RECT::default();
        if !GetMonitorInfoW(MonitorFromWindow(v, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() || GetWindowRect(v, &mut r).is_err() {
            return;
        }
        let area = m.rcWork;
        let w = ((ancho * ppp) as i32).min(area.right - area.left);
        let h = ((alto * ppp) as i32).min(area.bottom - area.top);
        let x = r.left.min(area.right - w).max(area.left);
        let y = r.top.min(area.bottom - h).max(area.top);
        let _ = SetWindowPos(v, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Deshace `ocultar` y `cubrir`.
pub fn descubrir(v: HWND) {
    let Some(mut antes) = LUGAR.take() else { return };
    unsafe {
        let estilo = GetWindowLongPtrW(v, GWL_STYLE) as u32;
        if estilo & WS_POPUP.0 != 0 {
            SetWindowLongPtrW(v, GWL_STYLE, ((estilo & !WS_POPUP.0) | WS_OVERLAPPEDWINDOW.0) as isize);
            let _ = SetWindowPos(v, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED);
        }
        if antes.showCmd == SW_HIDE.0 as u32 {
            antes.showCmd = SW_SHOWNORMAL.0 as u32;
        }
        if discreto() {
            antes.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            let _ = SetWindowPlacement(v, &antes);
            let _ = SetWindowPos(v, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        } else {
            let _ = SetWindowPlacement(v, &antes);
            let _ = SetForegroundWindow(v);
        }
    }
}

/// Deja la ventana por encima de las demás, o la devuelve a su sitio.
pub fn primer_plano(v: HWND, si: bool) {
    unsafe {
        let _ = SetWindowPos(v, Some(if si { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Marco y Mica en oscuro.
pub fn modo_oscuro(v: HWND, si: bool) {
    unsafe {
        let si = BOOL::from(si);
        let _ = DwmSetWindowAttribute(v, DWMWA_USE_IMMERSIVE_DARK_MODE, &si as *const _ as _, size_of_val(&si) as u32);
    }
}

/// ¿Windows tiene puesto el tema oscuro para las aplicaciones?
pub fn sistema_usa_oscuro() -> bool {
    // Para las pruebas: ver el tema oscuro sin cambiar el de Windows.
    if std::env::var_os("SUITE_OSCURO").is_some() {
        return true;
    }
    let (mut claro, mut largo) = (1u32, 4u32);
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut claro).cast()),
            Some(&mut largo),
        )
    };
    r.is_ok() && claro == 0
}

/// Mensaje que manda el icono junto al reloj.
const BANDEJA: u32 = WM_APP + 1;

/// Distingue los `WM_COPYDATA` propios.
const MARCA_DE_ENVIO: usize = 0x5352_4442;

thread_local! {
    /// Primera mitad de un carácter que llega en dos mensajes.
    static MITAD: Cell<u32> = const { Cell::new(0) };
}

/// Cierra la ventana sin volver a preguntar a la app.
pub fn destruir(v: HWND) {
    unsafe {
        let _ = DestroyWindow(v);
    }
}

/// Pone una marca para que otras instancias encuentren esta ventana.
pub fn marcar(v: HWND, nombre: &str) {
    unsafe {
        let _ = SetPropW(v, &HSTRING::from(nombre), Some(HANDLE(std::ptr::without_provenance_mut(1))));
    }
}

/// Manda un texto a la ventana de la suite que tenga la marca; `false` si no hay ninguna.
pub fn enviar(nombre: &str, texto: &str) -> bool {
    let (nombre, datos) = (HSTRING::from(nombre), texto.encode_utf16().collect::<Vec<u16>>());
    unsafe {
        let mut h = FindWindowExW(None, None, w!("SuiteKit"), None).ok();
        while let Some(v) = h {
            if !GetPropW(v, &nombre).is_invalid() {
                let mut pid = 0;
                GetWindowThreadProcessId(v, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let d = COPYDATASTRUCT { dwData: MARCA_DE_ENVIO, cbData: (datos.len() * 2) as u32, lpData: datos.as_ptr() as *mut _ };
                let mut r = 0;
                let enviado = SendMessageTimeoutW(v, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut r));
                return enviado.0 != 0 && r == 1;
            }
            h = FindWindowExW(None, Some(v), w!("SuiteKit"), None).ok();
        }
    }
    false
}

thread_local! {
    static EN_BANDEJA: Cell<Option<NOTIFYICONDATAW>> = const { Cell::new(None) };
    static OCULTAR_MINIMIZADA: Cell<bool> = const { Cell::new(false) };
    /// Mensaje con el que el Explorador avisa que rehizo la barra de tareas.
    static BARRA_NUEVA: Cell<u32> = const { Cell::new(0) };
}

/// Pone un icono junto al reloj: con un clic vuelve la ventana. Se quita al cerrarla.
pub fn bandeja(v: HWND, icono: HICON, texto: &str) {
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: v,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: BANDEJA,
        hIcon: icono,
        ..Default::default()
    };
    for (destino, c) in d.szTip.iter_mut().zip(texto.encode_utf16().take(127)) {
        *destino = c;
    }
    unsafe {
        BARRA_NUEVA.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
    }
    EN_BANDEJA.set(Some(d));
}

/// Al minimizar, la ventana se va de la barra de tareas y queda solo el icono.
pub fn ocultar_al_minimizar(si: bool) {
    OCULTAR_MINIMIZADA.set(si);
}

fn mostrar(v: HWND) {
    unsafe {
        let _ = ShowWindow(v, SW_SHOW);
        if IsIconic(v).as_bool() {
            let _ = ShowWindow(v, SW_RESTORE);
        }
        let _ = SetForegroundWindow(v);
    }
}

/// Menú del botón derecho sobre el icono.
fn menu_de_bandeja(v: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Abrir"));
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("Cerrar"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(v);
        let elegido = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, None, v, None);
        let _ = DestroyMenu(menu);
        match elegido.0 {
            1 => mostrar(v),
            2 => {
                let _ = PostMessageW(Some(v), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}

/// El icono puesto en los recursos del ejecutable (número 1).
pub fn icono_propio() -> Option<HICON> {
    unsafe { LoadIconW(Some(GetModuleHandleW(None).ok()?.into()), PCWSTR(std::ptr::without_provenance(1))).ok() }
}

pub fn ctrl_pulsado() -> bool {
    unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 }
}

pub fn mayus_pulsado() -> bool {
    unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 }
}

/// Manda un `Evento::Aviso` a la ventana; se puede llamar desde cualquier hilo.
pub fn avisar(ventana: isize, n: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(ventana as *mut _)), WM_APP, WPARAM(n as usize), LPARAM(0));
    }
}

fn punto(l: LPARAM, escala: f32) -> (f32, f32) {
    (((l.0 & 0xffff) as i16) as f32 / escala, (((l.0 >> 16) & 0xffff) as i16) as f32 / escala)
}

extern "system" fn procedimiento(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let mut dwm = LRESULT(0);
        if DwmDefWindowProc(v, m, w, l, &mut dwm).as_bool() {
            return dwm;
        }
        let puntero = GetWindowLongPtrW(v, GWLP_USERDATA) as *const Estado;
        if m == WM_NCCALCSIZE && w.0 != 0 {
            // Se conservan los bordes para cambiar el tamaño y se quita solo la barra de título.
            if es_pantalla_completa(v) {
                return LRESULT(0);
            }
            let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
            let arriba = p.rgrc[0].top;
            let r = DefWindowProcW(v, m, w, l);
            p.rgrc[0].top = arriba;
            if IsZoomed(v).as_bool() {
                let ppp = GetDpiForWindow(v);
                p.rgrc[0].top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, ppp) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, ppp);
            }
            return r;
        }
        if puntero.is_null() {
            return DefWindowProcW(v, m, w, l);
        }
        // Una referencia propia: una acción diferida puede cerrar la ventana a mitad de camino.
        Rc::increment_strong_count(puntero);
        let estado = Rc::from_raw(puntero);
        let escala = GetDpiForWindow(v) as f32 / 96.0;
        let tecla = |vk: VIRTUAL_KEY| GetKeyState(vk.0 as i32) < 0;
        match m {
            WM_NCHITTEST => {
                let r = DefWindowProcW(v, m, w, l);
                if r.0 as u32 != HTCLIENT {
                    return r;
                }
                let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: ((l.0 >> 16) & 0xffff) as i16 as i32 };
                let _ = ScreenToClient(v, &mut p);
                let (x, y) = (p.x as f32 / escala, p.y as f32 / escala);
                if es_pantalla_completa(v) {
                    return r;
                }
                if !IsZoomed(v).as_bool() && y < 6.0 {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(v, &mut rc);
                    let ancho = rc.right as f32 / escala;
                    return LRESULT(if x < 8.0 { HTTOPLEFT } else if x > ancho - 8.0 { HTTOPRIGHT } else { HTTOP } as isize);
                }
                if y < estado.alto_titulo && estado.app.try_borrow().is_ok_and(|a| a.es_arrastre(x, y)) {
                    return LRESULT(HTCAPTION as isize);
                }
                r
            }
            WM_PAINT => {
                pintar(v, &estado);
                let _ = ValidateRect(Some(v), None);
                LRESULT(0)
            }
            WM_SIZE => {
                if w.0 != SIZE_MINIMIZED as usize {
                    pintar(v, &estado);
                } else if OCULTAR_MINIMIZADA.get() && EN_BANDEJA.get().is_some() {
                    let _ = ShowWindow(v, SW_HIDE);
                }
                LRESULT(0)
            }
            BANDEJA => {
                // Sin versión nueva de la bandeja, `l` es el mensaje del ratón.
                match l.0 as u32 {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => mostrar(v),
                    WM_RBUTTONUP => menu_de_bandeja(v),
                    _ => {}
                }
                LRESULT(0)
            }
            _ if m != 0 && m == BARRA_NUEVA.get() => {
                if let Some(d) = EN_BANDEJA.get() {
                    let _ = Shell_NotifyIconW(NIM_ADD, &d);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_GETMINMAXINFO => {
                let info = &mut *(l.0 as *mut MINMAXINFO);
                let (w, h) = MINIMO.get();
                info.ptMinTrackSize = POINT { x: (w * escala) as i32, y: (h * escala) as i32 };
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(v, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                LRESULT(0)
            }
            WM_TIMER => {
                if !IsIconic(v).as_bool() {
                    despachar(v, &estado, Evento::Temporizador);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if !estado.siguiendo.get() {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: v, dwHoverTime: 0 };
                    estado.siguiendo.set(TrackMouseEvent(&mut t).is_ok());
                }
                let (x, y) = punto(l, escala);
                despachar(v, &estado, Evento::Mover { x, y });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                estado.siguiendo.set(false);
                despachar(v, &estado, Evento::Salio);
                LRESULT(0)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(v);
                let (x, y) = punto(l, escala);
                despachar(v, &estado, if m == WM_LBUTTONDOWN { Evento::Pulsar { x, y } } else { Evento::DobleClic { x, y } });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let (x, y) = punto(l, escala);
                despachar(v, &estado, Evento::Soltar { x, y });
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                SetCapture(v);
                let (x, y) = punto(l, escala);
                despachar(v, &estado, Evento::PulsarDerecho { x, y });
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                // Si el izquierdo sigue apretado, el arrastre sigue siendo suyo.
                if GetKeyState(VK_LBUTTON.0 as i32) >= 0 {
                    let _ = ReleaseCapture();
                }
                let (x, y) = punto(l, escala);
                despachar(v, &estado, Evento::Derecho { x, y });
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: ((l.0 >> 16) & 0xffff) as i16 as i32 };
                let _ = ScreenToClient(v, &mut p);
                let pasos = (w.0 >> 16) as i16 as f32 / 120.0;
                despachar(v, &estado, Evento::Rueda { x: p.x as f32 / escala, y: p.y as f32 / escala, pasos });
                LRESULT(0)
            }
            WM_KEYDOWN => {
                // AltGr (la Alt derecha) llega como Ctrl+Alt: no es un atajo, escribe un carácter.
                despachar(v, &estado, Evento::Tecla { vk: w.0 as u16, ctrl: tecla(VK_CONTROL) && !tecla(VK_RMENU), mayus: tecla(VK_SHIFT) });
                LRESULT(0)
            }
            WM_SYSKEYDOWN if w.0 != VK_F4.0 as usize && w.0 != VK_SPACE.0 as usize && w.0 != VK_MENU.0 as usize && w.0 != VK_F10.0 as usize => {
                despachar(v, &estado, Evento::TeclaAlt(w.0 as u16));
                LRESULT(0)
            }
            // F10 llega como tecla de sistema; con Mayús es el menú contextual.
            WM_SYSKEYDOWN if w.0 == VK_F10.0 as usize && mayus_pulsado() => {
                despachar(v, &estado, Evento::Tecla { vk: VK_F10.0, ctrl: ctrl_pulsado(), mayus: true });
                LRESULT(0)
            }
            // Sin esto Windows pita al no encontrar un menú con esa letra.
            WM_SYSCHAR if w.0 != b' ' as usize => LRESULT(0),
            WM_MBUTTONUP => {
                let (x, y) = punto(l, escala);
                despachar(v, &estado, Evento::Central { x, y });
                LRESULT(0)
            }
            WM_CHAR => {
                // Fuera del plano básico (emojis) llegan las dos mitades en dos mensajes.
                let unidad = w.0 as u32;
                let letra = match unidad {
                    0xD800..=0xDBFF => {
                        MITAD.set(unidad);
                        None
                    }
                    0xDC00..=0xDFFF => {
                        let alta = MITAD.replace(0);
                        (alta != 0).then(|| 0x10000 + ((alta - 0xD800) << 10) + (unidad - 0xDC00)).and_then(char::from_u32)
                    }
                    _ => char::from_u32(unidad),
                };
                if let Some(c) = letra.filter(|c| !c.is_control()) {
                    despachar(v, &estado, Evento::Caracter(c));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let pedido = estado.app.try_borrow_mut().ok().and_then(|mut a| a.al_cerrar());
                match pedido {
                    None => DefWindowProcW(v, m, w, l),
                    Some(r) => {
                        let _ = InvalidateRect(Some(v), None, false);
                        accion(v, &estado, r);
                        LRESULT(0)
                    }
                }
            }
            // Al apagar o cerrar sesión no hay tiempo de preguntar: la app guarda lo suyo.
            WM_ENDSESSION if w.0 != 0 => {
                if let Ok(mut a) = estado.app.try_borrow_mut() {
                    let _ = a.al_cerrar();
                }
                LRESULT(0)
            }
            WM_COPYDATA => {
                let d = &*(l.0 as *const COPYDATASTRUCT);
                if d.dwData != MARCA_DE_ENVIO || d.lpData.is_null() {
                    return LRESULT(0);
                }
                let texto = String::from_utf16_lossy(std::slice::from_raw_parts(d.lpData as *const u16, d.cbData as usize / 2));
                let respuesta = estado.app.try_borrow_mut().map(|mut a| a.recibir(texto));
                if let Ok(r) = respuesta {
                    let _ = InvalidateRect(Some(v), None, false);
                    mostrar(v);
                    accion(v, &estado, r);
                }
                LRESULT(1)
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = ScreenToClient(v, &mut p);
                let forma = estado.app.try_borrow().map_or(Cursor::Flecha, |a| a.cursor(p.x as f32 / escala, p.y as f32 / escala));
                let forma = match forma {
                    Cursor::Flecha => IDC_ARROW,
                    Cursor::Texto => IDC_IBEAM,
                    Cursor::Ancho => IDC_SIZEWE,
                    Cursor::Cruz => IDC_CROSS,
                };
                SetCursor(LoadCursorW(None, forma).ok());
                LRESULT(1)
            }
            WM_ACTIVATE => {
                let activa = (w.0 & 0xffff) != 0;
                estado.activa.set(activa);
                despachar(v, &estado, Evento::Activada(activa));
                if !activa {
                    despachar(v, &estado, Evento::Desactivada);
                }
                DefWindowProcW(v, m, w, l)
            }
            WM_APP => {
                despachar(v, &estado, Evento::Aviso(w.0 as u32));
                LRESULT(0)
            }
            WM_XBUTTONUP => {
                // Los botones "atrás" y "adelante" del ratón, como sus teclas.
                let vk = if (w.0 >> 16) & 0xffff == 1 { VK_BROWSER_BACK } else { VK_BROWSER_FORWARD };
                despachar(v, &estado, Evento::Tecla { vk: vk.0, ctrl: false, mayus: false });
                LRESULT(1)
            }
            WM_DROPFILES => {
                let soltado = HDROP(w.0 as *mut _);
                let rutas: Vec<PathBuf> = (0..DragQueryFileW(soltado, u32::MAX, None))
                    .map(|i| {
                        let mut texto = vec![0u16; DragQueryFileW(soltado, i, None) as usize + 1];
                        let n = DragQueryFileW(soltado, i, Some(&mut texto)) as usize;
                        PathBuf::from(String::from_utf16_lossy(&texto[..n]))
                    })
                    .collect();
                DragFinish(soltado);
                let respuesta = estado.app.try_borrow_mut().map(|mut a| a.soltar_archivos(rutas));
                if let Ok(respuesta) = respuesta {
                    ajustar_temporizador(v, &estado);
                    let _ = InvalidateRect(Some(v), None, false);
                    if let Some(f) = respuesta.despues {
                        f(v);
                        despachar(v, &estado, Evento::Refrescar);
                    }
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                if let Some(d) = EN_BANDEJA.take() {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &d);
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(v, GWLP_USERDATA, 0);
                drop(Rc::from_raw(puntero));
                DefWindowProcW(v, m, w, l)
            }
            _ => DefWindowProcW(v, m, w, l),
        }
    }
}
