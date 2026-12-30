//! Administrador de tareas: calco del de Windows 11, dibujado con Direct2D.
#![windows_subsystem = "windows"]

mod acciones;
mod formato;
mod logo;
mod modelo;
mod nueva;
mod procesos;
mod rendimiento;
mod sistema;

use kit::campo::Campo;
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Opciones};
use kit::{App, Color, Estilo, Evento, Imagen, Lienzo, Rect, Respuesta, Ventana, tema};
use modelo::{Categoria, Modelo, Tipo};
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
use windows::core::w;

const TITULO: f32 = 44.0;
const NAV: f32 = 240.0;
const NAV_CHICA: f32 = 48.0;
const BARRA_COMANDOS: f32 = 51.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Pagina {
    Procesos,
    Rendimiento,
    Historial,
    Arranque,
    Usuarios,
    Detalles,
    Servicios,
    Configuracion,
}

const PAGINAS: [(Pagina, &str, char); 7] = [
    (Pagina::Procesos, "Procesos", ' '),
    (Pagina::Rendimiento, "Rendimiento", '\u{E9D9}'),
    (Pagina::Historial, "Historial de aplicaciones", '\u{E81C}'),
    (Pagina::Arranque, "Aplicaciones de arranque", '\u{EC4A}'),
    (Pagina::Usuarios, "Usuarios", '\u{E716}'),
    (Pagina::Detalles, "Detalles", '\u{E8FD}'),
    (Pagina::Servicios, "Servicios", '\u{EA86}'),
];

/// Partes de la pantalla que responden al ratón; se rearman en cada pintada.
#[derive(Clone, Copy, PartialEq)]
pub enum Zona {
    Hamburguesa,
    Nav(Pagina),
    Buscar,
    Limpiar,
    Nueva,
    Finalizar,
    Eficiencia,
    Mas,
    Columna(usize),
    Flecha(usize),
    Fila(usize),
    Pista,
    Pulgar,
    /// Entrada de la lista de Rendimiento.
    Recurso(usize),
}

pub type Zonas = Vec<(Rect, Zona)>;

const CMD_NADA: u32 = 0;
const CMD_ALTERNAR: u32 = 1;
const CMD_FINALIZAR: u32 = 2;
const CMD_EFICIENCIA: u32 = 3;
const CMD_VOLCADO: u32 = 4;
const CMD_UBICACION: u32 = 5;
const CMD_BUSCAR: u32 = 6;
const CMD_PROPIEDADES: u32 = 7;
const CMD_EXPANDIR: u32 = 8;
const CMD_CONTRAER: u32 = 9;
const CMD_ACTUALIZAR: u32 = 10;
const CMD_COPIAR: u32 = 11;
const CMD_MONITOR: u32 = 12;

/// Sobre qué actúan los botones y el menú.
#[derive(Clone)]
struct Objetivo {
    pids: Vec<u32>,
    exe: String,
    nombre: String,
    ruta: Option<String>,
    clave: u64,
    expandible: bool,
    abierta: bool,
    de_windows: bool,
    eficiencia: bool,
}

struct Aplicacion {
    modelo: Modelo,
    formato: formato::Formato,
    tabla: procesos::Tabla,
    rendimiento: rendimiento::Rendimiento,
    pagina: Pagina,
    nav_chica: bool,
    buscador: Campo,
    menu: Option<Menu>,
    zonas: Zonas,
    sobre: Option<Zona>,
    pulsada: Option<Zona>,
    arrastre: Option<f32>,
    texto_busqueda_x: f32,
    imagenes: HashMap<Rc<str>, Option<Imagen>>,
    logo: Option<Imagen>,
    acento: Color,
}

impl Aplicacion {
    fn nueva(lado_icono: u32) -> Aplicacion {
        let mut modelo = Modelo::nuevo(lado_icono);
        modelo.actualizar();
        let mut rendimiento = rendimiento::Rendimiento::default();
        rendimiento.muestrear(&modelo, false);
        Aplicacion {
            modelo,
            formato: formato::Formato::del_sistema(),
            tabla: Default::default(),
            rendimiento,
            pagina: Pagina::Procesos,
            nav_chica: false,
            buscador: Campo::default(),
            menu: None,
            zonas: Vec::new(),
            sobre: None,
            pulsada: None,
            arrastre: None,
            texto_busqueda_x: 0.0,
            imagenes: HashMap::new(),
            logo: None,
            acento: tema::acento(),
        }
    }

