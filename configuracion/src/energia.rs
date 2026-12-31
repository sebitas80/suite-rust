//! Sistema › Energía y batería: planes de energía, modo de energía, pantalla y suspensión.
use crate::cambios;
use crate::filas::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::*;
use windows::core::{GUID, s, w};

const PANTALLA: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const APAGAR_PANTALLA: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
const BRILLO: GUID = GUID::from_u128(0xaded5e82_b909_4619_9949_f5d71dac0bcb);
const SUSPENSION: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const SUSPENDER: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
const HIBERNAR: GUID = GUID::from_u128(0x9d7815a6_7ee4_497e_8888_515a05f02364);
const BOTONES: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
const BOTON_ENCENDIDO: GUID = GUID::from_u128(0x7648efa3_dd9c_4e3e_b566_50f929386280);
const BOTON_SUSPENDER: GUID = GUID::from_u128(0x96996bc0_ad50_47ec_923b_6f41874dd9eb);
const CERRAR_TAPA: GUID = GUID::from_u128(0x5ca83367_6e45_459f_a27b_476b1d01c936);
/// Pedir la contraseña al despertar (no pertenece a ningún subgrupo).
pub const SIN_SUBGRUPO: GUID = GUID::from_u128(0xfea3413e_7e05_4911_9a71_700331f1c294);
pub const CONTRASENA_AL_DESPERTAR: GUID = GUID::from_u128(0x0e796bdb_100d_47d6_a2d5_f7d2daa51f51);

/// Los tres "modos de energía" de Windows 11.
const MODOS: [(&str, u128); 3] = [
    ("Mejor eficiencia energética", 0x961cc777_2547_4f9d_8174_7d86181b8a7a),
    ("Equilibrado", 0),
    ("Mejor rendimiento", 0xded574b5_45a0_4f42_8737_46345c09c238),
];

fn plan_activo() -> Option<GUID> {
    if let Some(g) = cambios::falso("plan").and_then(|g| g.parse().ok()).map(GUID::from_u128) {
        return Some(g);
    }
    let mut p = std::ptr::null_mut();
    unsafe {
        if PowerGetActiveScheme(None, &mut p) != ERROR_SUCCESS || p.is_null() {
            return None;
        }
        let g = *p;
        let _ = LocalFree(Some(HLOCAL(p.cast())));
        Some(g)
    }
}

fn planes() -> Vec<(GUID, String)> {
    let mut salida = Vec::new();
    for i in 0.. {
        let mut g = GUID::zeroed();
        let mut n = size_of::<GUID>() as u32;
        let r = unsafe { PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(std::ptr::from_mut(&mut g).cast()), &mut n) };
        if r != ERROR_SUCCESS {
            break;
        }
        let mut nombre = vec![0u16; 256];
        let mut bytes = 512u32;
        let r = unsafe { PowerReadFriendlyName(None, Some(&g), None, None, Some(nombre.as_mut_ptr().cast()), &mut bytes) };
        if r == ERROR_SUCCESS {
            salida.push((g, cambios::de_ancho(&nombre)));
        }
    }
    salida
}

/// El valor de un ajuste en el plan activo, enchufado (`corriente`) o con batería.
pub fn leer(sub: &GUID, ajuste: &GUID, corriente: bool) -> Option<u32> {
    let plan = plan_activo()?;
    if let Some(v) = cambios::falso(&format!("energia:{:?}:{}", ajuste, u8::from(corriente))) {
        return v.parse().ok();
    }
    let mut v = 0u32;
    let bien = unsafe {
        if corriente {
            PowerReadACValueIndex(None, Some(&plan), Some(sub), Some(ajuste), &mut v) == ERROR_SUCCESS
        } else {
            PowerReadDCValueIndex(None, Some(&plan), Some(sub), Some(ajuste), &mut v) == 0
        }
    };
    bien.then_some(v)
}

