//! Nuevo, abrir, guardar, el portapapeles, el fondo de escritorio y el título.
use crate::documento::Documento;
use crate::mapa::{BLANCO, Mapa, sobre};
use crate::{NUEVA, Paint};
use kit::imagenes::{self, Pixeles};
use kit::ventana;
use kit::{Respuesta, shell};
use std::path::{Path, PathBuf};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

/// Lo que se quería hacer antes de preguntar por los cambios sin guardar.
#[derive(Clone)]
pub enum Siguiente {
    Nada,
    Nuevo,
    Abrir(Option<PathBuf>),
    Cerrar,
}

/// Lo que respondió un cuadro de diálogo de Windows.
pub enum Elegido {
    Pregunta(Option<bool>, Siguiente),
    Abrir(PathBuf),
    Guardar(PathBuf, Siguiente),
    Pegar(PathBuf),
}

const IMAGENES: (&str, &str) = ("Imágenes", "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.ico");

/// Los formatos sin transparencia la llevan sobre blanco.
fn sin_transparencia(p: &Pixeles) -> Pixeles {
    let m = Mapa::de_pixeles(p);
    let px = m.px.iter().map(|&c| sobre(BLANCO, c)).collect();
    Mapa { px, ..m }.a_pixeles()
}

impl Paint {
    pub fn nombre(&self) -> String {
        self.archivo.as_ref().and_then(|a| a.file_name()).map_or_else(|| "Sin título".into(), |n| n.to_string_lossy().into_owned())
    }

