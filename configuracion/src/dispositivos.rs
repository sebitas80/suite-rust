//! Bluetooth y dispositivos: Bluetooth, impresoras, cámaras, mouse, teclado, reproducción automática y USB.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use crate::{fondo, radios};
use kit::shell;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceClass, DeviceInformation, DeviceUnpairingResultStatus};
use windows::Devices::Radios::RadioKind;
use windows::Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W, SetDefaultPrinterW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, GetKeyboardLayoutList};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const IMPRESION: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Windows";
const REPRODUCCION: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "dispositivos" => vec![
            boton('\u{E710}', "Agregar dispositivo", "Bluetooth, pantallas inalámbricas y otros", "Agregar", || {
                cambios::abrir_programa("ms-settings-connectabledevices:devicediscovery", "");
            }),
            boton('\u{E950}', "Administrador de dispositivos", "Controladores y hardware", "Abrir", || {
                cambios::abrir_programa("devmgmt.msc", "");
            }),
            original('\u{E8EA}', "Teléfono móvil", "Vincular el teléfono con este equipo", "ms-settings:mobile-devices"),
            original('\u{EDFB}', "Lápiz y Windows Ink", "Si el equipo tiene lápiz", "ms-settings:pen"),
        ],
        "dispositivos/bluetooth" => bluetooth(),
        "dispositivos/impresoras" => impresoras(),
        "dispositivos/camaras" => camaras(),
        "dispositivos/mouse" => mouse(),
        "dispositivos/paneltactil" => vec![original('\u{EFA5}', "Panel táctil", "Toques, gestos de tres y cuatro dedos, sensibilidad", "ms-settings:devices-touchpad")],
        "dispositivos/teclado" => teclado(),
        "dispositivos/autoplay" => reproduccion_automatica(),
        "dispositivos/usb" => vec![
            reg('\u{E7BA}', "Avisar si hay problemas al conectar dispositivos USB", "", r"Software\Microsoft\Windows\Shell\USB", "NotifyOnUsbErrors", true),
            reg('\u{E945}', "Avisar si el equipo se carga despacio por USB", "", r"Software\Microsoft\Windows\Shell\USB", "NotifyOnWeakCharger", true),
            original('\u{ECF0}', "Ahorro de energía de USB", "Qué dispositivos pueden suspenderse", "ms-settings:usb"),
        ],
        _ => Vec::new(),
    }
}

// ---------- Bluetooth ----------

#[derive(Clone)]
struct Emparejado {
    id: String,
    nombre: String,
    conectado: bool,
}

static EMPAREJADOS: fondo::Guardado<Vec<Emparejado>> = fondo::Guardado::nuevo();

fn emparejados() -> windows::core::Result<Vec<Emparejado>> {
    let mut v: Vec<Emparejado> = Vec::new();
    let conectado = |s: windows::core::Result<BluetoothConnectionStatus>| s.is_ok_and(|s| s == BluetoothConnectionStatus::Connected);
    let clasicos = DeviceInformation::FindAllAsyncAqsFilter(&BluetoothDevice::GetDeviceSelectorFromPairingState(true)?)?.join()?;
    for d in clasicos {
        let id = d.Id()?;
        let si = conectado(BluetoothDevice::FromIdAsync(&id).and_then(|o| o.join()).and_then(|b| b.ConnectionStatus()));
        v.push(Emparejado { id: id.to_string(), nombre: d.Name()?.to_string(), conectado: si });
    }
    let de_bajo_consumo = DeviceInformation::FindAllAsyncAqsFilter(&BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?)?.join()?;
    for d in de_bajo_consumo {
        let id = d.Id()?;
        let nombre = d.Name()?.to_string();
        if v.iter().any(|x| x.nombre == nombre) {
            continue;
        }
        let si = conectado(BluetoothLEDevice::FromIdAsync(&id).and_then(|o| o.join()).and_then(|b| b.ConnectionStatus()));
        v.push(Emparejado { id: id.to_string(), nombre, conectado: si });
    }
    v.sort_by_key(|x| (!x.conectado, x.nombre.to_lowercase()));
    Ok(v)
}