    fn zona_en(&self, x: f32, y: f32) -> Option<Zona> {
        self.zonas.iter().rev().find(|(r, _)| r.contiene(x, y)).map(|z| z.1)
    }

    fn objetivo(&self) -> Option<Objetivo> {
        let e = self.tabla.eleccion?;
        let en = self.modelo.entradas.iter().find(|x| x.clave == e.clave)?;
        let base = Objetivo {
            pids: en.pids.clone(),
            exe: en.exe.clone(),
            nombre: en.nombre.clone(),
            ruta: en.ruta.clone(),
            clave: en.clave,
            expandible: !en.hijos.is_empty(),
            abierta: self.tabla.abiertas.contains(&en.clave),
            de_windows: en.categoria == Categoria::Windows,
            eficiencia: en.estado == modelo::Estado::Eficiencia,
        };
        match e.hijo {
            Some((pid, _)) if pid != 0 => {
                let h = en.hijos.iter().find(|h| h.pid == pid && h.tipo == Tipo::Proceso)?;
                Some(Objetivo {
                    pids: vec![pid],
                    exe: h.exe.clone(),
                    nombre: h.nombre.clone(),
                    ruta: h.ruta.clone(),
                    expandible: false,
                    eficiencia: h.estado == modelo::Estado::Eficiencia,
                    ..base
                })
            }
            _ => Some(base),
        }
    }

    fn menu_de_proceso(o: &Objetivo, x: f32, y: f32) -> Menu {
        let real = !o.pids.is_empty();
        let reinicia = o.exe.eq_ignore_ascii_case("explorer.exe");
        let mut m = Vec::new();
        if o.expandible {
            m.push(Elemento::item(CMD_ALTERNAR, if o.abierta { "Contraer" } else { "Expandir" }).destacado());
        }
        m.extend([
            Elemento::item(CMD_FINALIZAR, if reinicia { "Reiniciar" } else { "Finalizar tarea" }).si(real),
            Elemento::item(CMD_NADA, "Valores del recurso").si(false),
            Elemento::item(CMD_NADA, "Enviar comentarios").si(false),
            Elemento::Separador,
            Elemento::item(CMD_EFICIENCIA, "Modo de rendimiento").si(real && !o.de_windows).marca(o.eficiencia),
            Elemento::item(CMD_VOLCADO, "Crear archivo de volcado de memoria").si(real),
            Elemento::Separador,
            Elemento::item(CMD_NADA, "Ir a detalles").si(false),
            Elemento::item(CMD_UBICACION, "Abrir ubicación del archivo").si(o.ruta.is_some()),
            Elemento::item(CMD_BUSCAR, "Buscar en línea").si(real),
            Elemento::item(CMD_PROPIEDADES, "Propiedades").si(o.ruta.is_some()),
        ]);
        Menu::nuevo(x, y, m)
    }

    fn abrir_menu_de_eleccion(&mut self, x: f32, y: f32) {
        self.menu = self.objetivo().map(|o| Self::menu_de_proceso(&o, x, y));
    }

