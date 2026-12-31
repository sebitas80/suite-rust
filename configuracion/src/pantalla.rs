//! Sistema › Pantalla: cada monitor con su brillo, escala, resolución, frecuencia y orientación.
use crate::cambios::{self, de_ancho};
use crate::filas::*;
use crate::{energia, fondo};
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, S_OK, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
use windows::core::{BOOL, HRESULT, HSTRING, PCWSTR, w};

const ESCALAS: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
const ORIENTACIONES: [&str; 4] = ["Horizontal", "Vertical", "Horizontal (volteada)", "Vertical (volteada)"];

fn dispositivo(i: u32) -> Option<DISPLAY_DEVICEW> {
    let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut d, 0).as_bool().then_some(d) }
}

/// Las placas de video.
pub fn adaptadores() -> Vec<String> {
    let mut v: Vec<String> = (0..).map_while(dispositivo).map(|d| de_ancho(&d.DeviceString)).collect();
    v.dedup();
    v
}

/// Un camino de la configuración de pantallas: qué dispositivo de dibujo va a qué monitor.
struct Camino {
    dispositivo: String,
    monitor: String,
    fuente: (windows::Win32::Foundation::LUID, u32),
    interno: bool,
}

fn caminos() -> Vec<Camino> {
    unsafe {
        let (mut n, mut m) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m).0 != 0 {
            return Vec::new();
        }
        let mut rutas = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
        let mut modos = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, rutas.as_mut_ptr(), &mut m, modos.as_mut_ptr(), None).0 != 0 {
            return Vec::new();
        }
        rutas.truncate(n as usize);
        rutas
            .iter()
            .map(|r| {
                let mut fuente = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                fuente.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&fuente) as u32, adapterId: r.sourceInfo.adapterId, id: r.sourceInfo.id };
                DisplayConfigGetDeviceInfo(&mut fuente.header);
                let mut destino = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                destino.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of_val(&destino) as u32, adapterId: r.targetInfo.adapterId, id: r.targetInfo.id };
                DisplayConfigGetDeviceInfo(&mut destino.header);
                Camino {
                    dispositivo: de_ancho(&fuente.viewGdiDeviceName),
                    monitor: de_ancho(&destino.monitorFriendlyDeviceName),
                    fuente: (r.sourceInfo.adapterId, r.sourceInfo.id),
                    interno: r.targetInfo.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
                }
            })
            .collect()
    }
}

// ---------- escala (no está documentada: es lo que hace la propia Configuración) ----------

#[repr(C)]
struct PedirEscala {
    cabeza: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    minima: i32,
    actual: i32,
    maxima: i32,
}

#[repr(C)]
struct PonerEscala {
    cabeza: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    relativa: i32,
}

/// (escalas posibles, la elegida, cuántos pasos hay de la menor a la recomendada)
fn escalas(c: &Camino) -> Option<(Vec<u32>, usize, i32)> {
    let mut p = PedirEscala { cabeza: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(-3), size: size_of::<PedirEscala>() as u32, adapterId: c.fuente.0, id: c.fuente.1 }, minima: 0, actual: 0, maxima: 0 };
    if unsafe { DisplayConfigGetDeviceInfo(&mut p.cabeza) } != 0 {
        return None;
    }
    let recomendada = -p.minima;
    let cuantas = (recomendada + p.maxima + 1).clamp(0, ESCALAS.len() as i32) as usize;
    let mut actual = (recomendada + p.actual).clamp(0, cuantas as i32 - 1) as usize;
    if let Some(v) = cambios::falso(&format!("escala:{}", c.dispositivo)).and_then(|v| v.parse::<u32>().ok()) {
        actual = ESCALAS.iter().position(|&e| e == v).unwrap_or(actual);
    }
    Some((ESCALAS[..cuantas].to_vec(), actual, recomendada))
}