fn quitar(id: String, nombre: String) {
    if !shell::preguntar(crate::hwnd(), "Configuración", &format!("¿Quitar \"{nombre}\"?"), "Para volver a usarlo hay que emparejarlo de nuevo.", "Quitar") {
        return;
    }
    cambios::aplicar(&format!("bluetooth:quitar:{id}"), 1, || {
        fondo::en_otro_hilo(move || {
            let d = DeviceInformation::CreateFromIdAsync(&HSTRING::from(id))?.join()?;
            windows::core::Result::Ok(d.Pairing()?.UnpairAsync()?.join()?.Status()? == DeviceUnpairingResultStatus::Unpaired)
        })
        .is_some_and(|r| r.unwrap_or(false))
    });
    EMPAREJADOS.olvidar();
}

fn bluetooth() -> Vec<Fila> {
    let mut f = Vec::new();
    match radios::buscar(RadioKind::Bluetooth) {
        Some(a) => {
            let detalle = if a.bloqueada {
                "Apagado desde un botón del equipo".to_string()
            } else if a.encendida {
                format!("Se puede detectar como \"{}\"", crate::sistema::nombre_del_equipo())
            } else {
                String::new()
            };
            f.push(interruptor('\u{E702}', "Bluetooth", detalle, a.encendida, |si| {
                radios::poner(RadioKind::Bluetooth, si);
            }));
        }
        None => f.push(valor('\u{E702}', "Este equipo no tiene Bluetooth", "")),
    }
    f.push(boton('\u{E710}', "Agregar dispositivo", "Auriculares, mandos, teclados, pantallas…", "Agregar", || {
        cambios::abrir_programa("ms-settings-connectabledevices:devicediscovery", "");
        EMPAREJADOS.olvidar();
    }));
    f.push(grupo("Dispositivos emparejados"));
    match EMPAREJADOS.pedir(|| emparejados().unwrap_or_default()) {
        None => f.push(valor('\u{E895}', "Buscando…", "")),
        Some(v) if v.is_empty() => f.push(valor('\u{E702}', "No hay dispositivos emparejados", "")),
        Some(v) => {
            for d in v {
                let estado = if d.conectado { "Conectado" } else { "Sin conectar" };
                let (id, nombre) = (d.id.clone(), d.nombre.clone());
                f.push(boton('\u{E702}', d.nombre, estado, "Quitar", move || quitar(id.clone(), nombre.clone())));
            }
        }
    }
    f.push(boton('\u{E72C}', "Actualizar la lista", "", "Actualizar", || EMPAREJADOS.olvidar()));
    f.push(original('\u{E713}', "Más opciones de Bluetooth", "Iconos, avisos y detección", "ms-settings:bluetooth"));
    f
}

// ---------- impresoras ----------

fn impresoras_instaladas() -> Vec<String> {
    let banderas = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut bytes, mut cuantas) = (0u32, 0u32);
    unsafe {
        let _ = EnumPrintersW(banderas, PCWSTR::null(), 4, None, &mut bytes, &mut cuantas);
        if bytes == 0 {
            return Vec::new();
        }
        // Alineado a 8 para las estructuras que devuelve.
        let mut memoria = vec![0u64; bytes.div_ceil(8) as usize];
        let vista = std::slice::from_raw_parts_mut(memoria.as_mut_ptr().cast::<u8>(), bytes as usize);
        if EnumPrintersW(banderas, PCWSTR::null(), 4, Some(vista), &mut bytes, &mut cuantas).is_err() {
            return Vec::new();
        }
        let todas = std::slice::from_raw_parts(memoria.as_ptr().cast::<PRINTER_INFO_4W>(), cuantas as usize);
        todas.iter().filter_map(|p| p.pPrinterName.to_string().ok()).collect()
    }
}

fn impresora_predeterminada() -> String {
    if let Some(v) = cambios::falso("impresora") {
        return v;
    }
    let mut n = 1024u32;
    let mut t = vec![0u16; 1024];
    unsafe {
        let _ = GetDefaultPrinterW(Some(PWSTR(t.as_mut_ptr())), &mut n);
    }
    de_ancho(&t)
}

fn printui(que: &str, nombre: &str) {
    cambios::abrir_programa("rundll32.exe", &format!("printui.dll,PrintUIEntry {que} /n \"{nombre}\""));
}

