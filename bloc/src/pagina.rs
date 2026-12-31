//! La página de configuración: tema, letra, ajuste de línea, barra de estado y qué mostrar al abrir.
use crate::{Bloc, CROMO, PAPEL, PESTANAS, Z, cmd};
use kit::controles::{self, Desplazamiento};
use kit::menu::{Elemento, Menu};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

/// Los comandos de la página, sumados a `cmd::DE_PAGINA`; el zoom usa el número directo.
pub const ZOOM: u32 = 0;
const FAMILIA: u32 = 1000;
const LETRA: u32 = 2000;
const TAMANO: u32 = 3000;

/// Las letras que se ofrecen (si están instaladas).
const FAMILIAS: [&str; 16] = [
    "Arial", "Calibri", "Cambria", "Cascadia Code", "Cascadia Mono", "Comic Sans MS", "Consolas", "Courier New", "Georgia", "Impact", "Lucida Console",
    "Segoe UI", "Tahoma", "Times New Roman", "Trebuchet MS", "Verdana",
];
const TAMANOS: [u32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];
const ESTILOS: [(&str, bool, bool); 4] = [("Normal", false, false), ("Cursiva", false, true), ("Negrita", true, false), ("Negrita cursiva", true, true)];

#[derive(Clone, Copy, PartialEq)]
pub enum P {
    Volver,
    Tema(u8),
    Familia,
    Letra,
    Tamano,
    Ajuste,
    Barra,
    Continuar(bool),
}

#[derive(Default)]
pub struct Pagina {
    pub desplazamiento: Desplazamiento,
    familias: Vec<String>,
}

impl Bloc {
    fn zona_de_pagina(&mut self, r: Rect, p: P, area: Rect) {
        // Lo que quedó escondido arriba no debe tapar las pestañas.
        let arriba = r.y.max(area.y);
        if r.abajo() > arriba {
            self.zonas.poner(Rect::new(r.x, arriba, r.w, r.abajo() - arriba), Z::Pagina(p));
        }
    }

    fn sobre_en_pagina(&self, p: P) -> bool {
        self.zonas.sobre == Some(Z::Pagina(p))
    }

    pub(crate) fn pintar_pagina(&mut self, l: &Lienzo, v: &Ventana, acento: Color) {
        if self.pagina.familias.is_empty() {
            let instaladas = self.editor.tipo.familias();
            self.pagina.familias = FAMILIAS.iter().filter(|f| instaladas.iter().any(|i| i.eq_ignore_ascii_case(f))).map(|f| f.to_string()).collect();
        }
        let area = Rect::new(0.0, PESTANAS, v.ancho, v.alto - PESTANAS);
        l.rellenar(area, CROMO);
        l.recortar(area);
        let ancho = (v.ancho - 48.0).clamp(300.0, 680.0);
        let x = ((v.ancho - ancho) / 2.0).floor();
        let mut y = PESTANAS + 16.0 - self.pagina.desplazamiento.pos;

        let volver = Rect::new(x, y + 4.0, 36.0, 36.0);
        if self.sobre_en_pagina(P::Volver) {
            l.redondo(volver, 4.0, tema::RESALTE);
        }
        l.icono('\u{E72B}', volver, 16.0, tema::TINTA);
        self.zona_de_pagina(volver, P::Volver, area);
        l.texto("Configuración", Rect::new(x + 48.0, y, 400.0, 44.0), Estilo::new(28.0).negrita(), tema::TINTA);
        y += 60.0;

        let seccion = |l: &Lienzo, y: &mut f32, t: &str| {
            l.texto(t, Rect::new(x, *y, ancho, 28.0), Estilo::new(14.0).negrita(), tema::TINTA);
            *y += 34.0;
        };

        seccion(l, &mut y, "Apariencia");
        let tarjeta = Rect::new(x, y, ancho, 148.0);
        controles::tarjeta(l, tarjeta);
        l.texto("Tema de la aplicación", Rect::new(x + 16.0, y + 8.0, ancho, 32.0), Estilo::new(14.0), tema::TINTA);
        for (i, (t, texto)) in [(1u8, "Claro"), (2, "Oscuro"), (0, "Usar la configuración del sistema")].into_iter().enumerate() {
            let fila = Rect::new(x + 16.0, y + 42.0 + i as f32 * 32.0, ancho - 32.0, 32.0);
            controles::radio(l, fila.x + 10.0, fila.y + 16.0, self.ajustes.tema == t, self.sobre_en_pagina(P::Tema(t)), acento);
            l.texto(texto, Rect::new(fila.x + 30.0, fila.y, 320.0, fila.h), Estilo::new(14.0), tema::TINTA);
            self.zona_de_pagina(Rect::new(fila.x, fila.y, 340.0, fila.h), P::Tema(t), area);
        }
        y += 160.0;

        seccion(l, &mut y, "Formato del texto");
        let estilo = ESTILOS.iter().find(|e| (e.1, e.2) == (self.ajustes.negrita, self.ajustes.cursiva)).map_or("Normal", |e| e.0);
        for (titulo, valor, p) in [("Familia", self.ajustes.familia.clone(), P::Familia), ("Estilo", estilo.to_string(), P::Letra), ("Tamaño", format!("{}", self.ajustes.puntos), P::Tamano)] {
            let r = Rect::new(x, y, ancho, 56.0);
            controles::tarjeta(l, r);
            l.texto(titulo, Rect::new(x + 16.0, y, 200.0, 56.0), Estilo::new(14.0), tema::TINTA);
            let caja = Rect::new(r.derecha() - 232.0, y + 12.0, 216.0, 32.0);
            controles::desplegable(l, caja, &valor, self.sobre_en_pagina(p));
            self.zona_de_pagina(caja, p, area);
            y += 60.0;
        }
        let muestra = Rect::new(x, y, ancho, 72.0);
        controles::tarjeta(l, muestra);
        l.rellenar(muestra.encoger(8.0), PAPEL);
        let mut fuente = self.ajustes.fuente();
        fuente.tam = fuente.tam.min(36.0);
        if let Some(p) = self.editor.tipo.parrafo("El veloz murciélago hindú comía feliz cardillo y kiwi.", &fuente, None) {
            l.recortar(muestra.encoger(12.0));
            l.parrafo(&p, x + 16.0, y + (72.0 - p.alto) / 2.0, tema::TINTA);
            l.fin_recorte();
        }
        y += 76.0;
        for (titulo, encendido, p) in [("Ajuste de línea", self.ajustes.ajuste, P::Ajuste), ("Barra de estado", self.ajustes.barra_estado, P::Barra)] {
            let r = Rect::new(x, y, ancho, 56.0);
            controles::tarjeta(l, r);
            l.texto(titulo, Rect::new(x + 16.0, y, 300.0, 56.0), Estilo::new(14.0), tema::TINTA);
            l.texto(if encendido { "Activado" } else { "Desactivado" }, Rect::new(r.derecha() - 170.0, y, 100.0, 56.0), Estilo::new(14.0).der(), tema::TINTA);
            let palanca = Rect::new(r.derecha() - 56.0, y + 18.0, 40.0, 20.0);
            controles::interruptor(l, palanca, encendido, self.sobre_en_pagina(p), acento);
            self.zona_de_pagina(palanca, p, area);
            y += 60.0;
        }
        y += 12.0;

        seccion(l, &mut y, "Al abrir el Bloc de notas");
        controles::tarjeta(l, Rect::new(x, y, ancho, 76.0));
        for (i, (c, texto)) in [(true, "Seguir con lo de la última vez"), (false, "Empezar de cero (y preguntar al cerrar)")].into_iter().enumerate() {
            let fila = Rect::new(x + 16.0, y + 6.0 + i as f32 * 32.0, ancho - 32.0, 32.0);
            controles::radio(l, fila.x + 10.0, fila.y + 16.0, self.ajustes.continuar == c, self.sobre_en_pagina(P::Continuar(c)), acento);
            l.texto(texto, Rect::new(fila.x + 30.0, fila.y, 340.0, fila.h), Estilo::new(14.0), tema::TINTA);
            self.zona_de_pagina(Rect::new(fila.x, fila.y, 370.0, fila.h), P::Continuar(c), area);
        }
        y += 100.0;
        l.fin_recorte();

        let contenido = y + self.pagina.desplazamiento.pos - PESTANAS;
        self.pagina.desplazamiento.ajustar(area, contenido);
        self.pagina.desplazamiento.pintar(l, tema::TINTA_APAGADA);
    }

