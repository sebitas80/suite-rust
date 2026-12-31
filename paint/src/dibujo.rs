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

    fn cinta(&mut self, l: &Lienzo, v: &Ventana) {
        let y = ARRIBA;
        l.rellenar(Rect::new(0.0, y, v.ancho, CINTA), tema::TARJETA);
        l.linea(0.0, y + CINTA - 0.5, v.ancho, y + CINTA - 0.5, tema::BORDE_TARJETA, 1.0);
        let grande = v.ancho >= 1070.0;
        let mediana = v.ancho >= 900.0;
        let separar = |l: &Lienzo, x: f32| l.linea(x, y + 8.0, x, y + CINTA - 8.0, tema::DIVISOR, 1.0);
        let nombre = |l: &Lienzo, x: f32, w: f32, t: &str| l.texto(t, Rect::new(x, y + CINTA - 22.0, w, 18.0), Estilo::new(11.0).centro(), tema::TINTA_SUAVE);
        let fila = y + 8.0;

        // Selección.
        let mut x = 8.0;
        let h = if self.herramienta == Herramienta::Libre { Herramienta::Libre } else { Herramienta::Rectangular };
        let r = Rect::new(x, fila + 4.0, 44.0, 36.0);
        self.boton(l, r, Z::Usar(h), ' ', 0.0, true, self.herramienta.selecciona());
        for i in 0..2 {
            // Un cuadro (o un lazo) punteado.
            let m = Rect::new(r.x + 12.0, r.y + 9.0, 20.0, 16.0);
            if h == Herramienta::Rectangular {
                for t in [0.0, 7.0, 14.0] {
                    l.linea(m.x + t, m.y + i as f32 * m.h, m.x + t + 4.0, m.y + i as f32 * m.h, tema::TINTA, 1.2);
                }
                for t in [0.0, 6.0, 12.0] {
                    l.linea(m.x + i as f32 * m.w, m.y + t, m.x + i as f32 * m.w, m.y + t + 4.0, tema::TINTA, 1.2);
                }
            } else {
                l.circulo(r.x + 20.0 + i as f32 * 6.0, r.y + 17.0, 8.0 - i as f32 * 2.0, tema::TINTA, Some(1.0));
            }
        }
        self.boton(l, Rect::new(x, fila + 42.0, 44.0, 18.0), Z::MenuSeleccion, '\u{E70D}', 9.0, true, false);
        nombre(l, x - 4.0, 52.0, "Selección");
        x += 52.0;
        separar(l, x);
        x += 6.0;

        // Imagen: recortar, tamaño, girar y voltear.
        let hay = self.seleccion.is_some();
        self.boton(l, Rect::new(x, fila, 34.0, 30.0), Z::Recortar, '\u{E7A8}', 15.0, hay, false);
        self.boton(l, Rect::new(x + 36.0, fila, 34.0, 30.0), Z::Tamano, '\u{E740}', 15.0, true, false);
        self.boton(l, Rect::new(x, fila + 32.0, 34.0, 30.0), Z::MenuGirar, '\u{E7AD}', 15.0, true, false);
        self.boton(l, Rect::new(x + 36.0, fila + 32.0, 34.0, 30.0), Z::Voltear, '\u{E8AB}', 15.0, true, false);
        nombre(l, x, 70.0, "Imagen");
        x += 76.0;
        separar(l, x);
        x += 6.0;

        // Herramientas.
        // El balde no está en la fuente de Windows: ese se dibuja.
        let herramientas = [(Herramienta::Lapiz, '\u{E70F}'), (Herramienta::Relleno, ' '), (Herramienta::Texto, '\u{E8D2}'), (Herramienta::Borrador, '\u{ED60}'), (Herramienta::Selector, '\u{EF3C}'), (Herramienta::Lupa, '\u{E721}')];
        for (i, (h, g)) in herramientas.into_iter().enumerate() {
            let r = Rect::new(x + (i % 3) as f32 * 34.0, fila + (i / 3) as f32 * 32.0, 32.0, 30.0);
            self.boton(l, r, Z::Usar(h), g, 16.0, true, self.herramienta == h);
            if h == Herramienta::Relleno {
                balde(l, r.x + 15.0, r.y + 16.0, tema::TINTA);
            }
        }
        nombre(l, x, 100.0, "Herramientas");
        x += 106.0;
        separar(l, x);
        x += 6.0;

        // Pinceles.
        let r = Rect::new(x, fila + 4.0, 44.0, 36.0);
        self.boton(l, r, Z::Usar(Herramienta::Pincel), '\u{E771}', 20.0, true, self.herramienta == Herramienta::Pincel);
        self.boton(l, Rect::new(x, fila + 42.0, 44.0, 18.0), Z::MenuPinceles, '\u{E70D}', 9.0, true, false);
        nombre(l, x - 4.0, 52.0, "Pinceles");
        x += 52.0;
        separar(l, x);
        x += 6.0;

        // Formas, con su contorno y su relleno.
        if grande {
            for (i, f) in Forma::TODAS.into_iter().enumerate() {
                let r = Rect::new(x + (i % 8) as f32 * 22.0, fila + (i / 8) as f32 * 21.0, 21.0, 20.0);
                let z = Z::Figura(f);
                if (self.herramienta == Herramienta::Forma && self.figura == f) || self.zonas.encima(z) {
                    l.redondo(r, 3.0, tema::RESALTE);
                    l.contorno(r, 3.0, tema::BORDE_TARJETA);
                }
                icono_de_forma(l, f, r, tema::TINTA);
                self.zonas.poner(r, z);
            }
            x += 8.0 * 22.0 + 4.0;
        } else {
            let r = Rect::new(x, fila + 4.0, 44.0, 36.0);
            self.boton(l, r, Z::Usar(Herramienta::Forma), ' ', 0.0, true, self.herramienta == Herramienta::Forma);
            icono_de_forma(l, self.figura, Rect::new(r.x + 10.0, r.y + 6.0, 24.0, 24.0), tema::TINTA);
            self.boton(l, Rect::new(x, fila + 42.0, 44.0, 18.0), Z::MenuFiguras, '\u{E70D}', 9.0, true, false);
            x += 48.0;
        }
        // Un cuadrado hueco para el contorno y uno lleno para el relleno.
        let r = Rect::new(x, fila, 32.0, 30.0);
        self.boton(l, r, Z::MenuContorno, ' ', 0.0, true, false);
        l.contorno(Rect::new(r.x + 9.0, r.y + 8.0, 14.0, 14.0), 2.0, if self.contorno { tema::TINTA } else { tema::TINTA_APAGADA });
        let r = Rect::new(x, fila + 32.0, 32.0, 30.0);
        self.boton(l, r, Z::MenuRelleno, ' ', 0.0, true, false);
        l.redondo(Rect::new(r.x + 9.0, r.y + 8.0, 14.0, 14.0), 2.0, if self.relleno { tema::TINTA } else { tema::DIVISOR });
        x += 34.0;
        nombre(l, x - if grande { 210.0 } else { 82.0 }, if grande { 210.0 } else { 82.0 }, "Formas");
        separar(l, x + 2.0);
        x += 8.0;

        // Colores 1 y 2, la paleta y los propios.
        for (i, (z, c, elegido)) in [(Z::Color1, self.color1, !self.segundo), (Z::Color2, self.color2, self.segundo)].into_iter().enumerate() {
            let r = Rect::new(x, fila + i as f32 * 32.0, 32.0, 30.0);
            if elegido {
                l.redondo(r, 4.0, tema::RESALTE);
                l.contorno(r, 4.0, tema::acento());
            }
            let (cx, cy, radio) = (r.x + 16.0, r.y + 15.0, if i == 0 { 12.0 } else { 10.0 });
            sin_noche(|| l.circulo(cx, cy, radio, Color::rgb(c), None));
            l.circulo(cx, cy, radio, tema::TINTA_APAGADA, Some(1.0));
            self.zonas.poner(r, z);
        }
        x += 36.0;
        let columnas = if mediana { 10 } else { 5 };
        let paso = 20.0;
        let mostrar: Vec<usize> = if mediana { (0..20).collect() } else { (0..5).chain(10..15).collect() };
        for (n, &i) in mostrar.iter().enumerate() {
            let (cx, cy) = (x + 10.0 + (n % columnas) as f32 * paso, fila + 10.0 + (n / columnas) as f32 * 21.0);
            sin_noche(|| l.circulo(cx, cy, 8.0, Color::rgb(PALETA[i]), None));
            l.circulo(cx, cy, 8.0, if self.zonas.encima(Z::Paleta(i)) { tema::acento() } else { tema::BORDE_TARJETA }, Some(1.0));
            self.zonas.poner(Rect::new(cx - 10.0, cy - 10.0, 20.0, 20.0), Z::Paleta(i));
        }
        for i in 0..columnas {
            let (cx, cy) = (x + 10.0 + i as f32 * paso, fila + 10.0 + 2.0 * 21.0);
            if let Some(&c) = self.propios.get(i) {
                sin_noche(|| l.circulo(cx, cy, 8.0, Color::rgb(c), None));
            }
            l.circulo(cx, cy, 8.0, tema::BORDE_TARJETA, Some(1.0));
            self.zonas.poner(Rect::new(cx - 10.0, cy - 10.0, 20.0, 20.0), Z::Propio(i));
        }
        x += columnas as f32 * paso + 6.0;
        // El botón de editar colores: un círculo con los seis tonos.
        let r = Rect::new(x, fila + 16.0, 34.0, 34.0);
        if self.zonas.encima(Z::EditarColores) {
            l.redondo(r, 4.0, tema::RESALTE);
        }
        sin_noche(|| {
            for (i, c) in [0xE81123, 0xFFB900, 0xFFF100, 0x16C60C, 0x0078D4, 0x886CE4].into_iter().enumerate() {
                let t = i as f32 * std::f32::consts::FRAC_PI_3;
                l.circulo(r.x + 17.0 + 7.0 * t.cos(), r.y + 17.0 + 7.0 * t.sin(), 4.5, Color::rgb(c), None);
            }
        });
        self.zonas.poner(r, Z::EditarColores);
        x += 38.0;
        nombre(l, x - columnas as f32 * paso - 80.0, columnas as f32 * paso + 80.0, "Colores");
        separar(l, x);
        x += 6.0;

        // Capas.
        let r = Rect::new(x, fila + 4.0, 40.0, 36.0);
        self.boton(l, r, Z::Capas, '\u{E81E}', 18.0, true, self.capas_abiertas);
        nombre(l, x - 6.0, 52.0, "Capas");
    }

    /// Las barras verticales de grosor y opacidad.
    fn barras_de_costado(&mut self, l: &Lienzo) {
        let con_grosor = matches!(self.herramienta, Herramienta::Lapiz | Herramienta::Pincel | Herramienta::Borrador | Herramienta::Forma);
        if !con_grosor {
            return;
        }
        let con_opacidad = self.herramienta != Herramienta::Borrador;
        let alto = 170.0_f32.min((self.area.h - 40.0) / if con_opacidad { 2.0 } else { 1.0 });
        if alto < 80.0 {
            return;
        }
        let total = if con_opacidad { alto * 2.0 + 12.0 } else { alto };
        let mut y = self.area.y + ((self.area.h - total) / 2.0).max(8.0);
        // Con las reglas puestas se corren para no taparlas.
        let x = if self.reglas { 30.0 } else { 10.0 };
        let grosor = (self.grosor() - 1.0) / 99.0;
        self.barra_vertical(l, Rect::new(x, y, 32.0, alto), Z::Grosor, grosor.max(0.0).sqrt(), ' ');
        // Tres trazos cada vez más gruesos: el tamaño.
        for (i, g) in [1.0, 2.0, 3.5].into_iter().enumerate() {
            let ly = y + 8.0 + i as f32 * 4.5;
            l.linea(x + 9.0, ly, x + 23.0, ly, tema::TINTA_SUAVE, g);
        }
        if con_opacidad {
            y += alto + 12.0;
            self.barra_vertical(l, Rect::new(x, y, 32.0, alto), Z::Opacidad, self.opacidad, '\u{E7A1}');
        }
        if self.zonas.encima(Z::Grosor) || matches!(self.accion, crate::Accion::Control(Z::Grosor)) {
            self.globo(l, x + 40.0, self.area.y + 20.0, &format!("Tamaño: {} px", self.grosor()));
        } else if self.zonas.encima(Z::Opacidad) || matches!(self.accion, crate::Accion::Control(Z::Opacidad)) {
            self.globo(l, x + 40.0, self.area.y + 20.0, &format!("Opacidad: {} %", (self.opacidad * 100.0).round()));
        }
    }

    fn globo(&self, l: &Lienzo, x: f32, y: f32, texto: &str) {
        let r = Rect::new(x, y, l.ancho_texto(texto, Estilo::new(12.0)) + 20.0, 26.0);
        l.redondo(r, 4.0, tema::EMERGENTE);
        l.contorno(r, 4.0, tema::BORDE_TARJETA);
        l.texto(texto, r, Estilo::new(12.0).centro(), tema::TINTA);
    }

    /// Una barra que se sube para agrandar; `t` de 0 (abajo) a 1 (arriba).
    fn barra_vertical(&mut self, l: &Lienzo, r: Rect, z: Z, t: f32, glifo: char) {
        l.redondo(r, 8.0, tema::TARJETA);
        l.contorno(r, 8.0, tema::BORDE_TARJETA);
        l.icono(glifo, Rect::new(r.x, r.y + 2.0, r.w, 22.0), 12.0, tema::TINTA_SUAVE);
        let pista = Rect::new(r.x, r.y + 18.0, r.w, r.h - 28.0);
        let cx = r.x + r.w / 2.0;
        let cy = pista.y + 8.0 + (1.0 - t.clamp(0.0, 1.0)) * (pista.h - 16.0);
        l.redondo(Rect::new(cx - 2.0, pista.y, 4.0, pista.h), 2.0, tema::BORDE_TARJETA);
        l.redondo(Rect::new(cx - 2.0, cy, 4.0, pista.abajo() - cy), 2.0, tema::acento());
        l.circulo(cx, cy, 8.0, tema::TARJETA, None);
        l.circulo(cx, cy, 8.0, tema::TINTA_APAGADA, Some(1.0));
        l.circulo(cx, cy, if self.zonas.encima(z) { 6.0 } else { 5.0 }, tema::acento(), None);
        self.zonas.poner(pista, z);
    }

    /// Letra, tamaño y estilos mientras se escribe.
    fn barra_de_texto(&mut self, l: &Lienzo) {
        let w = 470.0;
        let r = Rect::new((self.area.x + (self.area.w - w) / 2.0).round(), self.area.y + 6.0, w, 40.0);
        l.redondo(r, 8.0, tema::EMERGENTE);
        l.contorno(r, 8.0, tema::BORDE_TARJETA);
        self.zonas.poner(r, Z::Fondo);
        let (y, mut x) = (r.y + 4.0, r.x + 8.0);
        let familia = Rect::new(x, y, 160.0, 32.0);
        kit::controles::desplegable(l, familia, &self.fuente.familia, self.zonas.encima(Z::MenuFamilia));
        self.zonas.poner(familia, Z::MenuFamilia);
        x += 166.0;
        let tam = Rect::new(x, y, 70.0, 32.0);
        kit::controles::desplegable(l, tam, &self.fuente.tamano.to_string(), self.zonas.encima(Z::MenuTamano));
        self.zonas.poner(tam, Z::MenuTamano);
        x += 78.0;
        let estilos = [(Z::Negrita, '\u{E8DD}', self.fuente.negrita), (Z::Cursiva, '\u{E8DB}', self.fuente.cursiva), (Z::Subrayado, '\u{E8DC}', self.fuente.subrayado), (Z::Tachado, '\u{EDE0}', self.fuente.tachado)];
        for (z, g, si) in estilos {
            self.boton(l, Rect::new(x, y, 32.0, 32.0), z, g, 14.0, true, si);
            x += 34.0;
        }
        x += 6.0;
        self.boton(l, Rect::new(x, y, 64.0, 32.0), Z::FondoTexto, ' ', 0.0, true, self.fondo_texto);
        l.texto("Fondo", Rect::new(x, y, 64.0, 32.0), Estilo::new(13.0).centro(), tema::TINTA);
    }

    fn barra_de_estado(&mut self, l: &Lienzo, v: &Ventana) {
        let y = v.alto - ESTADO;
        l.rellenar(Rect::new(0.0, y, v.ancho, ESTADO), tema::FONDO);
        l.linea(0.0, y + 0.5, v.ancho, y + 0.5, tema::BORDE_TARJETA, 1.0);
        let e = Estilo::new(12.0);
        let dato = |l: &Lienzo, x: f32, glifo: char, texto: &str| {
            l.icono(glifo, Rect::new(x, y, 16.0, ESTADO), 12.0, tema::TINTA_SUAVE);
            l.texto(texto, Rect::new(x + 22.0, y, 140.0, ESTADO), e, tema::TINTA);
        };
        let puntero = self.raton.map_or(String::new(), |(x, y)| format!("{x}, {y} px"));
        dato(l, 12.0, '\u{E8B0}', &puntero);
        let seleccion = self.seleccion.as_ref().map(|s| (s.caja.ancho(), s.caja.alto()));
        let lienzo = match self.accion {
            crate::Accion::Lienzo { tamano, .. } => tamano,
            _ => (self.doc.ancho(), self.doc.alto()),
        };
        dato(l, 160.0, '\u{E7A8}', &seleccion.map_or(String::new(), |(w, h)| format!("{w} × {h} px")));
        dato(l, 308.0, '\u{E739}', &format!("{} × {} px", lienzo.0, lienzo.1));
        if v.ancho > 900.0 {
            let tam = self.archivo.as_ref().and_then(|a| std::fs::metadata(a).ok()).map(|m| m.len());
            if let Some(b) = tam {
                let t = if b < 1 << 20 { format!("{:.1} KB", b as f64 / 1024.0) } else { format!("{:.1} MB", b as f64 / f64::from(1 << 20)) };
                dato(l, 456.0, '\u{E74E}', &t.replace('.', ","));
            }
        }
        // El zoom, a la derecha.
        let r = |x: f32, w: f32| Rect::new(x, y + 2.0, w, ESTADO - 4.0);
        let x = v.ancho - 334.0;
        self.boton(l, r(x, 30.0), Z::Ajustar, '\u{E9A6}', 13.0, true, false);
        let porcentaje = r(x + 36.0, 92.0);
        kit::controles::desplegable(l, porcentaje, &format!("{} %", self.zoom * 100.0).replace('.', ","), self.zonas.encima(Z::MenuZoom));
        self.zonas.poner(porcentaje, Z::MenuZoom);
        self.boton(l, r(x + 132.0, 26.0), Z::Menos, '\u{E738}', 11.0, true, false);
        let pista = r(x + 162.0, 128.0);
        let (menor, mayor) = (crate::ZOOMS[0], crate::ZOOMS[crate::ZOOMS.len() - 1]);
        let t = (self.zoom / menor).ln() / (mayor / menor).ln();
        kit::controles::deslizador(l, pista, t, tema::acento(), tema::TARJETA, tema::BORDE_TARJETA, self.zonas.encima(Z::BarraZoom));
        self.zonas.poner(pista, Z::BarraZoom);
        self.boton(l, r(x + 294.0, 26.0), Z::Mas, '\u{E710}', 11.0, true, false);
    }
}
