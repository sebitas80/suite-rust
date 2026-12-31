//! Las radios del equipo (Wi-Fi, Bluetooth, datos móviles): prenderlas y apagarlas.
use crate::cambios;
use crate::fondo::en_otro_hilo;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};

#[derive(Clone)]
pub struct Antena {
    pub clase: RadioKind,
    pub nombre: String,
    pub encendida: bool,
    /// Apagada desde afuera (un botón del equipo o la configuración del sistema).
    pub bloqueada: bool,
}

fn clave(clase: RadioKind) -> String {
    format!("radio:{}", clase.0)
}

pub fn leer() -> Vec<Antena> {
    let lista = en_otro_hilo(|| {
        let todas = Radio::GetRadiosAsync()?.join()?;
        let mut v = Vec::new();
        for r in todas {
            let estado = r.State()?;
            v.push(Antena { clase: r.Kind()?, nombre: r.Name()?.to_string(), encendida: estado == RadioState::On, bloqueada: estado == RadioState::Disabled });
        }
        windows::core::Result::Ok(v)
    });
    let mut v = lista.and_then(Result::ok).unwrap_or_default();
    for a in &mut v {
        if let Some(x) = cambios::falso(&clave(a.clase)) {
            a.encendida = x == "true";
        }
    }
    v
}

pub fn buscar(clase: RadioKind) -> Option<Antena> {
    leer().into_iter().find(|a| a.clase == clase)
}

pub fn poner(clase: RadioKind, si: bool) -> bool {
    cambios::aplicar(&clave(clase), si, || {
        en_otro_hilo(move || {
            let _ = Radio::RequestAccessAsync()?.join()?;
            for r in Radio::GetRadiosAsync()?.join()? {
                if r.Kind()? == clase {
                    r.SetStateAsync(if si { RadioState::On } else { RadioState::Off })?.join()?;
                }
            }
            windows::core::Result::Ok(())
        })
        .is_some_and(|r| r.is_ok())
    })
}