    fn ejecutar(&mut self, cmd: u32) -> Respuesta {
        match cmd {
            CMD_EXPANDIR => {
                self.tabla.abiertas = self.modelo.entradas.iter().filter(|e| !e.hijos.is_empty()).map(|e| e.clave).collect();
                return Respuesta::pintar();
            }
            CMD_CONTRAER => {
                self.tabla.abiertas.clear();
                return Respuesta::pintar();
            }
            CMD_ACTUALIZAR => {
                self.modelo.actualizar();
                return Respuesta::pintar();
            }
            CMD_COPIAR => {
                let texto = self.rendimiento.resumen(&self.modelo, &self.formato);
                return Respuesta::luego(move |v| kit::campo::copiar(&texto, v));
            }
            CMD_MONITOR => return Respuesta::luego(|_| acciones::lanzar("resmon.exe")),
            _ => {}
        }
        let Some(o) = self.objetivo() else { return Respuesta::pintar() };
        match cmd {
            CMD_ALTERNAR => {
                self.tabla.alternar(o.clave);
                Respuesta::pintar()
            }
            CMD_FINALIZAR if !o.pids.is_empty() => Respuesta::luego(move |v| finalizar(v, &o)),
            CMD_EFICIENCIA if !o.pids.is_empty() && !o.de_windows => Respuesta::luego(move |v| {
                let activar = !o.eficiencia;
                let pregunta = format!(
                    "¿Quiere activar el modo de eficiencia para \"{}\"?\n\nReduce su prioridad y su consumo; en algunos programas puede causar inestabilidad.",
                    o.nombre
                );
                if activar && !acciones::confirmar(v, "Modo de eficiencia", &pregunta) {
                    return;
                }
                let fallos = o.pids.iter().filter(|&&p| acciones::eficiencia(p, activar).is_err()).count();
                if fallos == o.pids.len() {
                    acciones::aviso(v, "Modo de eficiencia", "Windows no permite cambiar este proceso.");
                }
            }),
            CMD_VOLCADO if !o.pids.is_empty() => Respuesta::luego(move |v| match acciones::volcado(o.pids[0], &o.exe) {
                Ok(ruta) => acciones::aviso(v, "Volcado de memoria", &format!("El archivo se creó correctamente en:\n{}", ruta.display())),
                Err(e) => acciones::aviso(v, "Volcado de memoria", &format!("No se pudo crear el archivo.\n{}", e.message())),
            }),
            CMD_UBICACION => Respuesta::luego(move |_| {
                if let Some(r) = &o.ruta {
                    acciones::abrir_ubicacion(r);
                }
            }),
            CMD_BUSCAR => Respuesta::luego(move |_| acciones::buscar_en_linea(&o.exe, &o.nombre)),
            CMD_PROPIEDADES => Respuesta::luego(move |v| {
                if let Some(r) = &o.ruta {
                    acciones::propiedades(r, v);
                }
            }),
            _ => Respuesta::pintar(),
        }
    }

