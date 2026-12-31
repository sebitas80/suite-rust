//! Dibujo: Direct2D + DirectWrite sobre DirectComposition. Las medidas son en DIP.
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::*;
use windows_numerics::Vector2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(v: u32) -> Color {
        Color::alfa(v, 1.0)
    }
    pub const fn alfa(v: u32, a: f32) -> Color {
        Color { r: ((v >> 16) & 255) as f32 / 255.0, g: ((v >> 8) & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a }
    }
    fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn derecha(&self) -> f32 {
        self.x + self.w
    }
    pub fn abajo(&self) -> f32 {
        self.y + self.h
    }
    pub fn encoger(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alineacion {
    Izq,
    Centro,
    Der,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estilo {
    pub tam: f32,
    pub peso: i32,
    pub alin: Alineacion,
    /// Texto de tabla: ClearType con métricas de GDI, como las listas de Windows.
    pub tabla: bool,
    pub clasica: bool,
    /// Con `tabla`: letras en píxeles enteros, como las listas antiguas (Detalles y Servicios).
    pub entera: bool,
    /// La variante "Text" aunque la letra sea chica (menús).
    pub estrecha: bool,
    /// Varias líneas, empezando arriba del rectángulo.
    pub envolver: bool,
}

impl Estilo {
    pub const fn new(tam: f32) -> Estilo {
        Estilo { tam, peso: 400, alin: Alineacion::Izq, tabla: false, clasica: false, entera: false, estrecha: false, envolver: false }
    }
    pub const fn negrita(mut self) -> Estilo {
        self.peso = 600;
        self
    }
    pub const fn centro(mut self) -> Estilo {
        self.alin = Alineacion::Centro;
        self
    }
    pub const fn der(mut self) -> Estilo {
        self.alin = Alineacion::Der;
        self
    }
    pub const fn tabla(mut self) -> Estilo {
        self.tabla = true;
        self
    }
    pub const fn envuelto(mut self) -> Estilo {
        self.envolver = true;
        self
    }
    pub const fn estrecha(mut self) -> Estilo {
        self.estrecha = true;
        self
    }
    pub const fn lista(mut self) -> Estilo {
        self.tabla = true;
        self.entera = true;
        self
    }
    /// Segoe UI clásica con suavizado normal (cabeceras de tabla).
    pub const fn clasica(mut self) -> Estilo {
        self.clasica = true;
        self
    }
}

/// Mapa de bits ya cargado en el dispositivo.
#[derive(Clone)]
pub struct Imagen(ID2D1Bitmap1);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Familia {
    Variable,
    VariableTexto,
    Clasica,
    Iconos,
}

fn familia_de(e: Estilo) -> Familia {
    if e.tabla || e.clasica {
        Familia::Clasica
    } else if e.estrecha {
        Familia::VariableTexto
    } else {
        Familia::Variable
    }
}

type ClaveFormato = (u32, i32, Alineacion, Familia, bool);

static GENERACION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub struct Lienzo {
    cadena: IDXGISwapChain1,
    dc: ID2D1DeviceContext,
    _dcomp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
    dw: IDWriteFactory,
    pincel: ID2D1SolidColorBrush,
    formatos: RefCell<HashMap<ClaveFormato, IDWriteTextFormat>>,
    pixeles: (u32, u32),
    ppp: f32,
    fabrica: ID2D1Factory1,
    guiones: ID2D1StrokeStyle,
    redondeado: ID2D1StrokeStyle,
    d3d: ID3D11Device,
    generacion: u64,
}

impl Lienzo {
    /// `gpu = false` usa el renderizador por software: no carga el controlador de vídeo y ocupa mucha menos memoria.
    pub fn nuevo(ventana: HWND, ancho: u32, alto: u32, ppp: f32, gpu: bool, compartido: Option<&ID3D11Device>) -> Result<Lienzo> {
        unsafe {
            let d3d = match compartido {
                Some(d) => d.clone(),
                None => {
                    let tipo = if gpu { D3D_DRIVER_TYPE_HARDWARE } else { D3D_DRIVER_TYPE_WARP };
                    let mut d3d = None;
                    // Sin hilos internos: la interfaz se redibuja poco y no los necesita.
                    let banderas = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
                    D3D11CreateDevice(None, tipo, HMODULE::default(), banderas, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
                    d3d.ok_or_else(Error::empty)?
                }
            };
            let dxgi: IDXGIDevice = d3d.cast()?;
            let fabrica: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: ancho.max(1),
                Height: alto.max(1),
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
            let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let objetivo = comp.CreateTargetForHwnd(ventana, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&cadena)?;
            objetivo.SetRoot(&visual)?;
            comp.Commit()?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let pincel = dc.CreateSolidColorBrush(&Color::rgb(0).d2d(), None)?;
            let trazo = D2D1_STROKE_STYLE_PROPERTIES1 { dashStyle: D2D1_DASH_STYLE_CUSTOM, ..Default::default() };
            let guiones = d2d.CreateStrokeStyle(&trazo, Some(&[3.0, 1.0]))?.into();
            let puntas = D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() };
            let redondeado = d2d.CreateStrokeStyle(&puntas, None)?.into();
            let lienzo = Lienzo {
                fabrica: d2d,
                guiones,
                redondeado,
                d3d,
                generacion: GENERACION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                cadena,
                dc,
                _dcomp: (comp, objetivo, visual),
                dw,
                pincel,
                formatos: RefCell::default(),
                pixeles: (ancho.max(1), alto.max(1)),
                ppp,
            };
            lienzo.enlazar()?;
            Ok(lienzo)
        }
    }

    unsafe fn enlazar(&self) -> Result<()> {
        unsafe {
            let superficie: IDXGISurface = self.cadena.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: self.ppp,
                dpiY: self.ppp,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let mapa = self.dc.CreateBitmapFromDxgiSurface(&superficie, Some(&props))?;
            self.dc.SetTarget(&mapa);
            self.dc.SetDpi(self.ppp, self.ppp);
            Ok(())
        }
    }

    pub fn redimensionar(&mut self, ancho: u32, alto: u32, ppp: f32) -> Result<()> {
        if (ancho, alto) == self.pixeles && ppp == self.ppp {
            return Ok(());
        }
        unsafe {
            self.dc.SetTarget(None);
            self.cadena.ResizeBuffers(0, ancho.max(1), alto.max(1), DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            self.pixeles = (ancho.max(1), alto.max(1));
            self.ppp = ppp;
            self.enlazar()
        }
    }

    /// Cambia si el lienzo se vuelve a crear: las imágenes anteriores ya no sirven.
    pub fn generacion(&self) -> u64 {
        self.generacion
    }

    pub fn empezar(&self) {
        unsafe {
            self.dc.BeginDraw();
            self.dc.Clear(Some(&Color::alfa(0, 0.0).d2d()));
        }
    }

    pub fn terminar(&self) -> Result<()> {
        unsafe {
            self.dc.EndDraw(None, None)?;
            self.cadena.Present(1, DXGI_PRESENT(0)).ok()
        }
    }

    fn pincel(&self, c: Color) -> &ID2D1SolidColorBrush {
        let c = if crate::tema::oscuro() { crate::tema::de_noche(c) } else { c };
        unsafe { self.pincel.SetColor(&c.d2d()) };
        &self.pincel
    }

    pub fn rellenar(&self, r: Rect, c: Color) {
        unsafe { self.dc.FillRectangle(&r.d2d(), self.pincel(c)) }
    }

    pub fn redondo(&self, r: Rect, radio: f32, c: Color) {
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radio, radiusY: radio };
        unsafe { self.dc.FillRoundedRectangle(&rr, self.pincel(c)) }
    }

    /// Contorno de 1 DIP por dentro del rectángulo.
    pub fn contorno(&self, r: Rect, radio: f32, c: Color) {
        let rr = D2D1_ROUNDED_RECT { rect: r.encoger(0.5).d2d(), radiusX: radio, radiusY: radio };
        unsafe { self.dc.DrawRoundedRectangle(&rr, self.pincel(c), 1.0, None) }
    }

    pub fn linea(&self, x1: f32, y1: f32, x2: f32, y2: f32, c: Color, grosor: f32) {
        unsafe { self.dc.DrawLine(Vector2 { X: x1, Y: y1 }, Vector2 { X: x2, Y: y2 }, self.pincel(c), grosor, None) }
    }

    pub fn circulo(&self, x: f32, y: f32, radio: f32, c: Color, grosor: Option<f32>) {
        let e = D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: radio, radiusY: radio };
        unsafe {
            match grosor {
                Some(g) => self.dc.DrawEllipse(&e, self.pincel(c), g, None),
                None => self.dc.FillEllipse(&e, self.pincel(c)),
            }
        }
    }

    /// Curva de actividad: `valores` van de 0 a 1 con el más nuevo al final, pegado a la derecha;
    /// `total` puntos ocupan todo el ancho.
    pub fn curva(&self, r: Rect, valores: impl ExactSizeIterator<Item = f32>, total: usize, linea: Color, relleno: Option<Color>, punteada: bool) {
        let n = valores.len();
        if n < 2 || total < 2 {
            return;
        }
        let paso = r.w / (total - 1) as f32;
        let puntos: Vec<Vector2> = valores
            .enumerate()
            .map(|(i, v)| Vector2 { X: r.derecha() - (n - 1 - i) as f32 * paso, Y: r.abajo() - v.clamp(0.0, 1.0) * r.h })
            .collect();
        let camino = |cerrado: bool| -> Result<ID2D1PathGeometry1> {
            unsafe {
                let g = self.fabrica.CreatePathGeometry()?;
                let s = g.Open()?;
                if cerrado {
                    s.BeginFigure(Vector2 { X: puntos[0].X, Y: r.abajo() }, D2D1_FIGURE_BEGIN_FILLED);
                    s.AddLines(&puntos);
                    s.AddLine(Vector2 { X: r.derecha(), Y: r.abajo() });
                    s.EndFigure(D2D1_FIGURE_END_CLOSED);
                } else {
                    s.BeginFigure(puntos[0], D2D1_FIGURE_BEGIN_HOLLOW);
                    s.AddLines(&puntos[1..]);
                    s.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                s.Close()?;
                Ok(g)
            }
        };
        self.recortar(r);
        unsafe {
            if let Some(c) = relleno
                && let Ok(g) = camino(true)
            {
                self.dc.FillGeometry(&g, self.pincel(c), None);
            }
            if let Ok(g) = camino(false) {
                let estilo = punteada.then_some(&self.guiones);
                self.dc.DrawGeometry(&g, self.pincel(linea), 1.0, estilo);
            }
        }
        self.fin_recorte();
    }

    pub fn recortar(&self, r: Rect) {
        unsafe { self.dc.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_ALIASED) }
    }

    pub fn fin_recorte(&self) {
        unsafe { self.dc.PopAxisAlignedClip() }
    }

    /// Borra un rectángulo hasta dejarlo transparente.
    pub fn vaciar(&self, r: Rect) {
        self.recortar(r);
        unsafe { self.dc.Clear(Some(&Color::alfa(0, 0.0).d2d())) };
        self.fin_recorte();
    }

    fn formato(&self, tam: f32, peso: i32, alin: Alineacion, familia: Familia) -> Result<IDWriteTextFormat> {
        self.formato_de(tam, peso, alin, familia, false)
    }

    fn formato_de(&self, tam: f32, peso: i32, alin: Alineacion, familia: Familia, envolver: bool) -> Result<IDWriteTextFormat> {
        let clave = (tam.to_bits(), peso, alin, familia, envolver);
        if let Some(f) = self.formatos.borrow().get(&clave) {
            return Ok(f.clone());
        }
        let iconos = familia == Familia::Iconos;
        let nombre = match familia {
            Familia::Iconos => w!("Segoe Fluent Icons"),
            Familia::Clasica => w!("Segoe UI"),
            Familia::VariableTexto => w!("Segoe UI Variable Text"),
            // La variante óptica que usa Windows 11 para cada tamaño.
            Familia::Variable if tam > 21.0 => w!("Segoe UI Variable Display"),
            Familia::Variable if tam > 12.5 => w!("Segoe UI Variable Text"),
            Familia::Variable => w!("Segoe UI Variable Small"),
        };
        unsafe {
            let f = self.dw.CreateTextFormat(nombre, None, DWRITE_FONT_WEIGHT(peso), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, tam, w!("es-es"))?;
            f.SetWordWrapping(if envolver { DWRITE_WORD_WRAPPING_EMERGENCY_BREAK } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            f.SetParagraphAlignment(if envolver { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetTextAlignment(match alin {
                Alineacion::Izq => DWRITE_TEXT_ALIGNMENT_LEADING,
                Alineacion::Centro => DWRITE_TEXT_ALIGNMENT_CENTER,
                Alineacion::Der => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            if !iconos {
                let puntos = self.dw.CreateEllipsisTrimmingSign(&f)?;
                let recorte = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                f.SetTrimming(&recorte, &puntos)?;
            }
            self.formatos.borrow_mut().insert(clave, f.clone());
            Ok(f)
        }
    }

    pub fn texto(&self, s: &str, r: Rect, e: Estilo, c: Color) {
        let Ok(f) = self.formato_de(e.tam, e.peso, e.alin, familia_de(e), e.envolver) else { return };
        let w: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let (suavizado, medida) = if e.entera {
                (D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE, DWRITE_MEASURING_MODE_GDI_CLASSIC)
            } else if e.tabla {
                (D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE, DWRITE_MEASURING_MODE_GDI_NATURAL)
            } else {
                (D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, DWRITE_MEASURING_MODE_NATURAL)
            };
            self.dc.SetTextAntialiasMode(suavizado);
            self.dc.DrawText(&w, &f, &r.d2d(), self.pincel(c), D2D1_DRAW_TEXT_OPTIONS_CLIP, medida);
        }
    }

    pub fn ancho_texto(&self, s: &str, e: Estilo) -> f32 {
        let Ok(f) = self.formato(e.tam, e.peso, Alineacion::Izq, familia_de(e)) else { return 0.0 };
        let w: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let Ok(d) = self.dw.CreateTextLayout(&w, &f, 4000.0, 100.0) else { return 0.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            if d.GetMetrics(&mut m).is_err() {
                return 0.0;
            }
            m.widthIncludingTrailingWhitespace
        }
    }

    /// Dibuja un párrafo (varias filas) con su esquina en (x, y).
    pub fn parrafo(&self, p: &crate::parrafo::Parrafo, x: f32, y: f32, c: Color) {
        unsafe {
            self.dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &p.d, self.pincel(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }

    /// Glifo de Segoe Fluent Icons centrado en el rectángulo.
    pub fn icono(&self, glifo: char, r: Rect, tam: f32, c: Color) {
        let Ok(f) = self.formato(tam, 400, Alineacion::Centro, Familia::Iconos) else { return };
        let mut buf = [0u16; 2];
        let w = glifo.encode_utf16(&mut buf);
        unsafe {
            self.dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.dc.DrawText(w, &f, &r.d2d(), self.pincel(c), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Imagen desde píxeles BGRA con alfa premultiplicado.
    pub fn crear_imagen(&self, ancho: u32, alto: u32, datos: &[u8]) -> Option<Imagen> {
        if datos.len() < (ancho * alto * 4) as usize || ancho == 0 {
            return None;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let tam = D2D_SIZE_U { width: ancho, height: alto };
        unsafe { self.dc.CreateBitmap(tam, Some(datos.as_ptr().cast()), ancho * 4, &props).ok().map(Imagen) }
    }

    /// Sube de nuevo solo una parte de una imagen: `datos` es la imagen entera, de `ancho` píxeles de
    /// ancho, y la zona va de (x0, y0) hasta antes de (x1, y1).
    pub fn actualizar_imagen(&self, img: &Imagen, datos: &[u8], ancho: u32, [x0, y0, x1, y1]: [u32; 4]) {
        let desde = (y0 * ancho + x0) as usize * 4;
        if x1 <= x0 || y1 <= y0 || datos.len() < ((y1 - 1) * ancho + x1) as usize * 4 {
            return;
        }
        let zona = D2D_RECT_U { left: x0, top: y0, right: x1, bottom: y1 };
        unsafe {
            let _ = img.0.CopyFromMemory(Some(&zona), datos[desde..].as_ptr().cast(), ancho * 4);
        }
    }

    pub fn imagen(&self, img: &Imagen, r: Rect, opacidad: f32) {
        unsafe { self.dc.DrawBitmap(&img.0, Some(&r.d2d()), opacidad, D2D1_INTERPOLATION_MODE_LINEAR, None, None) }
    }

    /// Para fotos: parte `origen` (en píxeles) con suavizado de calidad; `nitida` deja los píxeles cuadrados.
    pub fn foto(&self, img: &Imagen, destino: Rect, origen: Option<Rect>, nitida: bool) {
        let modo = if nitida { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
        let origen = origen.map(|o| o.d2d());
        unsafe { self.dc.DrawBitmap(&img.0, Some(&destino.d2d()), 1.0, modo, origen.as_ref().map(|o| o as *const _), None) }
    }

    /// Imagen recortada con esquinas redondeadas (portadas y miniaturas).
    pub fn imagen_redonda(&self, img: &Imagen, r: Rect, radio: f32) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radio, radiusY: radio };
            let Ok(g) = self.fabrica.CreateRoundedRectangleGeometry(&rr) else { return };
            let capa = D2D1_LAYER_PARAMETERS1 {
                contentBounds: r.d2d(),
                geometricMask: std::mem::ManuallyDrop::new(Some(g.into())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: windows_numerics::Matrix3x2::identity(),
                opacity: 1.0,
                ..Default::default()
            };
            self.dc.PushLayer(&capa, None);
            self.imagen(img, r, 1.0);
            self.dc.PopLayer();
            drop(std::mem::ManuallyDrop::into_inner(capa.geometricMask));
        }
    }

    /// Gira todo lo que se dibuje después, `grados` alrededor de (x, y). 0 lo deja normal.
    pub fn girar(&self, grados: f32, x: f32, y: f32) {
        let (s, c) = grados.to_radians().sin_cos();
        let m = windows_numerics::Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: x - c * x + s * y, M32: y - s * x - c * y };
        unsafe { self.dc.SetTransform(&m) }
    }

    /// Trazo continuo de puntas redondas (dibujar sobre una foto).
    pub fn trazo(&self, puntos: &[(f32, f32)], c: Color, grosor: f32) {
        if puntos.len() == 1 {
            return self.circulo(puntos[0].0, puntos[0].1, grosor / 2.0, c, None);
        }
        unsafe {
            let Ok(g) = self.fabrica.CreatePathGeometry() else { return };
            let Ok(s) = g.Open() else { return };
            let Some(&(x, y)) = puntos.first() else { return };
            s.BeginFigure(Vector2 { X: x, Y: y }, D2D1_FIGURE_BEGIN_HOLLOW);
            for &(x, y) in &puntos[1..] {
                s.AddLine(Vector2 { X: x, Y: y });
            }
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            if s.Close().is_ok() {
                self.dc.DrawGeometry(&g, self.pincel(c), grosor, Some(&self.redondeado));
            }
        }
    }

    /// Textura donde la reproducción de video deja cada cuadro, y la imagen que la dibuja.
    pub fn textura_de_video(&self, ancho: u32, alto: u32) -> Option<(ID3D11Texture2D, Imagen)> {
        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: ancho.max(1),
                Height: alto.max(1),
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            let mut textura = None;
            self.d3d.CreateTexture2D(&desc, None, Some(&mut textura)).ok()?;
            let textura = textura?;
            let superficie: IDXGISurface = textura.cast().ok()?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let imagen = self.dc.CreateBitmapFromDxgiSurface(&superficie, Some(&props)).ok()?;
            Some((textura, Imagen(imagen)))
        }
    }
}
