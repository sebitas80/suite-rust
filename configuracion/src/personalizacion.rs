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

const SOLIDOS: [(&str, u32); 10] = [("Negro", 0x000000), ("Gris oscuro", 0x2D2D30), ("Gris", 0x767676), ("Azul", 0x0063B1), ("Azul noche", 0x1B2A49), ("Verde", 0x107C10), ("Turquesa", 0x038387), ("Violeta", 0x744DA9), ("Bordó", 0x6B1E2E), ("Blanco", 0xFFFFFF)];

fn fondo() -> Vec<Fila> {
    let actual = fondo_actual();
    let ajuste = {
        let estilo = cambios::leer_texto(Raiz::Usuario, ESCRITORIO, "WallpaperStyle").unwrap_or_default();
        let mosaico = cambios::leer_texto(Raiz::Usuario, ESCRITORIO, "TileWallpaper").unwrap_or_default();
        AJUSTES.iter().position(|a| a.1 == estilo && a.2 == mosaico)
    };
    let tipo = if actual.is_empty() { 1 } else { 0 };
    let mut f = vec![lista('\u{EB9F}', "Personalizá tu fondo", "", textos(&["Imagen", "Color sólido", "Presentación"]), Some(tipo), |i| match i {
        0 => {
            if let Some(p) = carpetas_de_fondos().first() {
                poner_fondo(&p.to_string_lossy());
            }
        }
        1 => poner_fondo(""),
        _ => {
            cambios::abrir_programa("ms-settings:personalization-background", "");
        }
    })];
    if actual.is_empty() {
        let puesto = cambios::leer_texto(Raiz::Usuario, COLORES, "Background").unwrap_or_default();
        let n: Vec<u32> = puesto.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let rgb = if let [r, g, b] = n[..] { r << 16 | g << 8 | b } else { 0 };
        f.push(lista('\u{E790}', "Color de fondo", "", SOLIDOS.iter().map(|s| s.0.to_string()).collect(), SOLIDOS.iter().position(|s| s.1 == rgb), |i| poner_color_de_fondo(SOLIDOS[i].1)));
    } else {
        let nombre = Path::new(&actual).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        f.push(boton('\u{E8B9}', "Imagen actual", nombre, "Examinar fotos", || {
            if let Some(p) = shell::elegir_archivos(crate::hwnd(), &[("Imágenes", "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.heic;*.webp")], false).first() {
                poner_fondo(&p.to_string_lossy());
            }
        }));
        let incluidas = carpetas_de_fondos();
        if !incluidas.is_empty() {
            let nombres = incluidas.iter().map(|p| format!("{} · {}", p.parent().and_then(Path::file_name).map(|n| n.to_string_lossy()).unwrap_or_default(), p.file_stem().map(|n| n.to_string_lossy()).unwrap_or_default())).collect();
            let elegida = incluidas.iter().position(|p| p.to_string_lossy().eq_ignore_ascii_case(&actual));
            f.push(lista('\u{EB9F}', "Imágenes de Windows", "", nombres, elegida, move |i| poner_fondo(&incluidas[i].to_string_lossy())));
        }
        f.push(lista('\u{E740}', "Elegí un ajuste para tu imagen de escritorio", "", AJUSTES.iter().map(|a| a.0.to_string()).collect(), ajuste, poner_ajuste));
    }
    f.push(original('\u{E713}', "Presentación y más", "Álbumes, cada cuánto cambiar, imagen por monitor", "ms-settings:personalization-background"));
    f
}

// ---------- colores ----------

fn avisar_colores() {
    cambios::avisar("ImmersiveColorSet");
}

fn claro(nombre: &str) -> bool {
    cambios::leer_u32(Raiz::Usuario, PERSONALIZAR, nombre) != Some(0)
}

fn poner_claro(nombre: &str, si: bool) {
    cambios::poner_u32(Raiz::Usuario, PERSONALIZAR, nombre, u32::from(si));
    avisar_colores();
}

