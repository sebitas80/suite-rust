//! Administrador de tareas: calco del de Windows 11, dibujado con Direct2D.
#![windows_subsystem = "windows"]

mod acciones;
mod arranque;
mod configuracion;
mod detalles;
mod dialogos;
mod formato;
mod historial;
mod lista;
mod logo;
mod modelo;
mod nueva;
mod procesos;
mod registro;
mod rendimiento;
mod servicios;
mod sistema;
mod tabla;
mod usuarios;

use configuracion::{Ajustes, Control};
use kit::campo::Campo;
use kit::menu::{Clic, Elemento, Menu};
use kit::ventana::{self, Cursor, Opciones};
use kit::{App, Color, Estilo, Evento, Imagen, Lienzo, Rect, Respuesta, Ventana, tema};
use modelo::{Categoria, Modelo, Tipo};
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindow};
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
    Iniciar,
    Detener,
    Reiniciar,
    AbrirServicios,
    Mas,
    Columna(usize),
    /// Borde derecho de una columna, para ensancharla.
    Borde(usize),
    Flecha(usize),
    Fila(usize),
    Pista,
    Pulgar,
    PistaLateral,
    PulgarLateral,
    /// Entrada de la lista de Rendimiento.
    Recurso(usize),
    Habilitar,
    Deshabilitar,
    Propiedades,
    Desconectar,
    Cuentas,
    /// "Eliminar historial de uso".
    Enlace,
    /// Un control de "Configuración".
    Ajuste(Control),
}

pub type Zonas = Vec<(Rect, Zona)>;

pub const CMD_NADA: u32 = 0;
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
const CMD_A_DETALLES: u32 = 13;
const CMD_CAMBIAR: u32 = 14;
const CMD_TRAER: u32 = 15;
const CMD_MINIMIZAR: u32 = 16;
const CMD_MAXIMIZAR: u32 = 17;
const CMD_DESCONECTAR: u32 = 300;
const CMD_CERRAR: u32 = 301;
const CMD_CUENTAS: u32 = 302;
const CMD_HABILITAR: u32 = 310;
const CMD_DESHABILITAR: u32 = 311;
const CMD_ABRIR_APP: u32 = 320;
const AVISO_PRIMER_PLANO: u32 = 2;

/// Sobre qué actúan los botones y el menú de "Procesos".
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
    /// La ventana, si la fila es una ventana de un programa.
    ventana: isize,
}

impl Objetivo {
    /// Una fila que es un archivo y no un proceso abierto (arranque e historial).
    fn archivo(nombre: String, ruta: Option<String>) -> Objetivo {
        let exe = ruta.as_deref().and_then(|r| std::path::Path::new(r).file_name()).map_or_else(|| nombre.clone(), |n| n.to_string_lossy().into_owned());
        Objetivo { pids: Vec::new(), exe, nombre, ruta, clave: 0, expandible: false, abierta: false, de_windows: false, eficiencia: false, ventana: 0 }
    }
}

/// El icono de una fila, cargado al dibujarla.
fn imagen_de(l: &Lienzo, icono: &tabla::Icono, m: &mut Modelo, imagenes: &mut HashMap<Rc<str>, Option<Imagen>>) -> Option<Imagen> {
    let clave = match icono {
        tabla::Icono::Programa(k) => k.clone(),
        tabla::Icono::Archivo(ruta) => m.archivo(ruta).1,
        tabla::Icono::Aplicacion(id) => m.icono_de_aplicacion(id),
        tabla::Icono::Glifo(_) => return None,
    };
    imagenes.entry(clave.clone()).or_insert_with(|| m.iconos.get(&clave).and_then(Option::as_ref).and_then(|p| l.crear_imagen(p.lado, p.lado, &p.datos))).clone()
}

/// Lo que se está arrastrando con el ratón.
#[derive(Clone, Copy)]
enum Arrastre {
    /// Última posición en la barra vertical.
    Barra(f32),
    Lateral(f32),
    /// Columna, posición inicial del ratón y ancho inicial.
    Borde(usize, f32, f32),
}

struct Aplicacion {
    modelo: Modelo,
    formato: formato::Formato,
    tabla: procesos::Tabla,
    rendimiento: rendimiento::Rendimiento,
    detalles: detalles::Detalles,
    servicios: servicios::Servicios,
    usuarios: usuarios::Usuarios,
    arranque: arranque::Arranque,
    historial: historial::Historial,
    pagina_ajustes: configuracion::Pagina,
    ajustes: Ajustes,
    hwnd: HWND,
    pagina: Pagina,
    nav_chica: bool,
    buscador: Campo,
    menu: Option<Menu>,
    zonas: Zonas,
    sobre: Option<Zona>,
    pulsada: Option<Zona>,
    arrastre: Option<Arrastre>,
    texto_busqueda_x: f32,
    imagenes: HashMap<Rc<str>, Option<Imagen>>,
    logo: Option<Imagen>,
    acento: Color,
}

impl Aplicacion {
    fn nueva(lado_icono: u32, hwnd: HWND) -> Aplicacion {
        let mut modelo = Modelo::nuevo(lado_icono);
        modelo.actualizar();
        let mut rendimiento = rendimiento::Rendimiento::default();
        rendimiento.muestrear(&modelo, false);
        let mut historial = historial::Historial::nuevo();
        historial.registrar(&modelo);
        let ajustes = Ajustes::leer();
        let mut app = Aplicacion {
            modelo,
            formato: formato::Formato::del_sistema(),
            tabla: Default::default(),
            rendimiento,
            detalles: detalles::Detalles::nuevo(),
            servicios: Default::default(),
            usuarios: Default::default(),
            arranque: Default::default(),
            historial,
            pagina_ajustes: Default::default(),
            ajustes,
            hwnd,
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
        };
        app.ir_a(PAGINAS.get(usize::from(ajustes.inicio)).map_or(Pagina::Procesos, |p| p.0));
        app.aplicar_tema();
        // Antes de que la ventana se vea Windows lo ignora: se pide por mensaje.
        if ajustes.primer_plano {
            ventana::avisar(hwnd.0 as isize, AVISO_PRIMER_PLANO);
        }
        ventana::ocultar_al_minimizar(ajustes.ocultar_minimizado);
        app
    }

    fn aplicar_tema(&mut self) {
        let oscuro = match self.ajustes.tema {
            1 => false,
            2 => true,
            _ => ventana::sistema_usa_oscuro(),
        };
        if oscuro != tema::oscuro() {
            tema::poner_oscuro(oscuro);
            ventana::modo_oscuro(self.hwnd, oscuro);
        }
    }

    /// Guarda los ajustes y hace lo que cambia en la ventana.
    fn ajustes_cambiados(&mut self) -> Respuesta {
        self.ajustes.guardar();
        self.aplicar_tema();
        ventana::ocultar_al_minimizar(self.ajustes.ocultar_minimizado);
        let delante = self.ajustes.primer_plano;
        Respuesta::luego(move |v| ventana::primer_plano(v, delante))
    }

