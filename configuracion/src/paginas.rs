//! A qué módulo le toca cada página, y la portada.
use crate::filas::*;
use crate::indice::{self, SECCIONES};
use crate::{apps, cuentas, dispositivos, juegos, personalizacion, privacidad, red, sistema, tiempo, update};

pub fn existe(id: &str) -> bool {
    SECCIONES.iter().any(|s| s.0 == id) || indice::PAGINAS.iter().any(|p| p.0 == id) || id.starts_with("privacidad/permisos/")
}

/// Las filas de una página, leyendo cómo está todo ahora.
pub fn cargar(id: &str) -> Vec<Fila> {
    if id == "inicio" {
        return inicio();
    }
    let mut filas = match indice::seccion(id) {
        "sistema" => sistema::pagina(id),
        "dispositivos" => dispositivos::pagina(id),
        "red" => red::pagina(id),
        "personalizacion" => personalizacion::pagina(id),
        "apps" => apps::pagina(id),
        "cuentas" => cuentas::pagina(id),
        "hora" => tiempo::pagina(id),
        "juegos" => juegos::juegos(id),
        "accesibilidad" => juegos::accesibilidad(id),
        "privacidad" => privacidad::pagina(id),
        "update" => update::pagina(id),
        _ => Vec::new(),
    };
    // Las páginas que tienen hijas las listan: en las secciones primero (salvo Windows
    // Update y Hora e idioma, que muestran antes cómo está todo), en las demás al final.
    let hijas = indice::hijas(id).map(|p| pagina(p.2, p.1, p.3, p.0));
    if id != "update" && id != "hora" && SECCIONES.iter().any(|s| s.0 == id) {
        let mut todas: Vec<Fila> = hijas.collect();
        todas.append(&mut filas);
        return todas;
    }
    filas.extend(hijas);
    filas
}

fn inicio() -> Vec<Fila> {
    let mut f = sistema::resumen();
    f.push(grupo("Ajustes que más se usan"));
    for id in ["sistema/pantalla", "sistema/sonido", "dispositivos/bluetooth", "red/wifi", "personalizacion/fondo", "apps/instaladas", "cuentas/informacion", "update/historial"] {
        if let Some(p) = indice::PAGINAS.iter().find(|p| p.0 == id) {
            f.push(pagina(p.2, p.1, p.3, p.0));
        }
    }
    f.push(original('\u{E713}', "Abrir la Configuración de Windows", "La original, por si falta algo", "ms-settings:"));
    f
}

/// (título de una página o de una de sus filas, página) para el buscador.
pub fn indice_de_busqueda() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = SECCIONES.iter().map(|s| (s.1.to_string(), s.0.to_string())).collect();
    for p in indice::PAGINAS {
        v.push((p.1.to_string(), p.0.to_string()));
        // Las que tardan en armarse se encuentran solo por su nombre.
        if ["apps/instaladas", "red/wifi", "update/historial", "dispositivos/bluetooth", "dispositivos/camaras"].contains(&p.0) {
            continue;
        }
        for f in cargar(p.0) {
            if !matches!(f.control, Control::Pagina(_)) && !f.titulo.is_empty() {
                v.push((f.titulo, p.0.to_string()));
            }
        }
    }
    v
}
