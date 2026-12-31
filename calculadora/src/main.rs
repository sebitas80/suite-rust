//! Calculadora: estándar, científica, programador, fechas y conversores, con historial y memoria.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod conversor;
mod dibujo;
mod fecha;
mod motor;
mod numero;

use conversor::CATEGORIAS;
use fecha::Fecha;
use kit::campo;
use kit::controles::{Desplazamiento, Zonas};
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Opciones};
use kit::{App, Evento, Lienzo, Rect, Respuesta, Ventana};
use motor::{Angulo, Calc, Modo, Op, Tecla, Unaria};
use numero::Num;
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pantalla {
    Estandar,
    Cientifica,
    Programador,
    Fecha,
    Conversor(usize),
}

impl Pantalla {
    pub fn titulo(self) -> &'static str {
        match self {
            Pantalla::Estandar => "Estándar",
            Pantalla::Cientifica => "Científica",
            Pantalla::Programador => "Programador",
            Pantalla::Fecha => "Cálculo de fecha",
            Pantalla::Conversor(i) => CATEGORIAS[i].nombre,
        }
    }
    fn guardado(self) -> String {
        match self {
            Pantalla::Conversor(i) => format!("conversor {i}"),
            p => format!("{p:?}").to_lowercase(),
        }
    }
    fn leido(s: &str) -> Option<Pantalla> {
        Some(match s {
            "estandar" => Pantalla::Estandar,
            "cientifica" => Pantalla::Cientifica,
            "programador" => Pantalla::Programador,
            "fecha" => Pantalla::Fecha,
            _ => Pantalla::Conversor(s.strip_prefix("conversor ")?.parse().ok().filter(|&i| i < CATEGORIAS.len())?),
        })
    }
    fn es_calculo(self) -> bool {
        matches!(self, Pantalla::Estandar | Pantalla::Cientifica | Pantalla::Programador)
    }
}

/// Lo que responde al puntero.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    Nav,
    ItemNav(Pantalla),
    /// El fondo de un panel abierto: no hace nada, pero tapa lo de atrás.
    Fondo,
    Encima,
    BotonHistorial,
    Pestana(bool),
    Borrar,
    Entrada(usize),
    Tecla(Tecla),
    Guardar,
    Recuperar,
    MemoriaLimpiar,
    MemoriaSumar,
    MemoriaRestar,
    MemoriaLista,
    ItemSumar(usize),
    ItemRestar(usize),
    ItemBorrar(usize),
    Segunda,
    Angulo,
    Fe,
    Desplegar(Flotante),
    SegundaTrig,
    Hiperbolica,
    TecladoBits(bool),
    Palabra,
    Base(u32),
    Bit(u32),
    Valor(bool),
    Unidad(bool),
    ConvDigito(u8),
    ConvComa,
    ConvSigno,
    ConvBorrar,
    ConvCe,
    ModoFecha,
    Desde,
    Hasta,
    Restar(bool),
    Cantidad(usize),
    Mes(i64),
    Dia(i64),
    Opcion(usize),
    Visor,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flotante {
    Trigonometria,
    Funciones,
    Bits,
    Desplazamiento,
}

/// Lista desplegable abierta.
pub struct Lista {
    pub para: Z,
    pub opciones: Vec<String>,
    pub actual: usize,
    pub desp: Desplazamiento,
    /// De dónde sale.
    pub ancla: Rect,
    /// Dónde quedó (se mide al pintar).
    pub rect: Rect,
}

pub struct Conversion {
    pub de: usize,
    pub a: usize,
    pub entrada: String,
    /// Se está escribiendo en la de abajo.
    pub abajo: bool,
}

pub struct Fechas {
    /// `false`: diferencia entre fechas; `true`: sumar o restar días.
    pub sumar: bool,
    pub desde: Fecha,
    pub hasta: Fecha,
    pub restar: bool,
    /// Años, meses y días.
    pub cantidad: [i64; 3],
    /// Calendario abierto: para cuál fecha (`Z::Desde` o `Z::Hasta`) y el mes que se ve.
    pub calendario: Option<(Z, Fecha)>,
}