    pub fn poner_titulo(&self) {
        let t = HSTRING::from(format!("{} - Paint", self.nombre()));
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &t);
        }
    }

    fn poner_documento(&mut self, m: Mapa, archivo: Option<PathBuf>) {
        self.forma_viva = None;
        self.seleccion = None;
        self.cuadro = None;
        self.doc = Documento::nuevo(m);
        self.archivo = archivo;
        self.miniaturas.clear();
        self.desp = (0.0, 0.0);
        self.zoom = 1.0;
        self.poner_titulo();
    }

    pub fn abrir(&mut self, ruta: &Path) {
        match imagenes::cargar(ruta, 16384) {
            Ok(mut f) => self.poner_documento(Mapa::de_pixeles(&f.cuadros.swap_remove(0).0), Some(ruta.to_path_buf())),
            Err(_) => {
                let (v, t) = (self.hwnd, format!("No se pudo abrir {}", ruta.display()));
                shell::avisar_error(v, "Paint", &t, "El archivo no es una imagen que Windows sepa leer.");
            }
        }
    }

    /// Hace `s`, preguntando antes si se perderían cambios.
    pub fn puede_perder(&mut self, s: Siguiente) -> Respuesta {
        self.asentar();
        if !self.doc.modificado() {
            return self.seguir(s);
        }
        let (salida, texto) = (self.elegido.clone(), format!("¿Quieres guardar los cambios en {}?", self.nombre()));
        Respuesta::luego(move |v| *salida.borrow_mut() = Some(Elegido::Pregunta(shell::preguntar_guardar(v, "Paint", &texto), s)))
    }

    fn seguir(&mut self, s: Siguiente) -> Respuesta {
        match s {
            Siguiente::Nada => {}
            Siguiente::Nuevo => self.poner_documento(Mapa::nuevo(NUEVA.0, NUEVA.1, BLANCO), None),
            Siguiente::Abrir(Some(r)) => self.abrir(&r),
            Siguiente::Abrir(None) => {
                let salida = self.elegido.clone();
                return Respuesta::luego(move |v| {
                    if let Some(r) = shell::elegir_archivos(v, &[IMAGENES], false).into_iter().next() {
                        *salida.borrow_mut() = Some(Elegido::Abrir(r));
                    }
                });
            }
            Siguiente::Cerrar => return Respuesta::luego(ventana::destruir),
        }
        Respuesta::pintar()
    }

    pub fn guardar(&mut self, s: Siguiente) -> Respuesta {
        self.asentar();
        match self.archivo.clone() {
            Some(r) if self.guardar_en(&r) => self.seguir(s),
            _ => self.guardar_como(s),
        }
    }

    pub fn guardar_como(&mut self, s: Siguiente) -> Respuesta {
        self.asentar();
        let salida = self.elegido.clone();
        let base = self.archivo.as_ref().and_then(|a| a.file_stem()).map_or_else(|| "Sin título".into(), |n| n.to_string_lossy().into_owned());
        let nombre = format!("{base}.png");
        let carpeta = self.archivo.as_ref().and_then(|a| a.parent().map(Path::to_path_buf));
        Respuesta::luego(move |v| {
            let formatos = [("PNG", "*.png"), ("JPEG", "*.jpg;*.jpeg"), ("BMP", "*.bmp"), ("GIF", "*.gif"), ("TIFF", "*.tif;*.tiff")];
            if let Some(r) = shell::guardar_como(v, carpeta.as_deref(), &nombre, &formatos) {
                *salida.borrow_mut() = Some(Elegido::Guardar(r, s));
            }
        })
    }

    fn guardar_en(&mut self, ruta: &Path) -> bool {
        let ext = ruta.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let px = &self.doc.vista.px;
        let salida = if self.doc.translucida && !matches!(ext.as_str(), "png" | "gif" | "tif" | "tiff") { sin_transparencia(px) } else { px.clone() };
        if imagenes::guardar(&salida, ruta).is_err() {
            shell::avisar_error(self.hwnd, "Paint", "No se pudo guardar", "Comprueba que la carpeta exista y que se pueda escribir en ella.");
            return false;
        }
        self.archivo = Some(ruta.to_path_buf());
        self.doc.marcar_guardado();
        self.poner_titulo();
        true
    }

    pub fn al_volver(&mut self) -> Respuesta {
        let elegido = self.elegido.borrow_mut().take();
        match elegido {
            Some(Elegido::Pregunta(Some(true), s)) => return self.guardar(s),
            Some(Elegido::Pregunta(Some(false), s)) => return self.seguir(s),
            Some(Elegido::Abrir(r)) => self.abrir(&r),
            Some(Elegido::Guardar(r, s)) => {
                if self.guardar_en(&r) {
                    return self.seguir(s);
                }
            }
            Some(Elegido::Pegar(r)) => {
                if let Ok(mut f) = imagenes::cargar(&r, 16384) {
                    self.pegar_mapa(Mapa::de_pixeles(&f.cuadros.swap_remove(0).0));
                }
            }
            Some(Elegido::Pregunta(None, _)) | None => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    // ---------- portapapeles ----------

    /// Copia la selección, o la imagen entera si no hay.
    pub fn copiar(&mut self) {
        match self.pixeles_seleccionados() {
            Some(m) => shell::copiar_imagen(&m.a_pixeles(), self.hwnd),
            None => shell::copiar_imagen(&self.doc.vista.px, self.hwnd),
        }
    }

    pub fn cortar(&mut self) {
        if self.seleccion.is_some() {
            self.copiar();
            self.eliminar_seleccion();
        }
    }

    pub fn pegar(&mut self) {
        if let Some(p) = shell::pegar_imagen(self.hwnd) {
            self.pegar_mapa(Mapa::de_pixeles(&p));
        }
    }

    pub fn pegar_desde(&mut self) -> Respuesta {
        let salida = self.elegido.clone();
        Respuesta::luego(move |v| {
            if let Some(r) = shell::elegir_archivos(v, &[IMAGENES], false).into_iter().next() {
                *salida.borrow_mut() = Some(Elegido::Pegar(r));
            }
        })
    }

    // ---------- fondo de escritorio ----------

    /// Pone la imagen de fondo del escritorio: 0 rellenar, 1 mosaico, 2 centrar.
    pub fn fondo_de_escritorio(&mut self, como: u32) {
        self.asentar();
        let dir = crate::carpeta();
        let _ = std::fs::create_dir_all(&dir);
        let ruta = dir.join("fondo.bmp");
        if imagenes::guardar(&sin_transparencia(&self.doc.vista.px), &ruta).is_err() {
            return;
        }
        let (estilo, mosaico) = match como {
            1 => ("0", "1"),
            2 => ("0", "0"),
            _ => ("10", "0"),
        };
        for (nombre, valor) in [("WallpaperStyle", estilo), ("TileWallpaper", mosaico)] {
            escribir_en_escritorio(nombre, valor);
        }
        let ruta = HSTRING::from(ruta.as_path());
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(ruta.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
    }
}

/// Un valor de texto en HKCU\Control Panel\Desktop.
fn escribir_en_escritorio(nombre: &str, valor: &str) {
    use windows::Win32::System::Registry::*;
    let (nombre, valor): (HSTRING, Vec<u16>) = (nombre.into(), valor.encode_utf16().chain([0]).collect());
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, windows::core::w!("Control Panel\\Desktop"), &nombre, REG_SZ.0, Some(valor.as_ptr().cast()), (valor.len() * 2) as u32);
    }
}