fn impresoras() -> Vec<Fila> {
    let todas = impresoras_instaladas();
    let elegida = impresora_predeterminada();
    let administra = cambios::leer_u32(Raiz::Usuario, IMPRESION, "LegacyDefaultPrinterMode") != Some(1);
    let mut f = vec![
        boton('\u{E710}', "Agregar impresora o escáner", "", "Agregar", || {
            cambios::abrir_programa("ms-settings:printers", "");
        }),
        reg_con('\u{E749}', "Que Windows elija la impresora predeterminada", "La que se usó por última vez", IMPRESION, "LegacyDefaultPrinterMode", (0, 1), true, ""),
    ];
    if !todas.is_empty() && !administra {
        let nombres = todas.clone();
        f.push(lista('\u{E749}', "Impresora predeterminada", "", todas.clone(), todas.iter().position(|t| *t == elegida), move |i| {
            let n = nombres[i].clone();
            cambios::aplicar("impresora", n.clone(), || unsafe { SetDefaultPrinterW(&HSTRING::from(n)).as_bool() });
        }));
    }
    if todas.is_empty() {
        f.push(valor('\u{E749}', "No hay impresoras instaladas", ""));
    }
    for n in todas {
        let predeterminada = if n == elegida { " · predeterminada" } else { "" };
        f.push(grupo(format!("{n}{predeterminada}")));
        let m = n.clone();
        f.push(boton('\u{E8A0}', "Cola de impresión", "", "Abrir", move || printui("/o", &m)));
        let m = n.clone();
        f.push(boton('\u{E713}', "Preferencias de impresión", "Papel, calidad, doble faz", "Abrir", move || printui("/e", &m)));
        let m = n.clone();
        f.push(boton('\u{E946}', "Propiedades de la impresora", "Controlador, puertos, permisos", "Abrir", move || printui("/p", &m)));
        let m = n.clone();
        f.push(boton('\u{E749}', "Imprimir una página de prueba", "", "Imprimir", move || printui("/k", &m)));
        f.push(boton('\u{E74D}', "Quitar impresora", "", "Quitar", move || {
            if shell::preguntar(crate::hwnd(), "Configuración", &format!("¿Quitar \"{n}\"?"), "Se puede volver a agregar después.", "Quitar") {
                printui("/dl", &n);
            }
        }));
    }
    f
}

// ---------- cámaras ----------

static CAMARAS: fondo::Guardado<Vec<String>> = fondo::Guardado::nuevo();

fn camaras() -> Vec<Fila> {
    let v = CAMARAS.pedir(|| {
        let mut v = Vec::new();
        if let Ok(todas) = DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::VideoCapture).and_then(|o| o.join()) {
            for d in todas {
                v.extend(d.Name().map(|n| n.to_string()));
            }
        }
        v
    });
    let mut f = match v {
        None => vec![valor('\u{E895}', "Buscando…", "")],
        Some(v) if v.is_empty() => vec![valor('\u{E722}', "No hay cámaras conectadas", "")],
        Some(v) => v.into_iter().map(|n| original('\u{E722}', n, "Brillo, contraste y efectos", "ms-settings:camera")).collect(),
    };
    f.push(boton('\u{E72C}', "Actualizar la lista", "", "Actualizar", || CAMARAS.olvidar()));
    f.push(pagina_de_permiso("webcam", "Qué aplicaciones pueden usar la cámara"));
    f
}

fn pagina_de_permiso(permiso: &str, titulo: &str) -> Fila {
    crate::filas::pagina('\u{E72E}', titulo, "En Privacidad", format!("privacidad/permisos/{permiso}"))
}

// ---------- mouse ----------

/// El valor puesto en una prueba con la acción que escribe.
fn puesto(escribe: SYSTEM_PARAMETERS_INFO_ACTION) -> Option<u32> {
    cambios::falso(&format!("spi:{}", escribe.0 - 1)).and_then(|v| v.parse().ok())
}

fn interruptor_spi(icono: char, titulo: &str, lee: SYSTEM_PARAMETERS_INFO_ACTION, escribe: SYSTEM_PARAMETERS_INFO_ACTION) -> Fila {
    interruptor(icono, titulo, "", cambios::spi_numero(lee) != 0, move |si| {
        cambios::spi_poner(escribe, 0, usize::from(si), u32::from(si));
    })
}

