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

    fn barra_lateral(&mut self, l: &Lienzo, v: &Ventana, ancho: f32) {
        let ancha = ancho > 100.0;
        let mut y = 48.0;
        if ancha {
            let r = Rect::new(8.0, y, ancho - 16.0, 64.0);
            if self.zonas.encima(Z::Usuario) {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            self.zonas.poner(r, Z::Usuario);
            l.circulo(44.0, y + 32.0, 26.0, tema::acento(), None);
            let inicial: String = self.usuario.0.chars().take(1).flat_map(char::to_uppercase).collect();
            l.texto(&inicial, Rect::new(18.0, y + 6.0, 52.0, 52.0), Estilo::new(22.0).negrita().centro(), tema::TARJETA);
            l.texto(&self.usuario.0, Rect::new(82.0, y + 10.0, ancho - 96.0, 22.0), Estilo::new(14.0).negrita(), tema::TINTA);
            l.texto(&self.usuario.1, Rect::new(82.0, y + 32.0, ancho - 96.0, 20.0), Estilo::new(12.0), tema::TINTA_SUAVE);
            y += 76.0;
            self.caja_de_busqueda(l, Rect::new(16.0, y, ancho - 32.0, 34.0));
            y += 46.0;
        } else {
            let r = Rect::new(8.0, y, ancho - 16.0, 34.0);
            if self.zonas.encima(Z::Lupa) || self.busqueda.enfocado {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            l.icono('\u{E721}', Rect::new(r.x + 8.0, r.y, 28.0, r.h), 16.0, tema::TINTA);
            self.zonas.poner(r, Z::Lupa);
            y += 40.0;
        }
        let actual = indice::seccion(&self.pagina).to_string();
        let paso = ((v.alto - y - 6.0) / SECCIONES.len() as f32).min(38.0);
        for (i, (id, nombre, glifo)) in SECCIONES.into_iter().enumerate() {
            let r = Rect::new(8.0, y, ancho - 16.0, paso - 2.0);
            let elegida = id == actual;
            if elegida || self.zonas.encima(Z::Seccion(i)) {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            if elegida {
                l.redondo(Rect::new(r.x, r.y + r.h / 2.0 - 8.0, 3.0, 16.0), 1.5, tema::acento());
            }
            l.icono(glifo, Rect::new(r.x + 8.0, r.y, 28.0, r.h), 16.0, tema::TINTA);
            if ancha {
                l.texto(nombre, Rect::new(r.x + 46.0, r.y, r.w - 52.0, r.h), Estilo::new(14.0), tema::TINTA);
            }
            self.zonas.poner(r, Z::Seccion(i));
            y += paso;
        }
    }

    fn caja_de_busqueda(&mut self, l: &Lienzo, b: Rect) {
        l.redondo(b, 4.0, tema::TARJETA);
        l.contorno(b, 4.0, tema::BORDE_TARJETA);
        let raya = if self.busqueda.enfocado { 2.0 } else { 1.0 };
        l.rellenar(Rect::new(b.x + 2.0, b.abajo() - raya, b.w - 4.0, raya), if self.busqueda.enfocado { tema::acento() } else { tema::TINTA_APAGADA });
        self.busqueda.pintar(l, Rect::new(b.x + 12.0, b.y, b.w - 44.0, b.h), "Buscar una configuración", tema::acento());
        l.icono('\u{E721}', Rect::new(b.derecha() - 30.0, b.y, 24.0, b.h), 12.0, tema::TINTA_SUAVE);
        self.zonas.poner(b, Z::Buscar);
    }

}
