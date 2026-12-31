//! Lo que se recuerda entre usos (junto a la sesión).
use crate::archivo;
use crate::imprimir::{MARGENES, Margenes};
use kit::parrafo::Fuente;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub struct Ajustes {
    /// 0 el del sistema, 1 claro, 2 oscuro.
    pub tema: u8,
    pub familia: String,
    pub negrita: bool,
    pub cursiva: bool,
    pub puntos: f32,
    pub ajuste: bool,
    pub barra_estado: bool,
    /// Al abrir: seguir con lo de la última vez.
    pub continuar: bool,
    pub zoom: u32,
    pub margenes: Margenes,
    pub recientes: Vec<PathBuf>,
}
