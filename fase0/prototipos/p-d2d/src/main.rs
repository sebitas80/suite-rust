//! Dibujo propio: Direct2D + DirectWrite sobre DirectComposition, con Mica detrás.
//! PROTO_WARP=1 usa el renderizador por software (sin cargar el controlador de la GPU).
#![windows_subsystem = "windows"]

use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
use windows_numerics::Vector2;

const FILA: f32 = 32.0;
const NAV: f32 = 48.0;

struct App {
    cadena: IDXGISwapChain1,
    dc: ID2D1DeviceContext,
    _dcomp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
    texto: IDWriteTextFormat,
    iconos: IDWriteTextFormat,
    tinta: ID2D1SolidColorBrush,
    datos: datos::Datos,
    foto: datos::Foto,
    desplazamiento: f32,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

unsafe fn destino(cadena: &IDXGISwapChain1, dc: &ID2D1DeviceContext, ppp: f32) -> Result<()> {
    unsafe {
        let superficie: IDXGISurface = cadena.GetBuffer(0)?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: ppp,
            dpiY: ppp,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let mapa = dc.CreateBitmapFromDxgiSurface(&superficie, Some(&props))?;
        dc.SetTarget(&mapa);
        dc.SetDpi(ppp, ppp);
        Ok(())
    }
}

unsafe fn crear(ventana: HWND) -> Result<App> {
    unsafe {
        let tipo = if std::env::var_os("PROTO_WARP").is_some() { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE };
        let mut d3d = None;
        D3D11CreateDevice(None, tipo, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
        let dxgi: IDXGIDevice = d3d.unwrap().cast()?;
        let fabrica: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
        let mut r = RECT::default();
        GetClientRect(ventana, &mut r)?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: r.right.max(1) as u32,
            Height: r.bottom.max(1) as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let cadena = fabrica.CreateSwapChainForComposition(&dxgi, &desc, None)?;
        let d2d: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dc = d2d.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        destino(&cadena, &dc, GetDpiForWindow(ventana) as f32)?;
        dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

        let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let objetivo = comp.CreateTargetForHwnd(ventana, true)?;
        let visual = comp.CreateVisual()?;
        visual.SetContent(&cadena)?;
        objetivo.SetRoot(&visual)?;
        comp.Commit()?;

        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let formato = |familia: PCWSTR, tam: f32| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(familia, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, w!("es-es"))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(f)
        };
        let tinta = dc.CreateSolidColorBrush(&color(0.0, 0.0, 0.0, 1.0), None)?;
        let mut datos = datos::Datos::nuevo();
        let foto = datos.leer();
        Ok(App {
            texto: formato(w!("Segoe UI Variable Text"), 14.0)?,
            iconos: formato(w!("Segoe Fluent Icons"), 16.0)?,
            cadena,
            dc,
            _dcomp: (comp, objetivo, visual),
            tinta,
            datos,
            foto,
            desplazamiento: 0.0,
        })
    }
}

impl App {
    unsafe fn escribir(&self, s: &str, f: &IDWriteTextFormat, x: f32, y: f32, ancho: f32) {
        let w: Vec<u16> = s.encode_utf16().collect();
        let caja = D2D_RECT_F { left: x, top: y, right: x + ancho, bottom: y + FILA };
        unsafe { self.dc.DrawText(&w, f, &caja, &self.tinta, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL) }
    }