pub struct Calculadora {
    pub hwnd: HWND,
    pub calc: Calc,
    pub vista: Pantalla,
    pub zonas: Zonas<Z>,
    pub pulsado: Option<Z>,
    /// Panel de navegación abierto.
    pub nav: Option<Desplazamiento>,
    /// Historial o memoria abiertos encima (ventana angosta).
    pub panel: bool,
    pub en_memoria: bool,
    pub desp_panel: Desplazamiento,
    /// La ventana es ancha: el panel va al costado.
    pub al_costado: bool,
    pub flotante: Option<Flotante>,
    pub segunda: bool,
    pub segunda_trig: bool,
    pub hiperbolica: bool,
    pub bits: bool,
    pub conv: Conversion,
    pub fechas: Fechas,
    pub lista: Option<Lista>,
    pub menu: Option<Menu>,
    pub oscuro: bool,
    pub compacta: bool,
}

fn carpeta() -> PathBuf {
    std::env::var_os("SUITE_DATOS")
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("SuiteRust").into()))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Calculadora")
}

fn hoy() -> Fecha {
    let t = unsafe { GetLocalTime() };
    Fecha::nueva(t.wYear.into(), t.wMonth.into(), t.wDay.into())
}

impl Calculadora {
    fn nueva(hwnd: HWND) -> Calculadora {
        let vista = std::fs::read_to_string(carpeta().join("ajustes.txt")).ok().and_then(|s| Pantalla::leido(s.trim())).unwrap_or(Pantalla::Estandar);
        let hoy = hoy();
        let mut c = Calculadora {
            hwnd,
            calc: Calc::nueva(),
            vista: Pantalla::Estandar,
            zonas: Zonas::default(),
            pulsado: None,
            nav: None,
            panel: false,
            en_memoria: false,
            desp_panel: Desplazamiento::default(),
            al_costado: false,
            flotante: None,
            segunda: false,
            segunda_trig: false,
            hiperbolica: false,
            bits: false,
            conv: Conversion { de: 0, a: 1, entrada: "0".into(), abajo: false },
            fechas: Fechas { sumar: false, desde: hoy, hasta: hoy, restar: false, cantidad: [0; 3], calendario: None },
            lista: None,
            menu: None,
            oscuro: false,
            compacta: false,
        };
        c.ir(vista);
        c.aplicar_tema();
        c
    }

    fn aplicar_tema(&mut self) {
        self.oscuro = ventana::sistema_usa_oscuro();
        ventana::modo_oscuro(self.hwnd, self.oscuro);
    }

    fn cerrar_todo(&mut self) {
        self.nav = None;
        self.panel = false;
        self.flotante = None;
        self.lista = None;
        self.menu = None;
        self.fechas.calendario = None;
    }

    fn ir(&mut self, vista: Pantalla) {
        let cambia = self.vista != vista;
        self.cerrar_todo();
        self.vista = vista;
        match vista {
            Pantalla::Estandar => self.calc.cambiar_modo(Modo::Estandar),
            Pantalla::Cientifica => self.calc.cambiar_modo(Modo::Cientifica),
            Pantalla::Programador => self.calc.cambiar_modo(Modo::Programador),
            Pantalla::Conversor(i) if cambia => {
                let (de, a) = CATEGORIAS[i].par;
                self.conv = Conversion { de, a, entrada: "0".into(), abajo: false };
            }
            _ => {}
        }
        if cambia {
            let d = carpeta();
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(d.join("ajustes.txt"), vista.guardado());
        }
    }

    /// Los dos valores del conversor como se muestran: (arriba, abajo).
    pub fn valores(&self) -> (String, String) {
        let Pantalla::Conversor(i) = self.vista else { return Default::default() };
        let escrito = Num::leer(&self.conv.entrada).unwrap_or_default();
        let (de, a) = if self.conv.abajo { (self.conv.a, self.conv.de) } else { (self.conv.de, self.conv.a) };
        let otro = conversor::convertir(&CATEGORIAS[i], de, a, &escrito).map(|n| n.mostrar(12, ',', Some('.'), false)).unwrap_or_else(|e| e.mensaje().into());
        let propio = tecleado(&self.conv.entrada);
        if self.conv.abajo { (otro, propio) } else { (propio, otro) }
    }

