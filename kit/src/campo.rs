//! Cuadro de texto de una línea (búsqueda).
use crate::lienzo::{Color, Estilo, Lienzo, Rect};
use crate::tema;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

#[derive(Default)]
pub struct Campo {
    pub texto: Vec<char>,
    cursor: usize,
    ancla: usize,
    pub enfocado: bool,
    /// Tamaño de letra; 0 es el normal (14).
    pub tam: f32,
    /// Posición x de cada corte entre letras, medida al pintar.
    cortes: Vec<f32>,
    desplazado: f32,
}

impl Campo {
    pub fn cadena(&self) -> String {
        self.texto.iter().collect()
    }

    fn seleccion(&self) -> (usize, usize) {
        (self.cursor.min(self.ancla), self.cursor.max(self.ancla))
    }

    fn reemplazar(&mut self, nuevo: &str) {
        let (a, b) = self.seleccion();
        let letras: Vec<char> = nuevo.chars().filter(|c| !c.is_control()).collect();
        let n = letras.len();
        self.texto.splice(a..b, letras);
        self.cursor = a + n;
        self.ancla = self.cursor;
    }

    /// Pone un texto y lo deja seleccionado hasta `hasta` letras.
    pub fn poner(&mut self, texto: &str, hasta: usize) {
        self.texto = texto.chars().collect();
        self.ancla = 0;
        self.cursor = hasta.min(self.texto.len());
    }

    pub fn vaciar(&mut self) {
        self.texto.clear();
        self.cursor = 0;
        self.ancla = 0;
    }

    pub fn caracter(&mut self, c: char) {
        self.reemplazar(&c.to_string());
    }

    pub fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, ventana: HWND) {
        let n = self.texto.len();
        let (a, b) = self.seleccion();
        let mover = |nuevo: usize, s: &mut Campo| {
            s.cursor = nuevo;
            if !mayus {
                s.ancla = nuevo;
            }
        };
        match vk {
            0x08 => {
                if a == b && a > 0 {
                    self.ancla = a - 1;
                }
                self.reemplazar("");
            }
            0x2E => {
                if a == b && b < n {
                    self.ancla = b + 1;
                }
                self.reemplazar("");
            }
            0x25 => mover(self.cursor.saturating_sub(1), self),
            0x27 => mover((self.cursor + 1).min(n), self),
            0x24 => mover(0, self),
            0x23 => mover(n, self),
            0x41 if ctrl => {
                self.ancla = 0;
                self.cursor = n;
            }
            0x43 | 0x58 if ctrl && a != b => {
                copiar(&self.texto[a..b].iter().collect::<String>(), ventana);
                if vk == 0x58 {
                    self.reemplazar("");
                }
            }
            0x56 if ctrl => {
                if let Some(t) = pegar(ventana) {
                    self.reemplazar(t.lines().next().unwrap_or(""));
                }
            }
            _ => {}
        }
    }

    pub fn clic(&mut self, x: f32) {
        let x = x + self.desplazado;
        let i = self.cortes.iter().enumerate().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(0, |p| p.0);
        self.cursor = i.min(self.texto.len());
        self.ancla = self.cursor;
    }

    /// `r` es la zona de escritura; `ayuda` se ve cuando está vacío.
    pub fn pintar(&mut self, l: &Lienzo, r: Rect, ayuda: &str, acento: Color) {
        self.pintar_en(l, r, ayuda, acento, tema::CLARO);
    }

    /// Con los colores de un tema.
    pub fn pintar_en(&mut self, l: &Lienzo, r: Rect, ayuda: &str, acento: Color, p: tema::Paleta) {
        let e = Estilo::new(if self.tam > 0.0 { self.tam } else { 14.0 });
        self.cortes = (0..=self.texto.len()).map(|i| l.ancho_texto(&self.texto[..i].iter().collect::<String>(), e)).collect();
        let cur = self.cortes[self.cursor.min(self.texto.len())];
        self.desplazado = self.desplazado.min(cur).max(cur - r.w + 2.0).max(0.0);
        l.recortar(r);
        let x0 = r.x - self.desplazado;
        if self.texto.is_empty() {
            l.texto(ayuda, r, e, p.tinta_suave);
        }
        let (a, b) = self.seleccion();
        if self.enfocado && a != b {
            l.rellenar(Rect::new(x0 + self.cortes[a], r.y + 6.0, self.cortes[b] - self.cortes[a], r.h - 12.0), Color { a: 0.35, ..acento });
        }
        l.texto(&self.cadena(), Rect::new(x0, r.y, r.w + self.desplazado + 4000.0, r.h), e, p.tinta);
        if self.enfocado {
            let x = (x0 + cur).floor() + 0.5;
            l.linea(x, r.y + 7.0, x, r.abajo() - 7.0, p.tinta, 1.0);
        }
        l.fin_recorte();
    }
}

/// Copia texto al portapapeles.
pub fn copiar(t: &str, ventana: HWND) {
    let w: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(ventana)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                p.copy_from_nonoverlapping(w.as_ptr(), w.len());
                let _ = GlobalUnlock(h);
                let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

/// El texto del portapapeles.
pub fn pegar(ventana: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(ventana)).ok()?;
        let texto = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(g);
            Some(s)
        });
        let _ = CloseClipboard();
        texto
    }
}
