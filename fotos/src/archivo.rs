//! La foto abierta, la lista de la carpeta y lo que se hace con el archivo en disco.
use crate::{LINEA, SUAVE};
use kit::imagenes::{self, Datos, EnPantalla, Foto, Pixeles};
use kit::{Estilo, Lienzo, Rect, shell};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::EnhancedStorage::PKEY_Photo_Orientation;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToUInt32};
use windows::Win32::System::Variant::VT_UI2;
use windows::Win32::UI::Shell::PropertiesSystem::{GPS_READWRITE, IPropertyStore, SHGetPropertyStoreFromParsingName};
use windows::Win32::UI::Shell::StrCmpLogicalW;
use windows::Win32::UI::WindowsAndMessaging::{SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
use windows::core::HSTRING;

pub const FILTRO: &str = "*.jpg;*.jpeg;*.jpe;*.jfif;*.png;*.gif;*.bmp;*.dib;*.tif;*.tiff;*.ico;*.webp;*.heic;*.heif;*.avif;*.jxr;*.wdp;*.dds;*.cr2;*.cr3;*.nef;*.arw;*.dng;*.orf;*.rw2;*.raf;*.mp4;*.m4v;*.mov;*.mkv;*.avi;*.wmv;*.webm;*.3gp;*.mpg;*.mpeg;*.ts";
const VIDEOS: &[&str] = &["mp4", "m4v", "mov", "mkv", "avi", "wmv", "webm", "3gp", "mpg", "mpeg", "ts"];
const GUARDAR: &[(&str, &str)] = &[("JPEG", "*.jpg;*.jpeg"), ("PNG", "*.png"), ("Mapa de bits", "*.bmp"), ("TIFF", "*.tif;*.tiff"), ("GIF", "*.gif"), ("JPEG XR", "*.jxr")];

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Clase {
    Foto,
    Video,
    Otro,
}

fn extension(r: &Path) -> String {
    r.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

pub fn clase(r: &Path) -> Clase {
    let e = extension(r);
    if VIDEOS.contains(&e.as_str()) {
        Clase::Video
    } else if FILTRO.split(';').any(|f| f.strip_prefix("*.") == Some(e.as_str())) {
        Clase::Foto
    } else {
        Clase::Otro
    }
}

/// Las fotos y videos de la misma carpeta, en el orden del Explorador.
pub fn de_la_carpeta(ruta: &Path) -> Vec<PathBuf> {
    let mut lista: Vec<(HSTRING, PathBuf)> = ruta
        .parent()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_dir()))
        .map(|e| e.path())
        .filter(|r| clase(r) != Clase::Otro)
        .map(|r| (HSTRING::from(r.file_name().unwrap_or_default()), r))
        .collect();
    lista.sort_by(|a, b| unsafe { StrCmpLogicalW(&a.0, &b.0) }.cmp(&0));
    let mut lista: Vec<PathBuf> = lista.into_iter().map(|p| p.1).collect();
    // Se pidió abrir algo con otra extensión: se intenta igual.
    if !lista.iter().any(|r| r == ruta) && ruta.is_file() {
        lista.insert(0, ruta.to_path_buf());
    }
    lista
}

/// Un archivo decodificado. Sin cuadros es que no se pudo abrir.
pub struct Abierta {
    pub cuadros: Vec<(EnPantalla, u32)>,
    pub ancho: u32,
    pub alto: u32,
    pub datos: Datos,
    pub bytes: u64,
    pub modificada: Option<SystemTime>,
    pub formato: String,
    /// Cuántos píxeles hay de cada tono: rojo, verde, azul y luminancia.
    pub histograma: Box<[[u32; 256]; 4]>,
}

fn histograma(px: &Pixeles) -> Box<[[u32; 256]; 4]> {
    let mut h = Box::new([[0u32; 256]; 4]);
    // Alcanza con una muestra de unos 250.000 puntos.
    let salto = ((px.ancho as usize * px.alto as usize) / 250_000).max(1);
    for p in px.datos.chunks_exact(4).step_by(salto) {
        h[0][p[2] as usize] += 1;
        h[1][p[1] as usize] += 1;
        h[2][p[0] as usize] += 1;
        h[3][(p[2] as usize * 299 + p[1] as usize * 587 + p[0] as usize * 114) / 1000] += 1;
    }
    h
}

impl Abierta {
    pub fn de(ruta: &Path, foto: Option<Foto>) -> Abierta {
        let meta = std::fs::metadata(ruta).ok();
        let (bytes, modificada) = (meta.as_ref().map_or(0, |m| m.len()), meta.and_then(|m| m.modified().ok()));
        let formato = extension(ruta).to_ascii_uppercase();
        match foto {
            Some(f) => Abierta {
                histograma: f.cuadros.first().map_or_else(|| Box::new([[0; 256]; 4]), |c| histograma(&c.0)),
                cuadros: f.cuadros.into_iter().map(|(px, ms)| (EnPantalla::nueva(px), ms)).collect(),
                ancho: f.ancho,
                alto: f.alto,
                datos: f.datos,
                bytes,
                modificada,
                formato,
            },
            None => Abierta { cuadros: Vec::new(), ancho: 0, alto: 0, datos: Datos::default(), bytes, modificada, formato, histograma: Box::new([[0; 256]; 4]) },
        }
    }

