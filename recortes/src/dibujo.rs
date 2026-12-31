//! Todo lo que se ve: la barra, la captura con sus anotaciones y la capa para elegir qué recortar.
use crate::captura;
use crate::marcas::{Forma, Marca, Tipo};
use crate::{COLORES, Fase, Herramienta, Modo, Recortes, Seleccion, Z};
use kit::controles::deslizador;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

const TITULO: f32 = 32.0;
const HERRAMIENTAS: f32 = 56.0;
/// Alto de la barra de título más la de herramientas.
pub const BARRAS: f32 = TITULO + HERRAMIENTAS;

/// El grosor más chico y el más grande de cada herramienta, en píxeles.
pub fn limites(h: Herramienta) -> (f32, f32) {
    match h {
        Herramienta::Resaltador => (8.0, 60.0),
        _ => (1.0, 24.0),
    }
}

/// Los colores elegidos se ven tal cual, también en el tema oscuro.
fn sin_noche(dibujar: impl FnOnce()) {
    let antes = tema::oscuro();
    tema::poner_oscuro(false);
    dibujar();
    tema::poner_oscuro(antes);
}

fn icono_de_formas(l: &Lienzo, r: Rect, c: Color) {
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    l.contorno(Rect::new(x - 9.0, y - 9.0, 12.0, 12.0), 1.0, c);
    l.circulo(x + 2.5, y + 2.5, 6.0, c, Some(1.0));
}

impl Recortes {
    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        if matches!(self.fase, Fase::Eligiendo(_)) {
            // La selección se saca un momento para poder anotar zonas mientras se pinta.
            if let Fase::Eligiendo(s) = std::mem::replace(&mut self.fase, Fase::Inicio) {
                self.capa_de_seleccion(l, &s);
                self.fase = Fase::Eligiendo(s);
            }
            return;
        }
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), tema::FONDO);
        }
        l.icono('\u{F406}', Rect::new(14.0, 0.0, 16.0, TITULO), 14.0, tema::acento());
        l.texto("Recortes", Rect::new(40.0, 0.0, 200.0, TITULO), Estilo::new(12.0), if v.activa { tema::TINTA } else { tema::TINTA_APAGADA });
        self.barra(l, v);

        let area = Rect::new(16.0, BARRAS + 8.0, v.ancho - 32.0, v.alto - BARRAS - 24.0);
        if self.doc.is_some() {
            self.documento(l, v, area);
        } else {
            let medio = area.y + area.h / 2.0;
            l.texto("Presiona Nuevo para comenzar a recortar", Rect::new(area.x, medio - 28.0, area.w, 28.0), Estilo::new(16.0).centro(), tema::TINTA);
            l.texto("Ctrl+N: nueva captura · Ctrl+O: abrir una imagen", Rect::new(area.x, medio + 4.0, area.w, 22.0), Estilo::new(13.0).centro(), tema::TINTA_SUAVE);
        }
        if self.paleta {
            self.opciones_de_herramienta(l, v);
        }
        if let Some((texto, _)) = &self.aviso {
            let w = (l.ancho_texto(texto, Estilo::new(13.0)) + 32.0).min(v.ancho - 16.0);
            let r = Rect::new(((v.ancho - w) / 2.0).round(), v.alto - 44.0, w, 32.0);
            l.redondo(r, 6.0, tema::TARJETA);
            l.contorno(r, 6.0, tema::BORDE_TARJETA);
            l.texto(texto, r, Estilo::new(13.0).centro(), tema::TINTA);
        }
        if let Some(m) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    fn boton_de_barra(&mut self, l: &Lienzo, r: Rect, z: Z, habilitado: bool, elegido: bool) {
        if habilitado && (self.zonas.encima(z) || elegido) {
            l.redondo(r, 4.0, tema::RESALTE);
        }
        if elegido {
            l.redondo(Rect::new(r.x + r.w / 2.0 - 8.0, r.abajo() - 3.0, 16.0, 3.0), 1.5, tema::acento());
        }
        if habilitado {
            self.zonas.poner(r, z);
        }
    }

}
