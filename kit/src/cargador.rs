//! Trabajo en segundo plano (miniaturas, portadas, fotos): lo último que se pide sale primero.
use crate::ventana::avisar;
use std::collections::HashSet;
use std::hash::Hash;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

type Pila<K> = Arc<(Mutex<Vec<K>>, Condvar)>;

pub struct Cargador<K, V> {
    pila: Pila<K>,
    listos: Receiver<(K, V)>,
    pedidos: HashSet<K>,
}

impl<K: Send + Clone + Hash + Eq + 'static, V: Send + 'static> Cargador<K, V> {
    /// Al terminar cada pedido llega `Evento::Aviso(aviso)`.
    pub fn nuevo(ventana: isize, aviso: u32, trabajo: impl Fn(&K) -> V + Send + 'static) -> Self {
        let pila: Pila<K> = Arc::default();
        let (enviar, listos) = channel();
        let suya = pila.clone();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            loop {
                let clave = {
                    let (cola, hay) = &*suya;
                    let Ok(mut cola) = cola.lock() else { return };
                    loop {
                        if let Some(k) = cola.pop() {
                            break k;
                        }
                        let Ok(c) = hay.wait(cola) else { return };
                        cola = c;
                    }
                };
                let valor = trabajo(&clave);
                if enviar.send((clave, valor)).is_err() {
                    return;
                }
                avisar(ventana, aviso);
            }
        });
        Cargador { pila, listos, pedidos: HashSet::new() }
    }

    /// Pide algo una sola vez hasta que se olvide.
    pub fn pedir(&mut self, clave: K) {
        if self.pedidos.insert(clave.clone())
            && let Ok(mut cola) = self.pila.0.lock()
        {
            cola.push(clave);
            self.pila.1.notify_one();
        }
    }

    pub fn recibir(&mut self) -> Vec<(K, V)> {
        self.listos.try_iter().collect()
    }

    /// Descarta lo que no empezó y permite volver a pedir todo.
    pub fn olvidar(&mut self) {
        if let Ok(mut cola) = self.pila.0.lock() {
            cola.clear();
        }
        self.pedidos.clear();
    }

    pub fn olvidar_uno(&mut self, clave: &K) {
        self.pedidos.remove(clave);
    }
}
