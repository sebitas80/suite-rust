//! Juegos y Accesibilidad.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::personalizacion::{aplicar_tema, carpeta_de_recursos, temas_en};
use std::ffi::c_void;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const BARRA_DE_JUEGO: &str = r"Software\Microsoft\GameBar";
const CAPTURAS: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
const ACCESIBILIDAD: &str = r"Software\Microsoft\Accessibility";
const LUPA: &str = r"Software\Microsoft\ScreenMagnifier";
const FILTROS: &str = r"Software\Microsoft\ColorFiltering";
const PUNTEROS: &str = r"Control Panel\Cursors";
const ESQUEMAS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes";

pub fn juegos(id: &str) -> Vec<Fila> {
    match id {
        "juegos" => vec![original('\u{E7FC}', "Gráficos para juegos", "Qué placa usa cada juego y sincronización", "ms-settings:display-advancedgraphics")],
        "juegos/barra" => vec![
            reg('\u{E7FC}', "Permitir que el mando abra la Barra de juego", "Con el botón Xbox", BARRA_DE_JUEGO, "UseNexusForGameBarEnabled", true),
            boton('\u{E768}', "Abrir la Barra de juego", "También con Windows+G", "Abrir", || {
                cambios::abrir_programa("ms-gamebar:", "");
            }),
            original('\u{E765}', "Atajos de la Barra de juego", "", "ms-settings:gaming-gamebar"),
        ],
        "juegos/capturas" => capturas(),
        "juegos/modo" => vec![reg('\u{EC4A}', "Modo de juego", "Da prioridad al juego y frena actualizaciones y avisos mientras jugás", BARRA_DE_JUEGO, "AutoGameModeEnabled", true)],
        _ => Vec::new(),
    }
}

fn capturas() -> Vec<Fila> {
    let carpeta = std::env::var_os("USERPROFILE").map(|u| std::path::PathBuf::from(u).join(r"Videos\Captures"));
    let mut f = vec![
        reg('\u{E714}', "Permitir capturas y grabaciones de juegos", "", CAPTURAS, "AppCaptureEnabled", true),
        reg('\u{E81C}', "Grabar lo que pasó", "Graba de fondo para guardar los últimos momentos", CAPTURAS, "HistoricalCaptureEnabled", false),
        reg_lista('\u{E916}', "Cuánto guardar", "", CAPTURAS, "HistoricalBufferLength", 30, &[("15 segundos", 15), ("30 segundos", 30), ("1 minuto", 60), ("5 minutos", 300), ("10 minutos", 600)], ""),
        reg('\u{E767}', "Grabar el audio del juego", "", CAPTURAS, "AudioCaptureEnabled", true),
        reg('\u{E720}', "Grabar también el micrófono", "", CAPTURAS, "MicrophoneCaptureEnabled", false),
        reg('\u{E962}', "Grabar el puntero del mouse", "", CAPTURAS, "CursorCaptureEnabled", true),
        reg_lista('\u{E916}', "Cuadros por segundo", "", CAPTURAS, "VideoEncodingFrameRateMode", 0, &[("30", 0), ("60", 1)], ""),
    ];
    if let Some(c) = carpeta {
        f.push(boton('\u{E8B7}', "Carpeta de las capturas", c.display().to_string(), "Abrir", move || {
            cambios::abrir_programa("explorer.exe", &format!("\"{}\"", c.display()));
        }));
    }
    f
}

