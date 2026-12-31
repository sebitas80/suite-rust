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
