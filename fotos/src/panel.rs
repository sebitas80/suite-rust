//! Panel "Información".
use crate::archivo::{Abierta, tamano};
use crate::{CAJA, PALETA, PIE, SUAVE, TEXTO};
use kit::campo::Campo;
use kit::controles::Zonas;
use kit::{Color, Estilo, Lienzo, Rect, tema};
use std::path::Path;
use std::time::SystemTime;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{DATE_AUTOLAYOUT, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::core::{PCWSTR, w};

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Cerrar,
    Tamano,
    Ruta,
    Ubicacion,
    Renombrar,
}

const ENLACE: Color = Color::rgb(0x99EBFF);

/// Hora local de una fecha de archivo.
fn del_sistema(t: SystemTime) -> Option<SYSTEMTIME> {
    // FILETIME cuenta de a 100 ns desde 1601.
    let n = t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    let ft = FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
    }
    Some(local)
}

/// La fecha EXIF viene como "AAAA:MM:DD HH:MM:SS".
fn de_exif(t: &str) -> Option<SYSTEMTIME> {
    let n: Vec<u16> = t.split([':', ' ']).filter_map(|p| p.parse().ok()).collect();
    (n.len() >= 5 && n[1] >= 1).then(|| SYSTEMTIME { wYear: n[0], wMonth: n[1], wDay: n[2], wHour: n[3], wMinute: n[4], ..Default::default() })
}

fn fecha_y_hora(f: &SYSTEMTIME) -> (String, String) {
    let mut dia = [0u16; 80];
    let mut hora = [0u16; 40];
    unsafe {
        let n = GetDateFormatEx(PCWSTR::null(), DATE_AUTOLAYOUT, Some(f), w!("d 'de' MMMM 'de' yyyy"), Some(&mut dia), PCWSTR::null());
        let m = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(f), PCWSTR::null(), Some(&mut hora));
        (String::from_utf16_lossy(&dia[..(n.max(1) - 1) as usize]), String::from_utf16_lossy(&hora[..(m.max(1) - 1) as usize]))
    }
}

fn histograma(l: &Lienzo, r: Rect, h: &[[u32; 256]; 4]) {
    l.redondo(r, 4.0, Color::rgb(0x323232));
    // Los extremos suelen disparar la escala: se mide sin ellos.
    let tope = h.iter().flat_map(|c| c[2..254].iter()).copied().max().unwrap_or(1).max(1) as f32;
    let dentro = r.encoger(1.0);
    for (canal, c) in [(3, Color::rgb(0x8A8A8A)), (0, Color::rgb(0xE0423F)), (1, Color::rgb(0x2FBF4F)), (2, Color::rgb(0x2E8EF0))] {
        let valores = h[canal].iter().map(|&n| (n as f32 / tope).min(1.0) * 0.96);
        l.curva(dentro, valores, 256, c, Some(Color { a: if canal == 3 { 0.6 } else { 0.35 }, ..c }), false);
    }
}

