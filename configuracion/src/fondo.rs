//! Lo que tarda en leerse (dispositivos, redes, aplicaciones) se lee en otro hilo y queda
//! guardado; la página muestra "Buscando…" y se vuelve a armar cuando llega.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

