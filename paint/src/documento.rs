//! La imagen abierta: sus capas, cómo se ven juntas y lo que se puede deshacer.
use crate::mapa::{Mapa, TRANSPARENTE, Zona, sobre};
use kit::imagenes::EnPantalla;

/// Cuántos pasos se recuerdan, como Paint, y cuánta memoria pueden ocupar.
const PASOS: usize = 50;
const MEMORIA: usize = 256 << 20;

#[derive(Clone)]
pub struct Capa {
    pub mapa: Mapa,
    pub visible: bool,
}

#[derive(Clone)]
struct Estado {
    capas: Vec<Capa>,
    activa: usize,
}

enum Paso {
    /// Se pintó una zona de una capa.
    Pintura { capa: usize, zona: Zona, antes: Mapa, despues: Mapa },
    /// Cambió la imagen entera: tamaño, giro o capas.
    Entero { antes: Estado, despues: Estado },
}

impl Paso {
    fn bytes(&self) -> usize {
        match self {
            Paso::Pintura { antes, despues, .. } => (antes.px.len() + despues.px.len()) * 4,
            Paso::Entero { antes, despues } => antes.capas.iter().chain(&despues.capas).map(|c| c.mapa.px.len() * 4).sum(),
        }
    }
}

pub struct Documento {
    /// De la de abajo a la de arriba.
    pub capas: Vec<Capa>,
    pub activa: usize,
    /// Las capas juntas: como se ven y como se guardan.
    pub vista: EnPantalla,
    /// Hay partes transparentes (se dibuja un damero detrás).
    pub translucida: bool,
    hechos: Vec<(u64, Paso)>,
    deshechos: Vec<(u64, Paso)>,
    numero: u64,
    /// El paso en que estaba al guardar (0 = sin tocar).
    guardado: u64,
}

impl Documento {
    pub fn nuevo(fondo: Mapa) -> Documento {
        let mut d = Documento {
            vista: EnPantalla::nueva(fondo.a_pixeles()),
            capas: vec![Capa { mapa: fondo, visible: true }],
            activa: 0,
            translucida: false,
            hechos: Vec::new(),
            deshechos: Vec::new(),
            numero: 0,
            guardado: 0,
        };
        d.rehacer_vista();
        d
    }

    pub fn ancho(&self) -> i32 {
        self.capas[0].mapa.ancho
    }

    pub fn alto(&self) -> i32 {
        self.capas[0].mapa.alto
    }

    pub fn entera(&self) -> Zona {
        self.capas[0].mapa.entera()
    }

    /// La capa en la que se pinta.
    pub fn mapa(&self) -> &Mapa {
        &self.capas[self.activa].mapa
    }

    pub fn mapa_mut(&mut self) -> &mut Mapa {
        &mut self.capas[self.activa].mapa
    }

    /// Vuelve a juntar las capas en esa zona.
    pub fn componer(&mut self, z: Zona) {
        let z = z.cortar(self.entera());
        if z.vacia() {
            return;
        }
        let ancho = self.ancho() as usize;
        let visibles: Vec<&Mapa> = self.capas.iter().filter(|c| c.visible).map(|c| &c.mapa).collect();
        for y in z.y0 as usize..z.y1 as usize {
            for i in y * ancho + z.x0 as usize..y * ancho + z.x1 as usize {
                let c = visibles.iter().fold(TRANSPARENTE, |abajo, m| sobre(abajo, m.px[i]));
                self.translucida |= c >> 24 != 255;
                self.vista.px.datos[i * 4..i * 4 + 4].copy_from_slice(&c.to_le_bytes());
            }
        }
        self.vista.ensuciar([z.x0 as u32, z.y0 as u32, z.x1 as u32, z.y1 as u32]);
    }

    pub fn rehacer_vista(&mut self) {
        self.vista = EnPantalla::nueva(Mapa::nuevo(self.ancho(), self.alto(), TRANSPARENTE).a_pixeles());
        self.translucida = false;
        self.componer(self.entera());
    }

    /// Anota lo pintado en la capa activa; `original` es cómo estaba antes de pintar.
    pub fn anotar(&mut self, original: &Mapa, zona: Zona) {
        let zona = zona.cortar(self.entera());
        if zona.vacia() {
            return;
        }
        let paso = Paso::Pintura { capa: self.activa, zona, antes: original.copiar(zona), despues: self.mapa().copiar(zona) };
        self.sumar(paso);
    }

    /// Un cambio de toda la imagen: se guarda cómo estaba y cómo quedó.
    pub fn cambiar(&mut self, f: impl FnOnce(&mut Vec<Capa>, &mut usize)) {
        let antes = Estado { capas: self.capas.clone(), activa: self.activa };
        f(&mut self.capas, &mut self.activa);
        self.activa = self.activa.min(self.capas.len() - 1);
        let despues = Estado { capas: self.capas.clone(), activa: self.activa };
        self.sumar(Paso::Entero { antes, despues });
        self.rehacer_vista();
    }

    fn sumar(&mut self, paso: Paso) {
        self.numero += 1;
        self.hechos.push((self.numero, paso));
        self.deshechos.clear();
        // Se olvidan los más viejos.
        while self.hechos.len() > PASOS || (self.hechos.len() > 1 && self.hechos.iter().map(|p| p.1.bytes()).sum::<usize>() > MEMORIA) {
            self.hechos.remove(0);
        }
    }

