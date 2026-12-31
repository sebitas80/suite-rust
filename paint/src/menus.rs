//! Los menús de Paint y lo que hace cada opción.
use crate::archivo::Siguiente;
use crate::formas::Forma;
use crate::pinceles::Pincel;
use crate::texto::{FAMILIAS, TAMANOS};
use crate::{Herramienta, Paint, Z, ZOOMS};
use kit::menu::{Elemento, Menu};
use kit::Respuesta;

impl Paint {
    pub fn abrir_menu(&mut self, z: Z) {
        let elementos = match z {
            Z::MenuArchivo => vec![
                Elemento::item(1, "Nuevo").con_icono('\u{E7C3}').atajo("Ctrl+N"),
                Elemento::item(2, "Abrir").con_icono('\u{E8E5}').atajo("Ctrl+O"),
                Elemento::item(3, "Guardar").con_icono('\u{E74E}').atajo("Ctrl+S"),
                Elemento::item(4, "Guardar como").con_icono('\u{E792}').atajo("F12"),
                Elemento::Separador,
                Elemento::item(5, "Fondo de escritorio: rellenar").con_icono('\u{E771}'),
                Elemento::item(6, "Fondo de escritorio: mosaico"),
                Elemento::item(7, "Fondo de escritorio: centrar"),
                Elemento::item(8, "Propiedades de la imagen").con_icono('\u{E946}').atajo("Ctrl+E"),
                Elemento::Separador,
                Elemento::item(9, "Salir"),
            ],
            Z::MenuEditar => vec![
                Elemento::item(20, "Deshacer").con_icono('\u{E7A7}').atajo("Ctrl+Z").si(self.doc.puede_deshacer() || self.forma_viva.is_some()),
                Elemento::item(21, "Rehacer").con_icono('\u{E7A6}').atajo("Ctrl+Y").si(self.doc.puede_rehacer()),
                Elemento::Separador,
                Elemento::item(22, "Cortar").con_icono('\u{E8C6}').atajo("Ctrl+X").si(self.seleccion.is_some()),
                Elemento::item(23, "Copiar").con_icono('\u{E8C8}').atajo("Ctrl+C"),
                Elemento::item(24, "Pegar").con_icono('\u{E77F}').atajo("Ctrl+V"),
                Elemento::item(25, "Pegar desde un archivo"),
                Elemento::Separador,
                Elemento::item(26, "Seleccionar todo").atajo("Ctrl+A"),
                Elemento::item(27, "Invertir selección").atajo("Ctrl+Mayús+I").si(self.seleccion.is_some()),
                Elemento::item(28, "Eliminar").con_icono('\u{E74D}').atajo("Supr").si(self.seleccion.is_some()),
            ],
            Z::MenuVer => vec![
                Elemento::item(40, "Acercar").con_icono('\u{E8A3}').atajo("Ctrl+Re Pág"),
                Elemento::item(41, "Alejar").con_icono('\u{E71F}').atajo("Ctrl+Av Pág"),
                Elemento::item(42, "100 %").atajo("Ctrl+0"),
                Elemento::item(43, "Ajustar a la ventana"),
                Elemento::Separador,
                Elemento::item(44, "Reglas").atajo("Ctrl+R").marca(self.reglas),
                Elemento::item(45, "Líneas de cuadrícula").atajo("Ctrl+G").marca(self.cuadricula),
                Elemento::item(46, "Barra de estado").marca(self.barra_estado),
                Elemento::item(47, "Pantalla completa").atajo("F11"),
            ],
            Z::MenuSeleccion => vec![
                Elemento::item(60, "Rectangular").opcion(self.herramienta == Herramienta::Rectangular),
                Elemento::item(61, "Forma libre").opcion(self.herramienta == Herramienta::Libre),
                Elemento::Separador,
                Elemento::item(26, "Seleccionar todo"),
                Elemento::item(27, "Invertir selección").si(self.seleccion.is_some()),
                Elemento::item(28, "Eliminar").si(self.seleccion.is_some()),
                Elemento::item(62, "Selección transparente").marca(self.transparente),
            ],
            Z::MenuGirar => vec![
                Elemento::item(80, "Girar 90° a la derecha"),
                Elemento::item(81, "Girar 90° a la izquierda"),
                Elemento::item(82, "Girar 180°"),
                Elemento::Separador,
                Elemento::item(83, "Voltear en horizontal"),
                Elemento::item(84, "Voltear en vertical"),
            ],
            Z::MenuPinceles => Pincel::TODOS.iter().enumerate().map(|(i, p)| Elemento::item(90 + i as u32, p.nombre()).opcion(self.pincel == *p)).collect(),
            // En ventanas angostas las formas van en una lista, de a dos tandas.
            Z::MenuFiguras => Forma::TODAS.iter().enumerate().take(12).map(|(i, f)| Elemento::item(200 + i as u32, f.nombre()).opcion(self.figura == *f)).chain([Elemento::Separador, Elemento::item(198, "Más formas…")]).collect(),
            Z::MenuContorno => vec![Elemento::item(100, "Sin contorno").opcion(!self.contorno), Elemento::item(101, "Color sólido").opcion(self.contorno)],
            Z::MenuRelleno => vec![Elemento::item(102, "Sin relleno").opcion(!self.relleno), Elemento::item(103, "Color sólido").opcion(self.relleno)],
            Z::MenuZoom => ZOOMS.iter().rev().enumerate().map(|(i, &z)| Elemento::item(110 + i as u32, format!("{} %", z * 100.0)).opcion(self.zoom == z)).collect(),
            Z::MenuFamilia => FAMILIAS.iter().enumerate().map(|(i, f)| Elemento::item(130 + i as u32, *f).opcion(self.fuente.familia == *f)).collect(),
            Z::MenuTamano => TAMANOS.iter().enumerate().map(|(i, &t)| Elemento::item(150 + i as u32, t.to_string()).opcion(self.fuente.tamano == t)).collect(),
            _ => return,
        };
        let r = self.zonas.rect(z).unwrap_or_default();
        let ancho = match z {
            Z::MenuTamano | Z::MenuZoom => 110.0,
            Z::MenuContorno | Z::MenuRelleno => 170.0,
            _ => 270.0,
        };
        let alto = if matches!(z, Z::MenuTamano | Z::MenuZoom) { 28.0 } else { 32.0 };
        // Los de la barra de estado se abren hacia arriba.
        let filas = elementos.len() as f32;
        let y = if z == Z::MenuZoom { r.y - filas * alto - 12.0 } else { r.abajo() + 2.0 };
        self.menu = Some(Menu::de_barra(r.x, y, elementos).con_ancho(ancho).con_alto(alto));
    }

}