pub fn accesibilidad(id: &str) -> Vec<Fila> {
    match id {
        "accesibilidad" => Vec::new(),
        "accesibilidad/texto" => texto_grande(),
        "accesibilidad/efectos" => efectos(),
        "accesibilidad/puntero" => puntero(),
        "accesibilidad/cursor" => cursor_de_texto(),
        "accesibilidad/lupa" => lupa(),
        "accesibilidad/filtros" => filtros(),
        "accesibilidad/contraste" => contraste(),
        "accesibilidad/narrador" => vec![
            boton('\u{E720}', "Narrador", "Lee en voz alta lo que hay en pantalla (Windows+Ctrl+Entrar)", "Abrir", || {
                cambios::abrir_programa("narrator.exe", "");
            }),
            original('\u{E713}', "Voz, verbosidad y teclas del Narrador", "", "ms-settings:easeofaccess-narrator"),
        ],
        "accesibilidad/audio" => audio(),
        "accesibilidad/subtitulos" => vec![
            boton('\u{E7F0}', "Subtítulos en vivo", "Escribe en pantalla lo que se oye (Windows+Ctrl+L)", "Abrir", || {
                cambios::abrir_programa("LiveCaptions.exe", "");
            }),
            original('\u{E8D2}', "Estilo de los subtítulos", "Tamaño, color y fondo", "ms-settings:easeofaccess-closedcaptioning"),
        ],
        "accesibilidad/teclado" => teclado(),
        "accesibilidad/mouse" => teclas_de_mouse(),
        "accesibilidad/ojos" => vec![original('\u{E7B3}', "Control ocular", "Necesita un dispositivo de seguimiento de la vista", "ms-settings:easeofaccess-eyecontrol")],
        _ => Vec::new(),
    }
}

fn texto_grande() -> Vec<Fila> {
    let v = cambios::leer_u32(Raiz::Usuario, ACCESIBILIDAD, "TextScaleFactor").unwrap_or(100).clamp(100, 225);
    vec![
        deslizador('\u{E8E9}', "Tamaño del texto", "Se aplica al volver a iniciar sesión", (100, 225), v as i32, " %", |v| {
            cambios::poner_u32(Raiz::Usuario, ACCESIBILIDAD, "TextScaleFactor", v as u32);
        }),
        original('\u{E713}', "Aplicarlo enseguida", "Desde la Configuración de Windows", "ms-settings:easeofaccess-display"),
    ]
}

const DURACIONES: [(&str, u32); 6] = [("5 segundos", 5), ("7 segundos", 7), ("15 segundos", 15), ("30 segundos", 30), ("1 minuto", 60), ("5 minutos", 300)];

fn efectos() -> Vec<Fila> {
    let animaciones = cambios::spi_numero(SPI_GETCLIENTAREAANIMATION) != 0;
    let duracion = cambios::spi_numero(SPI_GETMESSAGEDURATION);
    vec![
        interruptor('\u{E9CA}', "Efectos de animación", "Ventanas que se deslizan y se desvanecen", animaciones, |si| {
            cambios::spi_poner(SPI_SETCLIENTAREAANIMATION, 0, usize::from(si), u32::from(si));
        }),
        reg_avisa('\u{E7B3}', "Efectos de transparencia", "", r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", true, "ImmersiveColorSet"),
        reg_con('\u{E8CB}', "Mostrar siempre las barras de desplazamiento", "", r"Control Panel\Accessibility", "DynamicScrollbars", (0, 1), false, "Accessibility"),
        lista('\u{EA8F}', "Cerrar las notificaciones después de", "", DURACIONES.iter().map(|d| d.0.to_string()).collect(), DURACIONES.iter().position(|d| d.1 == duracion), |i| {
            let s = DURACIONES[i].1;
            cambios::spi_poner(SPI_SETMESSAGEDURATION, 0, s as usize, s);
        }),
    ]
}

/// Los punteros de un esquema, en el orden en que Windows los guarda.
const PARTES: [&str; 17] = ["Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person"];

/// Que Windows vuelva a leer los punteros del registro.
fn recargar_punteros() {
    cambios::aplicar("spi:cursores", 1, || unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE).is_ok() });
}