    fn activar(&mut self, zona: Zona, v: &Ventana) -> Respuesta {
        match zona {
            Zona::Hamburguesa => self.nav_chica = !self.nav_chica,
            Zona::Nav(p) => {
                self.pagina = p;
                if p == Pagina::Rendimiento {
                    self.rendimiento.abrir(&self.modelo);
                }
            }
            Zona::Limpiar => self.buscador.vaciar(),
            Zona::Nueva => return Respuesta::luego(nueva::mostrar),
            Zona::Finalizar => return self.ejecutar(CMD_FINALIZAR),
            Zona::Eficiencia => return self.ejecutar(CMD_EFICIENCIA),
            Zona::Mas => {
                let (x, y) = (v.ancho - 200.0, TITULO + BARRA_COMANDOS - 4.0);
                self.menu = Some(if self.pagina == Pagina::Rendimiento {
                    Self::menu_de_rendimiento(x - 60.0, y)
                } else {
                    let m = vec![
                        Elemento::item(CMD_EXPANDIR, "Expandir todo"),
                        Elemento::item(CMD_CONTRAER, "Contraer todo"),
                        Elemento::Separador,
                        Elemento::item(CMD_ACTUALIZAR, "Actualizar ahora"),
                    ];
                    Menu::nuevo(x, y, m)
                });
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    fn menu_de_rendimiento(x: f32, y: f32) -> Menu {
        Menu::nuevo(x, y, vec![Elemento::item(CMD_COPIAR, "Copiar"), Elemento::Separador, Elemento::item(CMD_MONITOR, "Abrir el Monitor de recursos")])
    }

    fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool, v: &Ventana) -> Respuesta {
        const ESC: u16 = 0x1B;
        if let Some(menu) = &mut self.menu {
            if vk == ESC {
                self.menu = None;
                return Respuesta::pintar();
            }
            if let Some(cmd) = menu.tecla(vk) {
                self.menu = None;
                return self.ejecutar(cmd);
            }
            return Respuesta::pintar();
        }
        if ctrl && vk == b'F' as u16 {
            self.buscador.enfocado = true;
            return Respuesta::pintar();
        }
        if vk == 0x74 {
            return self.ejecutar(CMD_ACTUALIZAR);
        }
        if self.buscador.enfocado {
            if vk == ESC {
                self.buscador.vaciar();
                self.buscador.enfocado = false;
            } else {
                self.buscador.tecla(vk, ctrl, mayus, v.hwnd);
            }
            return Respuesta::pintar();
        }
        if self.pagina == Pagina::Rendimiento {
            match vk {
                0x26 => self.rendimiento.mover(-1),
                0x28 => self.rendimiento.mover(1),
                _ if ctrl && vk == b'C' as u16 => return self.ejecutar(CMD_COPIAR),
                _ => return Respuesta::nada(),
            }
            return Respuesta::pintar();
        }
        if self.pagina != Pagina::Procesos {
            return Respuesta::nada();
        }
        match vk {
            0x26 => self.tabla.mover(-1, &self.modelo),
            0x28 => self.tabla.mover(1, &self.modelo),
            0x21 => self.tabla.mover(-20, &self.modelo),
            0x22 => self.tabla.mover(20, &self.modelo),
            0x24 => self.tabla.mover(isize::MIN / 2, &self.modelo),
            0x23 => self.tabla.mover(isize::MAX / 2, &self.modelo),
            0x25 | 0x27 => {
                if let Some(o) = self.objetivo()
                    && o.expandible
                    && o.abierta != (vk == 0x27)
                {
                    self.tabla.alternar(o.clave);
                }
            }
            0x2E => return self.ejecutar(CMD_FINALIZAR),
            // Tecla de menú o Mayús+F10
            0x5D => return self.menu_desde_teclado(),
            0x79 if mayus => return self.menu_desde_teclado(),
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

    fn menu_desde_teclado(&mut self) -> Respuesta {
        if let Some(e) = self.tabla.eleccion
            && let Some(y) = self.tabla.y_de(e, &self.modelo)
        {
            let nav = if self.nav_chica { NAV_CHICA } else { NAV };
            self.abrir_menu_de_eleccion(nav + 80.0, y + 24.0);
        }
        Respuesta::pintar()
    }

    fn pintar_titulo(&mut self, l: &Lienzo, v: &Ventana) {
        let logo = self.logo.get_or_insert_with(|| {
            let lado = (16.0 * v.escala).round() as u32;
            l.crear_imagen(lado, lado, &logo::pixeles(lado)).expect("no se pudo crear el icono")
        });
        l.imagen(logo, Rect::new(16.0, 11.0, 16.0, 16.0), 1.0);
        let tinta = if v.activa { tema::TINTA } else { tema::TINTA_APAGADA };
        l.texto("Administrador de tareas", Rect::new(56.0, 12.0, 180.0, 20.0), Estilo::new(12.0), tinta);

        // Cuadro de búsqueda, entre el título y los botones de la ventana.
        let x = (v.ancho / 2.0 + 13.0 - 300.0).clamp(220.0, (v.ancho - 750.0).max(220.0)).round();
        let ancho = (v.ancho - x - 150.0).min(600.0);
        if ancho < 120.0 || self.pagina == Pagina::Configuracion || self.pagina == Pagina::Rendimiento {
            return;
        }
        let caja = Rect::new(x, 6.0, ancho, 32.0);
        l.redondo(caja, 4.0, Color::alfa(0xFFFFFF, 0.7));
        l.contorno(caja, 4.0, Color::alfa(0, 0.06));
        if self.buscador.enfocado {
            l.rellenar(Rect::new(x + 2.0, caja.abajo() - 2.0, ancho - 4.0, 2.0), self.acento);
        } else {
            l.rellenar(Rect::new(x + 2.0, caja.abajo() - 1.0, ancho - 4.0, 1.0), Color::alfa(0, 0.16));
        }
        self.zonas.push((caja, Zona::Buscar));
        l.icono('\u{E721}', Rect::new(x + 12.0, 6.0, 16.0, 32.0), 13.0, tema::TINTA_SUAVE);
        let zona_texto = Rect::new(x + 47.0, 6.0, ancho - 47.0 - 36.0, 32.0);
        self.texto_busqueda_x = zona_texto.x;
        self.buscador.pintar(l, zona_texto, "Busca por nombre, editor o PID", self.acento);
        if !self.buscador.texto.is_empty() {
            let r = Rect::new(caja.derecha() - 34.0, 10.0, 28.0, 24.0);
            if self.sobre == Some(Zona::Limpiar) {
                l.redondo(r, 4.0, tema::RESALTE);
            }
            l.icono('\u{E894}', r, 12.0, tema::TINTA_SUAVE);
            self.zonas.push((r, Zona::Limpiar));
        }
    }

    fn pintar_nav(&mut self, l: &Lienzo, v: &Ventana) {
        let ancho = if self.nav_chica { 40.0 } else { 232.0 };
        let toggle = Rect::new(4.0, 50.0, 40.0, 36.0);
        if self.sobre == Some(Zona::Hamburguesa) {
            l.redondo(toggle, 4.0, tema::RESALTE);
        }
        l.icono('\u{E700}', toggle, 16.0, tema::TINTA);
        self.zonas.push((toggle, Zona::Hamburguesa));

        let mut entradas: Vec<(Pagina, &str, char, f32)> =
            PAGINAS.iter().enumerate().map(|(i, &(p, t, g))| (p, t, g, 90.0 + 40.0 * i as f32)).collect();
        entradas.push((Pagina::Configuracion, "Configuración", '\u{E713}', v.alto - 42.0));
        for (pagina, texto, glifo, y) in entradas {
            let caja = Rect::new(4.0, y, ancho, 36.0);
            let zona = Zona::Nav(pagina);
            let actual = self.pagina == pagina;
            if actual || self.sobre == Some(zona) {
                l.redondo(caja, 4.0, tema::RESALTE);
            }
            if actual {
                l.redondo(Rect::new(4.0, y + 10.0, 3.0, 16.0), 1.5, self.acento);
            }
            let icono = Rect::new(16.0, y + 10.0, 16.0, 16.0);
            if pagina == Pagina::Procesos {
                icono_de_procesos(l, icono);
            } else {
                l.icono(glifo, icono, 16.0, tema::TINTA);
            }
            if !self.nav_chica {
                l.texto(texto, Rect::new(48.0, y, 180.0, 36.0), Estilo::new(14.0), tema::TINTA);
            }
            self.zonas.push((caja, zona));
        }
    }

    fn boton(&mut self, l: &Lienzo, caja: Rect, zona: Zona, texto: &str, habilitado: bool) {
        if habilitado && self.sobre == Some(zona) {
            let fondo = if self.pulsada == Some(zona) { tema::RESALTE_PULSADO } else { tema::RESALTE };
            l.redondo(Rect::new(caja.x + 2.0, caja.y + 6.0, caja.w - 4.0, caja.h - 12.0), 4.0, fondo);
        }
        let c = if habilitado { tema::TINTA } else { tema::TINTA_APAGADA };
        let icono = Rect::new(caja.x + 12.0, caja.y + 16.0, 16.0, 16.0);
        match zona {
            Zona::Nueva => icono_de_tarea_nueva(l, icono, c),
            Zona::Finalizar => l.icono('\u{E733}', icono, 16.0, c),
            Zona::Eficiencia => l.icono('\u{EC0A}', icono, 16.0, c),
            _ => l.icono('\u{E712}', Rect::new(caja.x, icono.y, caja.w, 16.0), 16.0, c),
        }
        if !texto.is_empty() {
            l.texto(texto, Rect::new(caja.x + 36.0, caja.y, caja.w - 36.0, caja.h), Estilo::new(12.0), c);
        }
        if habilitado {
            self.zonas.push((caja, zona));
        }
    }

    fn pintar_contenido(&mut self, l: &Lienzo, v: &Ventana) {
        let x0 = if self.nav_chica { NAV_CHICA } else { NAV };
        let tarjeta = Rect::new(x0, TITULO, v.ancho - x0 + 16.0, v.alto - TITULO + 16.0);
        l.redondo(tarjeta, 8.0, tema::TARJETA);
        l.contorno(tarjeta, 8.0, tema::BORDE_TARJETA);

        let titulo = PAGINAS.iter().find(|p| p.0 == self.pagina).map_or("Configuración", |p| p.1);
        l.texto(titulo, Rect::new(x0 + 17.0, TITULO, 300.0, BARRA_COMANDOS), Estilo::new(14.0).negrita(), tema::TINTA);
        l.rellenar(Rect::new(x0 + 1.0, TITULO + BARRA_COMANDOS, v.ancho, 1.0), tema::DIVISOR);

        if self.pagina == Pagina::Rendimiento {
            self.boton(l, Rect::new(v.ancho - 48.0, TITULO + 1.0, 48.0, 48.0), Zona::Mas, "", true);
            l.rellenar(Rect::new(v.ancho - 52.0, TITULO + 9.0, 1.0, 32.0), tema::DIVISOR);
            self.boton(l, Rect::new(v.ancho - 211.0, TITULO + 1.0, 158.0, 48.0), Zona::Nueva, "Ejecutar nueva tarea", true);
            let y = TITULO + BARRA_COMANDOS + 1.0;
            let area = Rect::new(x0, y, v.ancho - x0, v.alto - y - 8.0);
            self.rendimiento.pintar(l, area, &self.modelo, &self.formato, self.sobre, &mut self.zonas);
            return;
        }
        if self.pagina != Pagina::Procesos {
            let r = Rect::new(x0, TITULO + BARRA_COMANDOS, v.ancho - x0, v.alto - TITULO - BARRA_COMANDOS);
            l.texto("Esta página todavía no está hecha.", r, Estilo::new(14.0).centro(), tema::TINTA_SUAVE);
            return;
        }

        let o = self.objetivo();
        let puede_finalizar = o.as_ref().is_some_and(|o| !o.pids.is_empty());
        let puede_eficiencia = o.as_ref().is_some_and(|o| !o.pids.is_empty() && !o.de_windows);
        // Con poco ancho quedan solo los iconos.
        let ancho = v.ancho - x0 > 640.0;
        let anchos = if ancho { [158.0, 124.0, 168.0] } else { [40.0, 40.0, 40.0] };
        let mut x = v.ancho - 48.0;
        self.boton(l, Rect::new(x, TITULO + 1.0, 48.0, 48.0), Zona::Mas, "", true);
        x -= anchos[2];
        let texto = |t: &'static str| if ancho { t } else { "" };
        self.boton(l, Rect::new(x, TITULO + 1.0, anchos[2], 48.0), Zona::Eficiencia, texto("Modo de rendimiento"), puede_eficiencia);
        x -= anchos[1];
        self.boton(l, Rect::new(x, TITULO + 1.0, anchos[1], 48.0), Zona::Finalizar, texto("Finalizar tarea"), puede_finalizar);
        x -= 4.0;
        l.rellenar(Rect::new(x, TITULO + 9.0, 1.0, 32.0), tema::DIVISOR);
        x -= anchos[0] + 1.0;
        self.boton(l, Rect::new(x, TITULO + 1.0, anchos[0], 48.0), Zona::Nueva, texto("Ejecutar nueva tarea"), true);

        let area = Rect::new(x0, TITULO + BARRA_COMANDOS + 1.0, v.ancho - x0, v.alto - TITULO - BARRA_COMANDOS - 1.0);
        let busqueda = self.buscador.cadena();
        let mut recursos = procesos::Recursos {
            modelo: &self.modelo,
            formato: &self.formato,
            imagenes: &mut self.imagenes,
            busqueda: &busqueda,
            sobre: self.sobre,
        };
        self.tabla.pintar(l, area, &mut recursos, &mut self.zonas);
    }
}

fn finalizar(v: HWND, o: &Objetivo) {
    if o.pids.iter().any(|&p| acciones::es_critico(p)) {
        let texto = format!(
            "\"{}\" es un proceso crítico del sistema. Si lo finaliza, Windows se bloqueará y se perderá lo que no esté guardado.\n\n¿Finalizarlo de todos modos?",
            o.nombre
        );
        if !acciones::confirmar(v, "Finalizar tarea", &texto) {
            return;
        }
    }
    let mut terminados = 0;
    let mut fallo = None;
    // Primero los hijos: si no, algunos programas los vuelven a levantar.
    for &p in o.pids.iter().rev() {
        match acciones::terminar(p) {
            Ok(()) => terminados += 1,
            Err(e) => fallo = Some(e),
        }
    }
    if terminados == 0
        && let Some(e) = fallo
    {
        acciones::aviso(v, "No se puede finalizar el proceso", &e.message());
    }
    if terminados > 0 && o.exe.eq_ignore_ascii_case("explorer.exe") {
        // Windows suele volver a abrir el escritorio solo; si no lo hizo, se abre aquí.
        std::thread::sleep(std::time::Duration::from_millis(2000));
        if unsafe { windows::Win32::UI::WindowsAndMessaging::GetShellWindow() }.is_invalid() {
            let _ = std::process::Command::new("explorer.exe").spawn();
        }
    }
}

fn icono_de_procesos(l: &Lienzo, r: Rect) {
    let (x, y, c) = (r.x + 1.5, r.y + 1.5, tema::TINTA);
    for (x1, y1, x2, y2) in [(0.0, 0.0, 13.0, 0.0), (13.0, 0.0, 13.0, 6.5), (13.0, 6.5, 0.0, 6.5), (6.5, 0.0, 6.5, 13.0), (6.5, 13.0, 0.0, 13.0), (0.0, 13.0, 0.0, 0.0)] {
        l.linea(x + x1, y + y1, x + x2, y + y2, c, 1.1);
    }
}

fn icono_de_tarea_nueva(l: &Lienzo, r: Rect, c: Color) {
    let (x, y) = (r.x + 1.5, r.y + 1.5);
    for (x1, y1, x2, y2) in [(0.0, 0.0, 12.0, 0.0), (12.0, 0.0, 12.0, 5.5), (0.0, 0.0, 0.0, 12.0), (0.0, 12.0, 5.5, 12.0), (0.0, 6.0, 7.0, 6.0), (6.0, 0.0, 6.0, 7.0)] {
        l.linea(x + x1, y + y1, x + x2, y + y2, c, 1.1);
    }
    let (cx, cy) = (x + 10.0, y + 10.0);
    l.circulo(cx, cy, 4.5, c, None);
    l.linea(cx - 2.5, cy, cx + 2.5, cy, tema::TARJETA, 1.2);
    l.linea(cx, cy - 2.5, cx, cy + 2.5, tema::TARJETA, 1.2);
}

impl App for Aplicacion {
    fn pintar(&mut self, l: &Lienzo, v: &Ventana) {
        self.zonas.clear();
        if !v.mica {
            // Sin Mica se pinta el fondo, menos la esquina de los botones de la ventana.
            l.rellenar(Rect::new(0.0, 0.0, v.ancho - 140.0, TITULO), tema::FONDO);
            l.rellenar(Rect::new(0.0, TITULO, v.ancho, v.alto - TITULO), tema::FONDO);
        }
        self.pintar_titulo(l, v);
        self.pintar_nav(l, v);
        self.pintar_contenido(l, v);
        if let Some(m) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    fn evento(&mut self, e: Evento, v: &Ventana) -> Respuesta {
        match e {
            Evento::Mover { x, y } => {
                if let Some(antes) = self.arrastre {
                    self.arrastre = Some(y);
                    self.tabla.arrastrar(y - antes);
                    return Respuesta::pintar();
                }
                if let Some(m) = &mut self.menu {
                    return Respuesta::si(m.mover(x, y));
                }
                let z = self.zona_en(x, y);
                let cambio = z != self.sobre;
                self.sobre = z;
                Respuesta::si(cambio)
            }
            Evento::Salio => {
                let habia = self.sobre.take().is_some();
                Respuesta::si(habia)
            }
            Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => {
                if let Some(m) = &self.menu {
                    match m.clic(x, y) {
                        Clic::Dentro => {}
                        Clic::Fuera => self.menu = None,
                        Clic::Elegido(cmd) => {
                            self.menu = None;
                            return self.ejecutar(cmd);
                        }
                    }
                    return Respuesta::pintar();
                }
                let zona = self.zona_en(x, y);
                self.sobre = zona;
                self.pulsada = zona;
                self.buscador.enfocado = matches!(zona, Some(Zona::Buscar | Zona::Limpiar));
                match zona {
                    Some(Zona::Buscar) => self.buscador.clic(x - self.texto_busqueda_x),
                    Some(Zona::Fila(n)) => {
                        self.tabla.eleccion = self.tabla.en_fila(n, &self.modelo);
                        if matches!(e, Evento::DobleClic { .. }) {
                            return self.ejecutar(CMD_ALTERNAR);
                        }
                    }
                    Some(Zona::Flecha(n)) => {
                        if let Some(elegida) = self.tabla.en_fila(n, &self.modelo) {
                            self.tabla.alternar(elegida.clave);
                        }
                    }
                    Some(Zona::Columna(i)) => self.tabla.ordenar_por(procesos::COLUMNAS[i]),
                    Some(Zona::Recurso(i)) => self.rendimiento.elegir(i),
                    Some(Zona::Pulgar) => self.arrastre = Some(y),
                    Some(Zona::Pista) => {
                        let pulgar = self.zonas.iter().find(|z| z.1 == Zona::Pulgar).map_or(0.0, |z| z.0.y);
                        let pagina = v.alto * 0.7;
                        self.tabla.desplazar(if y < pulgar { -pagina } else { pagina });
                    }
                    _ => {}
                }
                Respuesta::pintar()
            }
            Evento::Soltar { x, y } => {
                self.arrastre = None;
                let pulsada = self.pulsada.take();
                match self.zona_en(x, y) {
                    Some(z @ (Zona::Hamburguesa | Zona::Nav(_) | Zona::Limpiar | Zona::Nueva | Zona::Finalizar | Zona::Eficiencia | Zona::Mas))
                        if pulsada == Some(z) =>
                    {
                        self.activar(z, v)
                    }
                    _ => Respuesta::pintar(),
                }
            }
            Evento::Derecho { x, y } => {
                self.menu = None;
                if let Some(Zona::Fila(n) | Zona::Flecha(n)) = self.zona_en(x, y) {
                    self.tabla.eleccion = self.tabla.en_fila(n, &self.modelo);
                    self.abrir_menu_de_eleccion(x, y);
                } else if self.pagina == Pagina::Rendimiento && y > TITULO + BARRA_COMANDOS {
                    if let Some(Zona::Recurso(i)) = self.zona_en(x, y) {
                        self.rendimiento.elegir(i);
                    }
                    self.menu = Some(Self::menu_de_rendimiento(x, y));
                }
                Respuesta::pintar()
            }
            Evento::Rueda { pasos, .. } => {
                self.menu = None;
                if self.pagina == Pagina::Procesos {
                    self.tabla.desplazar(-pasos * 84.0);
                } else if self.pagina == Pagina::Rendimiento {
                    self.rendimiento.desplazar(-pasos * 66.0);
                }
                Respuesta::pintar()
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus, v),
            Evento::Caracter(c) => {
                if self.buscador.enfocado {
                    self.buscador.caracter(c);
                    self.tabla.desplazamiento = 0.0;
                }
                Respuesta::si(self.buscador.enfocado)
            }
            Evento::Temporizador => {
                // Con Ctrl apretado la lista se congela, como en Windows.
                if unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 {
                    return Respuesta::nada();
                }
                self.modelo.actualizar();
                self.rendimiento.muestrear(&self.modelo, self.pagina == Pagina::Rendimiento);
                Respuesta::pintar()
            }
            Evento::Refrescar => {
                self.modelo.actualizar();
                Respuesta::pintar()
            }
            Evento::Activada(_) => Respuesta::pintar(),
            Evento::Desactivada => {
                self.menu = None;
                Respuesta::pintar()
            }
        }
    }

    fn es_arrastre(&self, x: f32, y: f32) -> bool {
        self.menu.is_none() && !matches!(self.zona_en(x, y), Some(Zona::Buscar | Zona::Limpiar))
    }

    fn intervalo(&self) -> u32 {
        1000
    }

    fn cursor_de_texto(&self, x: f32, y: f32) -> bool {
        self.menu.is_none() && self.zona_en(x, y) == Some(Zona::Buscar)
    }
}

/// Como el de Windows: si ya está abierto, se trae al frente en vez de abrir otro.
fn ya_abierto() -> bool {
    unsafe {
        // El objeto queda tomado hasta que el proceso termina.
        let _ = CreateMutexW(None, false, w!("SuiteRust.AdministradorDeTareas"));
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        if let Ok(v) = FindWindowW(w!("SuiteKit"), w!("Administrador de tareas")) {
            if IsIconic(v).as_bool() {
                let _ = ShowWindow(v, SW_RESTORE);
            }
            let _ = SetForegroundWindow(v);
        }
        true
    }
}

fn main() -> windows::core::Result<()> {
    if ya_abierto() {
        return Ok(());
    }
    if acciones::elevado() {
        acciones::activar_depuracion();
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let op = Opciones {
        titulo: "Administrador de tareas",
        ancho: 1000.0,
        alto: 680.0,
        alto_titulo: TITULO,
        maximizada: std::env::args().any(|a| a == "--max"),
        gpu: std::env::var_os("TAREAS_GPU").is_some(),
        icono: logo::icono(32),
    };
    ventana::ejecutar(op, |v| {
        let escala = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(v) } as f32 / 96.0;
        Box::new(Aplicacion::nueva((16.0 * escala).round() as u32))
    })
}
