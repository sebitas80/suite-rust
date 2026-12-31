//! Imágenes con los códecs de Windows (WIC) y las miniaturas del sistema.
//! Los píxeles van en BGRA con alfa premultiplicado, que es lo que dibuja el lienzo.
use std::path::Path;
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear, PropVariantToStringAlloc, PropVariantToUInt32, PropVariantToUInt64};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY};
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

#[derive(Clone)]
pub struct Pixeles {
    pub ancho: u32,
    pub alto: u32,
    pub datos: Vec<u8>,
}

/// Píxeles con su imagen ya subida al lienzo, que se rehace si el lienzo cambia.
pub struct EnPantalla {
    pub px: Pixeles,
    cache: std::cell::RefCell<Option<(u64, crate::lienzo::Imagen)>>,
    /// Lo que cambió en `px` y todavía no se subió: [x0, y0, x1, y1].
    cambiado: std::cell::Cell<Option<[u32; 4]>>,
}

impl EnPantalla {
    pub fn nueva(px: Pixeles) -> EnPantalla {
        EnPantalla { px, cache: Default::default(), cambiado: Default::default() }
    }
    /// Avisa que se tocaron los píxeles de esa zona: se vuelven a subir al dibujar.
    pub fn ensuciar(&self, [x0, y0, x1, y1]: [u32; 4]) {
        let (x1, y1) = (x1.min(self.px.ancho), y1.min(self.px.alto));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let z = self.cambiado.get().map_or([x0, y0, x1, y1], |a| [a[0].min(x0), a[1].min(y0), a[2].max(x1), a[3].max(y1)]);
        self.cambiado.set(Some(z));
    }
    pub fn imagen(&self, l: &crate::lienzo::Lienzo) -> Option<crate::lienzo::Imagen> {
        let mut c = self.cache.borrow_mut();
        let cambiado = self.cambiado.take();
        match c.as_ref().filter(|p| p.0 == l.generacion()) {
            Some(p) => {
                if let Some(z) = cambiado {
                    l.actualizar_imagen(&p.1, &self.px.datos, self.px.ancho, z);
                }
            }
            None => *c = l.crear_imagen(self.px.ancho, self.px.alto, &self.px.datos).map(|i| (l.generacion(), i)),
        }
        c.as_ref().map(|p| p.1.clone())
    }
}

/// Datos de la cámara y del archivo que acompañan a una foto.
#[derive(Default, Clone)]
pub struct Datos {
    /// "AAAA:MM:DD HH:MM:SS" de la toma.
    pub toma: Option<String>,
    pub camara: Option<String>,
    /// Exposición, apertura, sensibilidad y distancia focal, ya escritas.
    pub ajustes: Vec<String>,
    pub ppp: f64,
    pub bits: u32,
}

pub struct Foto {
    /// Cada cuadro y cuánto dura en milisegundos (uno solo si no es animada).
    pub cuadros: Vec<(Pixeles, u32)>,
    /// Tamaño real del archivo, ya enderezado; los cuadros pueden venir reducidos.
    pub ancho: u32,
    pub alto: u32,
    pub datos: Datos,
}

fn fabrica() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Lee un dato de la foto; `None` si no lo tiene.
fn consulta(m: &IWICMetadataQueryReader, ruta: PCWSTR) -> Option<PROPVARIANT> {
    let mut v = PROPVARIANT::default();
    unsafe { m.GetMetadataByName(ruta, &mut v).ok()? };
    Some(v)
}

fn numero(m: &IWICMetadataQueryReader, ruta: PCWSTR) -> Option<u32> {
    let mut v = consulta(m, ruta)?;
    let n = unsafe { PropVariantToUInt32(&v) }.ok();
    let _ = unsafe { PropVariantClear(&mut v) };
    n
}