fn puntero() -> Vec<Fila> {
    let tamano = cambios::leer_u32(Raiz::Usuario, ACCESIBILIDAD, "CursorSize").unwrap_or(1).clamp(1, 15);
    let esquemas = cambios::nombres(Raiz::Equipo, ESQUEMAS);
    let actual = cambios::leer_texto(Raiz::Usuario, PUNTEROS, "").unwrap_or_default();
    // El de fábrica se guarda con su nombre traducido: se reconoce por la flecha.
    let flecha = cambios::leer_texto(Raiz::Usuario, PUNTEROS, "Arrow").unwrap_or_default();
    let archivo = |r: &str| r.rsplit('\\').next().unwrap_or(r).to_lowercase();
    let elegido = esquemas.iter().position(|e| *e == actual).or_else(|| {
        esquemas.iter().position(|e| {
            let esquema = cambios::leer_texto(Raiz::Equipo, ESQUEMAS, e).unwrap_or_default();
            !flecha.is_empty() && esquema.split(',').next().is_some_and(|p| archivo(p) == archivo(&flecha))
        })
    });
    let nombres = esquemas.clone();
    let mut f = vec![deslizador('\u{E962}', "Tamaño del puntero", "", (1, 15), tamano as i32, "", |v| {
        cambios::poner_u32(Raiz::Usuario, ACCESIBILIDAD, "CursorSize", v as u32);
        // La acción 0x2029 cambia el tamaño enseguida (es la que usa la Configuración).
        let pixeles = 32 + (v as usize - 1) * 16;
        cambios::aplicar("spi:tamano-puntero", pixeles, || unsafe {
            SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x2029), 0, Some(pixeles as *mut c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok()
        });
    })];
    if !esquemas.is_empty() {
        f.push(lista('\u{E8B0}', "Estilo del puntero", "", esquemas, elegido, move |i| {
            let esquema = cambios::leer_texto(Raiz::Equipo, ESQUEMAS, &nombres[i]).unwrap_or_default();
            cambios::poner_texto(Raiz::Usuario, PUNTEROS, "", &nombres[i]);
            for (parte, ruta) in PARTES.iter().zip(esquema.split(',')) {
                cambios::poner_texto(Raiz::Usuario, PUNTEROS, parte, ruta);
            }
            recargar_punteros();
        }));
    }
    f.push(original('\u{E790}', "Color del puntero", "Blanco, negro, invertido o de color", "ms-settings:easeofaccess-mousepointer"));
    f.push(crate::filas::pagina('\u{E962}', "Velocidad y botones del mouse", "", "dispositivos/mouse"));
    f
}

fn cursor_de_texto() -> Vec<Fila> {
    let grosor = cambios::spi_numero(SPI_GETCARETWIDTH).clamp(1, 20);
    vec![
        deslizador('\u{E933}', "Grosor del cursor de texto", "", (1, 20), grosor as i32, "", |v| {
            cambios::spi_poner(SPI_SETCARETWIDTH, 0, v as usize, v as u32);
        }),
        original('\u{E933}', "Indicador del cursor de texto", "Una marca de color alrededor del cursor", "ms-settings:easeofaccess-cursor"),
        crate::filas::pagina('\u{E765}', "Parpadeo del cursor", "En Teclado", "dispositivos/teclado"),
    ]
}

fn lupa() -> Vec<Fila> {
    vec![
        boton('\u{E8A3}', "Lupa", "Windows y el signo + para abrirla; Windows+Esc para cerrarla", "Abrir", || {
            cambios::abrir_programa("magnify.exe", "");
        }),
        reg_lista('\u{E8A3}', "Vista", "", LUPA, "MagnificationMode", 2, &[("Acoplada", 1), ("Pantalla completa", 2), ("Lente", 3)], ""),
        reg_lista('\u{E71E}', "Nivel de zoom", "", LUPA, "Magnification", 200, &[("100 %", 100), ("150 %", 150), ("200 %", 200), ("300 %", 300), ("400 %", 400), ("600 %", 600), ("800 %", 800)], ""),
        reg_lista('\u{E710}', "Cuánto cambia cada vez", "", LUPA, "ZoomIncrement", 100, &[("5 %", 5), ("10 %", 10), ("25 %", 25), ("50 %", 50), ("100 %", 100), ("200 %", 200)], ""),
        reg('\u{E962}', "Seguir el puntero del mouse", "", LUPA, "FollowMouse", true),
        reg('\u{E765}', "Seguir el foco del teclado", "", LUPA, "FollowFocus", true),
        reg('\u{E933}', "Seguir el cursor de texto", "", LUPA, "FollowCaret", true),
        reg('\u{E793}', "Invertir los colores", "", LUPA, "Invert", false),
    ]
}