    /// Teclado numérico del conversor.
    fn convertir_tecla(&mut self, z: Z) {
        let e = &mut self.conv.entrada;
        match z {
            Z::ConvDigito(d) => {
                if e == "0" {
                    *e = d.to_string();
                } else if e == "-0" {
                    *e = format!("-{d}");
                } else if e.chars().filter(char::is_ascii_digit).count() < 15 {
                    e.push(char::from(b'0' + d));
                }
            }
            Z::ConvComa if !e.contains('.') => e.push('.'),
            Z::ConvSigno if matches!(self.vista, Pantalla::Conversor(3)) => {
                *e = e.strip_prefix('-').map_or_else(|| format!("-{e}"), str::to_string);
            }
            Z::ConvBorrar => {
                e.pop();
                if e.is_empty() || e == "-" {
                    *e = "0".into();
                }
            }
            Z::ConvCe => *e = "0".into(),
            _ => {}
        }
    }

    /// Al elegir el otro valor, lo que se veía pasa a ser lo escrito.
    fn activar_lado(&mut self, abajo: bool) {
        if self.conv.abajo == abajo {
            return;
        }
        let (a, b) = self.valores();
        let visto = if abajo { b } else { a };
        let n: String = visto.chars().filter(|&c| c != '.').map(|c| if c == ',' { '.' } else { c }).collect();
        self.conv.abajo = abajo;
        self.conv.entrada = if Num::leer(&n).is_some() && !n.contains('e') { n } else { "0".into() };
    }

    fn abrir_lista(&mut self, para: Z) {
        let Some(ancla) = self.zonas.rect(para) else { return };
        let (opciones, actual): (Vec<String>, usize) = match (para, self.vista) {
            (Z::Unidad(abajo), Pantalla::Conversor(i)) => (CATEGORIAS[i].unidades.iter().map(|u| u.nombre.to_string()).collect(), if abajo { self.conv.a } else { self.conv.de }),
            (Z::ModoFecha, _) => (vec!["Diferencia entre fechas".into(), "Sumar o restar días".into()], usize::from(self.fechas.sumar)),
            (Z::Cantidad(i), _) => ((0..1000).map(|n| n.to_string()).collect(), self.fechas.cantidad[i] as usize),
            _ => return,
        };
        let mut desp = Desplazamiento::default();
        desp.pos = (actual as f32 - 3.0).max(0.0) * dibujo::OPCION;
        self.lista = Some(Lista { para, opciones, actual, desp, ancla, rect: Rect::default() });
    }

    fn elegir(&mut self, i: usize) {
        let Some(l) = self.lista.take() else { return };
        match l.para {
            Z::Unidad(false) => self.conv.de = i,
            Z::Unidad(true) => self.conv.a = i,
            Z::ModoFecha => self.fechas.sumar = i == 1,
            Z::Cantidad(k) => self.fechas.cantidad[k] = i as i64,
            _ => {}
        }
    }

    /// Lo que se copia: el número sin separadores de miles.
    fn texto_para_copiar(&self) -> Option<String> {
        let visto = match self.vista {
            p if p.es_calculo() => {
                if self.calc.error.is_some() {
                    return None;
                }
                self.calc.pantalla()
            }
            Pantalla::Conversor(_) => {
                let (a, b) = self.valores();
                if self.conv.abajo { a } else { b }
            }
            _ => return None,
        };
        Some(visto.chars().filter(|&c| c != '.' && c != ' ').collect())
    }

    fn copiar(&self) {
        if let Some(t) = self.texto_para_copiar() {
            campo::copiar(&t, self.hwnd);
        }
    }

    fn pegar(&mut self) {
        let Some(t) = campo::pegar(self.hwnd) else { return };
        if self.vista.es_calculo() {
            self.calc.pegar(&t);
        } else if matches!(self.vista, Pantalla::Conversor(_)) {
            let n: String = t.trim().chars().filter(|&c| c != '.' && c != ' ').map(|c| if c == ',' { '.' } else { c }).collect();
            if Num::leer(&n).is_some() && !n.contains('e') {
                self.conv.entrada = n;
            }
        }
    }

