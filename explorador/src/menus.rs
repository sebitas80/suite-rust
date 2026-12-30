//! Los menús propios: barra de comandos y clic derecho al estilo de Windows 11.
use crate::datos::Forma;
use crate::lugar::{self, Lugar};
use crate::vista::{COLUMNAS, GRUPOS, Ver};
use crate::Explorador;
use kit::menu::{BotonIcono, Elemento, Menu};
use kit::shell;
use std::path::{Path, PathBuf};

/// Sobre qué actúa una orden.
pub enum Objetivo {
    Elementos(Vec<PathBuf>),
    /// La carpeta abierta.
    Fondo,
    /// Una carpeta del panel o una unidad.
    Ruta(PathBuf),
    Lugar(Lugar),
    Pestana(usize),
    /// Las carpetas que ofrece la flecha de la barra de direcciones.
    Lugares(Vec<Lugar>),
    Nada,
}

pub mod cmd {
    pub const MENU_NUEVO: u32 = 1;
    pub const MENU_ORDENAR: u32 = 2;
    pub const MENU_VER: u32 = 3;
    pub const MENU_MAS: u32 = 4;
    pub const NUEVA_CARPETA: u32 = 10;
    pub const NUEVO_TEXTO: u32 = 11;
    pub const NUEVO_BMP: u32 = 12;
    pub const NUEVO_ZIP: u32 = 13;
    pub const NUEVO_ACCESO: u32 = 14;
    pub const CORTAR: u32 = 20;
    pub const COPIAR: u32 = 21;
    pub const PEGAR: u32 = 22;
    pub const RENOMBRAR: u32 = 23;
    pub const COMPARTIR: u32 = 24;
    pub const ELIMINAR: u32 = 25;
    pub const BORRAR: u32 = 26;
    pub const ABRIR: u32 = 30;
    pub const ABRIR_PESTANA: u32 = 31;
    pub const ABRIR_VENTANA: u32 = 32;
    pub const ABRIR_CON: u32 = 33;
    pub const UBICACION: u32 = 34;
    pub const EDITAR: u32 = 35;
    pub const ANCLAR: u32 = 40;
    pub const DESANCLAR: u32 = 41;
    pub const FAVORITO: u32 = 42;
    pub const SIN_FAVORITO: u32 = 43;
    pub const COMPRIMIR: u32 = 44;
    pub const EXTRAER: u32 = 45;
    pub const RUTA: u32 = 46;
    pub const FONDO: u32 = 47;
    pub const GIRAR_IZQ: u32 = 48;
    pub const GIRAR_DER: u32 = 49;
    pub const PROPIEDADES: u32 = 50;
    pub const MAS_OPCIONES: u32 = 51;
    pub const ACTUALIZAR: u32 = 52;
    pub const DESHACER: u32 = 53;
    pub const TERMINAL: u32 = 54;
    pub const TODO: u32 = 55;
    pub const NINGUNO: u32 = 56;
    pub const INVERTIR: u32 = 57;
    pub const OPCIONES: u32 = 58;
    pub const DETALLES: u32 = 59;
    pub const PREVIA: u32 = 60;
    pub const OCULTOS: u32 = 61;
    pub const EXTENSIONES: u32 = 62;
    pub const ASCENDENTE: u32 = 63;
    pub const DESCENDENTE: u32 = 64;
    pub const RESTAURAR: u32 = 65;
    pub const VACIAR: u32 = 66;
    pub const NUEVA_VENTANA: u32 = 68;
    pub const CERRAR_PESTANA: u32 = 69;
    pub const CERRAR_OTRAS: u32 = 70;
    pub const DUPLICAR: u32 = 71;
    /// + la columna.
    pub const ORDEN: u32 = 100;
    /// + el criterio.
    pub const GRUPO: u32 = 110;
    /// + el número de vista.
    pub const VER: u32 = 120;
    /// + la posición en la lista de lugares del menú.
    pub const LUGAR: u32 = 200;
}

fn item(id: u32, texto: &str, glifo: char) -> Elemento {
    Elemento::item(id, texto).con_icono(glifo)
}