fn mouse() -> Vec<Fila> {
    let cambiados = puesto(SPI_SETMOUSEBUTTONSWAP).map_or_else(|| unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0, |v| v != 0);
    let velocidad = cambios::spi_numero(SPI_GETMOUSESPEED) as i32;
    let mut precision = [0i32; 3];
    cambios::spi_leer(SPI_GETMOUSE, 0, &mut precision);
    if let Some(v) = cambios::spi_falso(SPI_GETMOUSE) {
        precision[2] = v.parse().unwrap_or(precision[2]);
    }
    let lineas = cambios::spi_numero(SPI_GETWHEELSCROLLLINES);
    let columnas = cambios::spi_numero(SPI_GETWHEELSCROLLCHARS);
    let doble = puesto(SPI_SETDOUBLECLICKTIME).unwrap_or_else(|| unsafe { GetDoubleClickTime() });
    let rueda_abajo = cambios::spi_numero(SPI_GETMOUSEWHEELROUTING) != 0;
    let pantallazo = lineas == u32::MAX;
    vec![
        lista('\u{E962}', "Botón principal", "", textos(&["Izquierdo", "Derecho"]), Some(usize::from(cambiados)), |i| {
            cambios::spi_poner(SPI_SETMOUSEBUTTONSWAP, i as u32, 0, i as u32);
        }),
        deslizador('\u{E962}', "Velocidad del puntero", "", (1, 20), velocidad.clamp(1, 20), "", |v| {
            cambios::spi_poner(SPI_SETMOUSESPEED, 0, v as usize, v as u32);
        }),
        interruptor('\u{E8B0}', "Mejorar la precisión del puntero", "Acelera el puntero según la rapidez del movimiento", precision[2] != 0, move |si| {
            let mut p = precision;
            (p[0], p[1], p[2]) = if si { (6, 10, 1) } else { (0, 0, 0) };
            let acelera = p[2];
            cambios::spi_estructura(SPI_SETMOUSE, 0, &mut p, acelera);
        }),
        lista('\u{E8CB}', "La rueda desplaza", "", textos(&["Varias líneas a la vez", "Una pantalla a la vez"]), Some(usize::from(pantallazo)), |i| {
            let n = if i == 1 { u32::MAX } else { 3 };
            cambios::spi_poner(SPI_SETWHEELSCROLLLINES, n, 0, n);
        }),
        deslizador('\u{E8CB}', "Líneas por paso de la rueda", "", (1, 30), if pantallazo { 3 } else { lineas as i32 }, "", |v| {
            cambios::spi_poner(SPI_SETWHEELSCROLLLINES, v as u32, 0, v as u32);
        }),
        deslizador('\u{E8AB}', "Columnas por paso horizontal", "", (1, 30), columnas as i32, "", |v| {
            cambios::spi_poner(SPI_SETWHEELSCROLLCHARS, v as u32, 0, v as u32);
        }),
        interruptor('\u{E7C4}', "Desplazar las ventanas inactivas al pasar el puntero", "", rueda_abajo, |si| {
            // 0: a la ventana activa; 2: a la que está bajo el puntero.
            let mut v: u32 = if si { 2 } else { 0 };
            cambios::spi_estructura(SPI_SETMOUSEWHEELROUTING, 0, &mut v, if si { 2 } else { 0 });
        }),
        deslizador('\u{E916}', "Tiempo para el doble clic", "Cuánto puede pasar entre los dos clics", (200, 900), doble as i32, " ms", |v| {
            cambios::spi_poner(SPI_SETDOUBLECLICKTIME, v as u32, 0, v as u32);
        }),
        interruptor_spi('\u{E8E6}', "Mostrar dónde está el puntero al pulsar Ctrl", SPI_GETMOUSESONAR, SPI_SETMOUSESONAR),
        interruptor('\u{E8FB}', "Llevar el puntero al botón predeterminado", "En los cuadros de diálogo", cambios::spi_numero(SPI_GETSNAPTODEFBUTTON) != 0, |si| {
            cambios::spi_poner(SPI_SETSNAPTODEFBUTTON, u32::from(si), 0, u32::from(si));
        }),
        boton('\u{E713}', "Opciones adicionales del mouse", "Punteros, rueda y hardware", "Abrir", || {
            cambios::abrir_programa("control.exe", "main.cpl");
        }),
        crate::filas::pagina('\u{E962}', "Tamaño y color del puntero", "En Accesibilidad", "accesibilidad/puntero"),
    ]
}

// ---------- teclado ----------

fn distribuciones() -> Vec<String> {
    let n = unsafe { GetKeyboardLayoutList(None) }.max(0) as usize;
    let mut v = vec![Default::default(); n];
    unsafe { GetKeyboardLayoutList(Some(&mut v)) };
    v.iter()
        .map(|h| {
            let idioma = (h.0 as usize & 0xFFFF) as u32;
            let mut nombre = [0u16; 128];
            unsafe {
                windows::Win32::Globalization::GetLocaleInfoW(idioma, windows::Win32::Globalization::LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut nombre));
            }
            de_ancho(&nombre)
        })
        .collect()
}