/// La paleta de Windows 11 (RRGGBB).
const PALETA: [(&str, u32); 32] = [
    ("Azul predeterminado", 0x0078D4), ("Azul marino", 0x0063B1), ("Azul frío", 0x0099BC), ("Azul turquesa", 0x00B7C3),
    ("Turquesa", 0x038387), ("Verde menta", 0x00B294), ("Verde césped", 0x00CC6A), ("Verde", 0x107C10),
    ("Verde pradera", 0x498205), ("Verde musgo", 0x486860), ("Amarillo dorado", 0xFFB900), ("Oro", 0xFF8C00),
    ("Naranja", 0xF7630C), ("Calabaza", 0xCA5010), ("Ladrillo", 0xDA3B01), ("Salmón", 0xEF6950),
    ("Rojo ladrillo", 0xD13438), ("Rojo", 0xE81123), ("Frambuesa", 0xC30052), ("Rosa brillante", 0xEA005E),
    ("Rosa", 0xE3008C), ("Ciruela", 0xBF0077), ("Orquídea", 0xC239B3), ("Violeta", 0x881798),
    ("Púrpura", 0x744DA9), ("Iris", 0x8764B8), ("Púrpura sombra", 0x8E8CD8), ("Gris azulado", 0x68768A),
    ("Gris tormenta", 0x4C4A48), ("Gris", 0x7A7574), ("Arena", 0x847545), ("Salvia", 0x647C64),
];

fn mezclar(c: u32, con: u32, cuanto: f32) -> [u8; 3] {
    let canal = |d: u32| {
        let (a, b) = (((c >> d) & 0xFF) as f32, ((con >> d) & 0xFF) as f32);
        (a + (b - a) * cuanto).round() as u8
    };
    [canal(16), canal(8), canal(0)]
}

/// Los ocho tonos que Windows guarda para un color: tres claros, el color, tres oscuros y uno más.
pub fn tonos(c: u32) -> Vec<u8> {
    let (blanco, negro) = (0xFFFFFF, 0x000000);
    let lista = [mezclar(c, blanco, 0.65), mezclar(c, blanco, 0.45), mezclar(c, blanco, 0.22), mezclar(c, c, 0.0), mezclar(c, negro, 0.18), mezclar(c, negro, 0.36), mezclar(c, negro, 0.55), mezclar(c, blanco, 0.0)];
    lista.iter().enumerate().flat_map(|(i, [r, g, b])| [*r, *g, *b, if i == 7 { 0 } else { 0xFF }]).collect()
}

/// De `RRGGBB` a como lo quiere el registro (`AABBGGRR`).
fn abgr(c: u32) -> u32 {
    0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF
}

fn poner_acento(c: u32) {
    cambios::poner_u32(Raiz::Usuario, ESCRITORIO, "AutoColorization", 0);
    cambios::poner_u32(Raiz::Usuario, DWM, "AccentColor", abgr(c));
    cambios::poner_u32(Raiz::Usuario, DWM, "ColorizationColor", 0xC400_0000 | c);
    cambios::poner_u32(Raiz::Usuario, DWM, "ColorizationAfterglow", 0xC400_0000 | c);
    cambios::poner_bytes(Raiz::Usuario, ACENTO, "AccentPalette", &tonos(c));
    cambios::poner_u32(Raiz::Usuario, ACENTO, "AccentColorMenu", abgr(c));
    let [r, g, b] = mezclar(c, 0, 0.18);
    cambios::poner_u32(Raiz::Usuario, ACENTO, "StartColorMenu", abgr(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)));
    avisar_colores();
}

fn acento_actual() -> Option<u32> {
    cambios::leer_u32(Raiz::Usuario, DWM, "AccentColor").map(|v| (v & 0xFF) << 16 | (v & 0xFF00) | (v >> 16) & 0xFF)
}