fn menu_de_vistas(forma: Forma, detalles: bool, previa: bool, ocultos: bool, extensiones: bool) -> Vec<Elemento> {
    let glifos = ['\u{E91B}', '\u{E8B9}', '\u{E80A}', '\u{E8A9}', '\u{E8FD}', '\u{E700}', '\u{ECA5}', '\u{EA37}'];
    let mut v: Vec<Elemento> = Ver::TODAS.iter().zip(glifos).map(|(&(ver, nombre), g)| item(cmd::VER + ver as u32, nombre, g).opcion(forma.ver == ver)).collect();
    v.extend([
        Elemento::Separador,
        item(cmd::DETALLES, "Panel de detalles", '\u{E90D}').marca(detalles),
        item(cmd::PREVIA, "Panel de vista previa", '\u{E89F}').marca(previa),
        Elemento::Separador,
        Elemento::submenu(
            "Mostrar",
            vec![Elemento::item(cmd::OCULTOS, "Elementos ocultos").marca(ocultos), Elemento::item(cmd::EXTENSIONES, "Extensiones de nombre de archivo").marca(extensiones)],
        ),
    ]);
    v
}

fn menu_de_orden(forma: Forma) -> Vec<Elemento> {
    let mut v: Vec<Elemento> = COLUMNAS.iter().enumerate().map(|(i, n)| Elemento::item(cmd::ORDEN + i as u32, *n).opcion(forma.orden as usize == i)).collect();
    v.extend([
        Elemento::Separador,
        Elemento::item(cmd::ASCENDENTE, "Ascendente").opcion(forma.ascendente),
        Elemento::item(cmd::DESCENDENTE, "Descendente").opcion(!forma.ascendente),
    ]);
    v
}

fn menu_de_grupos(forma: Forma) -> Vec<Elemento> {
    GRUPOS.iter().enumerate().map(|(i, n)| Elemento::item(cmd::GRUPO + i as u32, *n).opcion(forma.grupo as usize == i)).collect()
}

fn menu_de_nuevos() -> Vec<Elemento> {
    vec![
        item(cmd::NUEVA_CARPETA, "Carpeta", '\u{E8F4}').atajo("Ctrl+Mayús+N"),
        item(cmd::NUEVO_ACCESO, "Acceso directo", '\u{E71B}'),
        Elemento::Separador,
        item(cmd::NUEVO_BMP, "Imagen de mapa de bits", '\u{E91B}'),
        item(cmd::NUEVO_TEXTO, "Documento de texto", '\u{E8A5}'),
        item(cmd::NUEVO_ZIP, "Carpeta comprimida en ZIP", '\u{E8B7}'),
    ]
}

impl Explorador {
    pub fn menu_nuevo(&mut self, x: f32, y: f32) {
        self.abrir_menu(Menu::contextual(x, y, menu_de_nuevos()), Objetivo::Fondo);
    }

    pub fn menu_ordenar(&mut self, x: f32, y: f32) {
        let forma = self.p().forma;
        let mut v = menu_de_orden(forma);
        v.extend([Elemento::Separador, Elemento::submenu("Agrupar por", menu_de_grupos(forma))]);
        self.abrir_menu(Menu::nuevo(x, y, v).con_alto(32.0), Objetivo::Fondo);
    }

    fn vistas(&self) -> Vec<Elemento> {
        let a = &self.ajustes;
        menu_de_vistas(self.p().forma, a.detalles, a.vista_previa, a.ocultos, a.extensiones)
    }

    pub fn menu_ver(&mut self, x: f32, y: f32) {
        let v = self.vistas();
        self.abrir_menu(Menu::contextual(x, y, v), Objetivo::Fondo);
    }

    pub fn menu_mas(&mut self, x: f32, y: f32) {
        let rutas = self.marcadas();
        let carpeta = self.carpeta_actual();
        let anclada = carpeta.as_ref().is_some_and(|c| self.ajustes.anclado(c));
        let mut v = Vec::new();
        if !self.deshacer.is_empty() {
            v.push(item(cmd::DESHACER, "Deshacer", '\u{E7A7}').atajo("Ctrl+Z"));
        }
        if carpeta.is_some() {
            v.push(if anclada { item(cmd::DESANCLAR, "Desanclar de Acceso rápido", '\u{E840}') } else { item(cmd::ANCLAR, "Anclar a Acceso rápido", '\u{E718}') });
        }
        if !rutas.is_empty() {
            v.push(item(cmd::RUTA, "Copiar como ruta de acceso", '\u{E62F}'));
            if carpeta.is_some() {
                v.push(item(cmd::COMPRIMIR, "Comprimir en archivo ZIP", '\u{E8B7}'));
            }
        }
        v.extend([
            Elemento::Separador,
            item(cmd::TODO, "Seleccionar todo", '\u{E8B3}'),
            item(cmd::NINGUNO, "No seleccionar ninguno", '\u{E8A9}'),
            item(cmd::INVERTIR, "Invertir selección", '\u{E7A1}'),
            Elemento::Separador,
            item(cmd::PROPIEDADES, "Propiedades", '\u{E90F}'),
            item(cmd::OPCIONES, "Opciones", '\u{E713}'),
        ]);
        let objetivo = if rutas.is_empty() { Objetivo::Fondo } else { Objetivo::Elementos(rutas) };
        self.abrir_menu(Menu::contextual(x, y, v), objetivo);
    }