fn filtros() -> Vec<Fila> {
    vec![
        original('\u{E790}', "Activar el filtro de color", "Desde la Configuración de Windows", "ms-settings:easeofaccess-colorfilter"),
        reg_lista('\u{E790}', "Filtro", "", FILTROS, "FilterType", 0, &[("Escala de grises", 0), ("Invertido", 1), ("Grises invertidos", 2), ("Deuteranopia (rojo-verde)", 3), ("Protanopia (rojo-verde)", 4), ("Tritanopia (azul-amarillo)", 5)], ""),
        reg('\u{E765}', "Atajo de teclado para el filtro", "Windows+Ctrl+C lo prende y lo apaga", FILTROS, "HotkeyEnabled", false),
    ]
}

fn contraste() -> Vec<Fila> {
    let mut actual = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    cambios::spi_leer(SPI_GETHIGHCONTRAST, size_of::<HIGHCONTRASTW>() as u32, &mut actual);
    let activo = actual.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0;
    let mut f = vec![valor('\u{E793}', "Tema de contraste", if activo { "Activado" } else { "Ninguno" })];
    for (nombre, ruta) in temas_en(&carpeta_de_recursos("Ease of Access Themes")) {
        f.push(boton('\u{E793}', nombre, "", "Aplicar", move || aplicar_tema(&ruta)));
    }
    let normal = carpeta_de_recursos("Themes").join("aero.theme");
    f.push(boton('\u{E771}', "Sin contraste", "Vuelve al tema de Windows", "Aplicar", move || aplicar_tema(&normal)));
    f
}

fn audio() -> Vec<Fila> {
    let mut s = SOUNDSENTRYW { cbSize: size_of::<SOUNDSENTRYW>() as u32, ..Default::default() };
    cambios::spi_leer(SPI_GETSOUNDSENTRY, size_of::<SOUNDSENTRYW>() as u32, &mut s);
    let efecto = if s.dwFlags.0 & SSF_SOUNDSENTRYON.0 == 0 { 0 } else { s.iWindowsEffect.0 };
    let efecto = cambios::spi_falso(SPI_GETSOUNDSENTRY).and_then(|v| v.parse().ok()).unwrap_or(efecto);
    vec![
        reg_con('\u{E767}', "Audio mono", "Junta el canal izquierdo y el derecho", r"Software\Microsoft\Multimedia\Audio", "AccessibilityMonoMixState", (1, 0), false, "Audio"),
        lista('\u{E7F4}', "Avisos visuales de sonido", "Destellar la pantalla cuando suena un aviso", textos(&["Ninguno", "La barra de título", "La ventana activa", "Toda la pantalla"]), Some(efecto.min(3) as usize), move |i| {
            let mut n = s;
            n.iWindowsEffect = SOUNDSENTRY_WINDOWS_EFFECT(i as u32);
            n.dwFlags = if i == 0 { SOUNDSENTRY_FLAGS(n.dwFlags.0 & !SSF_SOUNDSENTRYON.0) } else { SOUNDSENTRY_FLAGS(n.dwFlags.0 | SSF_SOUNDSENTRYON.0) };
            cambios::spi_estructura(SPI_SETSOUNDSENTRY, size_of::<SOUNDSENTRYW>() as u32, &mut n, i);
        }),
        crate::filas::pagina('\u{E767}', "Volumen y dispositivos", "", "sistema/sonido"),
    ]
}

/// Un interruptor sobre el bit `marca` de una de las estructuras de accesibilidad.
fn bit<T: ConTamano + 'static>(icono: char, titulo: &str, detalle: &str, acciones: (SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_ACTION), marca: u32, campo: fn(&mut T) -> &mut u32) -> Fila {
    let (lee, escribe) = acciones;
    let mut s = T::nueva();
    cambios::spi_leer(lee, size_of::<T>() as u32, &mut s);
    if let Some(v) = cambios::spi_falso(lee).and_then(|v| v.parse().ok()) {
        *campo(&mut s) = v;
    }
    let si = *campo(&mut s) & marca != 0;
    interruptor(icono, titulo, detalle, si, move |si| {
        let mut n = s;
        let c = campo(&mut n);
        *c = if si { *c | marca } else { *c & !marca };
        let marcas = *c;
        cambios::spi_estructura(escribe, size_of::<T>() as u32, &mut n, marcas);
    })
}

