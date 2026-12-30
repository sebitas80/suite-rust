//! Pestañas, barra de navegación, barra de comandos y barra de estado.
use crate::lugar::{self, Lugar};
use crate::menus::{Objetivo, cmd};
use crate::{ALTO_ESTADO, Edicion, Explorador, Respuesta, Z, vista};
use kit::ventana::Ventana;
use kit::{Color, Estilo, Lienzo, Rect, tema};

pub const FONDO_BARRAS: Color = Color::rgb(0xF9F9F9);
pub const LINEA: Color = Color::rgb(0xE5E5E5);
const TINTA: Color = tema::TINTA;
const APAGADO: Color = Color::rgb(0xB8B8B8);
const E12: Estilo = Estilo::new(12.0);
const E14: Estilo = Estilo::new(14.0);

/// Glifo del lugar en la barra de direcciones y en las pestañas sin icono propio.
fn glifo_de(l: &Lugar) -> char {
    match l {
        Lugar::Inicio => '\u{E80F}',
        Lugar::Galeria => '\u{E91B}',
        Lugar::Busqueda(..) => '\u{E721}',
        Lugar::Shell(n) if n.eq_ignore_ascii_case(lugar::PAPELERA) => '\u{E74D}',
        _ => '\u{E7F4}',
    }
}

impl Explorador {
    /// Icono pequeño de un lugar (el de Windows, como en el original).
    pub fn icono_de_lugar(&mut self, l: &Lienzo, lugar: &Lugar, r: Rect) {
        match lugar {
            Lugar::Inicio => self.iconos.ruta(l, lugar::ICONO_INICIO, r),
            Lugar::Galeria => self.iconos.ruta(l, lugar::ICONO_GALERIA, r),
            Lugar::EsteEquipo => self.iconos.ruta(l, lugar::EQUIPO, r),
            Lugar::Carpeta(p) => self.iconos.ruta(l, &p.to_string_lossy(), r),
            Lugar::Shell(n) => self.iconos.ruta(l, n, r),
            Lugar::Busqueda(..) => l.icono('\u{E721}', r, r.w - 2.0, TINTA),
        }
    }

