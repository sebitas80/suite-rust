//! La cola de reproducción: qué suena, en qué orden, aleatorio y repetición.
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Repetir {
    #[default]
    No,
    Todo,
    Una,
}

#[derive(Default)]
pub struct Cola {
    pub pistas: Vec<PathBuf>,
    pub actual: Option<usize>,
    pub aleatorio: bool,
    pub repetir: Repetir,
    /// Índices de `pistas` en el orden en que suenan.
    orden: Vec<usize>,
    azar: u64,
}

impl Cola {
    pub fn nueva(semilla: u64) -> Cola {
        Cola { azar: semilla | 1, ..Default::default() }
    }

    pub fn ruta(&self) -> Option<&PathBuf> {
        self.pistas.get(self.actual?)
    }

    fn sortear(&mut self, n: usize) -> usize {
        // xorshift: alcanza para mezclar canciones.
        self.azar ^= self.azar << 13;
        self.azar ^= self.azar >> 7;
        self.azar ^= self.azar << 17;
        (self.azar % n.max(1) as u64) as usize
    }

    /// Rehace el orden de reproducción; la pista actual queda primera al mezclar.
    fn ordenar(&mut self) {
        self.orden = (0..self.pistas.len()).collect();
        if !self.aleatorio {
            return;
        }
        for i in (1..self.orden.len()).rev() {
            let j = self.sortear(i + 1);
            self.orden.swap(i, j);
        }
        if let Some(a) = self.actual
            && let Some(p) = self.orden.iter().position(|&i| i == a)
        {
            self.orden.swap(0, p);
        }
    }

    /// Cambia la cola entera y empieza en `desde`.
    pub fn poner(&mut self, pistas: Vec<PathBuf>, desde: usize) {
        self.pistas = pistas;
        self.actual = (!self.pistas.is_empty()).then(|| desde.min(self.pistas.len() - 1));
        self.ordenar();
    }

    pub fn agregar(&mut self, nuevas: Vec<PathBuf>) {
        self.insertar(self.pistas.len(), nuevas);
    }

    pub fn a_continuacion(&mut self, nuevas: Vec<PathBuf>) {
        let i = self.actual.map_or(0, |a| a + 1);
        self.insertar(i, nuevas);
    }

    fn insertar(&mut self, en: usize, nuevas: Vec<PathBuf>) {
        let n = nuevas.len();
        let en = en.min(self.pistas.len());
        self.pistas.splice(en..en, nuevas);
        if self.actual.is_some_and(|a| a >= en) {
            self.actual = self.actual.map(|a| a + n);
        }
        // Sin aleatorio es el orden de la lista; con él, lo nuevo se mete detrás de lo que suena.
        if self.aleatorio {
            let donde = self.actual.and_then(|a| self.orden.iter().position(|&i| i == a.saturating_sub(if a >= en { n } else { 0 }))).map_or(self.orden.len(), |p| p + 1);
            for i in &mut self.orden {
                if *i >= en {
                    *i += n;
                }
            }
            self.orden.splice(donde.min(self.orden.len())..donde.min(self.orden.len()), en..en + n);
        } else {
            self.ordenar();
        }
    }

    pub fn quitar(&mut self, i: usize) {
        if i >= self.pistas.len() {
            return;
        }
        self.pistas.remove(i);
        self.orden.retain(|&x| x != i);
        for x in &mut self.orden {
            if *x > i {
                *x -= 1;
            }
        }
        self.actual = match self.actual {
            Some(a) if a > i => Some(a - 1),
            Some(a) if a == i => (!self.pistas.is_empty()).then(|| a.min(self.pistas.len() - 1)),
            a => a,
        };
    }

    pub fn vaciar(&mut self) {
        self.pistas.clear();
        self.orden.clear();
        self.actual = None;
    }

