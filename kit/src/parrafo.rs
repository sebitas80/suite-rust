//! Texto de varias filas con cursor y selección (DirectWrite). Las posiciones van en unidades UTF-16.
use crate::lienzo::Rect;
use std::cell::RefCell;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::*;