    /// Los botones de calculadora con el puntero.
    fn pulsar_boton(&mut self, z: Z) -> Respuesta {
        match z {
            Z::Nav => {
                let abierto = self.nav.is_some();
                self.cerrar_todo();
                self.nav = (!abierto).then(Desplazamiento::default);
            }
            Z::ItemNav(p) => self.ir(p),
            Z::Encima => {
                self.cerrar_todo();
                self.compacta = !self.compacta;
                let si = self.compacta;
                if si && self.vista != Pantalla::Estandar {
                    self.ir(Pantalla::Estandar);
                }
                return Respuesta::luego(move |v| ventana::ventanita(v, si, 320.0, 440.0));
            }
            Z::BotonHistorial => {
                let abrir = !self.panel;
                self.cerrar_todo();
                self.panel = abrir;
                self.desp_panel.pos = 0.0;
                if self.vista == Pantalla::Programador {
                    self.en_memoria = true;
                }
            }
            Z::Pestana(memoria) => {
                self.en_memoria = memoria;
                self.desp_panel.pos = 0.0;
            }
            Z::Borrar => {
                if self.en_memoria { self.calc.memoria.clear() } else { self.calc.historial.clear() }
            }
            Z::Entrada(i) => {
                if self.en_memoria {
                    self.calc.memoria_usar(i);
                } else if let Some(r) = self.calc.historial.get(i).map(|r| r.resultado.clone()) {
                    self.calc.usar(r);
                }
                self.panel = false;
            }
            // Como en Windows, "2nd" se queda puesto y los desplegables se cierran.
            Z::Tecla(t) => {
                self.flotante = None;
                self.calc.pulsar(t);
            }
            Z::Guardar => self.calc.memoria_guardar(),
            Z::Recuperar => self.calc.memoria_usar(0),
            Z::MemoriaLimpiar => self.calc.memoria.clear(),
            Z::MemoriaSumar => self.calc.memoria_sumar(0, 1),
            Z::MemoriaRestar => self.calc.memoria_sumar(0, -1),
            Z::MemoriaLista => {
                self.cerrar_todo();
                self.en_memoria = true;
                self.panel = !self.al_costado;
                self.desp_panel.pos = 0.0;
            }
            Z::ItemSumar(i) => self.calc.memoria_sumar(i, 1),
            Z::ItemRestar(i) => self.calc.memoria_sumar(i, -1),
            Z::ItemBorrar(i) => {
                if i < self.calc.memoria.len() {
                    self.calc.memoria.remove(i);
                }
            }
            Z::Segunda => self.segunda = !self.segunda,
            Z::Angulo => self.calc.angulo = self.calc.angulo.siguiente(),
            Z::Fe => self.calc.cientifica = !self.calc.cientifica,
            Z::Desplegar(f) => self.flotante = (self.flotante != Some(f)).then_some(f),
            Z::SegundaTrig => self.segunda_trig = !self.segunda_trig,
            Z::Hiperbolica => self.hiperbolica = !self.hiperbolica,
            Z::TecladoBits(si) => self.bits = si,
            Z::Palabra => {
                let bits = match self.calc.bits {
                    64 => 32,
                    32 => 16,
                    16 => 8,
                    _ => 64,
                };
                self.calc.cambiar_bits(bits);
            }
            Z::Base(b) => self.calc.cambiar_base(b),
            Z::Bit(b) => self.calc.alternar_bit(b),
            Z::Valor(abajo) => self.activar_lado(abajo),
            Z::Unidad(_) | Z::ModoFecha | Z::Cantidad(_) => self.abrir_lista(z),
            Z::ConvDigito(_) | Z::ConvComa | Z::ConvSigno | Z::ConvBorrar | Z::ConvCe => self.convertir_tecla(z),
            Z::Desde | Z::Hasta => {
                let f = if z == Z::Desde { self.fechas.desde } else { self.fechas.hasta };
                self.fechas.calendario = Some((z, Fecha::nueva(f.anio, f.mes, 1)));
            }
            Z::Restar(r) => self.fechas.restar = r,
            Z::Mes(n) => {
                if let Some((_, mes)) = &mut self.fechas.calendario {
                    *mes = mes.mas_meses(n);
                }
            }
            Z::Dia(n) => {
                if let Some((para, _)) = self.fechas.calendario.take() {
                    let f = Fecha::de_numero(n);
                    if para == Z::Desde { self.fechas.desde = f } else { self.fechas.hasta = f }
                }
            }
            Z::Opcion(i) => self.elegir(i),
            Z::Fondo | Z::Visor => {}
        }
        Respuesta::pintar()
    }