fn colores() -> Vec<Fila> {
    let (windows, apps) = (claro("SystemUsesLightTheme"), claro("AppsUseLightTheme"));
    let modo = match (windows, apps) {
        (true, true) => 0,
        (false, false) => 1,
        _ => 2,
    };
    let modo = cambios::falso("modo").and_then(|v| v.parse().ok()).unwrap_or(modo);
    let mut f = vec![lista('\u{E790}', "Elegí tu modo", "Los colores de Windows y de las aplicaciones", textos(&["Claro", "Oscuro", "Personalizado"]), Some(modo), |i| {
        cambios::aplicar("modo", i, || true);
        if i < 2 {
            poner_claro("SystemUsesLightTheme", i == 0);
            poner_claro("AppsUseLightTheme", i == 0);
        }
    })];
    if modo == 2 {
        for (titulo, nombre, si) in [("Modo predeterminado de Windows", "SystemUsesLightTheme", windows), ("Modo predeterminado de las aplicaciones", "AppsUseLightTheme", apps)] {
            f.push(lista('\u{E793}', titulo, "", textos(&["Claro", "Oscuro"]), Some(usize::from(!si)), move |i| poner_claro(nombre, i == 0)));
        }
    }
    f.push(interruptor('\u{E7B3}', "Efectos de transparencia", "Ventanas y superficies translúcidas", cambios::leer_u32(Raiz::Usuario, PERSONALIZAR, "EnableTransparency") != Some(0), |si| {
        cambios::poner_u32(Raiz::Usuario, PERSONALIZAR, "EnableTransparency", u32::from(si));
        avisar_colores();
    }));
    f.push(grupo("Color de énfasis"));
    let automatico = cambios::leer_u32(Raiz::Usuario, ESCRITORIO, "AutoColorization") == Some(1);
    f.push(interruptor('\u{E771}', "Color de énfasis automático", "Se toma de la imagen de fondo", automatico, |si| {
        cambios::poner_u32(Raiz::Usuario, ESCRITORIO, "AutoColorization", u32::from(si));
        avisar_colores();
    }));
    if !automatico {
        let actual = acento_actual();
        let mut nombres: Vec<String> = PALETA.iter().map(|p| p.0.to_string()).collect();
        let mut elegida = actual.and_then(|a| PALETA.iter().position(|p| p.1 == a));
        if elegida.is_none()
            && let Some(a) = actual
        {
            nombres.push(format!("Personalizado (#{a:06X})"));
            elegida = Some(PALETA.len());
        }
        f.push(lista('\u{E790}', "Colores de Windows", "", nombres, elegida, |i| {
            if let Some(p) = PALETA.get(i) {
                poner_acento(p.1);
            }
        }));
        f.push(texto('\u{E8D2}', "Color personalizado", "Código hexadecimal, por ejemplo #2D7D9A. Entrar para aplicar", actual.map_or_else(String::new, |a| format!("#{a:06X}")), |t| {
            let t = t.trim().trim_start_matches('#');
            if t.len() == 6
                && let Ok(c) = u32::from_str_radix(t, 16)
            {
                poner_acento(c);
            }
        }));
    }
    f.push(reg_avisa('\u{E90E}', "Mostrar el color de énfasis en Inicio y la barra de tareas", "Solo en modo oscuro", PERSONALIZAR, "ColorPrevalence", false, "ImmersiveColorSet"));
    f.push(reg_avisa('\u{E737}', "Mostrar el color de énfasis en las barras de título y los bordes", "", DWM, "ColorPrevalence", false, "ImmersiveColorSet"));
    f.push(crate::filas::pagina('\u{E793}', "Temas de contraste", "En Accesibilidad", "accesibilidad/contraste"));
    f
}

// ---------- temas ----------