    fn aplicar(&mut self, paso: &Paso, adelante: bool) {
        match paso {
            Paso::Pintura { capa, zona, antes, despues } => {
                self.capas[*capa].mapa.pegar(if adelante { despues } else { antes }, zona.x0, zona.y0, false);
                self.activa = *capa;
                self.componer(*zona);
            }
            Paso::Entero { antes, despues } => {
                let e = if adelante { despues } else { antes };
                self.capas = e.capas.clone();
                self.activa = e.activa;
                self.rehacer_vista();
            }
        }
    }

    pub fn deshacer(&mut self) -> bool {
        let Some(paso) = self.hechos.pop() else { return false };
        self.aplicar(&paso.1, false);
        self.deshechos.push(paso);
        true
    }

    pub fn rehacer(&mut self) -> bool {
        let Some(paso) = self.deshechos.pop() else { return false };
        self.aplicar(&paso.1, true);
        self.hechos.push(paso);
        true
    }

    pub fn puede_deshacer(&self) -> bool {
        !self.hechos.is_empty()
    }

    pub fn puede_rehacer(&self) -> bool {
        !self.deshechos.is_empty()
    }

    /// Cambió desde la última vez que se guardó o se abrió.
    pub fn modificado(&self) -> bool {
        self.hechos.last().map_or(0, |p| p.0) != self.guardado
    }

    pub fn marcar_guardado(&mut self) {
        self.guardado = self.hechos.last().map_or(0, |p| p.0);
    }

    // ---------- capas ----------

    pub fn agregar_capa(&mut self) {
        let (w, h) = (self.ancho(), self.alto());
        self.cambiar(|capas, activa| {
            *activa += 1;
            capas.insert(*activa, Capa { mapa: Mapa::nuevo(w, h, TRANSPARENTE), visible: true });
        });
    }

    pub fn duplicar_capa(&mut self) {
        self.cambiar(|capas, activa| {
            capas.insert(*activa + 1, capas[*activa].clone());
            *activa += 1;
        });
    }

    pub fn eliminar_capa(&mut self) {
        if self.capas.len() > 1 {
            self.cambiar(|capas, activa| {
                capas.remove(*activa);
                *activa = activa.saturating_sub(1);
            });
        }
    }

    /// Junta la capa activa con la de abajo.
    pub fn combinar_capa(&mut self) {
        if self.activa > 0 {
            self.cambiar(|capas, activa| {
                let arriba = capas.remove(*activa);
                *activa -= 1;
                if arriba.visible {
                    capas[*activa].mapa.pegar(&arriba.mapa, 0, 0, true);
                }
            });
        }
    }

    /// Sube (`arriba`) o baja la capa activa.
    pub fn mover_capa(&mut self, arriba: bool) {
        let otra = if arriba { self.activa + 1 } else { self.activa.wrapping_sub(1) };
        if otra < self.capas.len() {
            self.cambiar(|capas, activa| {
                capas.swap(*activa, otra);
                *activa = otra;
            });
        }
    }

    /// Ver u ocultar una capa no se deshace.
    pub fn ver_capa(&mut self, i: usize) {
        if let Some(c) = self.capas.get_mut(i) {
            c.visible = !c.visible;
            self.rehacer_vista();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::mapa::{BLANCO, opaco};

    fn pixel(d: &Documento, x: usize, y: usize) -> u32 {
        let i = (y * d.ancho() as usize + x) * 4;
        u32::from_le_bytes(d.vista.px.datos[i..i + 4].try_into().unwrap())
    }

    #[test]
    fn pintar_deshacer_y_rehacer() {
        let mut d = Documento::nuevo(Mapa::nuevo(8, 8, BLANCO));
        let original = d.mapa().clone();
        d.mapa_mut().rellenar(Zona::nueva(2, 2, 3, 3), opaco(0xFF0000));
        d.componer(Zona::nueva(2, 2, 3, 3));
        d.anotar(&original, Zona::nueva(2, 2, 3, 3));
        assert!(d.modificado());
        assert_eq!(pixel(&d, 3, 3), opaco(0xFF0000));
        assert!(d.deshacer());
        assert_eq!(pixel(&d, 3, 3), BLANCO);
        assert!(!d.modificado());
        assert!(d.rehacer());
        assert_eq!(pixel(&d, 3, 3), opaco(0xFF0000));
    }

    #[test]
    fn las_capas_se_juntan_y_vuelven() {
        let mut d = Documento::nuevo(Mapa::nuevo(4, 4, BLANCO));
        d.agregar_capa();
        d.mapa_mut().rellenar(Zona::nueva(0, 0, 1, 1), opaco(0x00FF00));
        d.componer(d.entera());
        assert_eq!((d.capas.len(), pixel(&d, 0, 0), pixel(&d, 1, 1)), (2, opaco(0x00FF00), BLANCO));
        d.ver_capa(1);
        assert_eq!(pixel(&d, 0, 0), BLANCO);
        d.ver_capa(1);
        d.combinar_capa();
        assert_eq!((d.capas.len(), pixel(&d, 0, 0)), (1, opaco(0x00FF00)));
        assert!(d.deshacer());
        assert_eq!(d.capas.len(), 2);
        assert!(!d.translucida);
    }
}