    /// La misma, ya girada un cuarto de vuelta.
    pub fn girada(&self, px: Pixeles) -> Abierta {
        Abierta {
            cuadros: vec![(EnPantalla::nueva(px), 0)],
            ancho: self.alto,
            alto: self.ancho,
            datos: self.datos.clone(),
            bytes: self.bytes,
            modificada: self.modificada,
            formato: self.formato.clone(),
            histograma: self.histograma.clone(),
        }
    }
}

/// "1.5 MB", como lo muestra Fotos.
pub fn tamano(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
        _ => format!("{:.2} GB", bytes as f64 / 1_073_741_824.0),
    }
}

/// Tipo, dimensiones y tamaño, abajo a la izquierda.
pub fn pintar_datos(l: &Lienzo, a: &Abierta, y: f32) {
    let e = Estilo::new(12.0);
    let c = SUAVE;
    let texto = |t: &str, x: f32| {
        let w = l.ancho_texto(t, e).ceil();
        l.texto(t, Rect::new(x, y, w + 4.0, 32.0), e, c);
        x + w
    };
    let linea = |x: f32| l.rellenar(Rect::new(x, y + 8.0, 1.0, 16.0), LINEA);
    let mut x = 100.0;
    if a.cuadros.is_empty() {
        return;
    }
    x = texto(&a.formato, x) + 8.0;
    linea(x);
    x += 9.0;
    // Dos recuadros superpuestos: las dimensiones.
    l.contorno(Rect::new(x, y + 11.0, 9.0, 11.0), 1.0, c);
    l.contorno(Rect::new(x + 5.0, y + 14.0, 7.0, 8.0), 1.0, c);
    x = texto(&format!("{} x {}", a.ancho, a.alto), x + 20.0) + 8.0;
    linea(x);
    x += 9.0;
    l.icono('\u{E74E}', Rect::new(x, y, 14.0, 32.0), 12.0, c);
    texto(&tamano(a.bytes), x + 20.0);
}

/// Las fotos con orientación propia (JPEG y similares) se giran sin tocar la imagen.
fn girar_orientacion(ruta: &Path) -> windows::core::Result<()> {
    unsafe {
        let almacen: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(ruta), None, GPS_READWRITE)?;
        let actual = PropVariantToUInt32(&almacen.GetValue(&PKEY_Photo_Orientation)?).unwrap_or(1);
        // La orientación EXIF que resulta de girar un cuarto a la derecha.
        let nueva = match actual {
            2 => 7,
            3 => 8,
            4 => 5,
            5 => 2,
            6 => 3,
            7 => 4,
            8 => 1,
            _ => 6,
        };
        let mut valor = PROPVARIANT::default();
        {
            let v = &mut *valor.Anonymous.Anonymous;
            v.vt = VT_UI2;
            v.Anonymous.uiVal = nueva;
        }
        almacen.SetValue(&PKEY_Photo_Orientation, &valor)?;
        almacen.Commit()
    }
}

/// Guarda el giro. `px` es la imagen ya girada, para los formatos sin orientación.
pub fn girar_en_disco(ruta: &Path, px: &Pixeles) -> bool {
    match extension(ruta).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" | "tif" | "tiff" => girar_orientacion(ruta).is_ok(),
        "png" | "bmp" | "dib" => imagenes::guardar(px, ruta).is_ok(),
        _ => false,
    }
}

fn avisar_fallo(h: HWND, r: windows::core::Result<()>) {
    if let Err(e) = r {
        shell::preguntar(h, "Fotos", "No se pudo guardar", &e.message(), "Cerrar");
    }
}

fn nombre_con(ruta: &Path, sufijo: &str) -> String {
    let base = ruta.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "imagen".into());
    let ext = extension(ruta);
    let ext = if ["jpg", "jpeg", "png", "bmp", "tif", "tiff", "gif", "jxr"].contains(&ext.as_str()) { ext } else { "jpg".into() };
    format!("{base}{sufijo}.{ext}")
}

pub fn pedir_destino(h: HWND, ruta: &Path) -> Option<PathBuf> {
    shell::guardar_como(h, ruta.parent(), &nombre_con(ruta, " (1)"), GUARDAR)
}

/// Sobre qué archivo se guarda una edición: el mismo, o un JPG si no se puede escribir su formato.
pub fn destino_de_edicion(ruta: &Path) -> PathBuf {
    ruta.with_file_name(nombre_con(ruta, ""))
}

pub fn guardar_como(h: HWND, ruta: &Path, px: &Pixeles) {
    if let Some(destino) = pedir_destino(h, ruta) {
        avisar_fallo(h, imagenes::guardar(px, &destino));
    }
}

pub fn guardar_captura(h: HWND, video: &Path, px: &Pixeles) {
    let nombre = format!("{} - captura.png", video.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    if let Some(destino) = shell::guardar_como(h, video.parent(), &nombre, &[("PNG", "*.png"), ("JPEG", "*.jpg")]) {
        avisar_fallo(h, imagenes::guardar(px, &destino));
    }
}

pub fn poner_de_fondo(ruta: &Path) {
    let mut ancho: Vec<u16> = HSTRING::from(ruta).iter().copied().chain([0]).collect();
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(ancho.as_mut_ptr().cast()), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}