    unsafe fn pintar(&mut self) -> Result<()> {
        unsafe {
            self.dc.BeginDraw();
            self.dc.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));
            let t = self.dc.GetSize();
            // Panel de contenido, como la capa clara sobre Mica
            self.tinta.SetColor(&color(1.0, 1.0, 1.0, 0.7));
            let panel = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: NAV, top: 4.0, right: t.width + 8.0, bottom: t.height + 8.0 }, radiusX: 8.0, radiusY: 8.0 };
            self.dc.FillRoundedRectangle(&panel, &self.tinta);

            self.tinta.SetColor(&color(0.1, 0.1, 0.1, 1.0));
            for (i, icono) in ["\u{E700}", "\u{E71D}", "\u{E9D9}"].iter().enumerate() {
                self.escribir(icono, &self.iconos, 16.0, 8.0 + i as f32 * 40.0, 24.0);
            }
            let x = [NAV + 16.0, t.width - 310.0, t.width - 220.0, t.width - 120.0];
            let cabecera = ["Nombre".to_string(), "PID".to_string(), format!("CPU {:.0}%", self.foto.cpu), format!("Memoria {:.0}%", self.foto.memoria)];
            for (c, s) in cabecera.iter().enumerate() {
                self.escribir(s, &self.texto, x[c], 12.0, if c == 0 { x[1] - x[0] - 8.0 } else { 110.0 });
            }
            self.tinta.SetColor(&color(0.0, 0.0, 0.0, 0.12));
            self.dc.DrawLine(Vector2 { X: NAV, Y: 48.0 }, Vector2 { X: t.width, Y: 48.0 }, &self.tinta, 1.0, None);

            let zona = D2D_RECT_F { left: NAV, top: 49.0, right: t.width, bottom: t.height };
            self.dc.PushAxisAlignedClip(&zona, D2D1_ANTIALIAS_MODE_ALIASED);
            self.tinta.SetColor(&color(0.1, 0.1, 0.1, 1.0));
            let tope = (self.foto.filas.len() as f32 * FILA - (t.height - 49.0)).max(0.0);
            self.desplazamiento = self.desplazamiento.clamp(0.0, tope);
            // Solo se dibujan las filas visibles
            let primera = (self.desplazamiento / FILA) as usize;
            let cuantas = (t.height / FILA) as usize + 2;
            for (i, f) in self.foto.filas.iter().enumerate().skip(primera).take(cuantas) {
                let y = 49.0 + i as f32 * FILA - self.desplazamiento;
                self.escribir(&f.nombre, &self.texto, x[0], y, x[1] - x[0] - 8.0);
                self.escribir(&f.pid.to_string(), &self.texto, x[1], y, 80.0);
                self.escribir(&format!("{:.1} %", f.cpu), &self.texto, x[2], y, 90.0);
                self.escribir(&format!("{:.1} MB", f.mb), &self.texto, x[3], y, 110.0);
            }
            self.dc.PopAxisAlignedClip();
            self.dc.EndDraw(None, None)?;
            self.cadena.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}

extern "system" fn procedimiento(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let repintar = |cambio: &dyn Fn(&mut App)| {
        APP.with(|a| {
            // try_borrow: Windows puede reentrar mientras ya estamos dentro
            if let Ok(mut a) = a.try_borrow_mut()
                && let Some(app) = a.as_mut()
            {
                cambio(app);
                let _ = unsafe { app.pintar() };
            }
        })
    };
    unsafe {
        match m {
            WM_PAINT => {
                repintar(&|_| {});
                let _ = ValidateRect(Some(v), None);
            }
            WM_TIMER => repintar(&|a| a.foto = a.datos.leer()),
            WM_MOUSEWHEEL => {
                let pasos = (w.0 >> 16) as i16 as f32 / 120.0;
                repintar(&|a| a.desplazamiento -= pasos * FILA * 3.0);
            }
            WM_SIZE => {
                let (ancho, alto) = ((l.0 & 0xffff) as u32, ((l.0 >> 16) & 0xffff) as u32);
                if ancho > 0 && alto > 0 {
                    let ppp = GetDpiForWindow(v) as f32;
                    repintar(&|a| {
                        a.dc.SetTarget(None);
                        if a.cadena.ResizeBuffers(0, ancho, alto, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).is_ok() {
                            let _ = destino(&a.cadena, &a.dc, ppp);
                        }
                    });
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(v, m, w, l),
        }
    }
    LRESULT(0)
}

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let modulo = GetModuleHandleW(None)?;
        let clase = w!("ProtoD2D");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedimiento),
            hInstance: modulo.into(),
            lpszClassName: clase,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        let ventana = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            clase,
            w!("Administrador de tareas (prototipo Direct2D)"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1500,
            960,
            None,
            None,
            Some(modulo.into()),
            None,
        )?;
        let mica = DWMSBT_MAINWINDOW;
        DwmSetWindowAttribute(ventana, DWMWA_SYSTEMBACKDROP_TYPE, &mica as *const _ as _, size_of_val(&mica) as u32)?;
        DwmExtendFrameIntoClientArea(ventana, &windows::Win32::UI::Controls::MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 })?;
        APP.with(|a| crear(ventana).map(|app| *a.borrow_mut() = Some(app)))?;
        let _ = ShowWindow(ventana, SW_SHOW);
        SetTimer(Some(ventana), 1, 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}
