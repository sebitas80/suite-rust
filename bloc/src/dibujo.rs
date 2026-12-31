//! Pintar la ventana: pestañas, barra de menús, texto, barra de estado y los paneles flotantes.
use crate::{Bloc, CROMO, ESTADO, MENU, PAPEL, PESTANAS, Pestana, Z};
use kit::campo::Campo;
use kit::controles::Zonas;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

/// Fondo de un panel flotante, con su sombra.
fn panel(l: &Lienzo, r: Rect) {
    for i in (1..=10).rev() {
        let d = i as f32;
        l.redondo(Rect::new(r.x - d, r.y - d + 4.0, r.w + 2.0 * d, r.h + 2.0 * d), 8.0 + d, Color::alfa(0, 0.010));
    }
    l.redondo(r, 8.0, tema::EMERGENTE);
    l.contorno(r, 8.0, tema::BORDE_TARJETA);
}

/// Caja de escritura de Windows 11: con el foco, el borde de abajo toma el color de acento.
fn caja(l: &Lienzo, r: Rect, campo: &mut Campo, ayuda: &str, acento: Color) {
    l.redondo(r, 4.0, PAPEL);
    l.contorno(r, 4.0, tema::BORDE_TARJETA);
    if campo.enfocado {
        l.rellenar(Rect::new(r.x + 2.0, r.abajo() - 2.0, r.w - 4.0, 2.0), acento);
    } else {
        l.rellenar(Rect::new(r.x + 2.0, r.abajo() - 1.0, r.w - 4.0, 1.0), tema::TINTA_APAGADA);
    }
    campo.pintar_en(l, Rect::new(r.x + 10.0, r.y, r.w - 20.0, r.h), ayuda, acento, tema::CLARO);
}