    /// ¿El clic fuera de algo abierto lo cierra? Devuelve si el clic ya se usó.
    fn cerrar_lo_de_afuera(&mut self, x: f32, y: f32) -> bool {
        let z = self.zonas.en(x, y);
        if let Some(l) = &self.lista {
            if !l.rect.contiene(x, y) {
                self.lista = None;
                return true;
            }
            return false;
        }
        if self.nav.is_some() && !matches!(z, Some(Z::ItemNav(_) | Z::Nav | Z::Fondo)) {
            self.nav = None;
            return true;
        }
        if self.fechas.calendario.is_some() && !matches!(z, Some(Z::Mes(_) | Z::Dia(_) | Z::Fondo)) {
            self.fechas.calendario = None;
            return true;
        }
        if self.flotante.is_some() && !matches!(z, Some(Z::Tecla(_) | Z::SegundaTrig | Z::Hiperbolica | Z::Desplegar(_) | Z::Fondo)) {
            self.flotante = None;
            return true;
        }
        if self.panel && !matches!(z, Some(Z::Fondo | Z::Pestana(_) | Z::Borrar | Z::Entrada(_) | Z::ItemSumar(_) | Z::ItemRestar(_) | Z::ItemBorrar(_) | Z::BotonHistorial)) {
            self.panel = false;
            return true;
        }
        false
    }

    fn menu_del_visor(&mut self, x: f32, y: f32) {
        let hay = self.texto_para_copiar().is_some();
        let m = Menu::contextual(
            x,
            y,
            vec![Elemento::item(1, "Copiar").con_icono('\u{E8C8}').atajo("Ctrl+C").si(hay), Elemento::item(2, "Pegar").con_icono('\u{E77F}').atajo("Ctrl+V")],
        );
        self.menu = Some(if self.oscuro { m.oscuro() } else { m });
    }

    fn accion_del_menu(&mut self, id: u32) {
        self.menu = None;
        match id {
            1 => self.copiar(),
            2 => self.pegar(),
            _ => {}
        }
    }