    /// Clic derecho sobre archivos o carpetas.
    pub fn menu_de_elementos(&mut self, x: f32, y: f32, rutas: Vec<PathBuf>) {
        let Some(primero) = self.p().sel.foco.and_then(|i| self.visibles().get(i)).or_else(|| self.visibles().iter().find(|e| rutas.contains(&e.ruta))).cloned() else { return };
        let una = rutas.len() == 1;
        let papelera = self.es_papelera();
        let unidades = matches!(self.p().lugar, Lugar::EsteEquipo);
        let carpeta = self.carpeta_actual().is_some();
        let boton = |id, glifo, texto, habilitado| BotonIcono { id, glifo, texto, habilitado };
        let mut v = Vec::new();
        if papelera {
            v.extend([
                item(cmd::RESTAURAR, "Restaurar", '\u{E7A7}'),
                item(cmd::CORTAR, "Cortar", '\u{E8C6}'),
                item(cmd::BORRAR, "Eliminar", '\u{E74D}'),
                item(cmd::PROPIEDADES, "Propiedades", '\u{E90F}'),
            ]);
        } else if unidades {
            v.extend([
                item(cmd::ABRIR, "Abrir", '\u{E838}').destacado(),
                item(cmd::ABRIR_PESTANA, "Abrir en pestaña nueva", '\u{E8A7}'),
                item(cmd::ABRIR_VENTANA, "Abrir en ventana nueva", '\u{E78B}'),
                item(cmd::ANCLAR, "Anclar a Acceso rápido", '\u{E718}'),
                Elemento::Separador,
                item(cmd::PROPIEDADES, "Propiedades", '\u{E90F}').atajo("Alt+Intro"),
            ]);
        } else {
            v.push(Elemento::Fila(vec![
                boton(cmd::CORTAR, '\u{E8C6}', "Cortar", true),
                boton(cmd::COPIAR, '\u{E8C8}', "Copiar", true),
                boton(cmd::RENOMBRAR, '\u{E8AC}', "Cambiar nombre", una),
                boton(cmd::COMPARTIR, '\u{E72D}', "Compartir", self.compartible()),
                boton(cmd::ELIMINAR, '\u{E74D}', "Eliminar", true),
            ]));
            v.push(item(cmd::ABRIR, "Abrir", '\u{E838}').atajo("Intro"));
            if una && primero.carpeta {
                v.push(item(cmd::ABRIR_PESTANA, "Abrir en pestaña nueva", '\u{E8A7}'));
                v.push(item(cmd::ABRIR_VENTANA, "Abrir en ventana nueva", '\u{E78B}'));
            }
            if una && !primero.carpeta {
                v.push(item(cmd::ABRIR_CON, "Abrir con…", '\u{E7AC}'));
            }
            if una && !carpeta && !primero.carpeta {
                v.push(item(cmd::UBICACION, "Abrir ubicación del archivo", '\u{E838}'));
            } else if matches!(self.p().lugar, Lugar::Busqueda(..)) && una {
                v.push(item(cmd::UBICACION, "Abrir ubicación del archivo", '\u{E838}'));
            }
            if self.seleccion_de_imagenes() {
                v.extend([
                    item(cmd::FONDO, "Establecer como fondo de escritorio", '\u{E91B}'),
                    item(cmd::GIRAR_DER, "Girar a la derecha", '\u{E7AD}'),
                    item(cmd::GIRAR_IZQ, "Girar a la izquierda", '\u{E7A7}'),
                ]);
            }
            if una && primero.carpeta {
                v.push(if self.ajustes.anclado(&primero.ruta) { item(cmd::DESANCLAR, "Desanclar de Acceso rápido", '\u{E840}') } else { item(cmd::ANCLAR, "Anclar a Acceso rápido", '\u{E718}') });
            }
            if una && !primero.carpeta {
                v.push(if self.ajustes.favoritos.contains(&primero.ruta) { item(cmd::SIN_FAVORITO, "Quitar de Favoritos", '\u{E735}') } else { item(cmd::FAVORITO, "Agregar a Favoritos", '\u{E734}') });
            }
            if carpeta {
                if una && lugar::es_comprimido(&primero.ruta) {
                    v.push(item(cmd::EXTRAER, "Extraer todo…", '\u{E8B7}'));
                }
                v.push(item(cmd::COMPRIMIR, "Comprimir en archivo ZIP", '\u{E8B7}'));
            }
            v.extend([
                item(cmd::RUTA, "Copiar como ruta de acceso", '\u{E62F}').atajo("Ctrl+Mayúsculas+C"),
                item(cmd::PROPIEDADES, "Propiedades", '\u{E90F}').atajo("Alt+Intro"),
            ]);
            if una && !primero.carpeta && ordenes_editables(&primero.ruta) {
                v.extend([Elemento::Separador, item(cmd::EDITAR, "Editar", '\u{E70F}')]);
            }
        }
        v.extend([Elemento::Separador, item(cmd::MAS_OPCIONES, "Mostrar más opciones", '\u{E8A7}').atajo("Mayús+F10")]);
        self.abrir_menu(Menu::contextual(x, y, v), Objetivo::Elementos(rutas));
    }

