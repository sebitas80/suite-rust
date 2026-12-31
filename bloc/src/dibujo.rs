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

fn icono(l: &Lienzo, zonas: &mut Zonas<Z>, r: Rect, z: Z, glifo: char) {
    zonas.boton(l, r, z, true, tema::CLARO);
    l.icono(glifo, r, 12.0, tema::TINTA);
}

impl Bloc {
    pub(crate) fn pintar_todo(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        let acento = tema::acento();
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho - 140.0, PESTANAS), tema::FONDO);
        }
        self.pintar_pestanas(l, v);
        if self.en_pagina {
            self.pintar_pagina(l, v, acento);
        } else {
            self.pintar_menu(l, v);
            let abajo = if self.ajustes.barra_estado { v.alto - ESTADO } else { v.alto };
            let area = Rect::new(0.0, PESTANAS + MENU, v.ancho, (abajo - PESTANAS - MENU).max(20.0));
            l.rellenar(area, PAPEL);
            self.editor.acomodar(area);
            let enfocado = !self.en_campo() && self.menu.is_none() && self.con_foco;
            let p = &mut self.pestanas[self.activa];
            self.editor.pintar(l, &p.texto, &mut p.vista, tema::TINTA, tema::TARJETA, acento, enfocado && self.parpadeo);
            let (total, pos) = self.editor.medidas(&p.texto, &p.vista);
            self.barra.ajustar(area, total);
            self.barra.pos = pos.min(self.barra.maximo());
            self.barra.pintar(l, tema::TINTA_APAGADA);
            if self.ajustes.barra_estado {
                self.pintar_estado(l, v);
            }
            self.pintar_busqueda(l, v, acento);
            self.pintar_ir(l, v, acento);
        }
        if let Some(m) = &mut self.menu {
            m.pintar(l, v);
        }
    }

}