/// El nombre que se muestra de un archivo `.theme`.
fn nombre_de_tema(ruta: &Path) -> String {
    let texto = std::fs::read(ruta).ok().map(|b| {
        if b.starts_with(&[0xFF, 0xFE]) {
            let w: Vec<u16> = b[2..].chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
            String::from_utf16_lossy(&w)
        } else {
            String::from_utf8_lossy(&b).into_owned()
        }
    });
    let crudo = texto.and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("DisplayName=").map(str::to_string)));
    let nombre = crudo.map(|c| {
        if !c.starts_with('@') {
            return c;
        }
        let mut v = [0u16; 256];
        match unsafe { SHLoadIndirectString(&HSTRING::from(c.as_str()), &mut v, None) } {
            Ok(()) => de_ancho(&v),
            Err(_) => String::new(),
        }
    });
    nombre.filter(|n| !n.is_empty()).unwrap_or_else(|| ruta.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Los archivos `.theme` de una carpeta y de sus subcarpetas.
pub fn temas_en(carpeta: &Path) -> Vec<(String, PathBuf)> {
    let mut v = Vec::new();
    let Ok(lista) = std::fs::read_dir(carpeta) else { return v };
    for e in lista.flatten() {
        let p = e.path();
        if p.is_dir() {
            v.extend(temas_en(&p));
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("theme")) {
            v.push((nombre_de_tema(&p), p));
        }
    }
    v.sort_by_key(|x| x.0.to_lowercase());
    v
}

pub fn carpeta_de_recursos(que: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("Resources").join(que)
}

/// Aplicar un tema es abrirlo, como hace el Explorador.
pub fn aplicar_tema(ruta: &Path) {
    cambios::poner_texto(Raiz::Usuario, TEMAS, "CurrentTheme", &ruta.to_string_lossy());
    cambios::abrir_programa(&ruta.to_string_lossy(), "");
}

fn temas() -> Vec<Fila> {
    let actual = cambios::leer_texto(Raiz::Usuario, TEMAS, "CurrentTheme").unwrap_or_default();
    let mut todos = temas_en(&carpeta_de_recursos("Themes"));
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        todos.extend(temas_en(&PathBuf::from(local).join(r"Microsoft\Windows\Themes")));
    }
    let mut f: Vec<Fila> = todos
        .into_iter()
        .map(|(nombre, ruta)| {
            let puesto = ruta.to_string_lossy().eq_ignore_ascii_case(&actual);
            let detalle = if puesto { "En uso".to_string() } else { String::new() };
            boton('\u{E771}', nombre, detalle, "Aplicar", move || aplicar_tema(&ruta))
        })
        .collect();
    f.push(grupo("Relacionado"));
    f.push(crate::filas::pagina('\u{EB9F}', "Fondo", "", "personalizacion/fondo"));
    f.push(boton('\u{E767}', "Sonidos", "", "Abrir", || {
        cambios::abrir_programa("control.exe", "mmsys.cpl,,2");
    }));
    f.push(boton('\u{E962}', "Cursor del mouse", "", "Abrir", || {
        cambios::abrir_programa("control.exe", "main.cpl,,1");
    }));
    f.push(boton('\u{E7F4}', "Iconos del escritorio", "Este equipo, Papelera…", "Abrir", || {
        cambios::abrir_programa("control.exe", "desk.cpl,,0");
    }));
    f.push(original('\u{E719}', "Más temas en Microsoft Store", "", "ms-windows-store://collection/WindowsThemes"));
    f
}

// ---------- pantalla de bloqueo y protector ----------

fn bloqueo() -> Vec<Fila> {
    vec![
        original('\u{EB9F}', "Imagen de la pantalla de bloqueo", "Contenido destacado, imagen o presentación", "ms-settings:lockscreen"),
        reg('\u{E734}', "Contenido destacado de Windows", "Una foto distinta cada día", CONTENIDO, "RotatingLockScreenEnabled", false),
        reg('\u{E946}', "Datos curiosos, consejos y trucos en la pantalla de bloqueo", "", CONTENIDO, "RotatingLockScreenOverlayEnabled", false),
        reg('\u{E946}', "Sugerencias de Windows en la pantalla de bloqueo", "", CONTENIDO, "SubscribedContent-338387Enabled", false),
        crate::filas::pagina('\u{E7F4}', "Protector de pantalla", "", "personalizacion/protector"),
    ]
}

fn nombre_de_protector(archivo: &str) -> String {
    match archivo.to_lowercase().as_str() {
        "bubbles.scr" => "Burbujas".into(),
        "mystify.scr" => "Líneas".into(),
        "ribbons.scr" => "Cintas".into(),
        "photoscreensaver.scr" => "Fotos".into(),
        "sstext3d.scr" => "Texto 3D".into(),
        "scrnsave.scr" => "Pantalla en blanco".into(),
        _ => archivo.trim_end_matches(".scr").to_string(),
    }
}

fn protectores() -> Vec<PathBuf> {
    let sistema = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
    let mut v: Vec<PathBuf> = std::fs::read_dir(sistema).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("scr"))).collect();
    v.sort();
    v
}