/// Las estructuras de accesibilidad empiezan diciendo cuánto miden.
trait ConTamano: Copy + Default {
    fn nueva() -> Self;
}

macro_rules! con_tamano {
    ($($t:ty),*) => {$(
        impl ConTamano for $t {
            fn nueva() -> Self {
                Self { cbSize: size_of::<Self>() as u32, ..Default::default() }
            }
        }
    )*};
}
con_tamano!(STICKYKEYS, FILTERKEYS, TOGGLEKEYS, MOUSEKEYS);

fn teclado() -> Vec<Fila> {
    const PEGAJOSAS: (SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_ACTION) = (SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS);
    const DE_FILTRO: (SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_ACTION) = (SPI_GETFILTERKEYS, SPI_SETFILTERKEYS);
    const DE_ALTERNANCIA: (SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_ACTION) = (SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS);
    // 1 = encendida; 4 = tiene atajo.
    let marcas_pegajosas: fn(&mut STICKYKEYS) -> &mut u32 = |s| &mut s.dwFlags.0;
    let marcas_de_filtro: fn(&mut FILTERKEYS) -> &mut u32 = |s| &mut s.dwFlags;
    let marcas_de_alternancia: fn(&mut TOGGLEKEYS) -> &mut u32 = |s| &mut s.dwFlags;
    let cues = cambios::spi_numero(SPI_GETKEYBOARDCUES) != 0;
    vec![
        bit('\u{E765}', "Teclas especiales", "Pulsar Ctrl, Alt, Mayús y Windows de a una", PEGAJOSAS, 1, marcas_pegajosas),
        bit('\u{E765}', "Atajo para las teclas especiales", "Pulsar Mayús cinco veces", PEGAJOSAS, 4, marcas_pegajosas),
        bit('\u{E916}', "Teclas de filtro", "Ignora las pulsaciones muy cortas o repetidas", DE_FILTRO, 1, marcas_de_filtro),
        bit('\u{E916}', "Atajo para las teclas de filtro", "Mantener Mayús derecha ocho segundos", DE_FILTRO, 4, marcas_de_filtro),
        bit('\u{E767}', "Teclas de alternancia", "Un sonido al tocar Bloq Mayús, Bloq Num o Bloq Despl", DE_ALTERNANCIA, 1, marcas_de_alternancia),
        bit('\u{E767}', "Atajo para las teclas de alternancia", "Mantener Bloq Num cinco segundos", DE_ALTERNANCIA, 4, marcas_de_alternancia),
        interruptor('\u{E8E9}', "Subrayar las teclas de acceso", "La letra que se usa con Alt en los menús", cues, |si| {
            cambios::spi_poner(SPI_SETKEYBOARDCUES, 0, usize::from(si), u32::from(si));
        }),
        reg('\u{E7B3}', "La tecla Impr Pant abre Recortes", "", r"Control Panel\Keyboard", "PrintScreenKeyForSnippingEnabled", true),
        boton('\u{E765}', "Teclado en pantalla", "Escribir con el mouse o tocando", "Abrir", || {
            cambios::abrir_programa("osk.exe", "");
        }),
    ]
}

fn teclas_de_mouse() -> Vec<Fila> {
    const ACCIONES: (SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_ACTION) = (SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS);
    let marcas: fn(&mut MOUSEKEYS) -> &mut u32 = |s| &mut s.dwFlags;
    vec![
        bit('\u{E962}', "Teclas de mouse", "Mover el puntero con el teclado numérico", ACCIONES, 1, marcas),
        bit('\u{E962}', "Atajo para las teclas de mouse", "Alt izquierdo + Mayús izquierdo + Bloq Num", ACCIONES, 4, marcas),
        bit('\u{E962}', "Usar Ctrl para ir más rápido y Mayús para ir más lento", "", ACCIONES, 0x40, marcas),
    ]
}
