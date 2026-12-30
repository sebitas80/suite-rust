//! Ventana con Mica y barra de título propia; los botones minimizar/maximizar/cerrar los dibuja Windows.
use crate::lienzo::Lienzo;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient, UpdateWindow, ValidateRect};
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
}

/// Forma del puntero sobre la ventana.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Flecha,
    Texto,
    /// Flecha doble, para ensanchar.
    Ancho,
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
}

pub struct Opciones<'a> {
    pub titulo: &'a str,
    pub ancho: f32,
    pub alto: f32,
    pub alto_titulo: f32,
    pub maximizada: bool,
    pub gpu: bool,
    pub icono: Option<HICON>,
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

        let estado = Rc::new(Estado {
            app: RefCell::new(crear(ventana)),
            lienzo: RefCell::new(None),
            activa: Cell::new(true),
            siguiendo: Cell::new(false),
            intervalo: Cell::new(0),
            alto_titulo: op.alto_titulo,
            gpu: op.gpu,
            mica: hay_mica,
        });
        SetWindowLongPtrW(ventana, GWLP_USERDATA, Rc::into_raw(estado.clone()) as isize);
        ajustar_temporizador(ventana, &estado);
        SetWindowPos(ventana, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)?;
        let _ = ShowWindow(ventana, if op.maximizada { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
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
    if let Some(f) = r.despues {
        f(v);
        despachar(v, estado, Evento::Refrescar);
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
        *lienzo = Lienzo::nuevo(v, ancho, alto, ppp, estado.gpu).ok();
    }
    let Some(l) = lienzo.as_ref() else { return };
    l.empezar();
    app.pintar(l, &ventana);
    if l.terminar().is_err() {
        *lienzo = None;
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
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_GETMINMAXINFO => {
                let info = &mut *(l.0 as *mut MINMAXINFO);
                info.ptMinTrackSize = POINT { x: (560.0 * escala) as i32, y: (380.0 * escala) as i32 };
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
            WM_RBUTTONUP => {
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
                despachar(v, &estado, Evento::Tecla { vk: w.0 as u16, ctrl: tecla(VK_CONTROL), mayus: tecla(VK_SHIFT) });
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control()) {
                    despachar(v, &estado, Evento::Caracter(c));
                }
                LRESULT(0)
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
            WM_DESTROY => {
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