fn protector() -> Vec<Fila> {
    let actual = cambios::leer_texto(Raiz::Usuario, ESCRITORIO, "SCRNSAVE.EXE").unwrap_or_default();
    let todos = protectores();
    let mut nombres = vec!["(Ninguno)".to_string()];
    nombres.extend(todos.iter().map(|p| nombre_de_protector(&p.file_name().unwrap_or_default().to_string_lossy())));
    let elegido = if actual.is_empty() { Some(0) } else { todos.iter().position(|p| p.file_name().is_some_and(|n| actual.to_lowercase().ends_with(&n.to_string_lossy().to_lowercase()))).map(|i| i + 1) };
    let rutas = todos.clone();
    let minutos = (cambios::spi_numero(SPI_GETSCREENSAVETIMEOUT) / 60).clamp(1, 120) as i32;
    let con_clave = cambios::leer_texto(Raiz::Usuario, ESCRITORIO, "ScreenSaverIsSecure").as_deref() == Some("1");
    let mut f = vec![
        lista('\u{E7F4}', "Protector de pantalla", "", nombres, elegido, move |i| {
            if i == 0 {
                cambios::borrar_valor(Raiz::Usuario, ESCRITORIO, "SCRNSAVE.EXE");
                cambios::spi_poner(SPI_SETSCREENSAVEACTIVE, 0, 0, 0);
            } else {
                cambios::poner_texto(Raiz::Usuario, ESCRITORIO, "SCRNSAVE.EXE", &rutas[i - 1].to_string_lossy());
                cambios::poner_texto(Raiz::Usuario, ESCRITORIO, "ScreenSaveActive", "1");
                cambios::spi_poner(SPI_SETSCREENSAVEACTIVE, 1, 0, 1);
            }
        }),
        deslizador('\u{E916}', "Esperar", "Minutos sin usar el equipo", (1, 120), minutos, " min", |v| {
            cambios::spi_poner(SPI_SETSCREENSAVETIMEOUT, v as u32 * 60, 0, v as u32 * 60);
        }),
        interruptor('\u{E72E}', "Mostrar la pantalla de inicio de sesión al volver", "Pide la contraseña al salir del protector", con_clave, |si| {
            cambios::poner_texto(Raiz::Usuario, ESCRITORIO, "ScreenSaverIsSecure", if si { "1" } else { "0" });
        }),
    ];
    if !actual.is_empty() {
        let (a, b) = (actual.clone(), actual);
        f.push(boton('\u{E768}', "Vista previa", "", "Ver", move || {
            cambios::abrir_programa(&a, "/s");
        }));
        f.push(boton('\u{E713}', "Configurar el protector", "", "Configurar", move || {
            cambios::abrir_programa(&b, "/c");
        }));
    }
    f
}

// ---------- menú Inicio y barra de tareas ----------

fn menu_inicio() -> Vec<Fila> {
    vec![
        reg_lista('\u{E80A}', "Diseño", "", AVANZADO, "Start_Layout", 0, &[("Predeterminado", 0), ("Más anclados", 1), ("Más recomendaciones", 2)], BARRA),
        reg('\u{E710}', "Mostrar las aplicaciones agregadas recientemente", "", INICIO, "ShowRecentList", true),
        reg_avisa('\u{E71D}', "Mostrar las aplicaciones más usadas", "", AVANZADO, "Start_TrackProgs", true, BARRA),
        reg_avisa('\u{E8A5}', "Mostrar lo que abriste hace poco", "En Inicio, las listas de accesos directos y el Explorador", AVANZADO, "Start_TrackDocs", true, BARRA),
        reg_avisa('\u{E82F}', "Mostrar recomendaciones de sugerencias, accesos directos y aplicaciones", "", AVANZADO, "Start_IrisRecommendations", true, BARRA),
        reg('\u{E77B}', "Mostrar notificaciones de la cuenta", "", AVANZADO, "Start_AccountNotifications", true),
        original('\u{E8B7}', "Carpetas", "Cuáles aparecen junto al botón de apagado", "ms-settings:personalization-start-places"),
    ]
}

/// La barra de tareas y si se oculta sola.
fn barra_oculta() -> bool {
    if let Some(v) = cambios::falso("barra:ocultar") {
        return v == "true";
    }
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) & 1 != 0 }
}

