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

    fn pintar_pestanas(&mut self, l: &Lienzo, v: &Ventana) {
        // A la derecha quedan los botones de la ventana y un tramo para arrastrarla.
        let libre = (v.ancho - 8.0 - 40.0 - 140.0 - 40.0).max(60.0);
        let ancho = (libre / self.pestanas.len() as f32).clamp(32.0, 240.0).floor();
        let mut x = 8.0;
        let sobre = self.zonas.sobre;
        for (i, p) in self.pestanas.iter().enumerate() {
            let r = Rect::new(x, 8.0, ancho, 32.0);
            let activa = i == self.activa;
            let encima = sobre == Some(Z::Pestana(i)) || sobre == Some(Z::Cerrar(i));
            if activa {
                l.redondo(r, 7.0, CROMO);
                l.rellenar(Rect::new(r.x, r.y + 16.0, r.w, 16.0), CROMO);
            } else if encima {
                l.redondo(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, 27.0), 5.0, tema::RESALTE);
            } else if i + 1 != self.activa {
                l.linea(r.derecha() - 0.5, r.y + 9.0, r.derecha() - 0.5, r.y + 23.0, tema::BORDE_TARJETA, 1.0);
            }
            self.zonas.poner(r, Z::Pestana(i));
            let cerrar = Rect::new(r.derecha() - 28.0, r.y + 4.0, 24.0, 24.0);
            let con_cerrar = ancho >= 72.0 || activa;
            let fin = if con_cerrar { cerrar.x - 2.0 } else { r.derecha() - 4.0 };
            l.texto(&Pestana::nombre(p), Rect::new(r.x + 10.0, r.y, (fin - r.x - 10.0).max(0.0), r.h), Estilo::new(12.0), tema::TINTA);
            if con_cerrar {
                let en_cerrar = sobre == Some(Z::Cerrar(i));
                if en_cerrar {
                    l.redondo(cerrar, 4.0, tema::RESALTE);
                }
                self.zonas.poner(cerrar, Z::Cerrar(i));
                if p.sin_guardar() && !encima {
                    l.circulo(cerrar.x + 12.0, cerrar.y + 12.0, 4.0, tema::TINTA, None);
                } else {
                    l.icono('\u{E8BB}', cerrar, 9.0, tema::TINTA);
                }
            }
            x += ancho;
        }
        let mas = Rect::new(x + 4.0, 10.0, 32.0, 28.0);
        icono(l, &mut self.zonas, mas, Z::Nueva, '\u{E710}');
    }

    fn pintar_menu(&mut self, l: &Lienzo, v: &Ventana) {
        l.rellenar(Rect::new(0.0, PESTANAS, v.ancho, MENU), CROMO);
        let mut x = 8.0;
        for (texto, z) in [("Archivo", Z::Archivo), ("Editar", Z::Editar), ("Ver", Z::Ver)] {
            let ancho = (l.ancho_texto(texto, Estilo::new(14.0)) + 22.0).ceil();
            let r = Rect::new(x, PESTANAS + 5.0, ancho, 30.0);
            self.zonas.boton(l, r, z, true, tema::CLARO);
            l.texto(texto, r, Estilo::new(14.0).centro(), tema::TINTA);
            x += ancho + 4.0;
        }
        let ajustes = Rect::new(v.ancho - 44.0, PESTANAS + 5.0, 34.0, 30.0);
        self.zonas.boton(l, ajustes, Z::Ajustes, true, tema::CLARO);
        l.icono('\u{E713}', ajustes, 16.0, tema::TINTA);
        l.linea(0.0, PESTANAS + MENU - 0.5, v.ancho, PESTANAS + MENU - 0.5, tema::DIVISOR, 1.0);
    }

    fn pintar_estado(&mut self, l: &Lienzo, v: &Ventana) {
        let y = v.alto - ESTADO;
        l.rellenar(Rect::new(0.0, y, v.ancho, ESTADO), CROMO);
        l.linea(0.0, y + 0.5, v.ancho, y + 0.5, tema::DIVISOR, 1.0);
        let letra = Estilo::new(12.0);
        let separar = |l: &Lienzo, x: f32| l.linea(x + 0.5, y + 8.0, x + 0.5, y + ESTADO - 8.0, tema::BORDE_TARJETA, 1.0);
        let p = &self.pestanas[self.activa];
        let c = p.vista.cursor;
        let columna = p.texto.linea(c.linea)[..c.col].chars().count() + 1;
        let donde = format!("Ln {}, Col {columna}", c.linea + 1);
        l.texto(&donde, Rect::new(16.0, y, 200.0, ESTADO), letra, tema::TINTA);
        let x = 16.0 + l.ancho_texto(&donde, letra).max(96.0) + 12.0;
        separar(l, x);
        let total = p.texto.letras();
        let cuantos = match &self.aviso {
            Some((a, _)) => a.clone(),
            None if p.vista.hay_seleccion() => {
                let (a, b) = p.vista.seleccion();
                format!("{} de {total} caracteres", p.texto.letras_entre(a, b))
            }
            None => format!("{total} {}", if total == 1 { "carácter" } else { "caracteres" }),
        };
        let derecha = v.ancho - 340.0;
        l.texto(&cuantos, Rect::new(x + 12.0, y, (derecha - x - 20.0).max(0.0), ESTADO), letra, tema::TINTA);
        let zoom = Rect::new(derecha, y + 3.0, 64.0, ESTADO - 6.0);
        separar(l, derecha - 4.0);
        self.zonas.boton(l, zoom, Z::Zoom, true, tema::CLARO);
        l.texto(&format!("{} %", self.ajustes.zoom), zoom, letra.centro(), tema::TINTA);
        separar(l, v.ancho - 272.0);
        l.texto(p.texto.salto.nombre(), Rect::new(v.ancho - 260.0, y, 130.0, ESTADO), letra, tema::TINTA);
        separar(l, v.ancho - 128.0);
        l.texto(p.codificacion.nombre(), Rect::new(v.ancho - 116.0, y, 110.0, ESTADO), letra, tema::TINTA);
    }

    fn pintar_busqueda(&mut self, l: &Lienzo, v: &Ventana, acento: Color) {
        let Some(b) = &mut self.busqueda else { return };
        let ancho = 392.0;
        let r = Rect::new((v.ancho - ancho - 24.0).max(8.0), PESTANAS + MENU + 6.0, ancho, if b.con_reemplazo { 88.0 } else { 48.0 });
        panel(l, r);
        self.zonas.poner(r, Z::Panel);
        let abrir = Rect::new(r.x + 4.0, r.y + 8.0, 28.0, 32.0);
        icono(l, &mut self.zonas, abrir, Z::Expandir, if b.con_reemplazo { '\u{E70D}' } else { '\u{E76C}' });
        let campo = Rect::new(r.x + 36.0, r.y + 8.0, 208.0, 32.0);
        caja(l, campo, &mut b.buscado, "Buscar", acento);
        self.zonas.poner(campo, Z::Buscado);
        let en = |i: f32| Rect::new(r.x + 250.0 + i * 33.0, r.y + 8.0, 32.0, 32.0);
        icono(l, &mut self.zonas, en(0.0), Z::Anterior, '\u{E70E}');
        icono(l, &mut self.zonas, en(1.0), Z::Siguiente, '\u{E70D}');
        icono(l, &mut self.zonas, en(2.0), Z::Opciones, '\u{E712}');
        icono(l, &mut self.zonas, en(3.0), Z::CerrarBusqueda, '\u{E711}');
        if b.con_reemplazo {
            let campo = Rect::new(r.x + 36.0, r.y + 48.0, 208.0, 32.0);
            caja(l, campo, &mut b.reemplazo, "Reemplazar", acento);
            self.zonas.poner(campo, Z::Reemplazo);
            for (boton, z, texto) in [(Rect::new(r.x + 250.0, r.y + 48.0, 86.0, 32.0), Z::Reemplazar, "Reemplazar"), (Rect::new(r.x + 340.0, r.y + 48.0, 46.0, 32.0), Z::ReemplazarTodo, "Todo")] {
                kit::controles::boton(l, boton, texto, self.zonas.encima(z), None);
                self.zonas.poner(boton, z);
            }
        }
    }

    fn pintar_ir(&mut self, l: &Lienzo, v: &Ventana, acento: Color) {
        let Some(c) = &mut self.ir_a else { return };
        let r = Rect::new((v.ancho - 320.0 - 24.0).max(8.0), PESTANAS + MENU + 6.0, 320.0, 48.0);
        panel(l, r);
        self.zonas.poner(r, Z::Panel);
        l.texto("Ir a la línea", Rect::new(r.x + 14.0, r.y, 100.0, r.h), Estilo::new(14.0), tema::TINTA);
        let campo = Rect::new(r.x + 112.0, r.y + 8.0, 100.0, 32.0);
        caja(l, campo, c, "", acento);
        self.zonas.poner(campo, Z::Linea);
        let ir = Rect::new(r.x + 220.0, r.y + 8.0, 54.0, 32.0);
        kit::controles::boton(l, ir, "Ir", self.zonas.encima(Z::Ir), Some(acento));
        self.zonas.poner(ir, Z::Ir);
        icono(l, &mut self.zonas, Rect::new(r.x + 280.0, r.y + 8.0, 32.0, 32.0), Z::CerrarBusqueda, '\u{E711}');
    }
}