    /// Sube o baja una pista un lugar.
    pub fn mover(&mut self, i: usize, arriba: bool) {
        let j = if arriba { i.checked_sub(1) } else { Some(i + 1) };
        let Some(j) = j.filter(|&j| j < self.pistas.len() && i < self.pistas.len()) else { return };
        self.pistas.swap(i, j);
        self.actual = self.actual.map(|a| if a == i { j } else if a == j { i } else { a });
        if !self.aleatorio {
            self.ordenar();
        }
    }

    pub fn saltar(&mut self, i: usize) {
        if i < self.pistas.len() {
            self.actual = Some(i);
        }
    }

    /// Pasa a la siguiente. `sola` es que terminó la anterior (respeta "repetir una").
    pub fn siguiente(&mut self, sola: bool) -> Option<usize> {
        let a = self.actual?;
        if sola && self.repetir == Repetir::Una {
            return Some(a);
        }
        let p = self.orden.iter().position(|&i| i == a)?;
        let n = match self.orden.get(p + 1) {
            Some(&n) => n,
            None if self.repetir != Repetir::No => *self.orden.first()?,
            None => return None,
        };
        self.actual = Some(n);
        Some(n)
    }

    pub fn anterior(&mut self) -> Option<usize> {
        let a = self.actual?;
        let p = self.orden.iter().position(|&i| i == a)?;
        let n = match p.checked_sub(1) {
            Some(p) => self.orden[p],
            None if self.repetir != Repetir::No => *self.orden.last()?,
            None => return None,
        };
        self.actual = Some(n);
        Some(n)
    }

    pub fn hay_siguiente(&self) -> bool {
        self.actual.is_some_and(|a| self.repetir != Repetir::No || self.orden.last() != Some(&a))
    }

    pub fn alternar_aleatorio(&mut self) {
        self.aleatorio = !self.aleatorio;
        self.ordenar();
    }

    pub fn ciclar_repetir(&mut self) {
        self.repetir = match self.repetir {
            Repetir::No => Repetir::Todo,
            Repetir::Todo => Repetir::Una,
            Repetir::Una => Repetir::No,
        };
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn rutas(n: usize) -> Vec<PathBuf> {
        (0..n).map(|i| PathBuf::from(i.to_string())).collect()
    }

    #[test]
    fn en_orden_y_con_repeticion() {
        let mut c = Cola::nueva(7);
        c.poner(rutas(3), 1);
        assert_eq!(c.siguiente(true), Some(2));
        assert_eq!(c.siguiente(true), None);
        c.repetir = Repetir::Todo;
        assert_eq!(c.siguiente(true), Some(0));
        c.repetir = Repetir::Una;
        assert_eq!(c.siguiente(true), Some(0));
        assert_eq!(c.siguiente(false), Some(1));
        assert_eq!(c.anterior(), Some(0));
        assert_eq!(c.anterior(), Some(2));
    }

    #[test]
    fn el_aleatorio_pasa_una_vez_por_cada_una() {
        let mut c = Cola::nueva(12345);
        c.poner(rutas(20), 4);
        c.alternar_aleatorio();
        let mut vistas = vec![4];
        while let Some(i) = c.siguiente(true) {
            vistas.push(i);
        }
        vistas.sort();
        assert_eq!(vistas, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn insertar_y_quitar_no_pierden_lo_que_suena() {
        for aleatorio in [false, true] {
            let mut c = Cola::nueva(99);
            c.poner(rutas(5), 2);
            if aleatorio {
                c.alternar_aleatorio();
            }
            c.a_continuacion(vec!["x".into()]);
            assert_eq!(c.ruta().unwrap(), &PathBuf::from("2"));
            assert_eq!(c.siguiente(true).map(|i| c.pistas[i].clone()), Some("x".into()), "aleatorio {aleatorio}");
            c.quitar(0);
            assert_eq!(c.ruta().unwrap(), &PathBuf::from("x"));
            c.agregar(vec!["y".into()]);
            assert_eq!(c.ruta().unwrap(), &PathBuf::from("x"));
            let mut vistas: Vec<usize> = c.orden.clone();
            vistas.sort();
            assert_eq!(vistas, (0..c.pistas.len()).collect::<Vec<_>>());
        }
    }
}