fn poner_escala(fuente: (windows::Win32::Foundation::LUID, u32), dispositivo: &str, i: usize, recomendada: i32) {
    cambios::aplicar(&format!("escala:{dispositivo}"), ESCALAS[i], || {
        let p = PonerEscala { cabeza: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(-4), size: size_of::<PonerEscala>() as u32, adapterId: fuente.0, id: fuente.1 }, relativa: i as i32 - recomendada };
        unsafe { DisplayConfigSetDeviceInfo(&p.cabeza) == 0 }
    });
}

// ---------- modo de la pantalla ----------

fn modo_vacio() -> DEVMODEW {
    DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() }
}

fn orientacion(m: &DEVMODEW) -> u32 {
    unsafe { m.Anonymous1.Anonymous2.dmDisplayOrientation.0 }
}

/// El modo actual (o el "puesto" en una prueba).
fn actual(dispositivo: &str) -> Option<DEVMODEW> {
    let mut m = modo_vacio();
    unsafe {
        if !EnumDisplaySettingsW(&HSTRING::from(dispositivo), ENUM_CURRENT_SETTINGS, &mut m).as_bool() {
            return None;
        }
    }
    if let Some(v) = cambios::falso(&format!("modo:{dispositivo}")) {
        let n: Vec<u32> = v.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
        if let [ancho, alto, hz, o] = n[..] {
            (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency) = (ancho, alto, hz);
            m.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(o);
        }
    }
    Some(m)
}

/// (ancho, alto, frecuencia) que acepta el monitor.
fn modos(dispositivo: &str) -> Vec<(u32, u32, u32)> {
    let nombre = HSTRING::from(dispositivo);
    let mut v = Vec::new();
    for i in 0.. {
        let mut m = modo_vacio();
        if !unsafe { EnumDisplaySettingsW(&nombre, ENUM_DISPLAY_SETTINGS_MODE(i), &mut m) }.as_bool() {
            break;
        }
        v.push((m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency));
    }
    v
}

fn cambiar(dispositivo: &str, m: &DEVMODEW) -> bool {
    let texto = format!("{}x{}@{} o{}", m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency, orientacion(m));
    cambios::aplicar(&format!("modo:{dispositivo}"), texto, || unsafe {
        let d = HSTRING::from(dispositivo);
        ChangeDisplaySettingsExW(&d, Some(m), None, CDS_TEST, None) == DISP_CHANGE_SUCCESSFUL && ChangeDisplaySettingsExW(&d, Some(m), None, CDS_UPDATEREGISTRY, None) == DISP_CHANGE_SUCCESSFUL
    })
}

/// Cambia el modo y, como Windows, vuelve al anterior si nadie confirma.
fn aplicar_modo(dispositivo: &str, mut nuevo: DEVMODEW) {
    let Some(antes) = actual(dispositivo) else { return };
    nuevo.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION;
    if !cambiar(dispositivo, &nuevo) {
        kit::shell::avisar_error(crate::hwnd(), "Configuración", "La pantalla no acepta ese modo", "No se cambió nada.");
        return;
    }
    if !confirmar(crate::hwnd()) {
        let mut antes = antes;
        antes.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION;
        cambiar(dispositivo, &antes);
    }
}

const ESPERA: usize = 15;

unsafe extern "system" fn contar(h: HWND, aviso: TASKDIALOG_NOTIFICATIONS, w: WPARAM, _: LPARAM, _: isize) -> HRESULT {
    if aviso == TDN_TIMER {
        let pasados = w.0 / 1000;
        unsafe {
            if pasados >= ESPERA {
                // Se acabó el tiempo: como si se pulsara "Revertir".
                SendMessageW(h, TDM_CLICK_BUTTON.0 as u32, Some(WPARAM(101)), None);
            } else {
                let texto = HSTRING::from(format!("Se vuelve a lo de antes en {} segundos.", ESPERA - pasados));
                SendMessageW(h, TDM_SET_ELEMENT_TEXT.0 as u32, Some(WPARAM(TDE_CONTENT.0 as usize)), Some(LPARAM(texto.as_ptr() as isize)));
            }
        }
    }
    S_OK
}

