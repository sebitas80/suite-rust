//! Reproducción de video dentro del visor.
use crate::{PALETA, SUAVE, TEXTO};
use kit::controles::{Zonas, deslizador, valor_en};
use kit::imagenes::Pixeles;
use kit::medios::{self, Motor, duracion_en_texto};
use kit::menu::Elemento;
use kit::{Color, Estilo, Imagen, Lienzo, Rect, tema};
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};

#[derive(Clone, Copy, PartialEq)]
pub enum Z {
    Pantalla,
    Reproducir,
    Barra,
    Silencio,
    Volumen,
    Atras,
    Adelante,
    Velocidad,
    Repetir,
    Capturar,
    Completa,
}

/// Donde se copia cada cuadro: textura, imagen y medidas.
struct Destino {
    generacion: u64,
    textura: ID3D11Texture2D,
    imagen: Imagen,
    medida: (u32, u32),
}

pub struct Video {
    motor: Motor,
    destino: Option<Destino>,
    error: bool,
    repetir: bool,
    velocidad: f64,
    arrastrando: Option<(Z, Rect)>,
    /// Lo último pintado, para repintar solo cuando cambia algo.
    segundo: u64,
}

impl Video {
    pub fn abrir(ventana: isize, dispositivo: Option<&ID3D11Device>, ruta: &Path) -> Option<Video> {
        let mut motor = Motor::nuevo(ventana, Some(dispositivo?)).ok()?;
        let error = motor.abrir(ruta).is_err();
        motor.reproducir();
        Some(Video { motor, destino: None, error, repetir: false, velocidad: 1.0, arrastrando: None, segundo: u64::MAX })
    }

    pub fn aviso(&mut self, n: u32) {
        match n {
            medios::ERROR => self.error = true,
            medios::LISTO => self.motor.poner_velocidad(self.velocidad),
            medios::FIN if self.repetir => {
                self.motor.ir_a(0.0);
                self.motor.reproducir();
            }
            _ => {}
        }
    }

    pub fn intervalo(&self) -> u32 {
        if self.error {
            0
        } else if self.motor.pausado() {
            250
        } else {
            10
        }
    }

    pub fn latir(&mut self) -> bool {
        let segundo = (self.motor.posicion() * 4.0) as u64;
        let cambio = segundo != self.segundo;
        self.segundo = segundo;
        cambio || self.motor.hay_cuadro()
    }

    pub fn pintar(&mut self, l: &Lienzo, area: Rect, zonas: &mut Zonas<crate::Z>) {
        zonas.poner(area, crate::Z::Video(Z::Pantalla));
        if self.error {
            let c = Rect::new(area.x, area.y + area.h / 2.0 - 20.0, area.w, 40.0);
            l.texto("No se puede reproducir este video: falta un códec de Windows o el archivo está dañado.", c, Estilo::new(14.0).centro(), SUAVE);
            return;
        }
        let pantalla = Rect::new(area.x, area.y, area.w, area.h - 96.0);
        if let Some((w, h)) = self.motor.tamano_de_video() {
            let k = (pantalla.w / w as f32).min(pantalla.h / h as f32);
            let r = Rect::new((pantalla.x + (pantalla.w - w as f32 * k) / 2.0).round(), (pantalla.y + (pantalla.h - h as f32 * k) / 2.0).round(), (w as f32 * k).round(), (h as f32 * k).round());
            // No se copia a más resolución que la del video.
            let medida = ((r.w as u32).clamp(1, w), (r.h as u32).clamp(1, h));
            let nuevo = self.destino.as_ref().is_none_or(|d| d.generacion != l.generacion() || d.medida != medida);
            if nuevo {
                self.destino = l.textura_de_video(medida.0, medida.1).map(|(textura, imagen)| Destino { generacion: l.generacion(), textura, imagen, medida });
            }
            if let Some(d) = &self.destino {
                self.motor.cuadro(&d.textura, SIZE { cx: d.medida.0 as i32, cy: d.medida.1 as i32 }, nuevo);
                l.imagen(&d.imagen, r, 1.0);
            }
        }
        self.pintar_controles(l, Rect::new(area.x, area.abajo() - 96.0, area.w, 96.0), zonas);
    }

