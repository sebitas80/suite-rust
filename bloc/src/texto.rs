//! El contenido: renglones con su propio salto de línea (se respetan aunque estén mezclados),
//! deshacer y búsqueda. Las posiciones son (renglón, byte dentro del renglón).

use std::sync::atomic::{AtomicU64, Ordering};