/// "¿Conservar estos cambios?", con cuenta regresiva.
fn confirmar(padre: HWND) -> bool {
    let botones = [TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: w!("Conservar") }, TASKDIALOG_BUTTON { nButtonID: 101, pszButtonText: w!("Revertir") }];
    let dialogo = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: padre,
        dwFlags: TDF_CALLBACK_TIMER | TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: w!("Configuración"),
        pszMainInstruction: w!("¿Conservar estos cambios de pantalla?"),
        pszContent: w!("Se vuelve a lo de antes en 15 segundos."),
        cButtons: botones.len() as u32,
        pButtons: botones.as_ptr(),
        nDefaultButton: 101,
        pfCallback: Some(contar),
        ..Default::default()
    };
    let mut boton = 0;
    unsafe { TaskDialogIndirect(&dialogo, Some(&mut boton), None, None).is_ok() && boton == 100 }
}

// ---------- brillo ----------

fn hmonitor(dispositivo: &str) -> Option<HMONITOR> {
    unsafe extern "system" fn juntar(m: HMONITOR, _: HDC, _: *mut RECT, dato: LPARAM) -> BOOL {
        unsafe { (*(dato.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut todos: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(juntar), LPARAM(&mut todos as *mut _ as isize));
    }
    todos.into_iter().find(|&m| {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        unsafe { GetMonitorInfoW(m, &mut info.monitorInfo).as_bool() && de_ancho(&info.szDevice) == dispositivo }
    })
}

/// Habla con el monitor (DDC/CI) y le hace `f` al primero que haya detrás de este dispositivo.
fn con_monitor<T>(dispositivo: &str, f: impl FnOnce(windows::Win32::Foundation::HANDLE) -> Option<T>) -> Option<T> {
    let m = hmonitor(dispositivo)?;
    let mut n = 0u32;
    unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n) }.ok()?;
    let mut fisicos = vec![PHYSICAL_MONITOR::default(); n as usize];
    unsafe { GetPhysicalMonitorsFromHMONITOR(m, &mut fisicos) }.ok()?;
    let primero = fisicos.first().map(|p| p.hPhysicalMonitor);
    let r = primero.and_then(f);
    for p in fisicos {
        let h = p.hPhysicalMonitor;
        unsafe {
            let _ = DestroyPhysicalMonitor(h);
        }
    }
    r
}

/// (mínimo, actual, máximo) de un monitor que se deje preguntar.
fn brillo_externo(dispositivo: &str) -> Option<(u32, u32, u32)> {
    con_monitor(dispositivo, |h| {
        let (mut a, mut b, mut c) = (0, 0, 0);
        (unsafe { GetMonitorBrightness(h, &mut a, &mut b, &mut c) } != 0 && c > a).then_some((a, b, c))
    })
}

/// Preguntar tarda, así que se hace una vez y en otro hilo.
static BRILLOS: fondo::Guardado<Vec<(String, (u32, u32, u32))>> = fondo::Guardado::nuevo();

/// Un solo hilo escribe el brillo: si llegan muchos pedidos juntos, vale el último.
fn escritor() -> &'static Sender<(String, u32)> {
    static ESCRITOR: OnceLock<Sender<(String, u32)>> = OnceLock::new();
    ESCRITOR.get_or_init(|| {
        let (tx, rx) = channel::<(String, u32)>();
        std::thread::spawn(move || {
            while let Ok(mut p) = rx.recv() {
                while let Ok(q) = rx.try_recv() {
                    p = q;
                }
                con_monitor(&p.0, |h| Some(unsafe { SetMonitorBrightness(h, p.1) }));
            }
        });
        tx
    })
}

fn fila_brillo_externo(dispositivo: &str, (minimo, valor, maximo): (u32, u32, u32)) -> Fila {
    let d = dispositivo.to_string();
    let valor = cambios::falso(&format!("brillo:{d}")).and_then(|v| v.parse().ok()).unwrap_or(valor);
    deslizador('\u{E706}', "Brillo", "El del propio monitor", (minimo as i32, maximo as i32), valor as i32, "", move |v| {
        cambios::aplicar(&format!("brillo:{d}"), v, || escritor().send((d.clone(), v as u32)).is_ok());
    })
}