    fn caracter(&mut self, c: char) {
        if let Pantalla::Conversor(_) = self.vista {
            match c {
                '0'..='9' => self.convertir_tecla(Z::ConvDigito(c as u8 - b'0')),
                ',' | '.' => self.convertir_tecla(Z::ConvComa),
                '-' => self.convertir_tecla(Z::ConvSigno),
                _ => {}
            }
            return;
        }
        if !self.vista.es_calculo() {
            return;
        }
        let cientifica = self.vista == Pantalla::Cientifica;
        let programador = self.vista == Pantalla::Programador;
        let t = match c {
            '0'..='9' => Tecla::Digito(c as u8 - b'0'),
            'a'..='f' | 'A'..='F' if programador => Tecla::Digito(c.to_ascii_lowercase() as u8 - b'a' + 10),
            ',' | '.' => Tecla::Coma,
            '+' => Tecla::Operador(Op::Sumar),
            '-' => Tecla::Operador(Op::Restar),
            '*' => Tecla::Operador(Op::Multiplicar),
            '/' => Tecla::Operador(Op::Dividir),
            '=' => Tecla::Igual,
            '%' if programador => Tecla::Operador(Op::Mod),
            '%' => Tecla::Porcentaje,
            '(' => Tecla::Abrir,
            ')' => Tecla::Cerrar,
            'r' | 'R' if !programador => Tecla::Unaria(Unaria::Inverso),
            '@' if !programador => Tecla::Unaria(Unaria::Raiz),
            'q' | 'Q' if !programador => Tecla::Unaria(Unaria::Cuadrado),
            '!' if cientifica => Tecla::Unaria(Unaria::Factorial),
            '^' if cientifica => Tecla::Operador(Op::Potencia),
            '|' if cientifica => Tecla::Unaria(Unaria::Absoluto),
            '&' if programador => Tecla::Operador(Op::Y),
            '<' if programador => Tecla::Operador(Op::Izquierda),
            '>' if programador => Tecla::Operador(Op::Derecha),
            '~' if programador => Tecla::Unaria(Unaria::No),
            'p' | 'P' if cientifica => Tecla::Pi,
            'e' | 'E' if cientifica => Tecla::E,
            'x' | 'X' if cientifica => Tecla::Exp,
            's' if cientifica => Tecla::Unaria(Unaria::Sen),
            'o' if cientifica => Tecla::Unaria(Unaria::Cos),
            't' if cientifica => Tecla::Unaria(Unaria::Tan),
            'l' | 'L' if cientifica => Tecla::Unaria(Unaria::Log),
            'n' | 'N' if cientifica => Tecla::Unaria(Unaria::Ln),
            _ => return,
        };
        self.calc.pulsar(t);
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool) {
        const INTRO: u16 = 0x0D;
        const ESC: u16 = 0x1B;
        if let Some(l) = &mut self.lista {
            match vk {
                ESC => self.lista = None,
                0x26 => l.actual = l.actual.saturating_sub(1),
                0x28 => l.actual = (l.actual + 1).min(l.opciones.len() - 1),
                INTRO => {
                    let i = l.actual;
                    self.elegir(i);
                    return;
                }
                _ => {}
            }
            if let Some(l) = &mut self.lista {
                l.desp.mostrar(l.actual as f32 * dibujo::OPCION, dibujo::OPCION);
            }
            return;
        }
        if ctrl {
            match vk {
                0x43 | 0x2D => self.copiar(),
                0x56 => self.pegar(),
                _ if !self.vista.es_calculo() => {}
                // Ctrl+H historial, M guardar, P sumar, Q restar, R recuperar, L limpiar.
                0x48 => {
                    let _ = self.pulsar_boton(Z::BotonHistorial);
                }
                0x4D => self.calc.memoria_guardar(),
                0x50 => self.calc.memoria_sumar(0, 1),
                0x51 => self.calc.memoria_sumar(0, -1),
                0x52 => self.calc.memoria_usar(0),
                0x4C => self.calc.memoria.clear(),
                0x44 if mayus => self.calc.historial.clear(),
                _ => {}
            }
            return;
        }
        if vk == ESC && (self.nav.is_some() || self.panel || self.flotante.is_some() || self.fechas.calendario.is_some()) {
            self.cerrar_todo();
            return;
        }
        if let Pantalla::Conversor(_) = self.vista {
            match vk {
                0x08 => self.convertir_tecla(Z::ConvBorrar),
                ESC | 0x2E => self.convertir_tecla(Z::ConvCe),
                0x26 => self.activar_lado(false),
                0x28 => self.activar_lado(true),
                _ => {}
            }
            return;
        }
        if !self.vista.es_calculo() {
            return;
        }
        match vk {
            INTRO => self.calc.pulsar(Tecla::Igual),
            0x08 => self.calc.pulsar(Tecla::Borrar),
            0x2E => self.calc.pulsar(Tecla::Ce),
            ESC => self.calc.pulsar(Tecla::C),
            0x78 => self.calc.pulsar(Tecla::Signo),
            0x72 if self.vista == Pantalla::Cientifica => self.calc.angulo = Angulo::Grados,
            0x73 if self.vista == Pantalla::Cientifica => self.calc.angulo = Angulo::Radianes,
            0x74 if self.vista == Pantalla::Cientifica => self.calc.angulo = Angulo::Gradianes,
            // F5 a F8: las bases del programador.
            0x74..=0x77 if self.vista == Pantalla::Programador => self.calc.cambiar_base([16, 10, 8, 2][vk as usize - 0x74]),
            _ => {}
        }
    }

    fn alt(&mut self, vk: u16) {
        // Alt+1..5 cambia de modo (el 3 era la de gráficas).
        match vk {
            0x31 => self.ir(Pantalla::Estandar),
            0x32 => self.ir(Pantalla::Cientifica),
            0x34 => self.ir(Pantalla::Programador),
            0x35 => self.ir(Pantalla::Fecha),
            _ => {}
        }
    }
}

/// Lo escrito en el conversor, con separadores de miles y coma.
fn tecleado(e: &str) -> String {
    let (signo, e) = e.strip_prefix('-').map_or(("", e), |r| ("-", r));
    let (entera, decimal) = e.split_once('.').map_or((e, None), |(a, b)| (a, Some(b)));
    let mut salida = format!("{signo}{}", numero::agrupar(entera, 3, Some('.')));
    if let Some(d) = decimal {
        salida.push(',');
        salida += d;
    }
    salida
}