pub fn pintar(l: &Lienzo, r: Rect, ruta: &Path, a: Option<&Abierta>, renombrando: Option<&mut Campo>, zonas: &mut Zonas<crate::Z>) {
    l.redondo(r, 8.0, PIE);
    l.rellenar(Rect::new(r.x, r.y + 8.0, r.w, 40.0), Color::rgb(0x303030));
    l.redondo(Rect::new(r.x, r.y, r.w, 16.0), 8.0, Color::rgb(0x303030));
    l.texto("Información", Rect::new(r.x + 20.0, r.y, 200.0, 48.0), Estilo::new(20.0).negrita(), TEXTO);
    let x = Rect::new(r.derecha() - 40.0, r.y + 8.0, 32.0, 32.0);
    zonas.boton(l, x, crate::Z::Panel(Z::Cerrar), true, PALETA);
    l.icono('\u{E711}', x, 12.0, TEXTO);
    l.recortar(Rect::new(r.x, r.y + 48.0, r.w, r.h - 48.0));

    let chico = Estilo::new(12.0).centro().envuelto();
    let foto = a.is_some_and(|a| !a.cuadros.is_empty());
    let mut acciones = Vec::new();
    if foto {
        acciones.push((Z::Tamano, '\u{E9A6}', "Cambiar el tamaño de imagen"));
    }
    acciones.push((Z::Ruta, '\u{E71B}', "Copiar como ruta de acceso"));
    acciones.push((Z::Ubicacion, '\u{E838}', "Abrir ubicación"));
    for (i, (z, g, t)) in acciones.iter().enumerate() {
        let c = Rect::new(r.x + 18.0 + (i % 2) as f32 * 150.0, r.y + 54.0 + (i / 2) as f32 * 80.0, 150.0, 72.0);
        zonas.boton(l, c, crate::Z::Panel(*z), true, PALETA);
        l.icono(*g, Rect::new(c.x, c.y + 8.0, c.w, 24.0), 16.0, TEXTO);
        l.texto(t, Rect::new(c.x + 12.0, c.y + 34.0, c.w - 24.0, 36.0), chico, TEXTO);
    }
    let mut y = r.y + 54.0 + acciones.len().div_ceil(2) as f32 * 80.0 + 2.0;
    l.rellenar(Rect::new(r.x + 22.0, y, r.w - 44.0, 1.0), tema::OSCURO.divisor);
    y += 16.0;

    let titulo = Estilo::new(14.0).negrita();
    let valor = Estilo::new(14.0);
    let fila = |t: &str, y: f32, e: Estilo, c: Color| l.texto(t, Rect::new(r.x + 22.0, y, r.w - 72.0, 21.0), e, c);
    let lapiz = Rect::new(r.derecha() - 48.0, y + 6.0, 32.0, 32.0);
    fila("Nombre de archivo", y, titulo, TEXTO);
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match renombrando {
        Some(campo) => {
            let caja = Rect::new(r.x + 18.0, y + 22.0, r.w - 76.0, 30.0);
            l.redondo(caja, 4.0, CAJA);
            l.rellenar(Rect::new(caja.x + 2.0, caja.abajo() - 2.0, caja.w - 4.0, 2.0), tema::acento_en_oscuro());
            campo.pintar_en(l, caja.encoger(2.0), "", tema::acento_en_oscuro(), tema::OSCURO);
            zonas.poner(caja, crate::Z::Panel(Z::Renombrar));
        }
        None => fila(&nombre, y + 22.0, valor, SUAVE),
    }
    zonas.boton(l, lapiz, crate::Z::Panel(Z::Renombrar), true, PALETA);
    l.icono('\u{E70F}', lapiz, 16.0, TEXTO);
    y += 56.0;

    let Some(a) = a else {
        l.fin_recorte();
        return;
    };
    let fecha = a.datos.toma.as_deref().and_then(de_exif).or_else(|| a.modificada.and_then(del_sistema));
    if let Some(f) = fecha {
        let (dia, hora) = fecha_y_hora(&f);
        fila("Fecha y hora", y, titulo, TEXTO);
        fila(&dia, y + 22.0, valor, SUAVE);
        fila(&hora, y + 43.0, valor, SUAVE);
        y += 77.0;
    }
    fila("Información de tamaño", y, titulo, TEXTO);
    if foto {
        fila(&format!("{} x {}", a.ancho, a.alto), y + 23.0, valor, SUAVE);
        fila(&format!("{}   {:.0} ppp   {} bits", tamano(a.bytes), a.datos.ppp, a.datos.bits), y + 46.0, valor, SUAVE);
        y += 81.0;
    } else {
        fila(&tamano(a.bytes), y + 23.0, valor, SUAVE);
        y += 58.0;
    }
    if a.datos.camara.is_some() || !a.datos.ajustes.is_empty() {
        fila("Cámara", y, titulo, TEXTO);
        y += 23.0;
        if let Some(c) = &a.datos.camara {
            fila(c, y, valor, SUAVE);
            y += 23.0;
        }
        if !a.datos.ajustes.is_empty() {
            fila(&a.datos.ajustes.join("   "), y, valor, SUAVE);
            y += 23.0;
        }
        y += 12.0;
    }
    fila("Ubicación de origen y carpeta", y, titulo, TEXTO);
    fila("Este equipo", y + 23.0, valor, SUAVE);
    let caja = Rect::new(r.x + 22.0, y + 46.0, r.w - 40.0, 36.0);
    l.texto(&ruta.display().to_string(), caja, Estilo::new(12.5).envuelto(), ENLACE);
    zonas.poner(caja, crate::Z::Panel(Z::Ubicacion));
    y += 100.0;
    if foto {
        fila("Histograma de colores", y, titulo, TEXTO);
        histograma(l, Rect::new(r.x + 22.0, y + 27.0, r.w - 46.0, 119.0), &a.histograma);
    }
    l.fin_recorte();
}