fn ocultar_barra(si: bool) {
    cambios::aplicar("barra:ocultar", si, || unsafe {
        let Ok(barra): windows::core::Result<HWND> = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) else { return false };
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: barra, lParam: LPARAM(if si { 1 } else { 2 }), ..Default::default() };
        SHAppBarMessage(ABM_SETSTATE, &mut d);
        true
    });
}

/// Los elementos que Windows protege: si no deja escribirlos, se abre su página.
fn protegido(icono: char, titulo: &str, ruta: &'static str, nombre: &'static str, por_defecto: bool) -> Fila {
    let si = cambios::leer_u32(Raiz::Usuario, ruta, nombre).map_or(por_defecto, |v| v != 0);
    interruptor(icono, titulo, "", si, move |si| {
        if cambios::poner_u32(Raiz::Usuario, ruta, nombre, u32::from(si)) {
            cambios::avisar(BARRA);
        } else {
            cambios::abrir_programa("ms-settings:taskbar", "");
        }
    })
}

fn barra_de_tareas() -> Vec<Fila> {
    vec![
        grupo("Elementos de la barra de tareas"),
        reg_lista('\u{E721}', "Buscar", "", r"Software\Microsoft\Windows\CurrentVersion\Search", "SearchboxTaskbarMode", 2, &[("Ocultar", 0), ("Solo el icono", 1), ("Cuadro de búsqueda", 2), ("Icono y etiqueta", 3)], BARRA),
        reg_avisa('\u{E7C4}', "Vista de tareas", "", AVANZADO, "ShowTaskViewButton", true, BARRA),
        protegido('\u{E8A9}', "Widgets", AVANZADO, "TaskbarDa", true),
        grupo("Iconos de la bandeja del sistema"),
        reg('\u{EDC6}', "Menú de lápiz", "", r"Software\Microsoft\Windows\CurrentVersion\PenWorkspace", "PenWorkspaceButtonDesiredVisibility", false),
        reg('\u{E765}', "Teclado táctil", "", r"Software\Microsoft\TabletTip\1.7", "TipbandDesiredVisibility", false),
        original('\u{EB9D}', "Otros iconos de la bandeja", "Cuáles se ven y cuáles quedan escondidos", "ms-settings:taskbar"),
        grupo("Comportamientos"),
        reg_lista('\u{E8E3}', "Alineación de la barra de tareas", "", AVANZADO, "TaskbarAl", 1, &[("Izquierda", 0), ("Centro", 1)], BARRA),
        interruptor('\u{E90E}', "Ocultar automáticamente la barra de tareas", "", barra_oculta(), ocultar_barra),
        reg_avisa('\u{EA8F}', "Mostrar notificaciones (globos) en las aplicaciones", "", AVANZADO, "TaskbarBadges", true, BARRA),
        reg_avisa('\u{E7BA}', "Mostrar parpadeo en las aplicaciones", "Cuando piden atención", AVANZADO, "TaskbarFlashing", true, BARRA),
        reg_avisa('\u{E72D}', "Compartir cualquier ventana desde la barra de tareas", "", AVANZADO, "TaskbarSn", true, BARRA),
        reg_avisa('\u{E7C4}', "Esquina para mostrar el escritorio", "", AVANZADO, "TaskbarSd", true, BARRA),
        reg_avisa('\u{E823}', "Mostrar los segundos en el reloj", "Consume un poco más de energía", AVANZADO, "ShowSecondsInSystemClock", false, BARRA),
        reg_lista('\u{E74C}', "Combinar botones y ocultar etiquetas", "", AVANZADO, "TaskbarGlomLevel", 0, &[("Siempre", 0), ("Cuando la barra está llena", 1), ("Nunca", 2)], BARRA),
        grupo("Varias pantallas"),
        reg_avisa('\u{E7F4}', "Mostrar la barra de tareas en todas las pantallas", "", AVANZADO, "MMTaskbarEnabled", true, BARRA),
        reg_lista('\u{E7F4}', "Al usar varias, mostrar los botones en", "", AVANZADO, "MMTaskbarMode", 0, &[("Todas las barras", 0), ("La principal y donde está la ventana", 1), ("Donde está la ventana", 2)], BARRA),
        reg_lista('\u{E74C}', "Combinar botones en las otras barras", "", AVANZADO, "MMTaskbarGlomLevel", 0, &[("Siempre", 0), ("Cuando la barra está llena", 1), ("Nunca", 2)], BARRA),
    ]
}