fn teclado() -> Vec<Fila> {
    let demora = cambios::spi_numero(SPI_GETKEYBOARDDELAY).min(3) as i32;
    let repeticion = cambios::spi_numero(SPI_GETKEYBOARDSPEED).min(31) as i32;
    let parpadeo = cambios::falso("parpadeo").and_then(|v| v.parse().ok()).unwrap_or_else(|| unsafe { GetCaretBlinkTime() });
    let parpadeos: [(&str, u32); 6] = [("Muy rápido", 200), ("Rápido", 350), ("Normal", 530), ("Lento", 800), ("Muy lento", 1200), ("Sin parpadeo", u32::MAX)];
    let mut f = vec![
        deslizador('\u{E916}', "Demora antes de repetir", "0 es la más corta", (0, 3), demora, "", |v| {
            cambios::spi_poner(SPI_SETKEYBOARDDELAY, v as u32, 0, v as u32);
        }),
        deslizador('\u{E765}', "Velocidad de repetición", "Al dejar una tecla apretada", (0, 31), repeticion, "", |v| {
            cambios::spi_poner(SPI_SETKEYBOARDSPEED, v as u32, 0, v as u32);
        }),
        lista('\u{E933}', "Parpadeo del cursor de texto", "", parpadeos.iter().map(|p| p.0.to_string()).collect(), parpadeos.iter().position(|p| p.1 == parpadeo), move |i| {
            let v = parpadeos[i].1;
            cambios::aplicar("parpadeo", v, || unsafe { SetCaretBlinkTime(v).is_ok() });
        }),
        reg('\u{E7B3}', "La tecla Impr Pant abre Recortes", "Para capturar una parte de la pantalla", r"Control Panel\Keyboard", "PrintScreenKeyForSnippingEnabled", true),
        grupo("Distribuciones instaladas"),
    ];
    f.extend(distribuciones().into_iter().map(|n| valor('\u{E765}', n, "")));
    f.push(original('\u{E710}', "Agregar o quitar distribuciones", "En Idioma y región", "ms-settings:regionlanguage"));
    f.push(original('\u{E765}', "Teclado táctil", "Tamaño, tema y cuándo aparece", "ms-settings:devices-touchkeyboard"));
    f.push(crate::filas::pagina('\u{E776}', "Teclas especiales y de filtro", "En Accesibilidad", "accesibilidad/teclado"));
    f
}

// ---------- reproducción automática ----------

fn accion_al_conectar(icono: char, titulo: &str, evento: &'static str) -> Fila {
    const ACCIONES: [(&str, &str); 4] = [
        ("Preguntar qué hacer", "MSPromptEachTime"),
        ("No hacer nada", "MSTakeNoAction"),
        ("Abrir la carpeta", "MSOpenFolder"),
        ("Que decida Windows", ""),
    ];
    let ruta = format!(r"{REPRODUCCION}\UserChosenExecuteHandlers\{evento}");
    let actual = cambios::leer_texto(Raiz::Usuario, &ruta, "").unwrap_or_default();
    let elegida = ACCIONES.iter().position(|a| a.1 == actual);
    lista(icono, titulo, "", ACCIONES.iter().map(|a| a.0.to_string()).collect(), elegida, move |i| {
        cambios::poner_texto(Raiz::Usuario, &ruta, "", ACCIONES[i].1);
        let otra = format!(r"{REPRODUCCION}\EventHandlersDefaultSelection\{evento}");
        cambios::poner_texto(Raiz::Usuario, &otra, "", ACCIONES[i].1);
    })
}

fn reproduccion_automatica() -> Vec<Fila> {
    vec![
        reg_con('\u{E768}', "Reproducción automática", "Para todos los medios y dispositivos", REPRODUCCION, "DisableAutoplay", (0, 1), true, ""),
        accion_al_conectar('\u{E88E}', "Unidad extraíble", "StorageOnArrival"),
        accion_al_conectar('\u{E7F1}', "Tarjeta de memoria con fotos", r"CameraAlternate\ShowPicturesOnArrival"),
        original('\u{E713}', "Más opciones", "", "ms-settings:autoplay"),
    ]
}
