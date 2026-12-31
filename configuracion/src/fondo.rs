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

    fn abrir(&self) -> MutexGuard<'_, (Option<T>, bool)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Lo guardado. Si todavía no está, lo manda a leer y devuelve `None`.
    pub fn pedir(&'static self, leer: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        let mut g = self.abrir();
        if g.0.is_some() || g.1 {
            return g.0.clone();
        }
        g.1 = true;
        FALTAN.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let v = leer();
            *self.abrir() = (Some(v), false);
            LISTAS.fetch_add(1, Ordering::SeqCst);
            FALTAN.fetch_sub(1, Ordering::SeqCst);
        });
        None
    }

    /// Para que la próxima vez se lea de nuevo.
    pub fn olvidar(&self) {
        self.abrir().0 = None;
    }
}

/// Hace algo que tarda sin trabar la ventana; al terminar la página se vuelve a armar.
pub fn lanzar(f: impl FnOnce() + Send + 'static) {
    FALTAN.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        f();
        LISTAS.fetch_add(1, Ordering::SeqCst);
        FALTAN.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Corre algo de WinRT en un hilo aparte y espera: en el de la ventana, esperar trabaría todo.
pub fn en_otro_hilo<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        f()
    })
    .join()
    .ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_una_vez_y_queda() {
        static G: Guardado<u32> = Guardado::nuevo();
        let antes = listas();
        assert_eq!(G.pedir(|| 7), None);
        while listas() == antes {
            std::thread::yield_now();
        }
        assert_eq!(G.pedir(|| 9), Some(7));
        G.olvidar();
        assert_eq!(G.pedir(|| 9), None);
    }
}