/// Qué se hace con varias pantallas (lo mismo que Windows+P).
fn proyectar() -> Fila {
    let actual = unsafe {
        let (mut n, mut m) = (0u32, 0u32);
        let mut topologia = DISPLAYCONFIG_TOPOLOGY_ID::default();
        let mut r = None;
        if GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut n, &mut m).0 == 0 {
            let mut rutas = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
            let mut modos = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
            if QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut n, rutas.as_mut_ptr(), &mut m, modos.as_mut_ptr(), Some(&mut topologia)).0 == 0 {
                r = [DISPLAYCONFIG_TOPOLOGY_INTERNAL, DISPLAYCONFIG_TOPOLOGY_CLONE, DISPLAYCONFIG_TOPOLOGY_EXTEND, DISPLAYCONFIG_TOPOLOGY_EXTERNAL].iter().position(|&t| t == topologia);
            }
        }
        r
    };
    let actual = cambios::falso("proyectar").and_then(|v| v.parse().ok()).or(actual);
    lista('\u{E7F4}', "Varias pantallas", "Lo mismo que Windows+P", textos(&["Solo la pantalla principal", "Duplicar", "Extender", "Solo la segunda pantalla"]), actual, |i| {
        let modo = ["/internal", "/clone", "/extend", "/external"][i];
        cambios::aplicar("proyectar", i, || std::process::Command::new("DisplaySwitch.exe").arg(modo).spawn().is_ok());
    })
}