    /// Clic derecho en el fondo de la carpeta.
    pub fn menu_de_fondo(&mut self, x: f32, y: f32) {
        let forma = self.p().forma;
        let carpeta = self.carpeta_actual().is_some();
        let mut v = Vec::new();
        if self.es_papelera() {
            let hay = !self.p().entradas.is_empty();
            v.extend([item(cmd::VACIAR, "Vaciar la papelera de reciclaje", '\u{E74D}').si(hay), item(cmd::RESTAURAR, "Restaurar todos los elementos", '\u{E7A7}').si(hay), Elemento::Separador]);
        }
        let vistas = self.vistas();
        v.extend([
            Elemento::submenu("Ver", vistas).con_icono('\u{E8A9}'),
            Elemento::submenu("Ordenar por", menu_de_orden(forma)).con_icono('\u{E8CB}'),
            Elemento::submenu("Agrupar por", menu_de_grupos(forma)).con_icono('\u{E700}'),
            item(cmd::ACTUALIZAR, "Actualizar", '\u{E72C}').atajo("F5"),
            Elemento::Separador,
        ]);
        if carpeta && shell::hay_archivos_en_portapapeles() {
            v.push(item(cmd::PEGAR, "Pegar", '\u{E77F}').atajo("Ctrl+V"));
        }
        if !self.deshacer.is_empty() {
            v.push(item(cmd::DESHACER, "Deshacer", '\u{E7A7}').atajo("Ctrl+Z"));
        }
        if carpeta {
            v.extend([
                Elemento::submenu("Nuevo", menu_de_nuevos()).con_icono('\u{E710}'),
                item(cmd::PROPIEDADES, "Propiedades", '\u{E90F}').atajo("Alt+Intro"),
                Elemento::Separador,
                item(cmd::TERMINAL, "Abrir en Terminal", '\u{E756}'),
            ]);
        }
        v.extend([Elemento::Separador, item(cmd::MAS_OPCIONES, "Mostrar más opciones", '\u{E8A7}').atajo("Mayús+F10")]);
        self.abrir_menu(Menu::contextual(x, y, v), Objetivo::Fondo);
    }

