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
