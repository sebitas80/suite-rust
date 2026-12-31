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