pub fn poner(sub: &GUID, ajuste: &GUID, corriente: bool, v: u32) -> bool {
    let Some(plan) = plan_activo() else { return false };
    let (sub, ajuste) = (*sub, *ajuste);
    cambios::aplicar(&format!("energia:{:?}:{}", ajuste, u8::from(corriente)), v, || unsafe {
        let bien = if corriente {
            PowerWriteACValueIndex(None, &plan, Some(&sub), Some(&ajuste), v) == ERROR_SUCCESS
        } else {
            PowerWriteDCValueIndex(None, &plan, Some(&sub), Some(&ajuste), v) == 0
        };
        // Volver a activar el plan hace que valga enseguida.
        bien && PowerSetActiveScheme(None, Some(&plan)) == ERROR_SUCCESS
    })
}

pub struct Bateria {
    pub hay: bool,
    pub carga: Option<u8>,
    pub enchufada: bool,
}

pub fn bateria() -> Bateria {
    let mut s = SYSTEM_POWER_STATUS::default();
    let _ = unsafe { GetSystemPowerStatus(&mut s) };
    // 128 = no hay batería; 255 = no se sabe.
    Bateria { hay: s.BatteryFlag != 128 && s.BatteryFlag != 255, carga: (s.BatteryLifePercent <= 100).then_some(s.BatteryLifePercent), enchufada: s.ACLineStatus == 1 }
}

pub fn brillo() -> Option<u32> {
    leer(&PANTALLA, &BRILLO, bateria().enchufada)
}

pub fn poner_brillo(v: u32) {
    poner(&PANTALLA, &BRILLO, true, v);
    poner(&PANTALLA, &BRILLO, false, v);
}

/// El modo de energía usa dos funciones que no están en la biblioteca de Windows para Rust.
fn funcion_de_powrprof(nombre: windows::core::PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe {
        let m = LoadLibraryW(w!("powrprof.dll")).ok()?;
        GetProcAddress(m, nombre)
    }
}

fn modo_activo() -> Option<usize> {
    if let Some(v) = cambios::falso("modo_de_energia") {
        return v.parse().ok();
    }
    let f = funcion_de_powrprof(s!("PowerGetEffectiveOverlayScheme"))?;
    // SAFETY: es `DWORD PowerGetEffectiveOverlayScheme(GUID*)`.
    let f: unsafe extern "system" fn(*mut GUID) -> u32 = unsafe { std::mem::transmute(f) };
    let mut g = GUID::zeroed();
    (unsafe { f(&mut g) } == 0).then(|| MODOS.iter().position(|m| GUID::from_u128(m.1) == g))?
}

fn poner_modo(i: usize) {
    cambios::aplicar("modo_de_energia", i, || {
        let Some(f) = funcion_de_powrprof(s!("PowerSetActiveOverlayScheme")) else { return false };
        // SAFETY: es `DWORD PowerSetActiveOverlayScheme(const GUID*)`.
        let f: unsafe extern "system" fn(*const GUID) -> u32 = unsafe { std::mem::transmute(f) };
        unsafe { f(&GUID::from_u128(MODOS[i].1)) == 0 }
    });
}

/// "Nunca" o un rato, en segundos.
const TIEMPOS: [(&str, u32); 12] = [
    ("1 minuto", 60), ("2 minutos", 120), ("3 minutos", 180), ("5 minutos", 300), ("10 minutos", 600), ("15 minutos", 900),
    ("25 minutos", 1500), ("30 minutos", 1800), ("45 minutos", 2700), ("1 hora", 3600), ("2 horas", 7200), ("Nunca", 0),
];

fn tiempo(icono: char, titulo: &str, sub: GUID, ajuste: GUID, corriente: bool) -> Option<Fila> {
    let v = leer(&sub, &ajuste, corriente)?;
    let mut opciones: Vec<(String, u32)> = TIEMPOS.iter().map(|t| (t.0.to_string(), t.1)).collect();
    if !opciones.iter().any(|o| o.1 == v) {
        opciones.insert(0, (format!("{} minutos", v / 60), v));
    }
    let elegida = opciones.iter().position(|o| o.1 == v);
    let nombres = opciones.iter().map(|o| o.0.clone()).collect();
    Some(lista(icono, titulo, "", nombres, elegida, move |i| {
        poner(&sub, &ajuste, corriente, opciones[i].1);
    }))
}

