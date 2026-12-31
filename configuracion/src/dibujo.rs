//! La barra lateral, el título con su camino y las filas de cada página.
use crate::filas::{Control, Fila};
use crate::indice::{self, SECCIONES};
use crate::{Config, Z};
use kit::controles::{boton, desplegable, interruptor, tarjeta};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

pub const TITULO: f32 = 40.0;
pub const OPCION: f32 = 34.0;
/// Dónde empiezan las filas.
const ARRIBA: f32 = 108.0;

fn alto(f: &Fila) -> f32 {
    match f.control {
        Control::Grupo => 40.0,
        _ if f.detalle.is_empty() => 54.0,
        _ => 66.0,
    }
}

impl Config {
    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), tema::FONDO);
        }
        let lateral = if v.ancho >= 900.0 { 280.0 } else { 56.0 };
        self.barra_lateral(l, v, lateral);
        self.contenido(l, v, lateral);
        self.barra_de_titulo(l, v);
        // Con la barra compacta, el cuadro de búsqueda aparece flotando.
        if lateral < 100.0 && self.busqueda.enfocado {
            let fondo = Rect::new(lateral, 44.0, 344.0, 46.0);
            l.redondo(fondo, 8.0, tema::EMERGENTE);
            l.contorno(fondo, 8.0, tema::BORDE_TARJETA);
            self.zonas.poner(fondo, Z::Fondo);
            self.caja_de_busqueda(l, Rect::new(fondo.x + 6.0, fondo.y + 6.0, fondo.w - 12.0, 34.0));
        }
        if !self.resultados.is_empty() {
            self.lista_de_resultados(l);
        }
        if self.emergente.is_some() {
            self.lista_abierta(l, v);
        }
    }

    fn barra_de_titulo(&mut self, l: &Lienzo, v: &Ventana) {
        let tinta = if v.activa { tema::TINTA } else { tema::TINTA_APAGADA };
        let atras = Rect::new(6.0, 4.0, 40.0, 32.0);
        let puede = !self.historial.is_empty();
        if puede {
            self.zonas.boton(l, atras, Z::Atras, true, tema::CLARO);
        }
        l.icono('\u{E72B}', atras, 12.0, if puede { tinta } else { tema::TINTA_APAGADA });
        l.texto("Configuración", Rect::new(56.0, 4.0, 200.0, 32.0), Estilo::new(12.0), tinta);
    }

}