    pub fn menu_de_arbol(&mut self, x: f32, y: f32, i: usize) {
        let Some(f) = self.arbol.filas.get(i).cloned() else { return };
        let mut v = vec![
            item(cmd::ABRIR, "Abrir", '\u{E838}').destacado(),
            item(cmd::ABRIR_PESTANA, "Abrir en pestaña nueva", '\u{E8A7}'),
            item(cmd::ABRIR_VENTANA, "Abrir en ventana nueva", '\u{E78B}'),
        ];
        let objetivo = match &f.lugar {
            Lugar::Carpeta(p) => {
                v.push(if self.ajustes.anclado(p) { item(cmd::DESANCLAR, "Desanclar de Acceso rápido", '\u{E840}') } else { item(cmd::ANCLAR, "Anclar a Acceso rápido", '\u{E718}') });
                v.extend([
                    Elemento::Separador,
                    item(cmd::COPIAR, "Copiar", '\u{E8C8}'),
                    item(cmd::PEGAR, "Pegar", '\u{E77F}').si(shell::hay_archivos_en_portapapeles()),
                    item(cmd::RUTA, "Copiar como ruta de acceso", '\u{E62F}'),
                    item(cmd::PROPIEDADES, "Propiedades", '\u{E90F}'),
                    Elemento::Separador,
                    item(cmd::MAS_OPCIONES, "Mostrar más opciones", '\u{E8A7}'),
                ]);
                Objetivo::Ruta(p.clone())
            }
            Lugar::Shell(n) if n.eq_ignore_ascii_case(lugar::PAPELERA) => {
                v.extend([Elemento::Separador, item(cmd::VACIAR, "Vaciar la papelera de reciclaje", '\u{E74D}')]);
                Objetivo::Lugar(f.lugar.clone())
            }
            _ => Objetivo::Lugar(f.lugar.clone()),
        };
        self.abrir_menu(Menu::contextual(x, y, v), objetivo);
    }

    pub fn menu_de_pestana(&mut self, x: f32, y: f32, i: usize) {
        let otras = self.pestanas.len() > 1;
        let v = vec![
            item(cmd::CERRAR_PESTANA, "Cerrar pestaña", '\u{E8BB}').atajo("Ctrl+W"),
            item(cmd::CERRAR_OTRAS, "Cerrar otras pestañas", '\u{E8BB}').si(otras),
            item(cmd::DUPLICAR, "Duplicar pestaña", '\u{E8C8}'),
        ];
        self.abrir_menu(Menu::contextual(x, y, v), Objetivo::Pestana(i));
    }

    /// El icono del principio de la barra de direcciones.
    pub fn menu_de_sitios(&mut self, x: f32) {
        let mut lugares = vec![Lugar::Inicio, Lugar::Galeria, Lugar::EsteEquipo];
        lugares.extend(self.conocidas.iter().cloned().map(Lugar::Carpeta));
        lugares.push(Lugar::Shell(lugar::PAPELERA.into()));
        // Y los tramos de la ruta, por si alguno no cabe en la barra.
        lugares.extend(self.migas().into_iter().map(|m| m.1).filter(|l| matches!(l, Lugar::Carpeta(c) if !self.conocidas.contains(c))));
        self.menu_de_lugares(x, lugares);
    }

    /// La flecha de un tramo: las carpetas que hay dentro.
    pub fn menu_de_chevron(&mut self, i: usize) {
        let Some(r) = self.zonas.rect(crate::Z::Chevron(i)) else { return };
        let lugares: Vec<Lugar> = match self.migas().get(i).map(|m| m.1.clone()) {
            Some(Lugar::EsteEquipo) => self.unidades.iter().filter(|u| u.espacio.is_some()).map(|u| Lugar::Carpeta(u.ruta.clone())).collect(),
            Some(Lugar::Carpeta(p)) => {
                let mut v = lugar::listar_carpeta(&p).unwrap_or_default();
                v.retain(|e| e.carpeta && (self.ajustes.ocultos || !e.oculto));
                v.sort_by(|a, b| lugar::natural(&a.nombre, &b.nombre));
                v.into_iter().take(30).map(|e| Lugar::Carpeta(e.ruta)).collect()
            }
            _ => Vec::new(),
        };
        self.menu_de_lugares(r.x, lugares);
    }

    fn menu_de_lugares(&mut self, x: f32, lugares: Vec<Lugar>) {
        if lugares.is_empty() {
            return;
        }
        let v = lugares.iter().enumerate().map(|(i, l)| {
            let glifo = match l {
                Lugar::Inicio => '\u{E80F}',
                Lugar::Galeria => '\u{E91B}',
                Lugar::EsteEquipo => '\u{E7F4}',
                Lugar::Shell(_) => '\u{E74D}',
                Lugar::Carpeta(p) if p.parent().is_none() => '\u{EDA2}',
                _ => '\u{E8B7}',
            };
            item(cmd::LUGAR + i as u32, &lugar::nombre(l), glifo)
        });
        let v: Vec<Elemento> = v.collect();
        self.abrir_menu(Menu::nuevo(x, 74.0, v), Objetivo::Lugares(lugares));
    }
}

fn ordenes_editables(p: &Path) -> bool {
    lugar::es_imagen(p) || crate::ordenes::es_texto(p)
}
