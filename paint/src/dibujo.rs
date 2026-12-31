//! La barra de menú, la cinta de herramientas, las barras de los costados y la de estado,
//! y lo que hace cada botón.
use crate::colores::PALETA;
use crate::formas::{self, Forma};
use crate::{Herramienta, Paint, Z};
use kit::{Color, Estilo, Lienzo, Rect, Respuesta, Ventana, tema};

const TITULO: f32 = 32.0;
const MENU: f32 = 40.0;
const CINTA: f32 = 98.0;
/// Alto de la barra de título más la del menú (desde acá se arrastra la ventana).
pub const ARRIBA: f32 = TITULO + MENU;
pub const ESTADO: f32 = 30.0;

/// Los colores elegidos se ven tal cual, también en el tema oscuro.
pub fn sin_noche<T>(f: impl FnOnce() -> T) -> T {
    let antes = tema::oscuro();
    tema::poner_oscuro(false);
    let r = f();
    tema::poner_oscuro(antes);
    r
}

/// Un balde inclinado, con su asa y la gota que cae.
fn balde(l: &Lienzo, x: f32, y: f32, c: Color) {
    l.trazo(&[(x - 7.0, y), (x, y - 7.0), (x + 7.0, y), (x, y + 7.0), (x - 7.0, y)], c, 1.3);
    l.linea(x - 7.0, y, x + 7.0, y, c, 1.3);
    l.linea(x - 3.5, y - 3.5, x - 3.5, y - 10.0, c, 1.3);
    l.circulo(x + 8.0, y + 5.5, 2.0, c, None);
}

/// El icono de una forma: su contorno en chico.
fn icono_de_forma(l: &Lienzo, f: Forma, r: Rect, c: Color) {
    let (a, b) = ((r.x + 4.0, r.y + 4.0), (r.derecha() - 4.0, r.abajo() - 4.0));
    let puntos = match f {
        Forma::Linea => vec![(a.0, b.1), (b.0, a.1)],
        Forma::Curva => formas::curva((a.0, b.1), (a.0, a.1 - 6.0), (b.0, b.1 + 6.0), (b.0, a.1)),
        Forma::Poligono => vec![(a.0, b.1), (a.0 + 2.0, a.1), (b.0 - 3.0, a.1 + 4.0), (b.0 - 5.0, a.1 + 7.0), (b.0, b.1), (a.0, b.1)],
        f => {
            let mut p = formas::contorno(f, a, b);
            p.push(p[0]);
            p
        }
    };
    l.trazo(&puntos, c, 1.0);
}

