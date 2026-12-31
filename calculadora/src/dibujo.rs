//! Todo lo que se ve.
use crate::conversor::CATEGORIAS;
use crate::fecha::{self, Fecha, MESES};
use crate::motor::{Op, Tecla, Unaria};
use crate::numero::Num;
use crate::{Calculadora, Flotante, Pantalla, Z, hoy};
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};

pub const TITULO: f32 = 32.0;
pub const CABECERA: f32 = 40.0;
/// Alto de una opción de las listas desplegables.
pub const OPCION: f32 = 32.0;
const COSTADO: f32 = 320.0;
const NAV: f32 = 260.0;

#[derive(Clone, Copy)]
struct Colores {
    fondo: Color,
    numero: [Color; 3],
    funcion: [Color; 3],
    borde: Color,
    tinta: Color,
    suave: Color,
    apagada: Color,
    acento: Color,
    sobre_acento: Color,
    panel: Color,
    resalte: Color,
    linea: Color,
}

fn colores(oscuro: bool) -> Colores {
    if oscuro {
        Colores {
            fondo: Color::rgb(0x202020),
            numero: [Color::rgb(0x3B3B3B), Color::rgb(0x323232), Color::rgb(0x2E2E2E)],
            funcion: [Color::rgb(0x323232), Color::rgb(0x3B3B3B), Color::rgb(0x2E2E2E)],
            borde: Color::rgb(0x2A2A2A),
            tinta: Color::rgb(0xFFFFFF),
            suave: Color::rgb(0xC5C5C5),
            apagada: Color::rgb(0x5C5C5C),
            acento: tema::acento_en_oscuro(),
            sobre_acento: Color::rgb(0x000000),
            panel: Color::rgb(0x2C2C2C),
            resalte: Color::alfa(0xFFFFFF, 0.061),
            linea: Color::rgb(0x404040),
        }
    } else {
        Colores {
            fondo: Color::rgb(0xF3F3F3),
            numero: [Color::rgb(0xFFFFFF), Color::rgb(0xF6F6F6), Color::rgb(0xEFEFEF)],
            funcion: [Color::rgb(0xF9F9F9), Color::rgb(0xF0F0F0), Color::rgb(0xEAEAEA)],
            borde: Color::rgb(0xE5E5E5),
            tinta: Color::rgb(0x1A1A1A),
            suave: Color::rgb(0x5D5D5D),
            apagada: Color::rgb(0xA3A3A3),
            acento: tema::acento(),
            sobre_acento: Color::rgb(0xFFFFFF),
            panel: Color::rgb(0xF9F9F9),
            resalte: Color::alfa(0x000000, 0.045),
            linea: Color::rgb(0xE0E0E0),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Clase {
    Numero,
    Funcion,
    Igual,
}

/// Celda (columna, fila) de una rejilla de botones con 2 px de separación.
fn celda(area: Rect, columnas: usize, filas: usize, c: usize, f: usize) -> Rect {
    let (w, h) = ((area.w - 2.0 * (columnas - 1) as f32) / columnas as f32, (area.h - 2.0 * (filas - 1) as f32) / filas as f32);
    Rect::new(area.x + c as f32 * (w + 2.0), area.y + f as f32 * (h + 2.0), w, h)
}

/// El tamaño de letra más grande (entre `minimo` y `maximo`) con el que el texto entra.
fn ajustar(l: &Lienzo, texto: &str, estilo: Estilo, minimo: f32, maximo: f32, ancho: f32) -> Estilo {
    let medido = l.ancho_texto(texto, Estilo { tam: maximo, ..estilo });
    let tam = if medido > ancho { (maximo * ancho / medido).floor().max(minimo) } else { maximo };
    Estilo { tam, ..estilo }
}

/// Si no entra, se ve el final.
fn cola(l: &Lienzo, texto: &str, estilo: Estilo, ancho: f32) -> String {
    if l.ancho_texto(texto, estilo) <= ancho {
        return texto.to_string();
    }
    let letras: Vec<char> = texto.chars().collect();
    let (mut desde, mut hasta) = (0, letras.len());
    while desde < hasta {
        let medio = (desde + hasta) / 2;
        let t: String = std::iter::once('…').chain(letras[medio..].iter().copied()).collect();
        if l.ancho_texto(&t, estilo) <= ancho { hasta = medio } else { desde = medio + 1 }
    }
    std::iter::once('…').chain(letras[desde..].iter().copied()).collect()
}

/// Sombra suave de un panel flotante.
fn sombra(l: &Lienzo, r: Rect) {
    for i in (1..=10).rev() {
        let d = i as f32;
        l.redondo(Rect::new(r.x - d, r.y - d + 4.0, r.w + 2.0 * d, r.h + 2.0 * d), 8.0 + d, Color::alfa(0, 0.012));
    }
}

impl Calculadora {
    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.limpiar();
        let c = colores(self.oscuro);
        let todo = Rect::new(0.0, 0.0, v.ancho, v.alto);
        if !v.mica {
            l.rellenar(todo, c.fondo);
        }
        self.al_costado = v.ancho >= 640.0 && self.vista.es_calculo() && !self.compacta;
        if self.al_costado {
            self.panel = false;
        }
        let ancho = if self.al_costado { v.ancho - COSTADO } else { v.ancho };

        // Barra de título (los botones de la ventana los dibuja Windows).
        l.icono('\u{E8EF}', Rect::new(14.0, 0.0, 16.0, TITULO), 14.0, c.acento);
        l.texto("Calculadora", Rect::new(40.0, 0.0, 200.0, TITULO), Estilo::new(12.0), if v.activa { c.tinta } else { c.apagada });

        // Cabecera
        let y = TITULO;
        if self.compacta {
            self.icono_boton(l, Rect::new(8.0, y + 2.0, 40.0, 36.0), Z::Encima, '\u{EE47}', 16.0, c);
        } else {
            self.icono_boton(l, Rect::new(4.0, y + 2.0, 40.0, 36.0), Z::Nav, '\u{E700}', 16.0, c);
            let titulo = Estilo::new(20.0).negrita();
            let nombre = self.vista.titulo();
            let w = l.ancho_texto(nombre, titulo).min(ancho - 140.0);
            l.texto(nombre, Rect::new(52.0, y, w + 4.0, CABECERA), titulo, c.tinta);
            if self.vista == Pantalla::Estandar {
                self.icono_boton(l, Rect::new(60.0 + w, y + 4.0, 36.0, 32.0), Z::Encima, '\u{EE49}', 14.0, c);
            }
            if self.vista.es_calculo() && !self.al_costado {
                self.icono_boton(l, Rect::new(ancho - 44.0, y + 2.0, 40.0, 36.0), Z::BotonHistorial, '\u{E81C}', 16.0, c);
            }
        }

        let cuerpo = Rect::new(0.0, TITULO + CABECERA, ancho, (v.alto - TITULO - CABECERA).max(0.0));
        match self.vista {
            Pantalla::Estandar => self.estandar(l, cuerpo, c),
            Pantalla::Cientifica => self.cientifica(l, cuerpo, c),
            Pantalla::Programador => self.programador(l, cuerpo, c),
            Pantalla::Fecha => self.fecha(l, cuerpo, c),
            Pantalla::Conversor(i) => self.conversor(l, cuerpo, i, c),
        }

        if self.al_costado {
            l.linea(ancho + 0.5, TITULO + 8.0, ancho + 0.5, v.alto - 8.0, c.linea, 1.0);
            self.panel_de_historial(l, Rect::new(ancho + 4.0, TITULO + 4.0, COSTADO - 8.0, v.alto - TITULO - 8.0), c);
        }
        if let Some(mut nav) = self.nav.take() {
            self.navegacion(l, v, &mut nav, c);
            self.nav = Some(nav);
        }
        if self.fechas.calendario.is_some() {
            self.calendario(l, v, c);
        }
        if self.lista.is_some() {
            self.lista_desplegada(l, v, c);
        }
        if let Some(m) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    /// Botón sin fondo con un icono.
    fn icono_boton(&mut self, l: &Lienzo, r: Rect, z: Z, glifo: char, tam: f32, c: Colores) {
        if self.zonas.encima(z) {
            l.redondo(r, 4.0, c.resalte);
        }
        l.icono(glifo, r, tam, c.tinta);
        self.zonas.poner(r, z);
    }

    /// Botón sin fondo con texto.
    fn texto_boton(&mut self, l: &Lienzo, r: Rect, z: Z, texto: &str, habilitado: bool, estilo: Estilo, c: Colores) {
        if habilitado {
            if self.zonas.encima(z) {
                l.redondo(r, 4.0, c.resalte);
            }
            self.zonas.poner(r, z);
        }
        l.texto(texto, r, estilo.centro(), if habilitado { c.tinta } else { c.apagada });
    }

    /// Un botón del teclado.
    #[allow(clippy::too_many_arguments)]
    fn boton(&mut self, l: &Lienzo, r: Rect, z: Z, texto: &str, clase: Clase, habilitado: bool, c: Colores) {
        let estado = if !habilitado {
            0
        } else if self.pulsado == Some(z) && self.zonas.encima(z) {
            2
        } else if self.zonas.encima(z) {
            1
        } else {
            0
        };
        let fondo = match clase {
            Clase::Numero => c.numero[estado],
            Clase::Funcion => c.funcion[estado],
            Clase::Igual => Color { a: [1.0, 0.9, 0.8][estado], ..c.acento },
        };
        l.redondo(r, 4.0, fondo);
        if clase != Clase::Igual {
            l.contorno(r, 4.0, c.borde);
        }
        let color = match (habilitado, clase) {
            (false, _) => c.apagada,
            (_, Clase::Igual) => c.sobre_acento,
            _ => c.tinta,
        };
        let primero = texto.chars().next().unwrap_or(' ');
        if ('\u{E000}'..='\u{F8FF}').contains(&primero) {
            l.icono(primero, r, (r.h * 0.34).clamp(12.0, 18.0), color);
        } else {
            let numero = clase == Clase::Numero;
            let base = if numero { (r.h * 0.4).clamp(14.0, 24.0) } else { (r.h * 0.34).clamp(12.0, 17.0) };
            let estilo = Estilo::new(base).centro();
            let estilo = if numero { estilo.negrita() } else { estilo };
            l.texto(texto, r, ajustar(l, texto, estilo, 10.0, base, r.w - 4.0), color);
        }
        if habilitado {
            self.zonas.poner(r, z);
        }
    }

    fn tecla_en(&mut self, l: &Lienzo, r: Rect, t: Tecla, texto: &str, clase: Clase, c: Colores) {
        self.boton(l, r, Z::Tecla(t), texto, clase, true, c);
    }

    /// La cuenta y el número grande.
    fn visor(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        let chico = Estilo::new(14.0).der();
        let cuenta = cola(l, &self.calc.expresion(), chico, r.w - 32.0);
        l.texto(&cuenta, Rect::new(r.x + 16.0, r.y, r.w - 32.0, 22.0), chico, c.suave);
        let numero = self.calc.pantalla();
        let caja = Rect::new(r.x + 12.0, r.y + 20.0, r.w - 24.0, r.h - 20.0);
        let maximo = (caja.h * 0.8).clamp(20.0, 48.0);
        let estilo = ajustar(l, &numero, Estilo::new(maximo).negrita().der(), 14.0, maximo, caja.w);
        l.texto(&numero, caja, estilo, c.tinta);
        self.zonas.poner(r, Z::Visor);
    }

    fn memoria(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        let hay = !self.calc.memoria.is_empty();
        let programador = self.vista == Pantalla::Programador;
        let botones: &[(Z, &str, bool)] = if programador {
            &[(Z::Guardar, "MS", true), (Z::MemoriaLista, "M⌄", hay)]
        } else {
            &[(Z::MemoriaLimpiar, "MC", hay), (Z::Recuperar, "MR", hay), (Z::MemoriaSumar, "M+", true), (Z::MemoriaRestar, "M−", true), (Z::Guardar, "MS", true), (Z::MemoriaLista, "M⌄", hay)]
        };
        for (i, &(z, texto, habilitado)) in botones.iter().enumerate() {
            let celda = celda(r, botones.len(), 1, i, 0);
            // Con el panel al costado, la lista de memoria ya se ve.
            if z == Z::MemoriaLista && self.al_costado {
                continue;
            }
            self.texto_boton(l, celda, z, texto, habilitado, Estilo::new(12.0).negrita(), c);
        }
    }

    /// Alto de la cuenta más el número, según la ventana.
    fn alto_visor(cuerpo: Rect, parte: f32) -> f32 {
        (cuerpo.h * parte).clamp(66.0, 132.0).floor()
    }

    fn estandar(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        let visor = Self::alto_visor(r, 0.23);
        self.visor(l, Rect::new(r.x, r.y, r.w, visor), c);
        let mut y = r.y + visor;
        if !self.compacta {
            self.memoria(l, Rect::new(r.x + 4.0, y, r.w - 8.0, 30.0), c);
            y += 34.0;
        }
        let area = Rect::new(r.x + 4.0, y, r.w - 8.0, r.abajo() - y - 4.0);
        let k = |col, fila| celda(area, 4, 6, col, fila);
        use Clase::{Funcion, Igual, Numero};
        use Tecla::{Borrar, C, Ce, Coma, Porcentaje, Signo, Unaria as U};
        for (col, t, texto) in [(0, Porcentaje, "\u{E94C}"), (1, Ce, "CE"), (2, C, "C"), (3, Borrar, "\u{E94F}")] {
            self.tecla_en(l, k(col, 0), t, texto, Funcion, c);
        }
        for (col, t, texto) in [(0, U(Unaria::Inverso), "¹⁄ₓ"), (1, U(Unaria::Cuadrado), "x²"), (2, U(Unaria::Raiz), "²√x"), (3, Tecla::Operador(Op::Dividir), "\u{E94A}")] {
            self.tecla_en(l, k(col, 1), t, texto, Funcion, c);
        }
        for (fila, op, texto) in [(2, Op::Multiplicar, "\u{E947}"), (3, Op::Restar, "\u{E949}"), (4, Op::Sumar, "\u{E948}")] {
            self.tecla_en(l, k(3, fila), Tecla::Operador(op), texto, Funcion, c);
        }
        for d in 1..=9u8 {
            let i = (d - 1) as usize;
            self.tecla_en(l, k(i % 3, 4 - i / 3), Tecla::Digito(d), &d.to_string(), Numero, c);
        }
        self.tecla_en(l, k(0, 5), Signo, "⁺∕₋", Numero, c);
        self.tecla_en(l, k(1, 5), Tecla::Digito(0), "0", Numero, c);
        self.tecla_en(l, k(2, 5), Coma, ",", Numero, c);
        self.tecla_en(l, k(3, 5), Tecla::Igual, "\u{E94E}", Igual, c);
        if self.panel {
            self.panel_encima(l, Rect::new(r.x, r.y + visor, r.w, r.h - visor), c);
        }
    }

    /// "CE" mientras hay un número escrito; si no, "C".
    fn borrar_todo_o_entrada(&self) -> (Tecla, &'static str) {
        if self.calc.pantalla() != "0" && self.calc.error.is_none() { (Tecla::Ce, "CE") } else { (Tecla::C, "C") }
    }

    fn cientifica(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        let visor = Self::alto_visor(r, 0.19);
        self.visor(l, Rect::new(r.x, r.y, r.w, visor), c);
        let mut y = r.y + visor;
        let angulo = self.calc.angulo.texto();
        self.texto_boton(l, Rect::new(r.x + 4.0, y, 56.0, 28.0), Z::Angulo, angulo, true, Estilo::new(12.0).negrita(), c);
        let fe = Rect::new(r.x + 64.0, y, 56.0, 28.0);
        if self.calc.cientifica {
            l.redondo(fe, 4.0, c.resalte);
            l.rellenar(Rect::new(fe.x + 18.0, fe.abajo() - 3.0, 20.0, 3.0), c.acento);
        }
        self.texto_boton(l, fe, Z::Fe, "F-E", true, Estilo::new(12.0).negrita(), c);
        y += 30.0;
        self.memoria(l, Rect::new(r.x + 4.0, y, r.w - 8.0, 28.0), c);
        y += 30.0;
        let trig = Rect::new(r.x + 4.0, y, 138.0, 30.0);
        let funciones = Rect::new(r.x + 146.0, y, 100.0, 30.0);
        self.texto_boton(l, trig, Z::Desplegar(Flotante::Trigonometria), "△ Trigonometría ⌄", true, Estilo::new(12.0), c);
        self.texto_boton(l, funciones, Z::Desplegar(Flotante::Funciones), "ƒ Función ⌄", true, Estilo::new(12.0), c);
        y += 34.0;
        let area = Rect::new(r.x + 4.0, y, r.w - 8.0, r.abajo() - y - 4.0);
        let k = |col, fila| celda(area, 5, 7, col, fila);
        use Clase::{Funcion, Igual, Numero};
        use Tecla::{Operador, Unaria as U};
        let s = self.segunda;
        let segunda = k(0, 0);
        self.boton(l, segunda, Z::Segunda, "2ⁿᵈ", Funcion, true, c);
        if s {
            l.redondo(segunda, 4.0, c.acento);
            l.texto("2ⁿᵈ", segunda, Estilo::new(14.0).centro(), c.sobre_acento);
        }
        let (borrar, texto_borrar) = self.borrar_todo_o_entrada();
        let columna: [(Tecla, &str); 6] = [
            if s { (U(Unaria::Cubo), "x³") } else { (U(Unaria::Cuadrado), "x²") },
            if s { (U(Unaria::RaizCubica), "³√x") } else { (U(Unaria::Raiz), "²√x") },
            if s { (Operador(Op::Raiz), "ʸ√x") } else { (Operador(Op::Potencia), "xʸ") },
            if s { (U(Unaria::DosA), "2ˣ") } else { (U(Unaria::DiezA), "10ˣ") },
            if s { (Operador(Op::Log), "logᵧx") } else { (U(Unaria::Log), "log") },
            if s { (U(Unaria::EA), "eˣ") } else { (U(Unaria::Ln), "ln") },
        ];
        for (i, (t, texto)) in columna.into_iter().enumerate() {
            self.tecla_en(l, k(0, i + 1), t, texto, Funcion, c);
        }
        for (col, fila, t, texto) in [
            (1, 0, Tecla::Pi, "π"),
            (2, 0, Tecla::E, "e"),
            (3, 0, borrar, texto_borrar),
            (4, 0, Tecla::Borrar, "\u{E94F}"),
            (1, 1, U(Unaria::Inverso), "¹⁄ₓ"),
            (2, 1, U(Unaria::Absoluto), "|x|"),
            (3, 1, Tecla::Exp, "exp"),
            (4, 1, Operador(Op::Mod), "mod"),
            (1, 2, Tecla::Abrir, "("),
            (2, 2, Tecla::Cerrar, ")"),
            (3, 2, U(Unaria::Factorial), "n!"),
            (4, 2, Operador(Op::Dividir), "\u{E94A}"),
            (4, 3, Operador(Op::Multiplicar), "\u{E947}"),
            (4, 4, Operador(Op::Restar), "\u{E949}"),
            (4, 5, Operador(Op::Sumar), "\u{E948}"),
        ] {
            self.tecla_en(l, k(col, fila), t, texto, Funcion, c);
        }
        if self.calc.parentesis() > 0 {
            let p = k(1, 2);
            l.texto(&self.calc.parentesis().to_string(), Rect::new(p.x + p.w / 2.0 + 4.0, p.abajo() - 18.0, 14.0, 14.0), Estilo::new(10.0), c.suave);
        }
        for d in 1..=9u8 {
            let i = (d - 1) as usize;
            self.tecla_en(l, k(1 + i % 3, 5 - i / 3), Tecla::Digito(d), &d.to_string(), Numero, c);
        }
        self.tecla_en(l, k(1, 6), Tecla::Signo, "⁺∕₋", Numero, c);
        self.tecla_en(l, k(2, 6), Tecla::Digito(0), "0", Numero, c);
        self.tecla_en(l, k(3, 6), Tecla::Coma, ",", Numero, c);
        self.tecla_en(l, k(4, 6), Tecla::Igual, "\u{E94E}", Igual, c);

        match self.flotante {
            Some(Flotante::Trigonometria) => self.trigonometria(l, Rect::new(trig.x, trig.abajo() + 2.0, (r.w - 8.0).min(360.0), 92.0), c),
            Some(Flotante::Funciones) => {
                let botones = [(U(Unaria::Absoluto), "|x|"), (U(Unaria::Piso), "⌊x⌋"), (U(Unaria::Techo), "⌈x⌉"), (Tecla::AlAzar, "rand"), (U(Unaria::AGms), "→dms"), (U(Unaria::AGrados), "→deg")];
                self.flotante_de_teclas(l, Rect::new(funciones.x.min(r.derecha() - 244.0), funciones.abajo() + 2.0, 240.0, 92.0), 3, &botones, c);
            }
            _ => {}
        }
        if self.panel {
            self.panel_encima(l, Rect::new(r.x, r.y + visor, r.w, r.h - visor), c);
        }
    }

    fn trigonometria(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        use Unaria::*;
        let (s, h) = (self.segunda_trig, self.hiperbolica);
        let funciones = match (s, h) {
            (false, false) => [(Sen, "sin"), (Cos, "cos"), (Tan, "tan"), (Sec, "sec"), (Csc, "csc"), (Cot, "cot")],
            (true, false) => [(ArcSen, "sin⁻¹"), (ArcCos, "cos⁻¹"), (ArcTan, "tan⁻¹"), (ArcSec, "sec⁻¹"), (ArcCsc, "csc⁻¹"), (ArcCot, "cot⁻¹")],
            (false, true) => [(Senh, "sinh"), (Cosh, "cosh"), (Tanh, "tanh"), (Sech, "sech"), (Csch, "csch"), (Coth, "coth")],
            (true, true) => [(ArcSenh, "sinh⁻¹"), (ArcCosh, "cosh⁻¹"), (ArcTanh, "tanh⁻¹"), (ArcSech, "sech⁻¹"), (ArcCsch, "csch⁻¹"), (ArcCoth, "coth⁻¹")],
        };
        self.fondo_flotante(l, r, c);
        let area = r.encoger(6.0);
        for (fila, z, texto, puesto) in [(0, Z::SegundaTrig, "2ⁿᵈ", s), (1, Z::Hiperbolica, "hyp", h)] {
            let k = celda(area, 4, 2, 0, fila);
            self.boton(l, k, z, texto, Clase::Funcion, true, c);
            if puesto {
                l.redondo(k, 4.0, c.acento);
                l.texto(texto, k, Estilo::new(14.0).centro(), c.sobre_acento);
            }
        }
        for (i, (u, texto)) in funciones.into_iter().enumerate() {
            self.tecla_en(l, celda(area, 4, 2, 1 + i % 3, i / 3), Tecla::Unaria(u), texto, Clase::Funcion, c);
        }
    }

    fn fondo_flotante(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        sombra(l, r);
        l.redondo(r, 8.0, c.panel);
        l.contorno(r, 8.0, c.borde);
        self.zonas.poner(r, Z::Fondo);
    }

    fn flotante_de_teclas(&mut self, l: &Lienzo, r: Rect, columnas: usize, botones: &[(Tecla, &str)], c: Colores) {
        self.fondo_flotante(l, r, c);
        let area = r.encoger(6.0);
        let filas = botones.len().div_ceil(columnas);
        for (i, &(t, texto)) in botones.iter().enumerate() {
            self.tecla_en(l, celda(area, columnas, filas, i % columnas, i / columnas), t, texto, Clase::Funcion, c);
        }
    }

    fn programador(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        let visor = Self::alto_visor(r, 0.16);
        self.visor(l, Rect::new(r.x, r.y, r.w, visor), c);
        let mut y = r.y + visor + 2.0;
        let fila_base = (r.h * 0.045).clamp(20.0, 28.0).floor();
        let actual = self.calc.actual();
        for (base, nombre) in [(16, "HEX"), (10, "DEC"), (8, "OCT"), (2, "BIN")] {
            let f = Rect::new(r.x + 4.0, y, r.w - 8.0, fila_base);
            let z = Z::Base(base);
            if self.zonas.encima(z) {
                l.redondo(f, 4.0, c.resalte);
            }
            let elegida = self.calc.base == base;
            if elegida {
                l.redondo(Rect::new(f.x, f.y + 4.0, 3.0, f.h - 8.0), 1.5, c.acento);
            }
            let estilo = if elegida { Estilo::new(13.0).negrita() } else { Estilo::new(13.0) };
            l.texto(nombre, Rect::new(f.x + 12.0, f.y, 40.0, f.h), estilo, c.tinta);
            let valor = self.calc.en_base(&actual, base);
            let caja = Rect::new(f.x + 56.0, f.y, f.w - 64.0, f.h);
            l.texto(&valor, caja, ajustar(l, &valor, estilo, 9.0, 13.0, caja.w), c.tinta);
            self.zonas.poner(f, z);
            y += fila_base;
        }
        y += 4.0;
        // Teclado completo o de bits, tamaño de palabra y memoria.
        for (i, (si, glifo)) in [(false, '\u{E75F}'), (true, '\u{E950}')].into_iter().enumerate() {
            let b = Rect::new(r.x + 4.0 + i as f32 * 44.0, y, 40.0, 30.0);
            self.icono_boton(l, b, Z::TecladoBits(si), glifo, 14.0, c);
            if self.bits == si {
                l.rellenar(Rect::new(b.x + 12.0, b.abajo() - 3.0, 16.0, 3.0), c.acento);
            }
        }
        let palabra = match self.calc.bits {
            64 => "QWORD",
            32 => "DWORD",
            16 => "WORD",
            _ => "BYTE",
        };
        self.texto_boton(l, Rect::new(r.x + 100.0, y, 72.0, 30.0), Z::Palabra, palabra, true, Estilo::new(12.0).negrita(), c);
        self.memoria(l, Rect::new(r.derecha() - 130.0, y, 126.0, 30.0), c);
        y += 34.0;
        let bit_a_bit = Rect::new(r.x + 4.0, y, 110.0, 30.0);
        let desplazar = Rect::new(r.x + 118.0, y, 150.0, 30.0);
        self.texto_boton(l, bit_a_bit, Z::Desplegar(Flotante::Bits), "⚙ Bit a bit ⌄", true, Estilo::new(12.0), c);
        self.texto_boton(l, desplazar, Z::Desplegar(Flotante::Desplazamiento), "⇆ Desplazamiento ⌄", true, Estilo::new(12.0), c);
        y += 34.0;
        let area = Rect::new(r.x + 4.0, y, r.w - 8.0, r.abajo() - y - 4.0);
        if self.bits {
            self.teclado_de_bits(l, area, c);
        } else {
            let k = |col, fila| celda(area, 5, 6, col, fila);
            use Clase::{Funcion, Igual, Numero};
            use Tecla::{Digito, Operador};
            let base = self.calc.base;
            for (fila, d) in (10..16u8).enumerate() {
                self.boton(l, k(0, fila), Z::Tecla(Digito(d)), &format!("{d:X}"), Numero, u32::from(d) < base, c);
            }
            let (borrar, texto_borrar) = self.borrar_todo_o_entrada();
            for (col, fila, t, texto) in [
                (1, 0, Operador(Op::Izquierda), "≪"),
                (2, 0, Operador(Op::Derecha), "≫"),
                (3, 0, borrar, texto_borrar),
                (4, 0, Tecla::Borrar, "\u{E94F}"),
                (1, 1, Tecla::Abrir, "("),
                (2, 1, Tecla::Cerrar, ")"),
                (3, 1, Operador(Op::Mod), "%"),
                (4, 1, Operador(Op::Dividir), "\u{E94A}"),
                (4, 2, Operador(Op::Multiplicar), "\u{E947}"),
                (4, 3, Operador(Op::Restar), "\u{E949}"),
                (4, 4, Operador(Op::Sumar), "\u{E948}"),
            ] {
                self.tecla_en(l, k(col, fila), t, texto, Funcion, c);
            }
            for d in 1..=9u8 {
                let i = (d - 1) as usize;
                self.boton(l, k(1 + i % 3, 4 - i / 3), Z::Tecla(Digito(d)), &d.to_string(), Numero, u32::from(d) < base, c);
            }
            self.tecla_en(l, k(1, 5), Tecla::Signo, "⁺∕₋", Numero, c);
            self.tecla_en(l, k(2, 5), Digito(0), "0", Numero, c);
            self.boton(l, k(3, 5), Z::Tecla(Tecla::Coma), ",", Numero, false, c);
            self.tecla_en(l, k(4, 5), Tecla::Igual, "\u{E94E}", Igual, c);
        }
        match self.flotante {
            Some(Flotante::Bits) => {
                let botones = [
                    (Tecla::Operador(Op::Y), "AND"),
                    (Tecla::Operador(Op::O), "OR"),
                    (Tecla::Unaria(Unaria::No), "NOT"),
                    (Tecla::Operador(Op::Noy), "NAND"),
                    (Tecla::Operador(Op::Noo), "NOR"),
                    (Tecla::Operador(Op::Oex), "XOR"),
                ];
                self.flotante_de_teclas(l, Rect::new(bit_a_bit.x, bit_a_bit.abajo() + 2.0, 240.0, 92.0), 3, &botones, c);
            }
            Some(Flotante::Desplazamiento) => {
                let botones = [(Tecla::Operador(Op::Izquierda), "Lsh ≪"), (Tecla::Operador(Op::Derecha), "Rsh ≫")];
                self.flotante_de_teclas(l, Rect::new(desplazar.x, desplazar.abajo() + 2.0, 200.0, 52.0), 2, &botones, c);
            }
            _ => {}
        }
        if self.panel {
            self.panel_encima(l, Rect::new(r.x, r.y + visor, r.w, r.h - visor), c);
        }
    }

    /// Los 64 bits en cuatro filas de a cuatro grupos.
    fn teclado_de_bits(&mut self, l: &Lienzo, area: Rect, c: Colores) {
        let valor = self.calc.bits_actuales();
        let alto = (area.h / 4.0).floor();
        let ancho = (area.w - 3.0 * 10.0) / 16.0;
        for bit in 0..64u32 {
            let i = 63 - bit;
            let (fila, col) = (i / 16, i % 16);
            let x = area.x + col as f32 * ancho + (col / 4) as f32 * 10.0;
            let r = Rect::new(x, area.y + fila as f32 * alto, ancho, alto - 16.0);
            let activo = bit < self.calc.bits;
            let z = Z::Bit(bit);
            if activo && self.zonas.encima(z) {
                l.redondo(r, 4.0, c.resalte);
            }
            let puesto = valor >> bit & 1 == 1;
            let color = if !activo { c.apagada } else if puesto { c.acento } else { c.tinta };
            let estilo = if puesto { Estilo::new(16.0).negrita().centro() } else { Estilo::new(16.0).centro() };
            l.texto(if puesto { "1" } else { "0" }, r, estilo, color);
            if bit % 4 == 0 {
                l.texto(&bit.to_string(), Rect::new(x - ancho, r.abajo(), ancho * 2.0, 14.0), Estilo::new(10.0).der(), c.suave);
            }
            if activo {
                self.zonas.poner(r, z);
            }
        }
    }

    /// Historial o memoria abiertos sobre el teclado (ventana angosta).
    fn panel_encima(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        sombra(l, r);
        l.redondo(r, 8.0, c.panel);
        self.zonas.poner(r, Z::Fondo);
        self.panel_de_historial(l, r.encoger(4.0), c);
    }

    fn panel_de_historial(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        if self.vista == Pantalla::Programador {
            self.en_memoria = true;
        }
        let pestanas: &[(bool, &str)] = if self.vista == Pantalla::Programador { &[(true, "Memoria")] } else { &[(false, "Historial"), (true, "Memoria")] };
        for (i, &(memoria, nombre)) in pestanas.iter().enumerate() {
            let p = Rect::new(r.x + 8.0 + i as f32 * 92.0, r.y, 84.0, 34.0);
            let estilo = Estilo::new(14.0).negrita();
            self.texto_boton(l, p, Z::Pestana(memoria), nombre, true, estilo, c);
            if self.en_memoria == memoria {
                l.redondo(Rect::new(p.x + 32.0, p.abajo() - 3.0, 20.0, 3.0), 1.5, c.acento);
            }
        }
        let lista = Rect::new(r.x, r.y + 40.0, r.w, (r.h - 80.0).max(0.0));
        let memoria: Vec<String> = if self.en_memoria { self.calc.memoria.iter().map(|n| self.calc.formatear(n)).collect() } else { Vec::new() };
        let historial: Vec<(String, String)> = if self.en_memoria { Vec::new() } else { self.calc.historial.iter().map(|h| (h.cuenta.clone(), self.calc.formatear(&h.resultado))).collect() };
        let (n, alto) = if self.en_memoria { (memoria.len(), 76.0) } else { (historial.len(), 64.0) };
        self.desp_panel.ajustar(lista, n as f32 * alto);
        if n == 0 {
            let texto = if self.en_memoria { "No hay nada guardado en la memoria" } else { "Todavía no hay historial" };
            l.texto(texto, Rect::new(r.x + 16.0, lista.y + 8.0, r.w - 32.0, 40.0), Estilo::new(14.0).envuelto(), c.tinta);
            return;
        }
        l.recortar(lista);
        for i in 0..n {
            let f = Rect::new(lista.x + 4.0, lista.y + i as f32 * alto - self.desp_panel.pos, lista.w - 16.0, alto - 4.0);
            if f.abajo() < lista.y || f.y > lista.abajo() {
                continue;
            }
            let visible = Rect::new(f.x, f.y.max(lista.y), f.w, f.abajo().min(lista.abajo()) - f.y.max(lista.y));
            let z = Z::Entrada(i);
            let sobre = self.zonas.encima(z) || matches!(self.zonas.sobre, Some(Z::ItemSumar(j) | Z::ItemRestar(j) | Z::ItemBorrar(j)) if j == i);
            if sobre {
                l.redondo(f, 4.0, c.resalte);
            }
            self.zonas.poner(visible, z);
            let numero = Rect::new(f.x + 8.0, f.y + if self.en_memoria { 8.0 } else { 24.0 }, f.w - 16.0, 30.0);
            let texto = if self.en_memoria {
                &memoria[i]
            } else {
                let (cuenta, resultado) = &historial[i];
                let chico = Estilo::new(13.0).der();
                l.texto(&cola(l, cuenta, chico, f.w - 16.0), Rect::new(f.x + 8.0, f.y + 4.0, f.w - 16.0, 20.0), chico, c.suave);
                resultado
            };
            l.texto(texto, numero, ajustar(l, texto, Estilo::new(20.0).negrita().der(), 11.0, 20.0, numero.w), c.tinta);
            if self.en_memoria && sobre {
                for (k, (z, nombre)) in [(Z::ItemBorrar(i), "MC"), (Z::ItemSumar(i), "M+"), (Z::ItemRestar(i), "M−")].into_iter().enumerate() {
                    let b = Rect::new(f.derecha() - 144.0 + k as f32 * 46.0, f.y + 42.0, 44.0, 26.0);
                    if b.y >= lista.y && b.abajo() <= lista.abajo() {
                        l.redondo(b, 4.0, c.numero[0]);
                        self.texto_boton(l, b, z, nombre, true, Estilo::new(12.0), c);
                    }
                }
            }
        }
        l.fin_recorte();
        self.desp_panel.pintar(l, c.suave);
        self.icono_boton(l, Rect::new(r.derecha() - 44.0, r.abajo() - 38.0, 40.0, 34.0), Z::Borrar, '\u{E74D}', 16.0, c);
    }

    fn navegacion(&mut self, l: &Lienzo, v: &Ventana, nav: &mut kit::controles::Desplazamiento, c: Colores) {
        let r = Rect::new(0.0, TITULO, NAV, v.alto - TITULO);
        sombra(l, r);
        l.redondo(r, 8.0, c.panel);
        self.zonas.poner(r, Z::Fondo);
        self.icono_boton(l, Rect::new(4.0, TITULO + 2.0, 40.0, 36.0), Z::Nav, '\u{E700}', 16.0, c);
        let lista = Rect::new(r.x, r.y + CABECERA, r.w, r.h - CABECERA - 4.0);
        let calculo = [
            (Pantalla::Estandar, '\u{E8EF}'),
            (Pantalla::Cientifica, '\u{F196}'),
            (Pantalla::Programador, '\u{E943}'),
            (Pantalla::Fecha, '\u{E787}'),
        ];
        let conversores: Vec<(Pantalla, char)> = CATEGORIAS.iter().enumerate().map(|(i, k)| (Pantalla::Conversor(i), k.glifo)).collect();
        nav.ajustar(lista, 2.0 * 32.0 + (calculo.len() + conversores.len()) as f32 * 38.0);
        l.recortar(lista);
        let mut y = lista.y - nav.pos;
        for (titulo, items) in [("Calculadora", &calculo[..]), ("Convertidor", &conversores[..])] {
            l.texto(titulo, Rect::new(r.x + 16.0, y, r.w - 32.0, 32.0), Estilo::new(14.0).negrita(), c.tinta);
            y += 32.0;
            for &(p, glifo) in items {
                let f = Rect::new(r.x + 4.0, y, r.w - 14.0, 36.0);
                y += 38.0;
                if f.abajo() < lista.y || f.y > lista.abajo() {
                    continue;
                }
                let z = Z::ItemNav(p);
                if self.zonas.encima(z) || self.vista == p {
                    l.redondo(f, 4.0, c.resalte);
                }
                if self.vista == p {
                    l.redondo(Rect::new(f.x, f.y + 10.0, 3.0, 16.0), 1.5, c.acento);
                }
                let icono = Rect::new(f.x + 12.0, f.y, 20.0, f.h);
                if glifo == '\u{2220}' {
                    l.texto("∠", icono, Estilo::new(18.0).centro(), c.tinta);
                } else {
                    l.icono(glifo, icono, 16.0, c.tinta);
                }
                l.texto(p.titulo(), Rect::new(f.x + 44.0, f.y, f.w - 48.0, f.h), Estilo::new(14.0), c.tinta);
                let visible = Rect::new(f.x, f.y.max(lista.y), f.w, f.abajo().min(lista.abajo()) - f.y.max(lista.y));
                self.zonas.poner(visible, z);
            }
        }
        l.fin_recorte();
        nav.pintar(l, c.suave);
    }

    /// Caja de lista desplegable cerrada.
    fn desplegable(&mut self, l: &Lienzo, r: Rect, z: Z, texto: &str, c: Colores) {
        l.redondo(r, 4.0, if self.zonas.encima(z) { c.numero[1] } else { c.numero[0] });
        l.contorno(r, 4.0, c.borde);
        l.texto(texto, Rect::new(r.x + 11.0, r.y, r.w - 38.0, r.h), Estilo::new(14.0), c.tinta);
        l.icono('\u{E70D}', Rect::new(r.derecha() - 28.0, r.y, 20.0, r.h), 11.0, c.suave);
        self.zonas.poner(r, z);
    }

    fn conversor(&mut self, l: &Lienzo, r: Rect, i: usize, c: Colores) {
        let categoria = &CATEGORIAS[i];
        let (arriba, abajo) = self.valores();
        let ancho = r.w - 32.0;
        // La zona de valores ocupa lo que no necesita el teclado.
        let teclado = (r.h * 0.55).min(360.0).floor();
        let alto = ((r.h - teclado - 8.0) / 2.0).clamp(60.0, 100.0).floor();
        let mut y = r.y;
        for (lado, valor, unidad) in [(false, arriba, self.conv.de), (true, abajo, self.conv.a)] {
            let caja = Rect::new(r.x + 16.0, y, ancho, alto - 36.0);
            let activo = self.conv.abajo == lado;
            let estilo = Estilo::new(34.0);
            let estilo = if activo { estilo.negrita() } else { estilo };
            let maximo = (caja.h * 0.8).clamp(18.0, 34.0);
            l.texto(&valor, caja, ajustar(l, &valor, estilo, 13.0, maximo, caja.w), c.tinta);
            self.zonas.poner(caja, Z::Valor(lado));
            let nombre = categoria.unidades[unidad].nombre;
            let w = (l.ancho_texto(nombre, Estilo::new(14.0)) + 52.0).max(160.0).min(ancho);
            self.desplegable(l, Rect::new(r.x + 16.0, y + alto - 34.0, w, 30.0), Z::Unidad(lado), nombre, c);
            y += alto;
        }
        let libre = r.abajo() - teclado - y;
        if libre >= 34.0 {
            // "Aproximadamente igual a": otras unidades de la misma categoría.
            let escrito = Num::leer(&self.conv.entrada).unwrap_or_default();
            let de = if self.conv.abajo { self.conv.a } else { self.conv.de };
            if !escrito.es_cero() {
                let otras: Vec<String> = [categoria.par.0, categoria.par.1, (categoria.par.0 + 1) % categoria.unidades.len()]
                    .into_iter()
                    .filter(|&u| u != self.conv.de && u != self.conv.a)
                    .take(2)
                    .filter_map(|u| crate::conversor::convertir(categoria, de, u, &escrito).ok().map(|n| format!("{} {}", n.mostrar(6, ',', Some('.'), false), categoria.unidades[u].nombre.to_lowercase())))
                    .collect();
                if !otras.is_empty() {
                    l.texto("Aproximadamente igual a", Rect::new(r.x + 16.0, y, ancho, 16.0), Estilo::new(12.0), c.suave);
                    l.texto(&otras.join("   "), Rect::new(r.x + 16.0, y + 16.0, ancho, 18.0), Estilo::new(13.0).negrita(), c.tinta);
                }
            }
        }
        let area = Rect::new(r.x + 4.0, r.abajo() - teclado, r.w - 8.0, teclado - 4.0);
        let k = |col, fila| celda(area, 3, 5, col, fila);
        self.boton(l, k(1, 0), Z::ConvCe, "CE", Clase::Funcion, true, c);
        self.boton(l, k(2, 0), Z::ConvBorrar, "\u{E94F}", Clase::Funcion, true, c);
        for d in 1..=9u8 {
            let j = (d - 1) as usize;
            self.boton(l, k(j % 3, 3 - j / 3), Z::ConvDigito(d), &d.to_string(), Clase::Numero, true, c);
        }
        if categoria.nombre == "Temperatura" {
            self.boton(l, k(0, 4), Z::ConvSigno, "⁺∕₋", Clase::Numero, true, c);
        }
        self.boton(l, k(1, 4), Z::ConvDigito(0), "0", Clase::Numero, true, c);
        self.boton(l, k(2, 4), Z::ConvComa, ",", Clase::Numero, true, c);
    }

    fn fecha(&mut self, l: &Lienzo, r: Rect, c: Colores) {
        let x = r.x + 16.0;
        let ancho = r.w - 32.0;
        let modo = if self.fechas.sumar { "Sumar o restar días" } else { "Diferencia entre fechas" };
        self.desplegable(l, Rect::new(x, r.y + 4.0, ancho.min(250.0), 32.0), Z::ModoFecha, modo, c);
        let etiqueta = |l: &Lienzo, y: f32, t: &str| l.texto(t, Rect::new(x, y, ancho, 20.0), Estilo::new(13.0), c.suave);
        let fecha_boton = |yo: &mut Calculadora, l: &Lienzo, y: f32, z: Z, f: Fecha| {
            let b = Rect::new(x, y, 190.0_f32.min(ancho), 32.0);
            l.redondo(b, 4.0, if yo.zonas.encima(z) { c.numero[1] } else { c.numero[0] });
            l.contorno(b, 4.0, c.borde);
            l.texto(&f.corta(), Rect::new(b.x + 11.0, b.y, b.w - 40.0, b.h), Estilo::new(14.0), c.tinta);
            l.icono('\u{E787}', Rect::new(b.derecha() - 32.0, b.y, 24.0, b.h), 14.0, c.suave);
            yo.zonas.poner(b, z);
        };
        etiqueta(l, r.y + 52.0, "Desde");
        fecha_boton(self, l, r.y + 74.0, Z::Desde, self.fechas.desde);
        if !self.fechas.sumar {
            etiqueta(l, r.y + 120.0, "Hasta");
            fecha_boton(self, l, r.y + 142.0, Z::Hasta, self.fechas.hasta);
            etiqueta(l, r.y + 194.0, "Diferencia");
            let (detalle, dias) = fecha::texto_diferencia(self.fechas.desde, self.fechas.hasta);
            let caja = Rect::new(x, r.y + 216.0, ancho, 56.0);
            l.texto(&detalle, caja, Estilo::new(20.0).negrita().envuelto(), c.tinta);
            if let Some(dias) = dias {
                l.texto(&dias, Rect::new(x, r.y + 274.0, ancho, 20.0), Estilo::new(14.0), c.suave);
            }
            return;
        }
        for (i, (restar, nombre)) in [(false, "Sumar"), (true, "Restar")].into_iter().enumerate() {
            let zona = Rect::new(x + i as f32 * 110.0, r.y + 116.0, 100.0, 28.0);
            let z = Z::Restar(restar);
            let (cx, cy) = (zona.x + 10.0, zona.y + 14.0);
            if self.fechas.restar == restar {
                l.circulo(cx, cy, 9.0, c.acento, None);
                l.circulo(cx, cy, 4.0, c.numero[0], None);
            } else {
                l.circulo(cx, cy, 8.5, c.suave, Some(1.0));
            }
            l.texto(nombre, Rect::new(zona.x + 28.0, zona.y, zona.w - 28.0, zona.h), Estilo::new(14.0), c.tinta);
            self.zonas.poner(zona, z);
        }
        let w = ((ancho - 16.0) / 3.0).min(100.0);
        for (i, nombre) in ["Años", "Meses", "Días"].into_iter().enumerate() {
            let bx = x + i as f32 * (w + 8.0);
            l.texto(nombre, Rect::new(bx, r.y + 152.0, w, 20.0), Estilo::new(13.0), c.suave);
            let cantidad = self.fechas.cantidad[i].to_string();
            self.desplegable(l, Rect::new(bx, r.y + 174.0, w, 32.0), Z::Cantidad(i), &cantidad, c);
        }
        etiqueta(l, r.y + 224.0, "Fecha");
        let [a, m, d] = self.fechas.cantidad;
        let resultado = fecha::sumar(self.fechas.desde, if self.fechas.restar { -1 } else { 1 }, a, m, d);
        l.texto(&resultado.larga(), Rect::new(x, r.y + 246.0, ancho, 56.0), Estilo::new(20.0).negrita().envuelto(), c.tinta);
    }

    fn calendario(&mut self, l: &Lienzo, v: &Ventana, c: Colores) {
        let Some((para, mes)) = self.fechas.calendario else { return };
        let ancla = self.zonas.rect(para).unwrap_or_default();
        let (w, h) = (288.0, 300.0);
        let x = ancla.x.min(v.ancho - w - 8.0).max(8.0);
        let y = (ancla.abajo() + 4.0).min(v.alto - h - 8.0).max(TITULO);
        let r = Rect::new(x, y, w, h);
        self.fondo_flotante(l, r, c);
        l.texto(&format!("{} de {}", MESES[mes.mes as usize - 1], mes.anio), Rect::new(x + 16.0, y + 8.0, 170.0, 32.0), Estilo::new(14.0).negrita(), c.tinta);
        self.icono_boton(l, Rect::new(x + w - 80.0, y + 8.0, 34.0, 30.0), Z::Mes(-1), '\u{E70E}', 12.0, c);
        self.icono_boton(l, Rect::new(x + w - 42.0, y + 8.0, 34.0, 30.0), Z::Mes(1), '\u{E70D}', 12.0, c);
        let celda_w = (w - 16.0) / 7.0;
        for (i, d) in ["lu", "ma", "mi", "ju", "vi", "sá", "do"].into_iter().enumerate() {
            l.texto(d, Rect::new(x + 8.0 + i as f32 * celda_w, y + 46.0, celda_w, 24.0), Estilo::new(12.0).negrita().centro(), c.tinta);
        }
        let primero = mes.numero() - mes.dia_de_semana() as i64;
        let elegida = if para == Z::Desde { self.fechas.desde } else { self.fechas.hasta };
        let hoy = hoy();
        for i in 0..42i64 {
            let f = Fecha::de_numero(primero + i);
            let k = Rect::new(x + 8.0 + (i % 7) as f32 * celda_w, y + 72.0 + (i / 7) as f32 * 36.0, celda_w, 36.0);
            let z = Z::Dia(primero + i);
            let (cx, cy) = (k.x + k.w / 2.0, k.y + k.h / 2.0);
            if self.zonas.encima(z) {
                l.circulo(cx, cy, 17.0, c.resalte, None);
            }
            if f == hoy {
                l.circulo(cx, cy, 16.0, c.acento, None);
            }
            if f == elegida && f != hoy {
                l.circulo(cx, cy, 16.0, c.acento, Some(1.5));
            }
            let color = if f == hoy { c.sobre_acento } else if f.mes == mes.mes { c.tinta } else { c.apagada };
            l.texto(&f.dia.to_string(), k, Estilo::new(13.0).centro(), color);
            self.zonas.poner(k, z);
        }
    }

    fn lista_desplegada(&mut self, l: &Lienzo, v: &Ventana, c: Colores) {
        let Some(mut lista) = self.lista.take() else { return };
        let texto = lista.opciones.iter().take(40).map(|o| l.ancho_texto(o, Estilo::new(14.0))).fold(0.0, f32::max);
        let w = lista.ancla.w.max(texto + 48.0).min(v.ancho - 16.0).ceil();
        let h = (lista.opciones.len() as f32 * OPCION + 8.0).min(v.alto - TITULO - 8.0).min(392.0);
        let x = lista.ancla.x.min(v.ancho - w - 8.0).max(8.0);
        let y = if lista.ancla.abajo() + 4.0 + h <= v.alto - 4.0 { lista.ancla.abajo() + 4.0 } else { (lista.ancla.y - h - 4.0).max(TITULO) };
        lista.rect = Rect::new(x, y, w, h);
        let dentro = Rect::new(x, y + 4.0, w, h - 8.0);
        lista.desp.ajustar(dentro, lista.opciones.len() as f32 * OPCION);
        self.fondo_flotante(l, lista.rect, c);
        l.recortar(dentro);
        for (i, o) in lista.opciones.iter().enumerate() {
            let f = Rect::new(x + 4.0, dentro.y + i as f32 * OPCION - lista.desp.pos, w - 12.0, OPCION);
            if f.abajo() < dentro.y || f.y > dentro.abajo() {
                continue;
            }
            let z = Z::Opcion(i);
            if self.zonas.encima(z) || i == lista.actual {
                l.redondo(f, 4.0, c.resalte);
            }
            if i == lista.actual {
                l.redondo(Rect::new(f.x, f.y + 8.0, 3.0, f.h - 16.0), 1.5, c.acento);
            }
            l.texto(o, Rect::new(f.x + 12.0, f.y, f.w - 16.0, f.h), Estilo::new(14.0), c.tinta);
            let visible = Rect::new(f.x, f.y.max(dentro.y), f.w, f.abajo().min(dentro.abajo()) - f.y.max(dentro.y));
            self.zonas.poner(visible, z);
        }
        l.fin_recorte();
        lista.desp.pintar(l, c.suave);
        self.lista = Some(lista);
    }
}