fn accion_de_boton(icono: char, titulo: &str, ajuste: GUID, corriente: bool) -> Option<Fila> {
    let v = leer(&BOTONES, &ajuste, corriente)?;
    let opciones = ["No hacer nada", "Suspender", "Hibernar", "Apagar"];
    Some(lista(icono, titulo, "", textos(&opciones), (v < 4).then_some(v as usize), move |i| {
        poner(&BOTONES, &ajuste, corriente, i as u32);
    }))
}

pub fn pagina() -> Vec<Fila> {
    let b = bateria();
    let mut f = Vec::new();
    if let (true, Some(c)) = (b.hay, b.carga) {
        let estado = if b.enchufada { "Enchufada" } else { "Con batería" };
        f.push(barra('\u{E83F}', "Batería", estado, f32::from(c) / 100.0, format!("{c} %")));
    }
    if let Some(m) = modo_activo() {
        f.push(lista('\u{E9D9}', "Modo de energía", "Cuánto rendimiento frente a cuánto consumo", textos(&MODOS.map(|m| m.0)), Some(m), poner_modo));
    }
    let planes = planes();
    if planes.len() > 1 {
        let activo = plan_activo();
        let elegida = planes.iter().position(|p| Some(p.0) == activo);
        let nombres = planes.iter().map(|p| p.1.clone()).collect();
        let guids: Vec<GUID> = planes.iter().map(|p| p.0).collect();
        f.push(lista('\u{E945}', "Plan de energía", "", nombres, elegida, move |i| {
            let g = guids[i];
            cambios::aplicar("plan", g.to_u128(), || unsafe { PowerSetActiveScheme(None, Some(&g)) == ERROR_SUCCESS });
        }));
    }
    f.push(grupo("Pantalla y suspensión"));
    let cuando = if b.hay { " (enchufada)" } else { "" };
    f.extend(tiempo('\u{E7F4}', &format!("Apagar la pantalla después de{cuando}"), PANTALLA, APAGAR_PANTALLA, true));
    f.extend(tiempo('\u{E708}', &format!("Suspender después de{cuando}"), SUSPENSION, SUSPENDER, true));
    f.extend(tiempo('\u{E708}', &format!("Hibernar después de{cuando}"), SUSPENSION, HIBERNAR, true));
    if b.hay {
        f.extend(tiempo('\u{E7F4}', "Apagar la pantalla después de (con batería)", PANTALLA, APAGAR_PANTALLA, false));
        f.extend(tiempo('\u{E708}', "Suspender después de (con batería)", SUSPENSION, SUSPENDER, false));
        f.extend(tiempo('\u{E708}', "Hibernar después de (con batería)", SUSPENSION, HIBERNAR, false));
    }
    f.push(grupo("Botones"));
    f.extend(accion_de_boton('\u{E7E8}', "Al pulsar el botón de encendido", BOTON_ENCENDIDO, true));
    f.extend(accion_de_boton('\u{E708}', "Al pulsar el botón de suspensión", BOTON_SUSPENDER, true));
    if b.hay {
        f.extend(accion_de_boton('\u{E7F8}', "Al cerrar la tapa (enchufada)", CERRAR_TAPA, true));
        f.extend(accion_de_boton('\u{E7F8}', "Al cerrar la tapa (con batería)", CERRAR_TAPA, false));
        f.push(original('\u{E863}', "Ahorro de batería", "Cuándo se activa y qué hace", "ms-settings:batterysaver"));
    }
    f.push(grupo("Relacionado"));
    let hiberna = cambios::leer_u32(cambios::Raiz::Equipo, r"SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled") != Some(0);
    f.push(interruptor('\u{E708}', "Hibernación", "Permitir apagar guardando lo abierto en el disco (pide permiso de administrador)", hiberna, |si| {
        cambios::como_admin("powercfg.exe", if si { "/hibernate on" } else { "/hibernate off" });
    }));
    f.push(boton('\u{E713}', "Opciones de energía avanzadas", "La ventana clásica", "Abrir", || {
        cambios::abrir_programa("control.exe", "powercfg.cpl");
    }));
    f
}