impl App for Calculadora {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.dibujar(l, v);
    }

    fn evento(&mut self, e: Evento, _v: &Ventana) -> Respuesta {
        match e {
            Evento::Mover { x, y } => {
                if let Some(m) = &mut self.menu {
                    return Respuesta::si(m.mover(x, y));
                }
                let mut cambio = self.zonas.mover(x, y);
                if let Some(l) = &mut self.lista {
                    cambio |= l.desp.mover(x, y);
                }
                cambio |= self.desp_panel.mover(x, y);
                if let Some(n) = &mut self.nav {
                    cambio |= n.mover(x, y);
                }
                Respuesta::si(cambio)
            }
            Evento::Salio => {
                self.zonas.sobre = None;
                Respuesta::pintar()
            }
            // El segundo clic de un doble clic también cuenta.
            Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => {
                if let Some(m) = &mut self.menu {
                    match m.clic(x, y) {
                        Clic::Elegido(id) => self.accion_del_menu(id),
                        Clic::Dentro => {}
                        Clic::Fuera => self.menu = None,
                    }
                    return Respuesta::pintar();
                }
                if self.cerrar_lo_de_afuera(x, y) {
                    return Respuesta::pintar();
                }
                if let Some(l) = &mut self.lista
                    && l.desp.pulsar(x, y)
                {
                    return Respuesta::pintar();
                }
                if self.desp_panel.pulsar(x, y) || self.nav.as_mut().is_some_and(|n| n.pulsar(x, y)) {
                    return Respuesta::pintar();
                }
                self.zonas.mover(x, y);
                self.pulsado = self.zonas.en(x, y);
                Respuesta::pintar()
            }
            Evento::Soltar { x, y } => {
                self.desp_panel.soltar();
                if let Some(n) = &mut self.nav {
                    n.soltar();
                }
                if let Some(l) = &mut self.lista {
                    l.desp.soltar();
                }
                match self.pulsado.take() {
                    Some(z) if self.zonas.en(x, y) == Some(z) => self.pulsar_boton(z),
                    _ => Respuesta::pintar(),
                }
            }
            Evento::Derecho { x, y } => {
                if matches!(self.zonas.en(x, y), Some(Z::Visor | Z::Valor(_))) {
                    self.menu_del_visor(x, y);
                }
                Respuesta::pintar()
            }
            Evento::Rueda { pasos, .. } => {
                let cambio = if let Some(l) = &mut self.lista {
                    l.desp.rueda(pasos)
                } else if let Some(n) = &mut self.nav {
                    n.rueda(pasos)
                } else if let Some((_, mes)) = &mut self.fechas.calendario {
                    *mes = mes.mas_meses(if pasos > 0.0 { -1 } else { 1 });
                    true
                } else {
                    self.desp_panel.rueda(pasos)
                };
                Respuesta::si(cambio)
            }
            Evento::Tecla { vk, ctrl, mayus } => {
                if let Some(m) = &mut self.menu {
                    if vk == 0x1B {
                        self.menu = None;
                    } else if let Some(id) = m.tecla(vk) {
                        self.accion_del_menu(id);
                    }
                    return Respuesta::pintar();
                }
                self.tecla(vk, ctrl, mayus);
                Respuesta::pintar()
            }
            Evento::TeclaAlt(vk) => {
                self.alt(vk);
                Respuesta::pintar()
            }
            Evento::Caracter(c) => {
                if self.menu.is_none() && self.lista.is_none() {
                    self.caracter(c);
                }
                Respuesta::pintar()
            }
            Evento::Activada(si) => {
                if si {
                    self.aplicar_tema();
                }
                Respuesta::pintar()
            }
            Evento::Desactivada => {
                self.menu = None;
                Respuesta::pintar()
            }
            Evento::Temporizador | Evento::Refrescar | Evento::Aviso(_) | Evento::Central { .. } | Evento::PulsarDerecho { .. } => Respuesta::nada(),
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        y < dibujo::TITULO + dibujo::CABECERA && self.menu.is_none() && self.lista.is_none() && self.zonas.en(x, y).is_none() && self.nav.is_none()
    }

    fn intervalo(&self) -> u32 {
        0
    }
}

fn main() -> windows::core::Result<()> {
    ventana::minimo(320.0, 460.0);
    let maximizada = std::env::args().any(|a| a == "--max");
    let op = Opciones { titulo: "Calculadora", ancho: 380.0, alto: 620.0, alto_titulo: dibujo::TITULO + dibujo::CABECERA, maximizada, icono: ventana::icono_propio(), ..Default::default() };
    ventana::ejecutar(op, |v| Box::new(Calculadora::nueva(v)))
}
