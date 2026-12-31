//! Lo que tarda en leerse (dispositivos, redes, aplicaciones) se lee en otro hilo y queda
//! guardado; la página muestra "Buscando…" y se vuelve a armar cuando llega.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// Lecturas que faltan y lecturas que ya terminaron.
static FALTAN: AtomicUsize = AtomicUsize::new(0);
static LISTAS: AtomicUsize = AtomicUsize::new(0);

pub fn faltan() -> usize {
    FALTAN.load(Ordering::SeqCst)
}

pub fn listas() -> usize {
    LISTAS.load(Ordering::SeqCst)
}

/// (lo leído, si se está leyendo)
pub struct Guardado<T>(Mutex<(Option<T>, bool)>);

impl<T: Clone + Send + 'static> Guardado<T> {
    pub const fn nuevo() -> Self {
        Guardado(Mutex::new((None, false)))
    }

}