    pub fn pintar_pestanas(&mut self, l: &Lienzo, v: &Ventana) {
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, v.ancho, 32.0), Color::rgb(0xE8E8E8));
        }
        let n = self.pestanas.len();
        // Deja sitio al botón "+" y a los de la ventana.
        let ancho = ((v.ancho - 4.0 - 40.0 - 150.0) / n as f32).min(248.0).max(40.0);
        let mut x = 4.0;
        for i in 0..n {
            let r = Rect::new(x, 0.0, ancho, 32.0);
            let activa = i == self.actual;
            let lugar = self.pestanas[i].lugar.clone();
            let nombre = self.pestanas[i].nombre.clone();
            self.zonas.poner(r, Z::Pestana(i));
            if activa {
                l.recortar(Rect::new(x, 0.0, ancho, 32.0));
                l.redondo(Rect::new(x, 1.0, ancho, 40.0), 8.0, FONDO_BARRAS);
                l.fin_recorte();
            } else if self.zonas.encima(Z::Pestana(i)) || self.zonas.encima(Z::Cerrar(i)) {
                l.redondo(Rect::new(x + 2.0, 3.0, ancho - 4.0, 26.0), 4.0, tema::RESALTE);
            }
            if !activa && i + 1 != self.actual {
                l.rellenar(Rect::new(x + ancho - 1.0, 8.0, 1.0, 16.0), Color::rgb(0xC8C8C8));
            }
            self.icono_de_lugar(l, &lugar, Rect::new(x + 12.0, 8.0, 16.0, 16.0));
            let con_cerrar = ancho > 76.0 || activa;
            l.texto(&nombre, Rect::new(x + 38.0, 1.0, (ancho - 38.0 - if con_cerrar { 40.0 } else { 6.0 }).max(0.0), 30.0), E12, TINTA);
            if con_cerrar {
                let c = Rect::new(x + ancho - 36.0, 4.0, 32.0, 24.0);
                self.zonas.boton(l, c, Z::Cerrar(i), true, tema::CLARO);
                l.icono('\u{E8BB}', c, 8.0, TINTA);
            }
            x += ancho;
        }
        let mas = Rect::new(x + 3.0, 5.0, 32.0, 24.0);
        self.zonas.boton(l, mas, Z::Nueva, true, tema::CLARO);
        l.icono('\u{E710}', mas, 12.0, TINTA);
    }

    pub fn pintar_navegacion(&mut self, l: &Lienzo, v: &Ventana) {
        l.rellenar(Rect::new(0.0, 32.0, v.ancho, crate::ARRIBA - 32.0), FONDO_BARRAS);
        l.rellenar(Rect::new(0.0, 80.0, v.ancho, 1.0), LINEA);
        l.rellenar(Rect::new(0.0, crate::ARRIBA - 1.0, v.ancho, 1.0), LINEA);
        let p = self.p();
        let lugar = p.lugar.clone();
        let botones = [
            (Z::Atras, '\u{E72B}', 11.0, !p.atras.is_empty()),
            (Z::Adelante, '\u{E72A}', 59.0, !p.adelante.is_empty()),
            (Z::Subir, '\u{E74A}', 107.0, lugar::padre(&lugar).is_some()),
            (Z::Actualizar, '\u{E72C}', 155.0, true),
        ];
        for (z, glifo, x, activo) in botones {
            let r = Rect::new(x, 40.0, 32.0, 32.0);
            self.zonas.boton(l, r, z, activo, tema::CLARO);
            l.icono(glifo, r, 14.0, if activo { TINTA } else { APAGADO });
        }

        let ancho_busqueda = (v.ancho * 0.26).clamp(180.0, 499.0).round();
        let xb = v.ancho - 11.0 - ancho_busqueda;
        let barra = Rect::new(201.0, 40.0, xb - 8.0 - 201.0, 32.0);
        let editando = self.edicion == Some(Edicion::Direccion);
        l.redondo(barra, 4.0, tema::TARJETA);
        self.zonas.poner(barra, Z::Direccion);
        if editando {
            l.contorno(barra, 4.0, LINEA);
            l.rellenar(Rect::new(barra.x + 1.0, barra.abajo() - 2.0, barra.w - 2.0, 2.0), tema::acento());
            self.icono_de_lugar(l, &lugar, Rect::new(214.0, 48.0, 16.0, 16.0));
            let r = Rect::new(245.0, 40.0, barra.derecha() - 253.0, 32.0);
            self.direccion.pintar(l, r, "", tema::acento());
        } else {
            self.pintar_migas(l, barra);
        }

        let caja = Rect::new(xb, 40.0, ancho_busqueda, 32.0);
        let buscando = self.edicion == Some(Edicion::Buscar);
        l.redondo(caja, 4.0, tema::TARJETA);
        self.zonas.poner(caja, Z::Buscar);
        let nombre = self.p().nombre.clone();
        let ayuda = if matches!(lugar, Lugar::Busqueda(..)) { "Buscar".to_owned() } else { format!("Buscar en {nombre}") };
        let texto = Rect::new(caja.x + 11.0, caja.y, caja.w - 48.0, caja.h);
        if buscando {
            l.contorno(caja, 4.0, LINEA);
            l.rellenar(Rect::new(caja.x + 1.0, caja.abajo() - 2.0, caja.w - 2.0, 2.0), tema::acento());
        }
        if buscando || !self.busqueda.texto.is_empty() {
            self.busqueda.pintar(l, texto, &ayuda, tema::acento());
        } else {
            l.texto(&ayuda, texto, E14, tema::TINTA_SUAVE);
        }
        let lupa = Rect::new(caja.derecha() - 32.0, 44.0, 26.0, 24.0);
        if matches!(lugar, Lugar::Busqueda(..)) || !self.busqueda.texto.is_empty() {
            self.zonas.boton(l, lupa, Z::Limpiar, true, tema::CLARO);
            l.icono('\u{E8BB}', lupa, 9.0, TINTA);
        } else {
            l.icono('\u{E721}', lupa, 12.0, tema::TINTA_SUAVE);
        }
    }

    pub fn migas(&self) -> Vec<(String, Lugar)> {
        lugar::migas(&self.p().lugar, &self.conocidas)
    }

    fn pintar_migas(&mut self, l: &Lienzo, barra: Rect) {
        let lugar = self.p().lugar.clone();
        let sitio = Rect::new(214.0, 44.0, 50.0, 24.0);
        self.zonas.boton(l, sitio, Z::Sitio, true, tema::CLARO);
        l.icono(glifo_de(&lugar), Rect::new(214.0, 44.0, 18.0, 24.0), 16.0, TINTA);
        l.icono('\u{E76C}', Rect::new(240.0, 44.0, 24.0, 24.0), 8.0, tema::TINTA_SUAVE);
        let migas = self.migas();
        let anchos: Vec<f32> = migas.iter().map(|m| l.ancho_texto(&m.0, E14).min(220.0).ceil() + 18.0).collect();
        // Si no caben, se van ocultando las de la izquierda.
        let disponible = barra.derecha() - 265.0 - 60.0;
        let mut primera = 0;
        while primera + 1 < migas.len() && anchos[primera..].iter().map(|a| a + 24.0).sum::<f32>() > disponible {
            primera += 1;
        }
        let mut x = 265.0;
        if primera > 0 {
            l.texto("…", Rect::new(x, 44.0, 24.0, 24.0), E14.centro(), tema::TINTA_SUAVE);
            x += 24.0;
        }
        for i in primera..migas.len() {
            let w = anchos[i].min((barra.derecha() - 40.0 - x).max(30.0));
            let r = Rect::new(x, 44.0, w, 24.0);
            self.zonas.boton(l, r, Z::Miga(i), true, tema::CLARO);
            l.texto(&migas[i].0, Rect::new(x + 9.0, 44.0, w - 17.0, 24.0), E14, TINTA);
            x += w;
            let c = Rect::new(x, 44.0, 24.0, 24.0);
            // La última no tiene flecha si no hay carpetas a donde ir.
            if !matches!(migas[i].1, Lugar::Inicio | Lugar::Galeria | Lugar::Busqueda(..)) {
                self.zonas.boton(l, c, Z::Chevron(i), true, tema::CLARO);
                l.icono('\u{E76C}', c, 8.0, tema::TINTA_SUAVE);
            }
            x += 24.0;
        }
    }

    /// Un botón de la barra de comandos; devuelve su borde derecho.
    #[allow(clippy::too_many_arguments)]
    fn comando(&mut self, l: &Lienzo, x: f32, id: u32, glifo: char, texto: &str, menu: bool, activo: bool) -> f32 {
        let tw = if texto.is_empty() { 0.0 } else { l.ancho_texto(texto, E12).ceil() };
        let w = match (texto.is_empty(), menu) {
            (true, _) => 40.0,
            (false, true) => 36.0 + tw + 25.0,
            (false, false) => 36.0 + tw + 12.0,
        };
        let r = Rect::new(x, 88.0, w, 34.0);
        let c = if activo { TINTA } else { APAGADO };
        self.zonas.boton(l, r, Z::Cmd(id), activo, tema::CLARO);
        let centro = if texto.is_empty() { x + w / 2.0 } else { x + 20.0 };
        if id == cmd::MENU_NUEVO {
            l.circulo(centro, 105.0, 7.5, c, Some(1.2));
            l.icono('\u{E710}', Rect::new(centro - 8.0, 97.0, 16.0, 16.0), 9.0, c);
        } else {
            l.icono(glifo, Rect::new(centro - 9.0, 96.0, 18.0, 18.0), 16.0, c);
        }
        if !texto.is_empty() {
            l.texto(texto, Rect::new(x + 36.0, 88.0, tw + 2.0, 34.0), E12, c);
            if menu {
                l.icono('\u{E70D}', Rect::new(x + 36.0 + tw + 4.0, 97.0, 10.0, 16.0), 8.0, tema::TINTA_SUAVE);
            }
        }
        x + w
    }

    fn separador(l: &Lienzo, x: f32) {
        l.rellenar(Rect::new(x, 93.0, 1.0, 24.0), LINEA);
    }

    pub fn pintar_comandos(&mut self, l: &Lienzo, v: &Ventana) {
        let papelera = self.es_papelera();
        let carpeta = self.carpeta_actual().is_some();
        let lista = self.es_lista();
        let marcadas = !self.p().sel.marcados.is_empty();
        let sistema = matches!(self.p().lugar, Lugar::EsteEquipo | Lugar::Inicio | Lugar::Galeria);
        let cambiable = marcadas && !sistema;
        let mut x = self.comando(l, 6.0, cmd::MENU_NUEVO, '\u{E710}', "Nuevo", true, carpeta && !matches!(self.p().lugar, Lugar::Busqueda(..)));
        Self::separador(l, x + 4.0);
        x += 11.0;
        let pegar = carpeta && kit::shell::hay_archivos_en_portapapeles();
        let uno = self.p().sel.marcados.len() == 1;
        for (id, glifo, activo) in [
            (cmd::CORTAR, '\u{E8C6}', cambiable && !papelera),
            (cmd::COPIAR, '\u{E8C8}', marcadas && !matches!(self.p().lugar, Lugar::EsteEquipo)),
            (cmd::PEGAR, '\u{E77F}', pegar),
            (cmd::RENOMBRAR, '\u{E8AC}', cambiable && uno && !papelera),
            (cmd::COMPARTIR, '\u{E72D}', marcadas && self.compartible()),
            (cmd::ELIMINAR, '\u{E74D}', cambiable),
        ] {
            x = self.comando(l, x, id, glifo, "", false, activo) + 8.0;
        }
        Self::separador(l, x - 2.0);
        x += 3.0;
        x = self.comando(l, x, cmd::MENU_ORDENAR, '\u{E8CB}', "Ordenar", true, lista || matches!(self.p().lugar, Lugar::Galeria)) + 4.0;
        x = self.comando(l, x, cmd::MENU_VER, '\u{E700}', "Ver", true, true);
        if papelera {
            Self::separador(l, x + 5.0);
            let hay = !self.p().entradas.is_empty();
            x = self.comando(l, x + 11.0, cmd::VACIAR, '\u{E74D}', "Vaciar la papelera de reciclaje", false, hay);
            let texto = if marcadas { "Restaurar los elementos seleccionados" } else { "Restaurar todos los elementos" };
            x = self.comando(l, x + 4.0, cmd::RESTAURAR, '\u{E7A7}', texto, false, hay);
        } else if self.seleccion_de_imagenes() && v.ancho > 1150.0 {
            Self::separador(l, x + 5.0);
            x = self.comando(l, x + 11.0, cmd::FONDO, '\u{E91B}', "Establecer como fondo", false, true);
            x = self.comando(l, x + 8.0, cmd::GIRAR_IZQ, '\u{E7A7}', "Girar a la izquierda", false, true);
            x = self.comando(l, x + 8.0, cmd::GIRAR_DER, '\u{E7AD}', "Girar a la derecha", false, true);
        }
        self.comando(l, x + 4.0, cmd::MENU_MAS, '\u{E712}', "", false, true);
        let w = 36.0 + l.ancho_texto("Detalles", E12).ceil() + 12.0;
        let r = Rect::new(v.ancho - 10.0 - w, 88.0, w, 34.0);
        if self.ajustes.detalles {
            l.redondo(r, 4.0, tema::RESALTE);
            l.contorno(r, 4.0, LINEA);
        }
        self.comando(l, r.x, cmd::DETALLES, '\u{E90D}', "Detalles", false, true);
    }

    pub fn seleccion_de_imagenes(&self) -> bool {
        self.es_lista() && vista::todo_imagenes(&self.p().entradas, &self.p().sel)
    }

    /// Compartir solo acepta archivos.
    pub fn compartible(&self) -> bool {
        let v = self.visibles();
        !self.p().sel.marcados.is_empty() && self.p().sel.marcados.iter().all(|&i| v.get(i).is_some_and(|e| !e.carpeta)) && !self.es_papelera()
    }

    pub fn boton_de_comando(&mut self, id: u32, v: &Ventana) -> Respuesta {
        let r = self.zonas.rect(Z::Cmd(id)).unwrap_or_default();
        match id {
            cmd::MENU_NUEVO => self.menu_nuevo(r.x, r.abajo() + 2.0),
            cmd::MENU_ORDENAR => self.menu_ordenar(r.x, r.abajo() + 2.0),
            cmd::MENU_VER => self.menu_ver(r.x, r.abajo() + 2.0),
            cmd::MENU_MAS => self.menu_mas(r.x, r.abajo() + 2.0),
            _ => {
                let rutas = self.marcadas();
                let objetivo = if id == cmd::PEGAR || rutas.is_empty() { Objetivo::Fondo } else { Objetivo::Elementos(rutas) };
                return self.orden(id, objetivo, v);
            }
        }
        Respuesta::pintar()
    }

    pub fn pintar_estado(&mut self, l: &Lienzo, v: &Ventana) {
        let y = v.alto - ALTO_ESTADO;
        l.rellenar(Rect::new(0.0, y, v.ancho, ALTO_ESTADO), tema::TARJETA);
        let gris = Color::rgb(0x444444);
        let total = self.visibles().len();
        let mut x = 14.0;
        let escribir = |l: &Lienzo, t: &str, x: &mut f32| {
            let w = l.ancho_texto(t, E12).ceil();
            l.texto(t, Rect::new(*x, y, w + 2.0, ALTO_ESTADO - 2.0), E12, gris);
            *x += w + 10.0;
            l.rellenar(Rect::new(*x, y + 5.0, 1.0, 13.0), LINEA);
            *x += 10.0;
        };
        let plural = |n: usize, uno: &str, varios: &str| if n == 1 { format!("{n} {uno}") } else { format!("{} {varios}", vista::miles(n as u64)) };
        escribir(l, &plural(total, "elemento", "elementos"), &mut x);
        let marcadas = self.p().sel.marcados.len();
        if marcadas > 0 {
            let entradas = self.visibles();
            let mut texto = plural(marcadas, "elemento seleccionado", "elementos seleccionados");
            let archivos: Vec<_> = self.p().sel.marcados.iter().filter_map(|&i| entradas.get(i)).collect();
            if archivos.iter().all(|e| !e.carpeta && e.tamano.is_some()) {
                texto = format!("{texto}  {}", lugar::tamano_texto(archivos.iter().filter_map(|e| e.tamano).sum()));
            }
            escribir(l, &texto, &mut x);
        }
        if self.busquedas.activa() {
            escribir(l, "Buscando…", &mut x);
        }
        if self.es_lista() {
            let ver = self.p().forma.ver;
            for (z, glifo, dx, marcada) in [(Z::VistaDetalles, '\u{E8FD}', 52.0, ver == vista::Ver::Detalles), (Z::VistaIconos, '\u{E91B}', 28.0, ver == vista::Ver::Grandes)] {
                let r = Rect::new(v.ancho - dx, y + 1.0, 22.0, 22.0);
                if marcada {
                    l.rellenar(r, Color::rgb(0xCCE8FF));
                    l.contorno(r, 0.0, Color::rgb(0x0067C0));
                }
                self.zonas.boton(l, r, z, true, tema::CLARO);
                l.icono(glifo, r, 13.0, TINTA);
            }
        }
    }
}