pub fn pagina() -> Vec<Fila> {
    let mut f = vec![grupo("Brillo y color")];
    let todos = caminos();
    if todos.iter().any(|c| c.interno)
        && let Some(b) = energia::brillo()
    {
        f.push(deslizador('\u{E706}', "Brillo", "La pantalla integrada", (0, 100), b as i32, " %", |v| energia::poner_brillo(v as u32)));
    }
    f.push(original('\u{E708}', "Luz nocturna", "Colores más cálidos para dormir mejor", "ms-settings:nightlight"));
    f.push(boton('\u{E790}', "Calibrar el color", "El asistente de Windows", "Calibrar", || {
        cambios::abrir_programa("dccw.exe", "");
    }));
    let externos: Vec<String> = todos.iter().filter(|c| !c.interno).map(|c| c.dispositivo.clone()).collect();
    let brillos = BRILLOS.pedir(move || externos.iter().filter_map(|d| Some((d.clone(), brillo_externo(d)?))).collect()).unwrap_or_default();
    let mut numero = 0;
    for i in 0.. {
        let Some(d) = dispositivo(i) else { break };
        if d.StateFlags.0 & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.0 == 0 {
            continue;
        }
        numero += 1;
        let nombre = de_ancho(&d.DeviceName);
        let principal = d.StateFlags.0 & DISPLAY_DEVICE_PRIMARY_DEVICE.0 != 0;
        let camino = todos.iter().find(|c| c.dispositivo == nombre);
        let monitor = camino.map(|c| c.monitor.clone()).filter(|m| !m.is_empty()).unwrap_or_else(|| "Monitor".into());
        f.push(grupo(format!("Pantalla {numero}: {monitor}{}", if principal { " (principal)" } else { "" })));
        if let Some((_, b)) = brillos.iter().find(|b| b.0 == nombre) {
            f.push(fila_brillo_externo(&nombre, *b));
        }
        if let Some(c) = camino
            && let Some((posibles, elegida, recomendada)) = escalas(c)
        {
            let nombres = posibles.iter().enumerate().map(|(i, e)| format!("{e} %{}", if i as i32 == recomendada { " (recomendado)" } else { "" })).collect();
            let (fuente, n) = (c.fuente, nombre.clone());
            f.push(lista('\u{E8A3}', "Escala", "Tamaño del texto, las apps y todo lo demás", nombres, Some(elegida), move |i| poner_escala(fuente, &n, i, recomendada)));
        }
        let Some(m) = actual(&nombre) else { continue };
        let todos_los_modos = modos(&nombre);
        let de_costado = |o: u32| o % 2 == 1;
        // Resoluciones de mayor a menor.
        let mut resoluciones: Vec<(u32, u32)> = todos_los_modos.iter().map(|x| (x.0, x.1)).filter(|x| x.0.max(x.1) >= 800).collect();
        // Como Windows: de la más ancha a la más angosta, y ahí de más alta a más baja.
        resoluciones.sort_by_key(|x| std::cmp::Reverse((x.0, x.1)));
        resoluciones.dedup();
        let elegida = resoluciones.iter().position(|&x| x == (m.dmPelsWidth, m.dmPelsHeight));
        let nombres = resoluciones.iter().map(|(a, b)| format!("{a} × {b}")).collect();
        let (n, mo) = (nombre.clone(), todos_los_modos.clone());
        f.push(lista('\u{E7F4}', "Resolución de pantalla", "", nombres, elegida, move |i| {
            let Some(mut nuevo) = actual(&n) else { return };
            let (ancho, alto) = resoluciones[i];
            let hz = mo.iter().filter(|x| (x.0, x.1) == (ancho, alto)).map(|x| x.2);
            // La frecuencia de ahora si la hay; si no, la más alta.
            nuevo.dmDisplayFrequency = hz.clone().find(|&h| h == nuevo.dmDisplayFrequency).or_else(|| hz.max()).unwrap_or(60);
            (nuevo.dmPelsWidth, nuevo.dmPelsHeight) = (ancho, alto);
            aplicar_modo(&n, nuevo);
        }));
        let mut frecuencias: Vec<u32> = todos_los_modos.iter().filter(|x| (x.0, x.1) == (m.dmPelsWidth, m.dmPelsHeight)).map(|x| x.2).collect();
        frecuencias.sort_by_key(|&h| std::cmp::Reverse(h));
        frecuencias.dedup();
        let elegida = frecuencias.iter().position(|&h| h == m.dmDisplayFrequency);
        let nombres = frecuencias.iter().map(|h| format!("{h} Hz")).collect();
        let n = nombre.clone();
        f.push(lista('\u{E916}', "Frecuencia de actualización", "Más alta se ve más fluido", nombres, elegida, move |i| {
            let Some(mut nuevo) = actual(&n) else { return };
            nuevo.dmDisplayFrequency = frecuencias[i];
            aplicar_modo(&n, nuevo);
        }));
        let n = nombre.clone();
        f.push(lista('\u{E7AD}', "Orientación", "", textos(&ORIENTACIONES), Some(orientacion(&m) as usize), move |i| {
            let Some(mut nuevo) = actual(&n) else { return };
            // Al pasar de acostada a parada se cambian el ancho y el alto.
            if de_costado(i as u32) != de_costado(orientacion(&nuevo)) {
                std::mem::swap(&mut nuevo.dmPelsWidth, &mut nuevo.dmPelsHeight);
            }
            nuevo.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(i as u32);
            aplicar_modo(&n, nuevo);
        }));
    }
    f.push(grupo("Más"));
    f.push(proyectar());
    f.push(original('\u{E7F4}', "Ordenar e identificar las pantallas", "Arrastrarlas y elegir la principal", "ms-settings:display"));
    f.push(original('\u{E790}', "HDR", "Alto rango dinámico", "ms-settings:display-hdr"));
    f.push(original('\u{E7F8}', "Gráficos", "Qué placa usa cada aplicación y funciones avanzadas", "ms-settings:display-advancedgraphics"));
    f.push(boton('\u{E8D2}', "Ajustar el texto ClearType", "Para que las letras se vean más nítidas", "Ajustar", || {
        cambios::abrir_programa("cttune.exe", "");
    }));
    f.push(pagina_texto());
    f
}

fn pagina_texto() -> Fila {
    crate::filas::pagina('\u{E8E9}', "Tamaño del texto", "Solo las letras, sin agrandar lo demás", "accesibilidad/texto")
}