    fn pintar_controles(&mut self, l: &Lienzo, r: Rect, zonas: &mut Zonas<crate::Z>) {
        l.rellenar(r, Color::alfa(0x1C1C1C, 0.92));
        let acento = tema::acento_en_oscuro();
        let (aro, resto) = (Color::rgb(0x454545), Color::rgb(0x8A8A8A));
        let (posicion, total) = (self.motor.posicion(), self.motor.duracion());
        let chico = Estilo::new(12.0);
        l.texto(&duracion_en_texto(posicion), Rect::new(r.x + 16.0, r.y + 10.0, 60.0, 24.0), chico, TEXTO);
        l.texto(&duracion_en_texto(total), Rect::new(r.derecha() - 76.0, r.y + 10.0, 60.0, 24.0), chico.der(), TEXTO);
        let barra = Rect::new(r.x + 70.0, r.y + 10.0, r.w - 140.0, 24.0);
        zonas.poner(barra, crate::Z::Video(Z::Barra));
        let t = if total > 0.0 { (posicion / total) as f32 } else { 0.0 };
        deslizador(l, barra, t, acento, aro, resto, zonas.encima(crate::Z::Video(Z::Barra)));

        let y = r.y + 48.0;
        let centro = r.x + r.w / 2.0;
        let mut boton = |x: f32, z: Z, g: char, c: Color| {
            let caja = Rect::new(x, y, 40.0, 40.0);
            zonas.boton(l, caja, crate::Z::Video(z), true, PALETA);
            l.icono(g, caja, 16.0, c);
        };
        let volumen = self.motor.volumen() as f32;
        let mudo = self.motor.silencio() || volumen == 0.0;
        boton(r.x + 12.0, Z::Silencio, if mudo { '\u{E74F}' } else { '\u{E767}' }, TEXTO);
        boton(centro - 68.0, Z::Atras, '\u{ED3C}', TEXTO);
        boton(centro + 28.0, Z::Adelante, '\u{ED3D}', TEXTO);
        boton(r.derecha() - 132.0, Z::Repetir, '\u{E8EE}', if self.repetir { acento } else { TEXTO });
        boton(r.derecha() - 92.0, Z::Capturar, '\u{E722}', TEXTO);
        boton(r.derecha() - 52.0, Z::Completa, '\u{E740}', TEXTO);

        let play = Rect::new(centro - 20.0, y, 40.0, 40.0);
        zonas.poner(play, crate::Z::Video(Z::Reproducir));
        l.circulo(play.x + 20.0, y + 20.0, 20.0, acento, None);
        l.icono(if self.motor.pausado() { '\u{E768}' } else { '\u{E769}' }, play, 16.0, Color::rgb(0));

        let barra = Rect::new(r.x + 56.0, y + 8.0, 110.0, 24.0);
        zonas.poner(barra, crate::Z::Video(Z::Volumen));
        deslizador(l, barra, if mudo { 0.0 } else { volumen }, acento, aro, resto, zonas.encima(crate::Z::Video(Z::Volumen)));
        let caja = Rect::new(r.x + 176.0, y + 4.0, 56.0, 32.0);
        zonas.boton(l, caja, crate::Z::Video(Z::Velocidad), true, PALETA);
        let v = format!("{}x", self.velocidad);
        l.texto(&v, caja, Estilo::new(14.0).centro(), TEXTO);
    }

    fn aplicar_barra(&mut self, z: Z, r: Rect, x: f32) {
        let t = valor_en(r, x) as f64;
        match z {
            Z::Barra => self.motor.ir_a(t * self.motor.duracion()),
            Z::Volumen => {
                self.motor.silenciar(false);
                self.motor.poner_volumen(t);
            }
            _ => {}
        }
    }

    /// Las barras actúan al pulsar y se arrastran; devuelve si fue una de ellas.
    pub fn pulsar(&mut self, z: Z, r: Rect, x: f32) -> bool {
        if !matches!(z, Z::Barra | Z::Volumen) {
            return false;
        }
        self.arrastrando = Some((z, r));
        self.aplicar_barra(z, r, x);
        true
    }

    pub fn mover(&mut self, x: f32) -> bool {
        let Some((z, r)) = self.arrastrando else { return false };
        self.aplicar_barra(z, r, x);
        true
    }

    pub fn soltar(&mut self) {
        self.arrastrando = None;
    }

    pub fn activar(&mut self, z: Z) {
        match z {
            Z::Pantalla | Z::Reproducir => self.motor.alternar(),
            Z::Silencio => self.motor.silenciar(!self.motor.silencio()),
            Z::Atras => self.motor.ir_a(self.motor.posicion() - 10.0),
            Z::Adelante => self.motor.ir_a(self.motor.posicion() + 30.0),
            Z::Repetir => self.repetir = !self.repetir,
            _ => {}
        }
    }

    pub fn capturar(&mut self, dispositivo: Option<&ID3D11Device>) -> Option<Pixeles> {
        self.motor.capturar(dispositivo?)
    }

    pub fn menu_de_velocidad(&self) -> Vec<Elemento> {
        [0.25, 0.5, 1.0, 1.5, 2.0].iter().map(|&v| Elemento::item(crate::cmd::VELOCIDAD + (v * 4.0) as u32, format!("{v}x")).opcion(v == self.velocidad)).collect()
    }

    pub fn poner_velocidad(&mut self, v: f64) {
        self.velocidad = v;
        self.motor.poner_velocidad(v);
    }

    pub fn rueda(&mut self, pasos: f32) {
        self.motor.silenciar(false);
        self.motor.poner_volumen(self.motor.volumen() + pasos as f64 * 0.05);
    }

    /// Las teclas propias del video; las flechas solas siguen cambiando de archivo.
    pub fn tecla(&mut self, vk: u16, ctrl: bool) -> bool {
        match vk {
            0x20 => self.motor.alternar(),
            0x4D => self.activar(Z::Silencio),
            0x25 if ctrl => self.activar(Z::Atras),
            0x27 if ctrl => self.activar(Z::Adelante),
            0x26 => self.rueda(1.0),
            0x28 => self.rueda(-1.0),
            0x4C if ctrl => self.activar(Z::Repetir),
            _ => return false,
        }
        true
    }
}