// ---------- fuentes ----------

fn carpeta_de_fuentes_propias() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Microsoft\Windows\Fonts"))
}

fn avisar_fuentes() {
    if !cambios::en_prueba() {
        unsafe {
            let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_FONTCHANGE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, None);
        }
    }
}

/// Instala las fuentes para este usuario, sin permisos.
fn instalar(archivos: Vec<PathBuf>) {
    let Some(destino) = carpeta_de_fuentes_propias() else { return };
    for a in archivos {
        let Some(nombre) = a.file_name() else { continue };
        let ruta = destino.join(nombre);
        let etiqueta = format!("{} (TrueType)", a.file_stem().unwrap_or_default().to_string_lossy());
        let copiada = cambios::aplicar(&format!("fuente:{}", ruta.display()), 1, || {
            std::fs::create_dir_all(&destino).is_ok() && std::fs::copy(&a, &ruta).is_ok() && unsafe { AddFontResourceW(&HSTRING::from(ruta.as_path())) } > 0
        });
        if copiada {
            cambios::poner_texto(Raiz::Usuario, FUENTES, &etiqueta, &ruta.to_string_lossy());
        }
    }
    avisar_fuentes();
}

fn desinstalar(etiqueta: String, ruta: PathBuf) {
    if !shell::preguntar(crate::hwnd(), "Configuración", &format!("¿Desinstalar la fuente \"{etiqueta}\"?"), "Se borra el archivo de la fuente de tu usuario.", "Desinstalar") {
        return;
    }
    cambios::aplicar(&format!("fuente:quitar:{etiqueta}"), 1, || unsafe {
        let _ = RemoveFontResourceW(&HSTRING::from(ruta.as_path()));
        let _ = std::fs::remove_file(&ruta);
        true
    });
    cambios::borrar_valor(Raiz::Usuario, FUENTES, &etiqueta);
    avisar_fuentes();
}

fn fuentes() -> Vec<Fila> {
    let mut f = vec![boton('\u{E710}', "Agregar fuentes", "Archivos .ttf, .otf o .ttc", "Examinar", || {
        let a = shell::elegir_archivos(crate::hwnd(), &[("Fuentes", "*.ttf;*.otf;*.ttc")], true);
        if !a.is_empty() {
            instalar(a);
        }
    })];
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("Fonts");
    for (raiz, titulo) in [(Raiz::Usuario, "Instaladas para vos"), (Raiz::Equipo, "Instaladas en el equipo")] {
        let mut nombres = cambios::nombres(raiz, FUENTES);
        nombres.sort_by_key(|n| n.to_lowercase());
        if nombres.is_empty() {
            continue;
        }
        f.push(grupo(format!("{titulo} ({})", nombres.len())));
        for n in nombres {
            let archivo = cambios::leer_texto(raiz, FUENTES, &n).unwrap_or_default();
            let ruta = if archivo.contains('\\') { PathBuf::from(&archivo) } else { windows.join(&archivo) };
            let bonito = n.trim_end_matches(" (TrueType)").trim_end_matches(" (OpenType)").to_string();
            if raiz == Raiz::Usuario {
                let (etiqueta, r) = (n.clone(), ruta.clone());
                f.push(boton('\u{E8D2}', bonito, archivo, "Desinstalar", move || desinstalar(etiqueta.clone(), r.clone())));
            } else {
                let r = ruta.clone();
                f.push(boton('\u{E8D2}', bonito, "", "Ver", move || {
                    cambios::abrir_programa("fontview.exe", &format!("\"{}\"", r.display()));
                }));
            }
        }
    }
    f
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn los_tonos_van_de_claro_a_oscuro() {
        let t = super::tonos(0x0078D4);
        assert_eq!(t.len(), 32);
        let luz = |i: usize| u32::from(t[i * 4]) + u32::from(t[i * 4 + 1]) + u32::from(t[i * 4 + 2]);
        assert!((0..6).all(|i| luz(i) > luz(i + 1)));
        assert_eq!(&t[12..16], &[0x00, 0x78, 0xD4, 0xFF]);
        assert_eq!(super::abgr(0x0078D4), 0xFFD4_7800);
    }
}