    /// La tabla de la pestaña actual, si es de las nuevas.
    fn tabla_de_pagina(&mut self) -> Option<&mut tabla::Tabla> {
        match self.pagina {
            Pagina::Usuarios => Some(&mut self.usuarios.tabla),
            Pagina::Arranque => Some(&mut self.arranque.tabla),
            Pagina::Historial => Some(&mut self.historial.tabla),
            _ => None,
        }
    }

    fn desplazar(&mut self, d: f32) {
        if let Some(t) = self.tabla_de_pagina() {
            t.desplazar(d);
        } else if let Some(l) = self.lista() {
            l.desplazar(d);
        } else if self.pagina == Pagina::Configuracion {
            self.pagina_ajustes.desplazar(d);
        } else {
            self.tabla.desplazar(d);
        }
    }

    fn zona_en(&self, x: f32, y: f32) -> Option<Zona> {
        self.zonas.iter().rev().find(|(r, _)| r.contiene(x, y)).map(|z| z.1)
    }

    /// La lista de la pestaña actual, si tiene una.
    fn lista(&mut self) -> Option<&mut lista::Lista> {
        match self.pagina {
            Pagina::Detalles => Some(&mut self.detalles.lista),
            Pagina::Servicios => Some(&mut self.servicios.lista),
            _ => None,
        }
    }

    fn ir_a(&mut self, p: Pagina) {
        self.pagina = p;
        match p {
            Pagina::Rendimiento => self.rendimiento.abrir(&self.modelo),
            Pagina::Servicios => self.servicios.actualizar(),
            Pagina::Usuarios => self.usuarios.actualizar(),
            Pagina::Arranque => self.arranque.actualizar(),
            Pagina::Historial => self.historial.refrescar(self.hwnd),
            _ => {}
        }
    }

    fn actualizar(&mut self) {
        self.modelo.actualizar();
        self.historial.registrar(&self.modelo);
        match self.pagina {
            Pagina::Servicios => self.servicios.actualizar(),
            Pagina::Usuarios => self.usuarios.actualizar(),
            Pagina::Historial => self.historial.refrescar(self.hwnd),
            _ => {}
        }
        if self.ajustes.tema == 0 {
            self.aplicar_tema();
        }
    }

    fn objetivo(&self) -> Option<Objetivo> {
        match self.pagina {
            Pagina::Usuarios => {
                let (clave, hijo) = self.usuarios.programa_elegido()?;
                let abierta = self.usuarios.tabla.abiertas.contains(&clave);
                return self.objetivo_de_entrada(clave, hijo).map(|o| Objetivo { abierta, ..o });
            }
            Pagina::Arranque => {
                if let Some(e) = self.arranque.elegida() {
                    return Some(Objetivo::archivo(e.nombre.clone(), e.ruta.clone()));
                }
                let pid = self.arranque.proceso_elegido(&self.modelo)?;
                let p = self.modelo.muestras.iter().find(|p| p.pid == pid)?;
                let ruta = self.modelo.datos_de(p.pid, p.creado).0.map(str::to_string);
                return Some(Objetivo { pids: vec![pid], ..Objetivo::archivo(p.exe.clone(), ruta) });
            }
            Pagina::Historial => {
                let (nombre, ruta, _) = self.historial.elegido()?;
                return Some(Objetivo::archivo(nombre, ruta));
            }
            _ => {}
        }
        let e = self.tabla.eleccion?;
        self.objetivo_de_entrada(e.clave, e.hijo)
    }