    pub(crate) fn pulsar_en_pagina(&mut self, p: P, bajo: Rect) {
        let lista = |elementos| Some(Menu::nuevo(bajo.x, bajo.abajo() + 2.0, elementos).con_ancho(bajo.w));
        let base = cmd::DE_PAGINA;
        match p {
            P::Volver => self.en_pagina = false,
            P::Tema(t) => {
                self.ajustes.tema = t;
                self.ajustes_cambiados();
            }
            P::Familia => {
                let e = self.pagina.familias.iter().enumerate().map(|(i, f)| Elemento::item(base + FAMILIA + i as u32, f.clone()).opcion(*f == self.ajustes.familia)).collect();
                self.menu = lista(e);
            }
            P::Letra => {
                let e = ESTILOS.iter().enumerate().map(|(i, s)| Elemento::item(base + LETRA + i as u32, s.0).opcion((s.1, s.2) == (self.ajustes.negrita, self.ajustes.cursiva))).collect();
                self.menu = lista(e);
            }
            P::Tamano => {
                let e = TAMANOS.iter().map(|&t| Elemento::item(base + TAMANO + t, t.to_string()).opcion(t as f32 == self.ajustes.puntos)).collect();
                self.menu = lista(e);
            }
            P::Ajuste => {
                self.ajustes.ajuste = !self.ajustes.ajuste;
                self.ajustes_cambiados();
            }
            P::Barra => {
                self.ajustes.barra_estado = !self.ajustes.barra_estado;
                self.ajustes.guardar();
            }
            P::Continuar(c) => self.poner_continuar(c),
        }
    }

    pub(crate) fn elegido_en_pagina(&mut self, c: u32) {
        match c {
            0..FAMILIA => return self.zoom(c - ZOOM),
            FAMILIA..LETRA => {
                if let Some(f) = self.pagina.familias.get((c - FAMILIA) as usize) {
                    self.ajustes.familia = f.clone();
                }
            }
            LETRA..TAMANO => {
                if let Some(s) = ESTILOS.get((c - LETRA) as usize) {
                    (self.ajustes.negrita, self.ajustes.cursiva) = (s.1, s.2);
                }
            }
            _ => self.ajustes.puntos = (c - TAMANO) as f32,
        }
        self.ajustes_cambiados();
    }
}
