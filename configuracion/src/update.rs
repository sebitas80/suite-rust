//! Windows Update: buscar actualizaciones, el historial y las opciones.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::fondo;
use std::sync::Mutex;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::UpdateAgent::{IUpdateSession, UpdateSession};
use windows::core::BSTR;

const AJUSTES: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "update" => principal(),
        "update/historial" => historial(),
        "update/opciones" => opciones(),
        _ => Vec::new(),
    }
}

/// Lo último que devolvió la búsqueda: `Ok(títulos)` o el error.
static BUSQUEDA: Mutex<Option<Result<Vec<String>, String>>> = Mutex::new(None);
static BUSCANDO: Mutex<bool> = Mutex::new(false);

fn pendientes() -> windows::core::Result<Vec<String>> {
    unsafe {
        let sesion: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_ALL)?;
        let buscador = sesion.CreateUpdateSearcher()?;
        let resultado = buscador.Search(&BSTR::from("IsInstalled=0 and IsHidden=0"))?;
        let lista = resultado.Updates()?;
        let mut v = Vec::new();
        for i in 0..lista.Count()? {
            v.push(lista.get_Item(i)?.Title()?.to_string());
        }
        Ok(v)
    }
}

fn buscar() {
    if BUSCANDO.lock().map(|mut b| std::mem::replace(&mut *b, true)).unwrap_or(true) {
        return;
    }
    fondo::lanzar(|| {
        let r = pendientes().map_err(|e| format!("No se pudo buscar ({:#010x})", e.code().0));
        if let Ok(mut b) = BUSQUEDA.lock() {
            *b = Some(r);
        }
        if let Ok(mut b) = BUSCANDO.lock() {
            *b = false;
        }
    });
}

fn principal() -> Vec<Fila> {
    let buscando = BUSCANDO.lock().is_ok_and(|b| *b);
    let resultado = BUSQUEDA.lock().ok().and_then(|b| b.clone());
    let estado = match (&resultado, buscando) {
        (_, true) => "Buscando actualizaciones…".to_string(),
        (Some(Ok(v)), _) if v.is_empty() => "Estás al día".to_string(),
        (Some(Ok(v)), _) => format!("Hay {} para instalar", v.len()),
        (Some(Err(e)), _) => e.clone(),
        (None, _) => "Todavía no se buscó".to_string(),
    };
    let mut f = vec![boton('\u{E895}', estado, "", "Buscar actualizaciones", buscar)];
    if let Some(Ok(v)) = resultado
        && !v.is_empty()
    {
        f.extend(v.into_iter().map(|t| valor('\u{E896}', t, "")));
        f.push(original('\u{E896}', "Descargar e instalar", "Lo hace Windows Update", "ms-settings:windowsupdate"));
    }
    f.push(grupo("Más opciones"));
    f.push(original('\u{E769}', "Pausar las actualizaciones", "Por unas semanas", "ms-settings:windowsupdate"));
    f.push(original('\u{E896}', "Actualizaciones opcionales", "Controladores y vistas previas", "ms-settings:windowsupdate-optionalupdates"));
    f.push(boton('\u{E74D}', "Desinstalar actualizaciones", "Ver las instaladas", "Abrir", || {
        cambios::abrir_programa("control.exe", "appwiz.cpl,,2");
    }));
    f.push(original('\u{E928}', "Programa Windows Insider", "Probar versiones antes de tiempo", "ms-settings:windowsinsider"));
    f
}

static HISTORIAL: fondo::Guardado<Vec<(String, String)>> = fondo::Guardado::nuevo();

/// (título, "fecha · resultado") de las últimas actualizaciones.
fn leer_historial() -> windows::core::Result<Vec<(String, String)>> {
    unsafe {
        let sesion: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_ALL)?;
        let buscador = sesion.CreateUpdateSearcher()?;
        let total = buscador.GetTotalHistoryCount()?.min(100);
        if total == 0 {
            return Ok(Vec::new());
        }
        let lista = buscador.QueryHistory(0, total)?;
        let mut v = Vec::new();
        for i in 0..lista.Count()? {
            let e = lista.get_Item(i)?;
            let titulo = e.Title()?.to_string();
            if titulo.is_empty() {
                continue;
            }
            // Las fechas vienen en días desde el 30/12/1899.
            let unix = ((e.Date()? - 25_569.0) * 86_400.0) as i64;
            let resultado = match e.ResultCode()?.0 {
                2 => "Instalada",
                3 => "Instalada con errores",
                4 => "No se pudo instalar",
                5 => "Cancelada",
                _ => "En curso",
            };
            v.push((titulo, format!("{} · {resultado}", crate::tiempo::fecha_de_unix(unix))));
        }
        Ok(v)
    }
}

fn historial() -> Vec<Fila> {
    match HISTORIAL.pedir(|| leer_historial().unwrap_or_default()) {
        None => vec![valor('\u{E895}', "Leyendo el historial…", "")],
        Some(v) if v.is_empty() => vec![valor('\u{E81C}', "No hay actualizaciones en el historial", "")],
        Some(v) => v
            .into_iter()
            .map(|(t, d)| {
                // El número de la actualización baja al detalle, detrás de la fecha.
                let (titulo, detalle) = match t.split_once(" - KB") {
                    Some((nombre, resto)) => (nombre.to_string(), format!("{d} · KB{resto}")),
                    None => (t, d),
                };
                Fila { icono: '\u{E896}', titulo, detalle, control: Control::Valor(String::new()) }
            })
            .collect(),
    }
}

fn hora_activa(titulo: &str, nombre: &'static str, por_defecto: u32) -> Fila {
    let actual = cambios::leer_u32(Raiz::Equipo, AJUSTES, nombre).unwrap_or(por_defecto);
    let horas = (0..24).map(|h| format!("{h:02}:00")).collect();
    lista('\u{E823}', titulo, "Pide permiso de administrador", horas, Some(actual.min(23) as usize), move |i| {
        cambios::poner_u32(Raiz::Equipo, AJUSTES, nombre, i as u32);
    })
}

fn opciones() -> Vec<Fila> {
    vec![
        reg_equipo('\u{E895}', "Recibir las últimas actualizaciones apenas salgan", "", AJUSTES, "IsContinuousInnovationOptedIn", (1, 0), false),
        reg_equipo('\u{E710}', "Actualizar también otros productos de Microsoft", "Office y demás junto con Windows", AJUSTES, "AllowMUUpdateService", (1, 0), false),
        reg_equipo('\u{E7BA}', "Avisar cuando haga falta reiniciar", "", AJUSTES, "RestartNotificationsAllowed2", (1, 0), false),
        reg_equipo('\u{E704}', "Descargar por conexiones de uso medido", "Puede consumir datos del plan", AJUSTES, "AllowAutoWindowsUpdateDownloadOverMeteredNetwork", (1, 0), false),
        reg_equipo('\u{E945}', "Ponerse al día lo antes posible", "Reinicia apenas termina, aunque sea en horas activas", AJUSTES, "IsExpedited", (1, 0), false),
        grupo("Horas activas (no se reinicia solo en ese rato)"),
        hora_activa("Desde", "ActiveHoursStart", 8),
        hora_activa("Hasta", "ActiveHoursEnd", 17),
        original('\u{E823}', "Horas activas automáticas", "Según cuándo usás el equipo", "ms-settings:windowsupdate-activehours"),
        original('\u{E72D}', "Optimización de distribución", "Descargar de otros equipos de tu red", "ms-settings:delivery-optimization"),
    ]
}
