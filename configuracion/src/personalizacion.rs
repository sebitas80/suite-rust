//! Personalización: fondo, colores, temas, pantalla de bloqueo, protector, Inicio, barra de tareas y fuentes.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use kit::shell;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{AddFontResourceW, COLOR_DESKTOP, RemoveFontResourceW, SetSysColors};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage, SHLoadIndirectString};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const ESCRITORIO: &str = r"Control Panel\Desktop";
const COLORES: &str = r"Control Panel\Colors";
const PERSONALIZAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACENTO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const TEMAS: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes";
const AVANZADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const CONTENIDO: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const INICIO: &str = r"Software\Microsoft\Windows\CurrentVersion\Start";
const BARRA: &str = "TraySettings";
const FUENTES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "personalizacion" => vec![
            original('\u{E765}', "Teclado táctil", "Tamaño, tema y cuándo aparece", "ms-settings:personalization-touchkeyboard"),
            original('\u{E7F4}', "Uso del dispositivo", "Para juegos, escuela, trabajo…", "ms-settings:personalization"),
        ],
        "personalizacion/fondo" => fondo(),
        "personalizacion/colores" => colores(),
        "personalizacion/temas" => temas(),
        "personalizacion/bloqueo" => bloqueo(),
        "personalizacion/protector" => protector(),
        "personalizacion/inicio" => menu_inicio(),
        "personalizacion/barra" => barra_de_tareas(),
        "personalizacion/fuentes" => fuentes(),
        _ => Vec::new(),
    }
}

// ---------- fondo ----------

/// (nombre, WallpaperStyle, TileWallpaper)
const AJUSTES: [(&str, &str, &str); 6] = [("Rellenar", "10", "0"), ("Ajustar", "6", "0"), ("Expandir", "2", "0"), ("Mosaico", "0", "1"), ("Centro", "0", "0"), ("Extender", "22", "0")];

fn carpetas_de_fondos() -> Vec<PathBuf> {
    let base = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"Web\Wallpaper");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&base)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("png")))
        .collect();
    v.sort();
    v
}

fn fondo_actual() -> String {
    cambios::leer_texto(Raiz::Usuario, ESCRITORIO, "WallPaper").unwrap_or_default()
}

pub fn poner_fondo(ruta: &str) {
    cambios::poner_texto(Raiz::Usuario, ESCRITORIO, "WallPaper", ruta);
    let h = HSTRING::from(ruta);
    cambios::spi_poner(SPI_SETDESKWALLPAPER, 0, h.as_ptr() as usize, 1);
}

fn poner_ajuste(i: usize) {
    cambios::poner_texto(Raiz::Usuario, ESCRITORIO, "WallpaperStyle", AJUSTES[i].1);
    cambios::poner_texto(Raiz::Usuario, ESCRITORIO, "TileWallpaper", AJUSTES[i].2);
    // Volver a ponerlo para que se vea el cambio.
    poner_fondo(&fondo_actual());
}

/// El color que se ve detrás cuando no hay imagen.
fn poner_color_de_fondo(rgb: u32) {
    let (r, g, b) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
    cambios::poner_texto(Raiz::Usuario, COLORES, "Background", &format!("{r} {g} {b}"));
    cambios::aplicar("color_de_escritorio", rgb, || {
        let elemento = COLOR_DESKTOP.0;
        let color = COLORREF(r | (g << 8) | (b << 16));
        unsafe { SetSysColors(1, &elemento, &color).is_ok() }
    });
}