    fn objetivo_de_entrada(&self, clave: u64, hijo: Option<(u32, usize)>) -> Option<Objetivo> {
        let en = self.modelo.entradas.iter().find(|x| x.clave == clave)?;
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
            ventana: 0,
        };
        match hijo {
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
            Some((_, n)) => {
                let ventana = n.checked_sub(1).and_then(|n| en.hijos.get(n)).map_or(0, |h| h.ventana);
                Some(Objetivo { ventana, expandible: false, ..base })
            }
            None => Some(base),
        }
    }

    fn menu_de_proceso(o: &Objetivo, x: f32, y: f32) -> Menu {
        let real = !o.pids.is_empty();
        let reinicia = o.exe.eq_ignore_ascii_case("explorer.exe");
        let mut m = Vec::new();
        if o.ventana != 0 {
            m.extend([
                Elemento::item(CMD_CAMBIAR, "Cambiar a").destacado(),
                Elemento::item(CMD_TRAER, "Traer al frente"),
                Elemento::item(CMD_MINIMIZAR, "Minimizar"),
                Elemento::item(CMD_MAXIMIZAR, "Maximizar"),
                Elemento::Separador,
            ]);
        }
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
            Elemento::item(CMD_A_DETALLES, "Ir a detalles").si(real),
            Elemento::item(CMD_UBICACION, "Abrir ubicación del archivo").si(o.ruta.is_some()),
            Elemento::item(CMD_BUSCAR, "Buscar en línea").si(real),
            Elemento::item(CMD_PROPIEDADES, "Propiedades").si(o.ruta.is_some()),
        ]);
        Menu::nuevo(x, y, m)
    }

    /// Menú de la fila elegida, en la pestaña que sea.
    fn abrir_menu_de_eleccion(&mut self, x: f32, y: f32) {
        self.menu = match self.pagina {
            Pagina::Procesos => self.objetivo().map(|o| Self::menu_de_proceso(&o, x, y)),
            Pagina::Detalles => {
                let servicios = self.detalles.elegido(&self.modelo).is_some_and(|o| sistema::servicios::por_proceso().contains_key(&o.pid));
                self.detalles.menu(&self.modelo, x, y, servicios)
            }
            Pagina::Servicios => self.servicios.elegido().is_some().then(|| self.servicios.menu(x, y)),
            Pagina::Usuarios => match self.usuarios.sesion_elegida() {
                Some(s) => {
                    let abierta = self.usuarios.tabla.eleccion.is_some_and(|e| self.usuarios.tabla.abiertas.contains(&e));
                    let mut m = vec![
                        Elemento::item(CMD_ALTERNAR, if abierta { "Contraer" } else { "Expandir" }).destacado(),
                        Elemento::item(CMD_DESCONECTAR, "Desconectar"),
                    ];
                    // Como Windows: cerrar la sesión solo se ofrece para las de otros.
                    if s.id != sistema::sesiones::propia() {
                        m.push(Elemento::item(CMD_CERRAR, "Cerrar sesión"));
                    }
                    m.extend([Elemento::Separador, Elemento::item(CMD_CUENTAS, "Administrar cuentas de usuario")]);
                    Some(Menu::nuevo(x, y, m))
                }
                None => self.objetivo().map(|o| Self::menu_de_proceso(&o, x, y)),
            },
            Pagina::Arranque => self.objetivo().map(|o| {
                let mut m = Vec::new();
                if let Some(e) = self.arranque.elegida() {
                    let (cmd, texto) = if e.habilitada { (CMD_DESHABILITAR, "Deshabilitar") } else { (CMD_HABILITAR, "Habilitar") };
                    m.extend([Elemento::item(cmd, texto), Elemento::Separador]);
                }
                m.extend([
                    Elemento::item(CMD_UBICACION, "Abrir ubicación del archivo").si(o.ruta.is_some()),
                    Elemento::item(CMD_BUSCAR, "Buscar en línea"),
                    Elemento::item(CMD_PROPIEDADES, "Propiedades").si(o.ruta.is_some()),
                ]);
                Menu::nuevo(x, y, m)
            }),
            Pagina::Historial => self.objetivo().map(|o| {
                Menu::nuevo(x, y, vec![Elemento::item(CMD_BUSCAR, "Buscar en línea"), Elemento::item(CMD_PROPIEDADES, "Propiedades").si(o.ruta.is_some())])
            }),
            _ => None,
        };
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
                self.actualizar();
                return Respuesta::pintar();
            }
            CMD_COPIAR => {
                let texto = self.rendimiento.resumen(&self.modelo, &self.formato);
                return Respuesta::luego(move |v| kit::campo::copiar(&texto, v));
            }
            CMD_MONITOR => return Respuesta::luego(|_| acciones::lanzar("resmon.exe", "")),
            CMD_DESCONECTAR | CMD_CERRAR => {
                let Some(s) = self.usuarios.sesion_elegida() else { return Respuesta::pintar() };
                let (id, nombre) = (s.id, s.nombre(self.ajustes.nombre_completo));
                return Respuesta::luego(move |v| salir_de_sesion(v, id, &nombre, cmd == CMD_CERRAR));
            }
            CMD_CUENTAS => {
                return Respuesta::luego(|v| {
                    acciones::como_usuario("control.exe", "/name Microsoft.UserAccounts", v);
                });
            }
            CMD_HABILITAR | CMD_DESHABILITAR => {
                let Some(origen) = self.arranque.elegida().map(|e| e.origen.clone()) else { return Respuesta::pintar() };
                let r = sistema::arranque::habilitar(&origen, cmd == CMD_HABILITAR);
                self.arranque.actualizar();
                return match r {
                    Ok(()) => Respuesta::pintar(),
                    Err(e) => Respuesta::luego(move |v| acciones::aviso(v, "Aplicaciones de arranque", &format!("No se pudo cambiar.\n\n{}", e.message()))),
                };
            }
            CMD_ABRIR_APP => {
                let Some((_, _, Some(id))) = self.historial.elegido() else { return Respuesta::pintar() };
                return Respuesta::luego(move |v| {
                    acciones::como_usuario("explorer.exe", &format!(r"shell:AppsFolder\{id}"), v);
                });
            }
            configuracion::CMD_OPCION..=429 => {
                self.ajustes.elegir(cmd);
                return self.ajustes_cambiados();
            }
            CMD_ALTERNAR if self.pagina == Pagina::Usuarios || self.pagina == Pagina::Arranque => {
                if let Some(t) = self.tabla_de_pagina()
                    && let Some(e) = t.eleccion
                {
                    t.alternar(e);
                }
                return Respuesta::pintar();
            }
            detalles::CMD_FINALIZAR..=detalles::CMD_OCULTAR => return self.ejecutar_en_detalles(cmd),
            servicios::CMD_INICIAR..=servicios::CMD_DETALLES => return self.ejecutar_en_servicios(cmd),
            _ => {}
        }
        let Some(o) = self.objetivo() else { return Respuesta::pintar() };
        match cmd {
            CMD_ALTERNAR => {
                self.tabla.alternar(o.clave);
                Respuesta::pintar()
            }
            CMD_FINALIZAR if !o.pids.is_empty() => Respuesta::luego(move |v| finalizar(v, &o.pids, &o.exe, &o.nombre)),
            CMD_EFICIENCIA if !o.pids.is_empty() && !o.de_windows => {
                let preguntar = self.ajustes.preguntar_eficiencia;
                Respuesta::luego(move |v| cambiar_eficiencia(v, &o.pids, &o.nombre, !o.eficiencia, preguntar))
            }
            CMD_CAMBIAR | CMD_TRAER | CMD_MINIMIZAR | CMD_MAXIMIZAR if o.ventana != 0 => {
                let apartarse = cmd == CMD_CAMBIAR && self.ajustes.minimizar_al_usar;
                Respuesta::luego(move |v| usar_ventana(v, o.ventana, cmd, apartarse))
            }
            CMD_A_DETALLES if !o.pids.is_empty() => {
                self.ir_a(Pagina::Detalles);
                self.buscador.vaciar();
                self.detalles.ir_a(o.pids[0], &self.modelo);
                Respuesta::pintar()
            }
            CMD_VOLCADO if !o.pids.is_empty() => volcado(o.pids[0], o.exe),
            CMD_UBICACION => ubicacion(o.ruta),
            CMD_BUSCAR => Respuesta::luego(move |_| acciones::buscar_en_linea(&o.exe, &o.nombre)),
            CMD_PROPIEDADES => propiedades(o.ruta),
            _ => Respuesta::pintar(),
        }
    }

    fn ejecutar_en_detalles(&mut self, cmd: u32) -> Respuesta {
        use detalles::*;
        let columna = self.detalles.columna_del_menu;
        match cmd {
            CMD_AJUSTAR => self.detalles.lista.ajustar = Some(columna),
            CMD_AJUSTAR_TODO => self.detalles.lista.ajustar = Some(usize::MAX),
            CMD_OCULTAR => self.detalles.ocultar(columna),
            CMD_COLUMNAS => {
                let elementos = self.detalles.para_elegir();
                let destino = self.detalles.elegidas.clone();
                return Respuesta::luego(move |v| *destino.borrow_mut() = dialogos::columnas(v, &elementos));
            }
            _ => {}
        }
        let Some(o) = self.detalles.elegido(&self.modelo) else { return Respuesta::pintar() };
        match cmd {
            CMD_FINALIZAR => Respuesta::luego(move |v| {
                let pregunta = format!("¿Quiere finalizar \"{}\"?", o.exe);
                let detalle = "Si finaliza un programa abierto o un proceso del sistema, puede perder lo que no haya guardado.";
                if acciones::preguntar(v, &pregunta, detalle, "Finalizar proceso") {
                    finalizar(v, &[o.pid], &o.exe, &o.nombre);
                }
            }),
            CMD_ARBOL => {
                let pids = acciones::arbol(&self.modelo.muestras, o.pid);
                Respuesta::luego(move |v| {
                    let pregunta = format!("¿Quiere finalizar el árbol de procesos de \"{}\"?", o.exe);
                    let detalle = format!("Se cerrarán el proceso y todos los que haya abierto ({} en total). Puede perder lo que no haya guardado.", pids.len());
                    if acciones::preguntar(v, &pregunta, &detalle, "Finalizar árbol de procesos") {
                        finalizar(v, &pids, &o.exe, &o.nombre);
                    }
                })
            }
            CMD_EFICIENCIA if !o.de_windows => {
                let preguntar = self.ajustes.preguntar_eficiencia;
                Respuesta::luego(move |v| cambiar_eficiencia(v, &[o.pid], &o.nombre, !o.eficiencia, preguntar))
            }
            CMD_AFINIDAD => Respuesta::luego(move |v| {
                if let Some((propia, sistema)) = acciones::afinidad(o.pid)
                    && let Some(mascara) = dialogos::afinidad(v, &o.exe, propia, sistema)
                    && let Err(e) = acciones::cambiar_afinidad(o.pid, mascara)
                {
                    acciones::aviso(v, "Afinidad del procesador", &format!("No se pudo cambiar la afinidad.\n\n{}", e.message()));
                }
            }),
            CMD_ESPERA => {
                let nombres: HashMap<u32, String> = self.modelo.muestras.iter().map(|m| (m.pid, m.exe.clone())).collect();
                Respuesta::luego(move |v| {
                    let cadenas = sistema::espera::cadenas(o.pid, &nombres);
                    if dialogos::cadena_de_espera(v, &o.exe, &cadenas) {
                        finalizar(v, &[o.pid], &o.exe, &o.nombre);
                    }
                })
            }
            CMD_VIRTUALIZACION => Respuesta::luego(move |v| {
                let Some(activa) = acciones::virtualizacion(o.pid) else { return };
                let pregunta = format!("¿Quiere cambiar la virtualización de UAC de \"{}\"?", o.exe);
                if acciones::preguntar(v, &pregunta, "Cambiarla puede hacer que el programa funcione mal.", "Cambiar virtualización")
                    && let Err(e) = acciones::cambiar_virtualizacion(o.pid, !activa)
                {
                    acciones::aviso(v, "Virtualización de UAC", &e.message());
                }
            }),
            CMD_VOLCADO => volcado(o.pid, o.exe),
            CMD_UBICACION => ubicacion(o.ruta),
            CMD_BUSCAR => Respuesta::luego(move |_| acciones::buscar_en_linea(&o.exe, "")),
            CMD_PROPIEDADES => propiedades(o.ruta),
            CMD_SERVICIOS => {
                self.ir_a(Pagina::Servicios);
                self.buscador.vaciar();
                self.servicios.ir_a(o.pid);
                Respuesta::pintar()
            }
            c if (CMD_PRIORIDAD..CMD_PRIORIDAD + 6).contains(&c) => {
                let (_, clase) = acciones::PRIORIDADES[(c - CMD_PRIORIDAD) as usize];
                Respuesta::luego(move |v| {
                    let pregunta = format!("¿Quiere cambiar la prioridad de \"{}\"?", o.exe);
                    if acciones::preguntar(v, &pregunta, "Cambiar la prioridad de algunos procesos puede volver inestable el sistema.", "Cambiar prioridad")
                        && let Err(e) = acciones::cambiar_prioridad(o.pid, clase)
                    {
                        acciones::aviso(v, "Establecer prioridad", &format!("No se pudo cambiar la prioridad.\n\n{}", e.message()));
                    }
                })
            }
            _ => Respuesta::pintar(),
        }
    }

    fn ejecutar_en_servicios(&mut self, cmd: u32) -> Respuesta {
        use servicios::*;
        if cmd == CMD_ABRIR {
            return Respuesta::luego(|_| acciones::lanzar("mmc.exe", &format!("\"{}\"", acciones::del_sistema("services.msc"))));
        }
        let Some(s) = self.servicios.elegido() else { return Respuesta::pintar() };
        let (nombre, descripcion, pid) = (s.nombre.clone(), s.descripcion.clone(), s.pid);
        let (iniciar, detener) = self.servicios.se_puede();
        match cmd {
            CMD_INICIAR if iniciar => Respuesta::luego(move |v| controlar(v, nombre, cmd)),
            CMD_DETENER | CMD_REINICIAR if detener => Respuesta::luego(move |v| controlar(v, nombre, cmd)),
            CMD_BUSCAR => Respuesta::luego(move |_| acciones::buscar_en_linea(&nombre, &descripcion)),
            CMD_DETALLES if pid != 0 => {
                self.ir_a(Pagina::Detalles);
                self.buscador.vaciar();
                self.detalles.ir_a(pid, &self.modelo);
                Respuesta::pintar()
            }
            _ => Respuesta::pintar(),
        }
    }

    fn activar(&mut self, zona: Zona, v: &Ventana) -> Respuesta {
        match zona {
            Zona::Hamburguesa => self.nav_chica = !self.nav_chica,
            Zona::Nav(p) => self.ir_a(p),
            Zona::Limpiar => self.buscador.vaciar(),
            Zona::Nueva => return Respuesta::luego(nueva::mostrar),
            Zona::Finalizar if self.pagina == Pagina::Detalles => return self.ejecutar(detalles::CMD_FINALIZAR),
            Zona::Finalizar => return self.ejecutar(CMD_FINALIZAR),
            Zona::Eficiencia => return self.ejecutar(CMD_EFICIENCIA),
            Zona::Iniciar => return self.ejecutar(servicios::CMD_INICIAR),
            Zona::Detener => return self.ejecutar(servicios::CMD_DETENER),
            Zona::Reiniciar => return self.ejecutar(servicios::CMD_REINICIAR),
            Zona::AbrirServicios => return self.ejecutar(servicios::CMD_ABRIR),
            Zona::Desconectar => return self.ejecutar(CMD_DESCONECTAR),
            Zona::Cuentas => return self.ejecutar(CMD_CUENTAS),
            Zona::Habilitar => return self.ejecutar(CMD_HABILITAR),
            Zona::Deshabilitar => return self.ejecutar(CMD_DESHABILITAR),
            Zona::Propiedades => return self.ejecutar(CMD_PROPIEDADES),
            Zona::Enlace => self.historial.borrar(self.hwnd),
            Zona::Ajuste(c) => match c {
                Control::Tema | Control::Inicio | Control::Velocidad => self.menu = self.pagina_ajustes.menu(c, &self.ajustes),
                Control::Grupo(i) => self.pagina_ajustes.alternar(i),
                Control::Casilla(i) => {
                    let casilla = self.ajustes.casilla(i);
                    *casilla = !*casilla;
                    return self.ajustes_cambiados();
                }
                Control::Restablecer => {
                    self.ajustes = Ajustes::default();
                    return self.ajustes_cambiados();
                }
            },
            Zona::Mas => {
                let (x, y) = (v.ancho - 200.0, TITULO + BARRA_COMANDOS - 4.0);
                self.menu = Some(match self.pagina {
                    Pagina::Usuarios | Pagina::Arranque => {
                        let o = self.objetivo();
                        let con_ruta = o.as_ref().is_some_and(|o| o.ruta.is_some());
                        let elementos = vec![
                            Elemento::item(CMD_UBICACION, "Abrir ubicación de archivo").con_icono('\u{E838}').si(con_ruta),
                            Elemento::item(CMD_BUSCAR, "Buscar en línea").con_icono('\u{E721}').si(o.is_some()),
                        ];
                        Menu::de_barra(v.ancho - 159.0, y + 2.0, elementos)
                    }
                    Pagina::Historial => {
                        let abrible = self.historial.elegido().is_some_and(|e| e.2.is_some());
                        let abrir = Elemento::item(CMD_ABRIR_APP, "Abrir la aplicación").con_icono('\u{E8A7}').si(abrible);
                        Menu::de_barra(v.ancho - 159.0, y + 2.0, vec![abrir])
                    }
                    Pagina::Rendimiento => Self::menu_de_rendimiento(x - 60.0, y),
                    Pagina::Detalles => {
                        let con_ruta = self.detalles.elegido(&self.modelo).is_some_and(|o| o.ruta.is_some());
                        let propiedades = Elemento::item(detalles::CMD_PROPIEDADES, "Propiedades").con_icono('\u{E9A4}').si(con_ruta);
                        Menu::de_barra(v.ancho - 159.0, y + 2.0, vec![propiedades])
                    }
                    Pagina::Servicios => self.servicios.menu_de_barra(v.ancho - 159.0, y + 2.0),
                    _ => Menu::nuevo(
                        x,
                        y,
                        vec![
                            Elemento::item(CMD_EXPANDIR, "Expandir todo"),
                            Elemento::item(CMD_CONTRAER, "Contraer todo"),
                            Elemento::Separador,
                            Elemento::item(CMD_ACTUALIZAR, "Actualizar ahora"),
                        ],
                    ),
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
        // Tecla de menú o Mayús+F10
        if vk == 0x5D || (vk == 0x79 && mayus) {
            return self.menu_desde_teclado();
        }
        if matches!(self.pagina, Pagina::Usuarios | Pagina::Arranque | Pagina::Historial) {
            if vk == 0x2E && self.pagina == Pagina::Usuarios {
                return self.ejecutar(CMD_FINALIZAR);
            }
            let Some(t) = self.tabla_de_pagina() else { return Respuesta::nada() };
            // Derecha abre la fila, izquierda la cierra.
            if let (0x25 | 0x27, Some(e)) = (vk, t.eleccion) {
                if t.abiertas.contains(&e) != (vk == 0x27) {
                    t.alternar(e);
                }
                return Respuesta::pintar();
            }
            return Respuesta::si(t.mover(vk));
        }
        match self.pagina {
            Pagina::Rendimiento => {
                match vk {
                    0x26 => self.rendimiento.mover(-1),
                    0x28 => self.rendimiento.mover(1),
                    _ if ctrl && vk == b'C' as u16 => return self.ejecutar(CMD_COPIAR),
                    _ => return Respuesta::nada(),
                }
                Respuesta::pintar()
            }
            Pagina::Detalles | Pagina::Servicios => {
                if vk == 0x2E && self.pagina == Pagina::Detalles {
                    return self.ejecutar(detalles::CMD_FINALIZAR);
                }
                let Some(lista) = self.lista() else { return Respuesta::nada() };
                match vk {
                    0x25 => lista.desplazar_lateral(-50.0),
                    0x27 => lista.desplazar_lateral(50.0),
                    _ => return Respuesta::si(lista.mover(vk)),
                }
                Respuesta::pintar()
            }
            Pagina::Procesos => {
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
                    _ => return Respuesta::nada(),
                }
                Respuesta::pintar()
            }
            Pagina::Configuracion => {
                match vk {
                    0x26 => self.pagina_ajustes.desplazar(-66.0),
                    0x28 => self.pagina_ajustes.desplazar(66.0),
                    _ => return Respuesta::nada(),
                }
                Respuesta::pintar()
            }
            _ => Respuesta::nada(),
        }
    }

    fn menu_desde_teclado(&mut self) -> Respuesta {
        let y = match self.pagina {
            Pagina::Procesos => self.tabla.eleccion.and_then(|e| self.tabla.y_de(e, &self.modelo)),
            Pagina::Usuarios | Pagina::Arranque | Pagina::Historial => self.tabla_de_pagina().and_then(|t| t.y_elegida()),
            _ => self.lista().and_then(|l| l.y_elegida()),
        };
        if let Some(y) = y {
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
            Zona::Iniciar => l.icono('\u{E768}', icono, 16.0, c),
            Zona::Detener => l.icono('\u{E71A}', icono, 16.0, c),
            Zona::Reiniciar => l.icono('\u{E777}', icono, 16.0, c),
            Zona::AbrirServicios => icono_de_servicios(l, icono, c),
            Zona::Habilitar => l.icono('\u{E73E}', icono, 16.0, c),
            Zona::Deshabilitar => l.icono('\u{E733}', icono, 16.0, c),
            Zona::Propiedades => l.icono('\u{E9A4}', icono, 16.0, c),
            Zona::Desconectar => l.icono('\u{E8F8}', icono, 16.0, c),
            Zona::Cuentas => l.icono('\u{E716}', icono, 16.0, c),
            _ => l.icono('\u{E712}', Rect::new(caja.x, icono.y, caja.w, 16.0), 16.0, c),
        }
        if !texto.is_empty() {
            l.texto(texto, Rect::new(caja.x + 36.0, caja.y, caja.w - 36.0, caja.h), Estilo::new(12.0), c);
        }
        if habilitado {
            self.zonas.push((caja, zona));
        }
    }

    /// Los botones de la derecha, de derecha a izquierda. `None` = línea divisoria.
    fn barra_de_comandos(&mut self, l: &Lienzo, v: &Ventana, botones: &[Option<(Zona, &str, f32, bool)>]) {
        let x0 = if self.nav_chica { NAV_CHICA } else { NAV };
        // Con poco ancho quedan solo los iconos.
        let pedido: f32 = botones.iter().map(|b| b.map_or(5.0, |b| b.2)).sum();
        let ancho = v.ancho - x0 > pedido + 190.0;
        let mut x = v.ancho - 48.0;
        self.boton(l, Rect::new(x, TITULO + 1.0, 48.0, 48.0), Zona::Mas, "", true);
        for b in botones {
            match *b {
                Some((zona, texto, w, habilitado)) => {
                    let w = if ancho { w } else { 40.0 };
                    x -= w;
                    self.boton(l, Rect::new(x, TITULO + 1.0, w, 48.0), zona, if ancho { texto } else { "" }, habilitado);
                }
                None => {
                    x -= 4.0;
                    l.rellenar(Rect::new(x, TITULO + 9.0, 1.0, 32.0), tema::DIVISOR);
                    x -= 1.0;
                }
            }
        }
    }

    fn pintar_contenido(&mut self, l: &Lienzo, v: &Ventana) {
        let x0 = if self.nav_chica { NAV_CHICA } else { NAV };
        // "Configuración" no tiene tarjeta blanca ni barra de comandos.
        if self.pagina == Pagina::Configuracion {
            let area = Rect::new(x0, TITULO, v.ancho - x0, v.alto - TITULO);
            self.pagina_ajustes.pintar(l, area, &self.ajustes, self.acento, self.sobre, &mut self.zonas);
            return;
        }
        let tarjeta = Rect::new(x0, TITULO, v.ancho - x0 + 16.0, v.alto - TITULO + 16.0);
        l.redondo(tarjeta, 8.0, tema::TARJETA);
        l.contorno(tarjeta, 8.0, tema::BORDE_TARJETA);

        let titulo = PAGINAS.iter().find(|p| p.0 == self.pagina).map_or("", |p| p.1);
        l.texto(titulo, Rect::new(x0 + 17.0, TITULO, 300.0, BARRA_COMANDOS), Estilo::new(14.0).negrita(), tema::TINTA);
        l.rellenar(Rect::new(x0 + 1.0, TITULO + BARRA_COMANDOS, v.ancho, 1.0), tema::DIVISOR);

        // La lista clásica empieza pegada a la barra de comandos.
        let lista = Rect::new(x0 + 2.0, TITULO + BARRA_COMANDOS + 2.0, v.ancho - x0 - 2.0, v.alto - TITULO - BARRA_COMANDOS - 2.0);
        let nueva = Some((Zona::Nueva, "Ejecutar nueva tarea", 158.0, true));
        let busqueda = self.buscador.cadena();
        match self.pagina {
            Pagina::Rendimiento => {
                self.barra_de_comandos(l, v, &[None, nueva]);
                let y = TITULO + BARRA_COMANDOS + 1.0;
                let area = Rect::new(x0, y, v.ancho - x0, v.alto - y - 8.0);
                self.rendimiento.pintar(l, area, &self.modelo, &self.formato, self.sobre, &mut self.zonas);
            }
            Pagina::Procesos => {
                let o = self.objetivo();
                let finaliza = o.as_ref().is_some_and(|o| !o.pids.is_empty());
                let eficiencia = o.as_ref().is_some_and(|o| !o.pids.is_empty() && !o.de_windows);
                self.barra_de_comandos(
                    l,
                    v,
                    &[Some((Zona::Eficiencia, "Modo de rendimiento", 168.0, eficiencia)), Some((Zona::Finalizar, "Finalizar tarea", 124.0, finaliza)), None, nueva],
                );
                let area = Rect::new(x0, TITULO + BARRA_COMANDOS + 1.0, v.ancho - x0, v.alto - TITULO - BARRA_COMANDOS - 1.0);
                let mut recursos = procesos::Recursos {
                    modelo: &self.modelo,
                    formato: &self.formato,
                    imagenes: &mut self.imagenes,
                    busqueda: &busqueda,
                    sobre: self.sobre,
                };
                self.tabla.pintar(l, area, &mut recursos, &mut self.zonas);
            }
            Pagina::Detalles => {
                let finaliza = self.detalles.elegido(&self.modelo).is_some();
                self.barra_de_comandos(l, v, &[Some((Zona::Finalizar, "Finalizar tarea", 124.0, finaliza)), None, nueva]);
                self.detalles.pintar(l, lista, &mut self.modelo, &self.formato, &mut self.imagenes, &busqueda, self.sobre, &mut self.zonas);
            }
            Pagina::Servicios => {
                let (iniciar, detener) = self.servicios.se_puede();
                self.barra_de_comandos(
                    l,
                    v,
                    &[
                        Some((Zona::AbrirServicios, "Abrir servicios", 125.0, true)),
                        None,
                        Some((Zona::Reiniciar, "Reiniciar", 94.0, detener)),
                        Some((Zona::Detener, "Detener", 92.0, detener)),
                        Some((Zona::Iniciar, "Iniciar", 81.0, iniciar)),
                        None,
                        nueva,
                    ],
                );
                self.servicios.pintar(l, lista, v.escala, &busqueda, self.sobre, &mut self.zonas);
            }
            Pagina::Usuarios => {
                let desconectar = self.usuarios.sesion_elegida().is_some();
                self.barra_de_comandos(
                    l,
                    v,
                    &[Some((Zona::Cuentas, "Administrar cuentas de usuario", 217.0, true)), Some((Zona::Desconectar, "Desconectar", 115.0, desconectar)), None, nueva],
                );
                let area = Rect::new(x0, TITULO + BARRA_COMANDOS + 1.0, v.ancho - x0, v.alto - TITULO - BARRA_COMANDOS - 1.0);
                let imagenes = &mut self.imagenes;
                self.usuarios.pintar(
                    l,
                    area,
                    &mut self.modelo,
                    &self.formato,
                    self.ajustes.nombre_completo,
                    &busqueda,
                    &mut |l, i, m| imagen_de(l, i, m, imagenes),
                    self.sobre,
                    &mut self.zonas,
                );
            }
            Pagina::Arranque => {
                let habilitada = self.arranque.elegida().map(|e| e.habilitada);
                let propiedades = self.objetivo().is_some_and(|o| o.ruta.is_some());
                self.barra_de_comandos(
                    l,
                    v,
                    &[
                        Some((Zona::Propiedades, "Propiedades", 116.0, propiedades)),
                        Some((Zona::Deshabilitar, "Deshabilitar", 113.0, habilitada == Some(true))),
                        Some((Zona::Habilitar, "Habilitar", 94.0, habilitada == Some(false))),
                        None,
                        nueva,
                    ],
                );
                let area = Rect::new(x0, TITULO + BARRA_COMANDOS + 1.0, v.ancho - x0, v.alto - TITULO - BARRA_COMANDOS - 1.0);
                let imagenes = &mut self.imagenes;
                self.arranque.pintar(l, area, &mut self.modelo, &busqueda, &mut |l, i, m| imagen_de(l, i, m, imagenes), self.sobre, &mut self.zonas);
            }
            Pagina::Historial => {
                self.barra_de_comandos(l, v, &[None, nueva]);
                let area = Rect::new(x0, TITULO + BARRA_COMANDOS + 1.0, v.ancho - x0, v.alto - TITULO - BARRA_COMANDOS - 1.0);
                let imagenes = &mut self.imagenes;
                self.historial.pintar(
                    l,
                    area,
                    &mut self.modelo,
                    &self.formato,
                    self.ajustes.historial_todos,
                    &busqueda,
                    &mut |l, i, m| imagen_de(l, i, m, imagenes),
                    self.sobre,
                    &mut self.zonas,
                );
            }
            Pagina::Configuracion => {}
        }
    }

    fn mover(&mut self, x: f32, y: f32) -> Respuesta {
        if let Some(a) = self.arrastre {
            match a {
                Arrastre::Barra(antes) => {
                    self.arrastre = Some(Arrastre::Barra(y));
                    let d = y - antes;
                    if let Some(t) = self.tabla_de_pagina() {
                        t.arrastrar(d);
                    } else if let Some(l) = self.lista() {
                        l.arrastrar(d);
                    } else if self.pagina == Pagina::Configuracion {
                        self.pagina_ajustes.arrastrar(d);
                    } else {
                        self.tabla.arrastrar(d);
                    }
                }
                Arrastre::Lateral(antes) => {
                    self.arrastre = Some(Arrastre::Lateral(x));
                    if let Some(l) = self.lista() {
                        l.arrastrar_lateral(x - antes);
                    }
                }
                Arrastre::Borde(i, desde, ancho) => match self.pagina {
                    Pagina::Detalles => self.detalles.ensanchar(i, ancho + x - desde),
                    Pagina::Servicios => self.servicios.ensanchar(i, ancho + x - desde),
                    _ => {}
                },
            }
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

    fn pulsar(&mut self, x: f32, y: f32, doble: bool, v: &Ventana) -> Respuesta {
        if let Some(m) = &mut self.menu {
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
                if self.pagina == Pagina::Procesos {
                    self.tabla.eleccion = self.tabla.en_fila(n, &self.modelo);
                    if doble {
                        // Doble clic en una ventana cambia a ella; en un grupo, lo abre.
                        let ventana = self.objetivo().is_some_and(|o| o.ventana != 0);
                        return self.ejecutar(if ventana { CMD_CAMBIAR } else { CMD_ALTERNAR });
                    }
                } else if let Some(t) = self.tabla_de_pagina() {
                    t.eleccion = t.en_fila(n);
                    if doble
                        && let Some(e) = t.eleccion
                    {
                        t.alternar(e);
                    }
                } else if let Some(l) = self.lista() {
                    l.elegida = l.en_fila(n);
                }
            }
            Some(Zona::Flecha(n)) => {
                if let Some(t) = self.tabla_de_pagina() {
                    if let Some(e) = t.en_fila(n) {
                        t.alternar(e);
                    }
                } else if let Some(elegida) = self.tabla.en_fila(n, &self.modelo) {
                    self.tabla.alternar(elegida.clave);
                }
            }
            Some(Zona::Columna(i)) => match self.pagina {
                Pagina::Procesos => self.tabla.ordenar_por(procesos::COLUMNAS[i]),
                Pagina::Detalles => self.detalles.ordenar(i),
                Pagina::Servicios => self.servicios.ordenar(i),
                Pagina::Usuarios => self.usuarios.ordenar(i),
                Pagina::Arranque => self.arranque.ordenar(i),
                Pagina::Historial => self.historial.ordenar(i),
                _ => {}
            },
            Some(Zona::Borde(i)) => {
                if let Some(l) = self.lista() {
                    if doble {
                        l.ajustar = Some(i);
                    } else {
                        let ancho = l.ancho_de(i);
                        self.arrastre = Some(Arrastre::Borde(i, x, ancho));
                    }
                }
            }
            Some(Zona::Recurso(i)) => self.rendimiento.elegir(i),
            Some(Zona::Pulgar) => self.arrastre = Some(Arrastre::Barra(y)),
            Some(Zona::PulgarLateral) => self.arrastre = Some(Arrastre::Lateral(x)),
            Some(z @ (Zona::Pista | Zona::PistaLateral)) => {
                let lateral = z == Zona::PistaLateral;
                let pulgar_de = if lateral { Zona::PulgarLateral } else { Zona::Pulgar };
                let pulgar = self.zonas.iter().find(|z| z.1 == pulgar_de).map_or(0.0, |z| if lateral { z.0.x } else { z.0.y });
                let pagina = if lateral { v.ancho * 0.5 } else { v.alto * 0.7 };
                let d = if (if lateral { x } else { y }) < pulgar { -pagina } else { pagina };
                match self.lista() {
                    Some(l) if lateral => l.desplazar_lateral(d),
                    _ => self.desplazar(d),
                }
            }
            _ => {}
        }
        Respuesta::pintar()
    }

    fn clic_derecho(&mut self, x: f32, y: f32) -> Respuesta {
        self.menu = None;
        // El clic derecho fuera del buscador también le quita el foco.
        self.buscador.enfocado &= matches!(self.zona_en(x, y), Some(Zona::Buscar | Zona::Limpiar));
        match self.zona_en(x, y) {
            Some(Zona::Fila(n) | Zona::Flecha(n)) => {
                if self.pagina == Pagina::Procesos {
                    self.tabla.eleccion = self.tabla.en_fila(n, &self.modelo);
                } else if let Some(t) = self.tabla_de_pagina() {
                    t.eleccion = t.en_fila(n);
                } else if let Some(l) = self.lista() {
                    l.elegida = l.en_fila(n);
                }
                self.abrir_menu_de_eleccion(x, y);
            }
            Some(Zona::Columna(i) | Zona::Borde(i)) if self.pagina == Pagina::Detalles => {
                self.menu = Some(self.detalles.menu_de_columna(i, x, y));
            }
            zona if self.pagina == Pagina::Rendimiento && y > TITULO + BARRA_COMANDOS => {
                if let Some(Zona::Recurso(i)) = zona {
                    self.rendimiento.elegir(i);
                }
                self.menu = Some(Self::menu_de_rendimiento(x, y));
            }
            _ => {}
        }
        Respuesta::pintar()
    }
}

fn finalizar(v: HWND, pids: &[u32], exe: &str, nombre: &str) {
    if pids.iter().any(|&p| acciones::es_critico(p)) {
        let texto = format!(
            "\"{nombre}\" es un proceso crítico del sistema. Si lo finaliza, Windows se bloqueará y se perderá lo que no esté guardado.\n\n¿Finalizarlo de todos modos?"
        );
        if !acciones::confirmar(v, "Finalizar tarea", &texto) {
            return;
        }
    }
    let mut terminados = 0;
    let mut fallo = None;
    // Primero los hijos: si no, algunos programas los vuelven a levantar.
    for &p in pids.iter().rev() {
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
    if terminados > 0 && exe.eq_ignore_ascii_case("explorer.exe") {
        // Windows suele volver a abrir el escritorio solo; si no lo hizo, se abre aquí.
        std::thread::sleep(std::time::Duration::from_millis(2000));
        if unsafe { windows::Win32::UI::WindowsAndMessaging::GetShellWindow() }.is_invalid() {
            let _ = std::process::Command::new("explorer.exe").spawn();
        }
    }
}

fn salir_de_sesion(v: HWND, id: u32, nombre: &str, cerrar: bool) {
    let (accion, detalle) = if cerrar {
        ("Cerrar sesión", "Se cerrarán sus programas y se perderá lo que no esté guardado.")
    } else {
        ("Desconectar", "La sesión queda abierta con sus programas; se vuelve a ella iniciando sesión.")
    };
    let pregunta = format!("¿{accion} a \"{nombre}\"?");
    if !acciones::preguntar(v, &pregunta, detalle, accion) {
        return;
    }
    let r = if cerrar { sistema::sesiones::cerrar(id) } else { sistema::sesiones::desconectar(id) };
    if let Err(e) = r {
        acciones::aviso(v, "Usuarios", &e.message());
    }
}

fn usar_ventana(propia: HWND, ventana: isize, cmd: u32, apartarse: bool) {
    let otra = HWND(ventana as *mut _);
    unsafe {
        match cmd {
            CMD_MINIMIZAR => {
                let _ = ShowWindow(otra, SW_MINIMIZE);
            }
            CMD_MAXIMIZAR => {
                let _ = ShowWindow(otra, SW_MAXIMIZE);
            }
            _ => {
                if IsIconic(otra).as_bool() {
                    let _ = ShowWindow(otra, SW_RESTORE);
                }
                let _ = SetForegroundWindow(otra);
                if apartarse {
                    let _ = ShowWindow(propia, SW_MINIMIZE);
                }
            }
        }
    }
}

fn cambiar_eficiencia(v: HWND, pids: &[u32], nombre: &str, activar: bool, preguntar: bool) {
    let pregunta = format!("¿Quiere activar el modo de eficiencia para \"{nombre}\"?");
    let detalle = "Reduce su prioridad y su consumo; en algunos programas puede causar inestabilidad.";
    if activar && preguntar && !acciones::preguntar(v, &pregunta, detalle, "Activar el modo de eficiencia") {
        return;
    }
    let fallos = pids.iter().filter(|&&p| acciones::eficiencia(p, activar).is_err()).count();
    if fallos == pids.len() {
        acciones::aviso(v, "Modo de eficiencia", "Windows no permite cambiar este proceso.");
    }
}

fn volcado(pid: u32, exe: String) -> Respuesta {
    Respuesta::luego(move |v| match acciones::volcado(pid, &exe) {
        Ok(ruta) => acciones::aviso(v, "Volcado de memoria", &format!("El archivo se creó correctamente en:\n{}", ruta.display())),
        Err(e) => acciones::aviso(v, "Volcado de memoria", &format!("No se pudo crear el archivo.\n{}", e.message())),
    })
}

fn ubicacion(ruta: Option<String>) -> Respuesta {
    Respuesta::luego(move |_| {
        if let Some(r) = &ruta {
            acciones::abrir_ubicacion(r);
        }
    })
}

fn propiedades(ruta: Option<String>) -> Respuesta {
    Respuesta::luego(move |v| {
        if let Some(r) = &ruta {
            acciones::propiedades(r, v);
        }
    })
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

/// "Abrir servicios": una ficha con lupa.
fn icono_de_servicios(l: &Lienzo, r: Rect, c: Color) {
    let (x, y) = (r.x, r.y);
    l.contorno(Rect::new(x + 1.5, y + 1.0, 12.0, 12.0), 2.5, c);
    l.linea(x + 14.5, y + 4.0, x + 14.5, y + 11.0, c, 1.1);
    l.circulo(x + 10.5, y + 4.5, 0.9, c, None);
    l.circulo(x + 5.0, y + 10.5, 3.2, tema::TARJETA, None);
    l.circulo(x + 5.0, y + 10.5, 3.2, c, Some(1.1));
    l.linea(x + 7.3, y + 12.8, x + 10.0, y + 15.0, c, 1.1);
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
            Evento::Mover { x, y } => self.mover(x, y),
            Evento::Salio => {
                let habia = self.sobre.take().is_some();
                Respuesta::si(habia)
            }
            Evento::Pulsar { x, y } => self.pulsar(x, y, false, v),
            Evento::DobleClic { x, y } => self.pulsar(x, y, true, v),
            Evento::Soltar { x, y } => {
                if let Some(Arrastre::Borde(..)) = self.arrastre.take()
                    && self.pagina == Pagina::Detalles
                {
                    self.detalles.fin_de_arrastre();
                }
                let pulsada = self.pulsada.take();
                match self.zona_en(x, y) {
                    Some(
                        z @ (Zona::Hamburguesa
                        | Zona::Nav(_)
                        | Zona::Limpiar
                        | Zona::Nueva
                        | Zona::Finalizar
                        | Zona::Eficiencia
                        | Zona::Iniciar
                        | Zona::Detener
                        | Zona::Reiniciar
                        | Zona::AbrirServicios
                        | Zona::Habilitar
                        | Zona::Deshabilitar
                        | Zona::Propiedades
                        | Zona::Desconectar
                        | Zona::Cuentas
                        | Zona::Enlace
                        | Zona::Ajuste(_)
                        | Zona::Mas),
                    ) if pulsada == Some(z) => self.activar(z, v),
                    _ => Respuesta::pintar(),
                }
            }
            Evento::Derecho { x, y } => self.clic_derecho(x, y),
            Evento::Rueda { pasos, .. } => {
                self.menu = None;
                // Con Mayús la rueda mueve las columnas.
                let lateral = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                match self.pagina {
                    Pagina::Procesos | Pagina::Usuarios | Pagina::Arranque | Pagina::Historial => self.desplazar(-pasos * 84.0),
                    Pagina::Configuracion => self.desplazar(-pasos * 66.0),
                    Pagina::Rendimiento => self.rendimiento.desplazar(-pasos * 66.0),
                    _ => {
                        if let Some(l) = self.lista() {
                            if lateral {
                                l.desplazar_lateral(-pasos * 75.0);
                            } else {
                                l.desplazar(-pasos * 75.0);
                            }
                        }
                    }
                }
                Respuesta::pintar()
            }
            Evento::Tecla { vk, ctrl, mayus } => self.tecla(vk, ctrl, mayus, v),
            Evento::Caracter(c) => {
                if self.buscador.enfocado {
                    self.buscador.caracter(c);
                    self.tabla.desplazamiento = 0.0;
                } else if self.menu.is_none() && c != ' ' {
                    match self.pagina {
                        Pagina::Detalles => self.detalles.escribir_letra(c, &self.modelo),
                        Pagina::Servicios => self.servicios.escribir_letra(c),
                        _ => return Respuesta::nada(),
                    }
                    return Respuesta::pintar();
                }
                Respuesta::si(self.buscador.enfocado)
            }
            Evento::Temporizador => {
                // Con Ctrl apretado la lista se congela, como en Windows.
                if unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 {
                    return Respuesta::nada();
                }
                self.actualizar();
                self.rendimiento.muestrear(&self.modelo, self.pagina == Pagina::Rendimiento);
                Respuesta::pintar()
            }
            Evento::Refrescar => {
                self.detalles.aplicar_columnas();
                self.actualizar();
                if self.pagina == Pagina::Arranque {
                    self.arranque.actualizar();
                }
                Respuesta::pintar()
            }
            Evento::Activada(_) => Respuesta::pintar(),
            Evento::Aviso(AVISO_PRIMER_PLANO) => Respuesta::luego(|v| ventana::primer_plano(v, true)),
            Evento::Aviso(historial::AVISO) => {
                self.historial.recibir();
                Respuesta::si(self.pagina == Pagina::Historial)
            }
            Evento::Aviso(_) | Evento::TeclaAlt(_) | Evento::Central { .. } | Evento::PulsarDerecho { .. } => Respuesta::nada(),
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
        self.ajustes.intervalo()
    }

    fn cursor(&self, x: f32, y: f32) -> Cursor {
        if matches!(self.arrastre, Some(Arrastre::Borde(..))) {
            return Cursor::Ancho;
        }
        if self.menu.is_some() {
            return Cursor::Flecha;
        }
        match self.zona_en(x, y) {
            Some(Zona::Buscar) => Cursor::Texto,
            Some(Zona::Borde(_)) => Cursor::Ancho,
            _ => Cursor::Flecha,
        }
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
        ..Default::default()
    };
    let icono = logo::icono(32);
    ventana::ejecutar(op, move |v| {
        let escala = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(v) } as f32 / 96.0;
        if let Some(icono) = icono {
            ventana::bandeja(v, icono, "Administrador de tareas");
        }
        Box::new(Aplicacion::nueva((16.0 * escala).round() as u32, v))
    })
}