impl Paint {
    pub fn activar(&mut self, z: Z) -> Respuesta {
        match z {
            Z::MenuArchivo | Z::MenuEditar | Z::MenuVer | Z::MenuSeleccion | Z::MenuGirar | Z::MenuPinceles | Z::MenuFiguras | Z::MenuContorno | Z::MenuRelleno | Z::MenuZoom | Z::MenuFamilia | Z::MenuTamano => self.abrir_menu(z),
            Z::Guardar => return self.guardar(crate::archivo::Siguiente::Nada),
            Z::Deshacer => self.deshacer(),
            Z::Rehacer => self.rehacer(),
            Z::Usar(h) => self.usar(h),
            Z::Recortar => self.recortar_seleccion(),
            Z::Tamano => self.abrir_tamano(),
            Z::Voltear => self.transformar(|m| m.voltear(true)),
            Z::Figura(f) => {
                self.usar(Herramienta::Forma);
                self.figura = f;
            }
            Z::Color1 => self.segundo = false,
            Z::Color2 => self.segundo = true,
            Z::Paleta(i) => self.elegir_color(PALETA[i]),
            Z::Propio(i) => match self.propios.get(i).copied() {
                Some(c) => self.elegir_color(c),
                None => self.abrir_colores(),
            },
            Z::EditarColores => self.abrir_colores(),
            Z::Capas => self.capas_abiertas = !self.capas_abiertas,
            Z::Menos => self.zoom_al_centro(false),
            Z::Mas => self.zoom_al_centro(true),
            Z::Ajustar => self.ajustar_a_ventana(),
            Z::Negrita | Z::Cursiva | Z::Subrayado | Z::Tachado => {
                let v = match z {
                    Z::Negrita => &mut self.fuente.negrita,
                    Z::Cursiva => &mut self.fuente.cursiva,
                    Z::Subrayado => &mut self.fuente.subrayado,
                    _ => &mut self.fuente.tachado,
                };
                *v = !*v;
                self.redibujar_texto();
            }
            Z::FondoTexto => {
                self.fondo_texto = !self.fondo_texto;
                self.redibujar_texto();
            }
            Z::AgregarCapa => {
                self.asentar();
                self.doc.agregar_capa();
                self.miniaturas.clear();
            }
            Z::Capa(i) => {
                self.asentar();
                self.doc.activa = i.min(self.doc.capas.len() - 1);
            }
            Z::VerCapa(i) => {
                self.asentar();
                self.doc.ver_capa(i);
            }
            Z::DuplicarCapa | Z::CombinarCapa | Z::SubirCapa | Z::BajarCapa | Z::EliminarCapa => {
                self.asentar();
                match z {
                    Z::DuplicarCapa => self.doc.duplicar_capa(),
                    Z::CombinarCapa => self.doc.combinar_capa(),
                    Z::SubirCapa => self.doc.mover_capa(true),
                    Z::BajarCapa => self.doc.mover_capa(false),
                    _ => self.doc.eliminar_capa(),
                }
                self.miniaturas.clear();
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    fn elegir_color(&mut self, c: u32) {
        if self.segundo {
            self.color2 = c;
        } else {
            self.color1 = c;
        }
        self.redibujar_texto();
    }

    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho, v.alto), tema::FONDO);
        }
        let abajo = v.alto - if self.barra_estado && !self.completa { ESTADO } else { 0.0 };
        let derecha = v.ancho - if self.capas_abiertas && !self.completa { crate::vista::PANEL } else { 0.0 };
        let arriba = if self.completa { 0.0 } else { ARRIBA + CINTA };
        self.area = Rect::new(0.0, arriba, derecha, abajo - arriba);
        self.limitar_desplazamiento();
        self.dibujar_vista(l);
        if !self.completa {
            self.barra_de_menu(l, v);
            self.cinta(l, v);
            self.barras_de_costado(l);
            if self.cuadro.is_some() {
                self.barra_de_texto(l);
            }
            if self.capas_abiertas {
                self.panel_de_capas(l, v);
            }
            if self.barra_estado {
                self.barra_de_estado(l, v);
            }
        }
        if self.dialogo.is_some() {
            self.dibujar_dialogo(l, v);
        }
        if let Some(m) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    /// Botón plano con un icono; resalta al pasar y marca si está elegido.
    pub fn boton(&mut self, l: &Lienzo, r: Rect, z: Z, glifo: char, tam: f32, habilitado: bool, elegido: bool) {
        if elegido {
            l.redondo(r, 4.0, tema::TARJETA);
            l.contorno(r, 4.0, tema::BORDE_TARJETA);
            l.redondo(Rect::new(r.x + r.w / 2.0 - 8.0, r.abajo() - 3.0, 16.0, 3.0), 1.5, tema::acento());
        } else if habilitado && self.zonas.encima(z) {
            l.redondo(r, 4.0, tema::RESALTE);
        }
        if glifo != ' ' {
            l.icono(glifo, r, tam, if habilitado { tema::TINTA } else { tema::TINTA_APAGADA });
        }
        if habilitado {
            self.zonas.poner(r, z);
        }
    }

    fn texto_de_boton(&mut self, l: &Lienzo, r: Rect, z: Z, texto: &str) {
        if self.zonas.encima(z) {
            l.redondo(r, 4.0, tema::RESALTE);
        }
        l.texto(texto, r, Estilo::new(13.0).centro(), tema::TINTA);
        self.zonas.poner(r, z);
    }

    fn barra_de_menu(&mut self, l: &Lienzo, v: &Ventana) {
        let tinta = if v.activa { tema::TINTA } else { tema::TINTA_APAGADA };
        l.icono('\u{E790}', Rect::new(12.0, 0.0, 18.0, TITULO), 15.0, tema::acento());
        let titulo = format!("{}{} - Paint", if self.doc.modificado() { "• " } else { "" }, self.nombre());
        l.texto(&titulo, Rect::new(40.0, 0.0, v.ancho - 200.0, TITULO), Estilo::new(12.0), tinta);
        let y = TITULO + 4.0;
        self.texto_de_boton(l, Rect::new(8.0, y, 64.0, 32.0), Z::MenuArchivo, "Archivo");
        self.texto_de_boton(l, Rect::new(74.0, y, 56.0, 32.0), Z::MenuEditar, "Editar");
        self.texto_de_boton(l, Rect::new(132.0, y, 44.0, 32.0), Z::MenuVer, "Ver");
        l.linea(184.0, y + 8.0, 184.0, y + 24.0, tema::DIVISOR, 1.0);
        let (atras, adelante) = (self.doc.puede_deshacer() || self.forma_viva.is_some(), self.doc.puede_rehacer());
        self.boton(l, Rect::new(192.0, y, 34.0, 32.0), Z::Guardar, '\u{E74E}', 15.0, true, false);
        self.boton(l, Rect::new(230.0, y, 34.0, 32.0), Z::Deshacer, '\u{E7A7}', 15.0, atras, false);
        self.boton(l, Rect::new(268.0, y, 34.0, 32.0), Z::Rehacer, '\u{E7A6}', 15.0, adelante, false);
    }

}