fn cadena(m: &IWICMetadataQueryReader, ruta: PCWSTR) -> Option<String> {
    let mut v = consulta(m, ruta)?;
    let texto = unsafe {
        PropVariantToStringAlloc(&v).ok().and_then(|p| {
            let t = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            t
        })
    };
    let _ = unsafe { PropVariantClear(&mut v) };
    texto.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// Fracción EXIF: numerador en la mitad baja y denominador en la alta.
fn fraccion(m: &IWICMetadataQueryReader, ruta: PCWSTR) -> Option<(u32, u32)> {
    let mut v = consulta(m, ruta)?;
    let n = unsafe { PropVariantToUInt64(&v) }.ok();
    let _ = unsafe { PropVariantClear(&mut v) };
    n.map(|n| (n as u32, (n >> 32) as u32)).filter(|f| f.1 != 0)
}

fn datos_de(marco: &IWICBitmapFrameDecode) -> (Datos, u16) {
    let mut datos = Datos::default();
    let mut orientacion = 1;
    unsafe {
        let (mut x, mut y) = (96.0, 96.0);
        let _ = marco.GetResolution(&mut x, &mut y);
        datos.ppp = x;
        if let Ok(f) = marco.GetPixelFormat()
            && let Ok(info) = fabrica().and_then(|fa| fa.CreateComponentInfo(&f)).and_then(|i| i.cast::<IWICPixelFormatInfo>())
        {
            datos.bits = info.GetBitsPerPixel().unwrap_or(0);
        }
        let Ok(m) = marco.GetMetadataQueryReader() else { return (datos, orientacion) };
        // JPEG guarda el EXIF bajo /app1; TIFF, directamente.
        for (o, fecha, marca, modelo) in [
            (w!("/app1/ifd/{ushort=274}"), w!("/app1/ifd/exif/{ushort=36867}"), w!("/app1/ifd/{ushort=271}"), w!("/app1/ifd/{ushort=272}")),
            (w!("/ifd/{ushort=274}"), w!("/ifd/exif/{ushort=36867}"), w!("/ifd/{ushort=271}"), w!("/ifd/{ushort=272}")),
        ] {
            if let Some(n) = numero(&m, o) {
                orientacion = n as u16;
            }
            datos.toma = datos.toma.take().or_else(|| cadena(&m, fecha));
            let marca = cadena(&m, marca);
            let modelo = cadena(&m, modelo);
            datos.camara = datos.camara.take().or(match (marca, modelo) {
                (Some(a), Some(b)) if !b.starts_with(&a) => Some(format!("{a} {b}")),
                (_, Some(b)) => Some(b),
                (a, None) => a,
            });
        }
        if let Some((n, d)) = fraccion(&m, w!("/app1/ifd/exif/{ushort=33434}")) {
            let s = n as f64 / d as f64;
            datos.ajustes.push(if s < 1.0 && s > 0.0 { format!("1/{:.0} s", 1.0 / s) } else { format!("{s} s") });
        }
        if let Some((n, d)) = fraccion(&m, w!("/app1/ifd/exif/{ushort=33437}")) {
            datos.ajustes.push(format!("ƒ/{:.1}", n as f64 / d as f64));
        }
        if let Some(iso) = numero(&m, w!("/app1/ifd/exif/{ushort=34855}")) {
            datos.ajustes.push(format!("ISO {iso}"));
        }
        if let Some((n, d)) = fraccion(&m, w!("/app1/ifd/exif/{ushort=37386}")) {
            datos.ajustes.push(format!("{:.0} mm", n as f64 / d as f64));
        }
    }
    (datos, orientacion)
}

/// Aplica la orientación EXIF (1 a 8).
pub fn enderezar(px: Pixeles, orientacion: u16) -> Pixeles {
    match orientacion {
        2 => voltear(&px, true),
        3 => girar(&px, 2),
        4 => voltear(&px, false),
        5 => voltear(&girar(&px, 1), true),
        6 => girar(&px, 1),
        7 => voltear(&girar(&px, 3), true),
        8 => girar(&px, 3),
        _ => px,
    }
}

/// Gira de a cuartos de vuelta en el sentido del reloj.
pub fn girar(px: &Pixeles, cuartos: u32) -> Pixeles {
    let (w, h) = (px.ancho as usize, px.alto as usize);
    let cuartos = cuartos % 4;
    let (nw, nh) = if cuartos % 2 == 1 { (h, w) } else { (w, h) };
    let mut datos = vec![0u8; px.datos.len()];
    for (y, fila) in datos.chunks_exact_mut(nw * 4).enumerate().take(nh) {
        for (x, d) in fila.chunks_exact_mut(4).enumerate() {
            let (ox, oy) = match cuartos {
                1 => (y, h - 1 - x),
                2 => (w - 1 - x, h - 1 - y),
                3 => (w - 1 - y, x),
                _ => (x, y),
            };
            let o = (oy * w + ox) * 4;
            d.copy_from_slice(&px.datos[o..o + 4]);
        }
    }
    Pixeles { ancho: nw as u32, alto: nh as u32, datos }
}

/// Espejo: de lado a lado o de arriba abajo.
pub fn voltear(px: &Pixeles, horizontal: bool) -> Pixeles {
    let ancho = px.ancho as usize * 4;
    let datos = if horizontal {
        px.datos.chunks_exact(ancho).flat_map(|f| f.chunks_exact(4).rev().flatten().copied()).collect()
    } else {
        px.datos.chunks_exact(ancho).rev().flatten().copied().collect()
    };
    Pixeles { ancho: px.ancho, alto: px.alto, datos }
}

unsafe fn a_pixeles(f: &IWICImagingFactory, origen: &IWICBitmapSource, lado_max: u32) -> Result<Pixeles> {
    unsafe {
        let (mut w, mut h) = (0, 0);
        origen.GetSize(&mut w, &mut h)?;
        let mut fuente = origen.clone();
        if w.max(h) > lado_max {
            let k = lado_max as f64 / w.max(h) as f64;
            (w, h) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
            let escala = f.CreateBitmapScaler()?;
            escala.Initialize(&fuente, w, h, WICBitmapInterpolationModeFant)?;
            fuente = escala.cast()?;
        }
        let conversor = f.CreateFormatConverter()?;
        conversor.Initialize(&fuente, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut datos = vec![0u8; w as usize * h as usize * 4];
        conversor.CopyPixels(std::ptr::null(), w * 4, &mut datos)?;
        Ok(Pixeles { ancho: w, alto: h, datos })
    }
}

/// Decodifica un archivo. `lado_max` limita el lado mayor de lo que se devuelve.
pub fn cargar(ruta: &Path, lado_max: u32) -> Result<Foto> {
    unsafe {
        let f = fabrica()?;
        let decodificador = f.CreateDecoderFromFilename(&HSTRING::from(ruta), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let cuantos = decodificador.GetFrameCount()?;
        let marco = decodificador.GetFrame(0)?;
        let (mut ancho, mut alto) = (0, 0);
        marco.GetSize(&mut ancho, &mut alto)?;
        let (datos, orientacion) = datos_de(&marco);
        let gif = decodificador.GetContainerFormat()? == GUID_ContainerFormatGif;
        let cuadros = if gif && cuantos > 1 {
            animacion(&f, &decodificador, cuantos, lado_max)?
        } else {
            vec![(enderezar(a_pixeles(&f, &marco.cast()?, lado_max)?, orientacion), 0)]
        };
        if gif && cuantos > 1 {
            (ancho, alto) = (cuadros[0].0.ancho, cuadros[0].0.alto);
        } else if orientacion >= 5 {
            std::mem::swap(&mut ancho, &mut alto);
        }
        Ok(Foto { cuadros, ancho, alto, datos })
    }
}

/// GIF animado: cada cuadro se compone sobre el anterior como indica el archivo.
unsafe fn animacion(f: &IWICImagingFactory, d: &IWICBitmapDecoder, cuantos: u32, lado_max: u32) -> Result<Vec<(Pixeles, u32)>> {
    unsafe {
        let global = d.GetMetadataQueryReader()?;
        let (ancho, alto) = (numero(&global, w!("/logscrdesc/Width")).unwrap_or(1), numero(&global, w!("/logscrdesc/Height")).unwrap_or(1));
        let mut lienzo = vec![0u8; ancho as usize * alto as usize * 4];
        let mut cuadros = Vec::new();
        // Límite de memoria: unos 256 MB de cuadros.
        let tope = (256 * 1024 * 1024 / lienzo.len().max(1)).clamp(1, cuantos as usize);
        for i in 0..tope as u32 {
            let marco = d.GetFrame(i)?;
            let m = marco.GetMetadataQueryReader()?;
            let izq = numero(&m, w!("/imgdesc/Left")).unwrap_or(0) as usize;
            let arr = numero(&m, w!("/imgdesc/Top")).unwrap_or(0) as usize;
            let ms = numero(&m, w!("/grctlext/Delay")).unwrap_or(10) * 10;
            let descarte = numero(&m, w!("/grctlext/Disposal")).unwrap_or(0);
            let px = a_pixeles(f, &marco.cast()?, u32::MAX)?;
            let antes = (descarte == 3).then(|| lienzo.clone());
            for y in 0..(px.alto as usize).min((alto as usize).saturating_sub(arr)) {
                for x in 0..(px.ancho as usize).min((ancho as usize).saturating_sub(izq)) {
                    let o = (y * px.ancho as usize + x) * 4;
                    if px.datos[o + 3] != 0 {
                        let a = ((arr + y) * ancho as usize + izq + x) * 4;
                        lienzo[a..a + 4].copy_from_slice(&px.datos[o..o + 4]);
                    }
                }
            }
            let mut entero = Pixeles { ancho, alto, datos: lienzo.clone() };
            if ancho.max(alto) > lado_max {
                entero = reducir(&entero, lado_max)?;
            }
            // Menos de 20 ms es "lo más rápido posible": los visores lo muestran a 100 ms.
            cuadros.push((entero, if ms < 20 { 100 } else { ms }));
            match descarte {
                2 => {
                    for y in arr..(arr + px.alto as usize).min(alto as usize) {
                        let desde = (y * ancho as usize + izq.min(ancho as usize)) * 4;
                        let hasta = (y * ancho as usize + (izq + px.ancho as usize).min(ancho as usize)) * 4;
                        lienzo[desde..hasta].fill(0);
                    }
                }
                3 => lienzo = antes.unwrap_or(lienzo),
                _ => {}
            }
        }
        Ok(cuadros)
    }
}

/// Copia reducida (o ampliada) para que el lado mayor mida `lado`.
pub fn reducir(px: &Pixeles, lado: u32) -> Result<Pixeles> {
    let k = lado as f64 / px.ancho.max(px.alto) as f64;
    escalar(px, ((px.ancho as f64 * k).round() as u32).max(1), ((px.alto as f64 * k).round() as u32).max(1))
}

/// Cambia el tamaño con buena calidad.
pub fn escalar(px: &Pixeles, ancho: u32, alto: u32) -> Result<Pixeles> {
    unsafe {
        let f = fabrica()?;
        let mapa = f.CreateBitmapFromMemory(px.ancho, px.alto, &GUID_WICPixelFormat32bppPBGRA, px.ancho * 4, &px.datos)?;
        let escala = f.CreateBitmapScaler()?;
        escala.Initialize(&mapa, ancho, alto, WICBitmapInterpolationModeHighQualityCubic)?;
        let mut datos = vec![0u8; ancho as usize * alto as usize * 4];
        escala.CopyPixels(std::ptr::null(), ancho * 4, &mut datos)?;
        Ok(Pixeles { ancho, alto, datos })
    }
}

/// Guarda con el formato que diga la extensión (jpg, png, bmp, tif, gif o jxr).
/// Escribe aparte y reemplaza al final, para no dejar a medias el archivo que ya estaba.
pub fn guardar(px: &Pixeles, ruta: &Path) -> Result<()> {
    let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let formato = match ext.as_str() {
        "png" => GUID_ContainerFormatPng,
        "bmp" => GUID_ContainerFormatBmp,
        "tif" | "tiff" => GUID_ContainerFormatTiff,
        "gif" => GUID_ContainerFormatGif,
        "jxr" => GUID_ContainerFormatWmp,
        _ => GUID_ContainerFormatJpeg,
    };
    // Los codificadores esperan el color sin multiplicar por el alfa.
    let mut datos = px.datos.clone();
    for p in datos.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    let temporal = ruta.with_extension(format!("{ext}.tmp"));
    let escrito = unsafe {
        (|| -> Result<()> {
            let f = fabrica()?;
            let mapa = f.CreateBitmapFromMemory(px.ancho, px.alto, &GUID_WICPixelFormat32bppBGRA, px.ancho * 4, &datos)?;
            let flujo = f.CreateStream()?;
            flujo.InitializeFromFilename(&HSTRING::from(temporal.as_path()), GENERIC_WRITE.0)?;
            let codificador = f.CreateEncoder(&formato, std::ptr::null())?;
            codificador.Initialize(&flujo, WICBitmapEncoderNoCache)?;
            let mut marco = None;
            codificador.CreateNewFrame(&mut marco, std::ptr::null_mut())?;
            let marco = marco.ok_or_else(windows::core::Error::empty)?;
            marco.Initialize(None)?;
            marco.SetSize(px.ancho, px.alto)?;
            marco.WriteSource(&mapa, std::ptr::null())?;
            marco.Commit()?;
            codificador.Commit()
        })()
    };
    let resultado = escrito.and_then(|()| unsafe { MoveFileExW(&HSTRING::from(temporal.as_path()), &HSTRING::from(ruta), MOVEFILE_REPLACE_EXISTING) });
    if resultado.is_err() {
        let _ = std::fs::remove_file(&temporal);
    }
    resultado
}

/// La imagen que Windows muestra para un archivo o carpeta.
pub enum Vista {
    /// Miniatura del contenido si la hay; si no, el icono.
    Miniatura,
    /// Solo miniatura del contenido (portadas, fotos).
    SoloContenido,
    /// Solo el icono de su tipo.
    Icono,
}

pub fn miniatura(ruta: &Path, lado: u32, vista: Vista) -> Option<Pixeles> {
    let banderas = match vista {
        Vista::Miniatura => SIIGBF_RESIZETOFIT,
        Vista::SoloContenido => SIIGBF_THUMBNAILONLY,
        Vista::Icono => SIIGBF_ICONONLY,
    };
    miniatura_de(&HSTRING::from(ruta), lado, banderas)
}

/// También sirve para lo que no es un archivo ("::{CLSID}", "shell:...").
pub fn miniatura_de(nombre: &HSTRING, lado: u32, banderas: SIIGBF) -> Option<Pixeles> {
    unsafe {
        let fabrica: IShellItemImageFactory = SHCreateItemFromParsingName(nombre, None).ok()?;
        let mapa = fabrica.GetImage(SIZE { cx: lado as i32, cy: lado as i32 }, banderas).ok()?;
        let px = de_mapa(mapa);
        let _ = DeleteObject(mapa.into());
        px
    }
}

unsafe fn de_mapa(mapa: HBITMAP) -> Option<Pixeles> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(mapa.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut datos = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let filas = GetDIBits(dc, mapa, 0, h as u32, Some(datos.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        if filas == 0 {
            return None;
        }
        // Sin canal alfa viene todo en cero: es opaca.
        if datos.chunks_exact(4).all(|p| p[3] == 0) {
            datos.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        Some(Pixeles { ancho: w as u32, alto: h as u32, datos })
    }
}
