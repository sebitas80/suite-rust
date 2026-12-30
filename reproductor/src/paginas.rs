//! El panel de navegación y las páginas.
use crate::biblioteca::Pista;
use crate::{APAGADA, BORDE, FONDO, FONDO_NAV, NAV, PIE, Pagina, Reproductor, SUAVE, TINTA, Z, carpetas};
use kit::medios::duracion_en_texto;
use kit::{Color, Estilo, Lienzo, Rect, Ventana, tema};
use std::path::Path;

/// Margen izquierdo del contenido y paso de la cuadrícula.
const X: f32 = NAV + 54.0;
const LADO: f32 = 160.0;
const PASO_X: f32 = 170.0;
const PASO_Y: f32 = 228.0;
const FILA: f32 = 44.0;
const RESALTE: Color = Color::alfa(0, 0.037);

fn fin_contenido(v: &Ventana) -> f32 {
    v.alto - PIE
}

impl Reproductor {
    fn columnas(ancho: f32) -> usize {
        ((ancho - X - 40.0 + PASO_X - LADO) / PASO_X).floor().max(1.0) as usize
    }

    /// Desplaza para que se vea el elemento `i` (al moverse con el teclado).
    pub fn mostrar(&mut self, i: usize) {
        if self.es_lista() {
            self.desp.mostrar(i as f32 * FILA, FILA);
        } else {
            let columnas = self.columnas_vistas.max(1);
            self.desp.mostrar((i / columnas) as f32 * PASO_Y, PASO_Y);
        }
    }

    fn es_lista(&self) -> bool {
        match self.pagina {
            Pagina::Musica => self.pestana == 0,
            Pagina::Cola | Pagina::Lista(_) | Pagina::Buscar | Pagina::Album(_) | Pagina::Artista(_) => true,
            _ => false,
        }
    }

    pub fn caratula(&mut self, l: &Lienzo, ruta: &Path, r: Rect, video: bool, radio: f32) {
        match self.caratulas.get(ruta) {
            Some(c) => {
                if let Some(img) = c.as_ref().and_then(|c| c.imagen(l)) {
                    l.imagen_redonda(&img, r, radio);
                    l.contorno(r, radio, Color::alfa(0, 0.08));
                    return;
                }
            }
            None if ruta.is_absolute() => self.cargador.pedir(ruta.to_owned()),
            None => {}
        }
        l.redondo(r, radio, Color::rgb(0xEEEEEE));
        l.contorno(r, radio, Color::rgb(0xD1D1D1));
        l.icono(if video { '\u{E714}' } else { '\u{E8D6}' }, r, (r.w * 0.3).round(), Color::rgb(0x5A5A5A));
    }

    pub fn pintar_nav(&mut self, l: &Lienzo, v: &Ventana) {
        let alto = fin_contenido(v);
        // El panel y la franja de título quedan sin pintar: se ve Mica, y los botones de la ventana.
        if !v.mica {
            l.rellenar(Rect::new(0.0, 0.0, NAV, v.alto), FONDO_NAV);
        }
        let atras = Rect::new(4.0, 4.0, 40.0, 40.0);
        let hay = !self.atras.is_empty();
        self.zonas.boton(l, atras, Z::Atras, hay, tema::CLARO);
        l.icono('\u{E72B}', atras, 14.0, if hay { TINTA } else { APAGADA });
        logotipo(l, 68.0, 24.0, 9.0);
        l.texto("Reproductor multimedia", Rect::new(88.0, 14.0, 220.0, 20.0), Estilo::new(12.0), TINTA);

        let caja = Rect::new(16.0, 48.0, 288.0, 32.0);
        l.redondo(caja, 4.0, Color::rgb(0xFBFBFB));
        l.contorno(caja, 4.0, BORDE);
        let acento = self.acento();
        let (linea, grosor) = if self.buscar.enfocado { (acento, 2.0) } else { (Color::rgb(0x8A8A8A), 1.0) };
        l.rellenar(Rect::new(caja.x + 1.0, caja.abajo() - grosor, caja.w - 2.0, grosor), linea);
        self.zonas.poner(caja, Z::Buscar);
        self.buscar.pintar(l, Rect::new(28.0, 48.0, 236.0, 32.0), "Buscar", acento);
        l.icono('\u{E721}', Rect::new(269.0, 48.0, 32.0, 32.0), 12.0, SUAVE);

        let elegido = match &self.pagina {
            Pagina::Inicio => 0,
            Pagina::Musica | Pagina::Album(_) | Pagina::Artista(_) => 1,
            Pagina::Videos => 2,
            Pagina::Cola => 3,
            Pagina::Listas | Pagina::Lista(_) => 4,
            Pagina::Configuracion => 5,
            Pagina::Buscar => 9,
        };
        let items = [
            ('\u{E80F}', "Página principal", 112.0),
            ('\u{E8D6}', "Biblioteca de música", 152.0),
            ('\u{E8B2}', "Biblioteca de videos", 192.0),
            ('\u{E90B}', "Cola de reproducción", 240.0),
            ('\u{E93C}', "Listas de reproducción", 280.0),
            ('\u{E713}', "Configuración", alto - 24.0),
        ];
        for (i, (g, t, y)) in items.into_iter().enumerate() {
            let r = Rect::new(4.0, y - 18.0, NAV - 9.0, 36.0);
            if i == elegido {
                l.redondo(r, 4.0, Color::rgb(0xEAEAEA));
                l.redondo(Rect::new(4.0, y - 8.0, 3.0, 16.0), 1.5, acento);
            }
            self.zonas.boton(l, r, Z::Nav(i as u8), true, tema::CLARO);
            l.icono(g, Rect::new(16.0, y - 8.0, 16.0, 16.0), 16.0, TINTA);
            l.texto(t, Rect::new(48.0, y - 10.0, NAV - 60.0, 20.0), Estilo::new(14.0), TINTA);
        }
        l.rellenar(Rect::new(0.0, 215.0, NAV - 1.0, 1.0), BORDE);
    }

    /// Botón con icono y texto; devuelve su ancho.
    pub fn boton(&mut self, l: &Lienzo, x: f32, y: f32, glifo: Option<char>, texto: &str, z: Z, activo: bool, destacado: bool) -> f32 {
        let e = Estilo::new(14.0);
        let sangria = if glifo.is_some() { 24.0 } else { 0.0 };
        let r = Rect::new(x, y, (l.ancho_texto(texto, e) + sangria + 24.0).ceil(), 32.0);
        let (fondo, tinta) = if destacado { (self.acento(), Color::rgb(0xFFFFFF)) } else { (Color::rgb(0xFDFDFD), if activo { TINTA } else { APAGADA }) };
        l.redondo(r, 4.0, fondo);
        if !destacado {
            l.contorno(r, 4.0, BORDE);
        }
        if activo {
            self.zonas.boton(l, r, z, true, tema::CLARO);
        }
        if let Some(g) = glifo {
            l.icono(g, Rect::new(r.x + 12.0, y, 16.0, 32.0), 14.0, tinta);
        }
        l.texto(texto, Rect::new(r.x + 12.0 + sangria, y, r.w, 32.0), e, tinta);
        r.w
    }

    fn vacio(&mut self, l: &Lienzo, v: &Ventana, glifo: char, titulo: &str, detalle: &str, boton: Option<(&str, Z)>) {
        let cx = (NAV + v.ancho) / 2.0;
        let cy = fin_contenido(v) / 2.0 + 30.0;
        let x = cx - 100.0;
        l.icono(glifo, Rect::new(x - 130.0, cy - 60.0, 110.0, 110.0), 88.0, self.acento());
        l.texto(titulo, Rect::new(x, cy - 46.0, 320.0, 56.0), Estilo::new(20.0).negrita().envuelto(), TINTA);
        l.texto(detalle, Rect::new(x, cy + 14.0, 420.0, 20.0), Estilo::new(12.0), SUAVE);
        if let Some((t, z)) = boton {
            self.boton(l, x, cy + 40.0, Some('\u{E710}'), t, z, true, true);
        }
    }

    /// La cuadrícula de fichas desde `area.y`; devuelve el alto que ocupa todo.
    fn cuadricula(&mut self, l: &Lienzo, area: Rect, fichas: &[(String, String, std::path::PathBuf, bool, char)]) -> f32 {
        let columnas = Self::columnas(area.derecha());
        self.columnas_vistas = columnas;
        let filas = fichas.len().div_ceil(columnas);
        let contenido = filas as f32 * PASO_Y + 16.0;
        self.desp.ajustar(area, contenido);
        l.recortar(area);
        let primera = (self.desp.pos / PASO_Y).floor() as usize;
        for f in primera..filas {
            let y = area.y + 8.0 + f as f32 * PASO_Y - self.desp.pos;
            if y > area.abajo() {
                break;
            }
            for c in 0..columnas {
                let i = f * columnas + c;
                let Some((titulo, sub, ruta, video, glifo)) = fichas.get(i) else { break };
                let x = X + 3.0 + c as f32 * PASO_X;
                let arte = Rect::new(x, y, LADO, LADO);
                if *glifo == ' ' {
                    self.caratula(l, ruta, arte, *video, 4.0);
                } else {
                    // Listas y artistas: un dibujo en vez de portada.
                    l.redondo(arte, if *glifo == '\u{E77B}' { LADO / 2.0 } else { 4.0 }, Color::rgb(0xEEEEEE));
                    l.icono(*glifo, arte, 56.0, Color::rgb(0x5A5A5A));
                }
                let visible = Rect::new(x, y.max(area.y), LADO, (LADO + 44.0).min(area.abajo() - y));
                self.zonas.poner(visible, Z::Ficha(i));
                let encima = self.zonas.encima(Z::Ficha(i)) || self.zonas.encima(Z::Tocar(i));
                if self.elegido == Some(i) {
                    l.contorno(arte.encoger(-2.0), 5.0, TINTA);
                }
                if encima {
                    l.redondo(arte, 4.0, Color::alfa(0, 0.06));
                    let (px, py) = (x + 26.0, y + LADO - 26.0);
                    l.circulo(px, py, 18.0, Color::alfa(0xFFFFFF, 0.95), None);
                    l.icono('\u{E768}', Rect::new(px - 16.0, py - 16.0, 32.0, 32.0), 14.0, TINTA);
                    if py - 18.0 > area.y && py + 18.0 < area.abajo() {
                        self.zonas.poner(Rect::new(px - 18.0, py - 18.0, 36.0, 36.0), Z::Tocar(i));
                    }
                }
                l.texto(titulo, Rect::new(x + 3.0, y + LADO + 4.0, LADO - 6.0, 20.0), Estilo::new(14.0).negrita(), TINTA);
                if !sub.is_empty() {
                    l.texto(sub, Rect::new(x + 3.0, y + LADO + 22.0, LADO - 6.0, 18.0), Estilo::new(12.0), SUAVE);
                }
            }
        }
        l.fin_recorte();
        self.desp.pintar(l, Color::alfa(0, 0.45));
        contenido
    }

    /// La lista de pistas con sus columnas, desde `area.y`.
    fn lista(&mut self, l: &Lienzo, area: Rect) {
        let ancho = area.w - 56.0 - 54.0;
        let columnas = [(X + 48.0, ancho * 0.38), (X + ancho * 0.45, ancho * 0.19), (X + ancho * 0.65, ancho * 0.19), (X + ancho * 0.85, 60.0), (X + ancho - 76.0, 64.0)];
        let chico = Estilo::new(12.0);
        for (i, t) in ["Título", "Artista", "Álbum", "Año"].iter().enumerate() {
            l.texto(t, Rect::new(columnas[i].0, area.y, columnas[i].1, 28.0), chico, SUAVE);
        }
        l.texto("Duración", Rect::new(columnas[4].0, area.y, columnas[4].1, 28.0), chico.der(), SUAVE);
        let area = Rect::new(area.x, area.y + 30.0, area.w, area.h - 30.0);
        self.desp.ajustar(area, self.vista.len() as f32 * FILA + 8.0);
        l.recortar(area);
        let acento = self.acento();
        let sonando = self.sonando.as_ref().map(|p| p.ruta.clone());
        let primera = (self.desp.pos / FILA).floor() as usize;
        let ultima = (primera + (area.h / FILA) as usize + 2).min(self.vista.len());
        for i in primera..ultima {
            let y = area.y + i as f32 * FILA - self.desp.pos;
            let fila = Rect::new(X - 8.0, y + 2.0, ancho + 8.0, FILA - 4.0);
            let p: Pista = self.vista[i].clone();
            let actual = if self.pagina == Pagina::Cola { self.cola.actual == Some(i) } else { sonando.as_ref() == Some(&p.ruta) };
            let visible = Rect::new(fila.x, fila.y.max(area.y), fila.w, fila.h.min(area.abajo() - fila.y));
            self.zonas.poner(visible, Z::Fila(i));
            let encima = self.zonas.encima(Z::Fila(i)) || self.zonas.encima(Z::Tocar(i));
            if self.elegido == Some(i) {
                l.redondo(fila, 4.0, Color::alfa(0, 0.07));
            } else if encima {
                l.redondo(fila, 4.0, RESALTE);
            } else if i % 2 == 0 {
                l.redondo(fila, 4.0, Color::rgb(0xF4F4F4));
            }
            let boton = Rect::new(X, y + 6.0, 32.0, 32.0);
            let tinta = if actual { acento } else { TINTA };
            if encima {
                l.icono('\u{E768}', boton, 14.0, tinta);
                if boton.y >= area.y && boton.abajo() <= area.abajo() {
                    self.zonas.poner(boton, Z::Tocar(i));
                }
            } else if actual {
                l.icono(if self.pausado() { '\u{E769}' } else { '\u{E767}' }, boton, 14.0, acento);
            } else {
                l.icono(if p.video() { '\u{E714}' } else { '\u{E8D6}' }, boton, 14.0, SUAVE);
            }
            let e = Estilo::new(14.0);
            let celda = |k: usize, t: &str, e: Estilo, c: Color| l.texto(t, Rect::new(columnas[k].0, y, columnas[k].1 - 12.0, FILA), e, c);
            celda(0, &p.titulo, e, tinta);
            celda(1, &p.artista, chico, SUAVE);
            celda(2, &p.album, chico, SUAVE);
            if p.anio > 0 {
                celda(3, &p.anio.to_string(), chico, SUAVE);
            }
            if p.segundos > 0 {
                l.texto(&duracion_en_texto(p.segundos as f64), Rect::new(columnas[4].0, y, columnas[4].1, FILA), chico.der(), SUAVE);
            }
        }
        l.fin_recorte();
        self.desp.pintar(l, Color::alfa(0, 0.45));
    }

    pub fn pintar_pagina(&mut self, l: &Lienzo, v: &Ventana) {
        let fin = fin_contenido(v);
        if !v.mica {
            l.rellenar(Rect::new(NAV, 0.0, v.ancho - NAV, 32.0), FONDO_NAV);
        }
        // El contenido es una hoja con la esquina redondeada; lo que sobra lo tapa el pie.
        let hoja = Rect::new(NAV - 1.0, 32.0, v.ancho - NAV + 9.0, fin - 24.0);
        l.redondo(hoja, 8.0, FONDO);
        l.contorno(hoja, 8.0, BORDE);
        let titulo = match &self.pagina {
            Pagina::Inicio => "Página principal".to_string(),
            Pagina::Musica => "Música".into(),
            Pagina::Videos => "Video".into(),
            Pagina::Cola => "Cola de reproducción".into(),
            Pagina::Listas => "Listas de reproducción".into(),
            Pagina::Lista(n) | Pagina::Album(n) | Pagina::Artista(n) => n.clone(),
            Pagina::Configuracion => "Configuración".into(),
            Pagina::Buscar => format!("Resultados de \"{}\"", self.buscar.cadena().trim()),
        };
        l.texto(&titulo, Rect::new(X, 38.0, v.ancho - X - 260.0, 56.0), Estilo::new(40.0).negrita(), TINTA);
        if self.biblioteca.buscando {
            l.texto("Actualizando la biblioteca…", Rect::new(v.ancho - 260.0, fin - 30.0, 200.0, 20.0), Estilo::new(12.0).der(), SUAVE);
        }
        let area = |y: f32| Rect::new(NAV, y, v.ancho - NAV, fin - y);
        match self.pagina.clone() {
            Pagina::Inicio => {
                self.abrir_archivos(l, v, "Abrir archivo(s)", true);
                if self.vista.is_empty() {
                    self.vacio(l, v, '\u{E8D6}', "Aún no reprodujiste nada", "Abre un archivo o arrástralo a esta ventana.", Some(("Abrir archivo(s)", Z::AbrirArchivo)));
                    return;
                }
                l.texto("Elementos multimedia recientes", Rect::new(X, 118.0, 500.0, 30.0), Estilo::new(20.0).negrita(), TINTA);
                let fichas = self.fichas();
                self.cuadricula(l, area(169.0), &fichas);
            }
            Pagina::Videos => {
                if self.vista.is_empty() {
                    self.vacio(l, v, '\u{E8B2}', "No pudimos encontrar ningún video", "La biblioteca de videos no tiene contenido de video.", Some(("Agregar carpeta", Z::Agregar(1))));
                    return;
                }
                self.orden_boton(l, v.ancho - 56.0, 112.0);
                let fichas = self.fichas();
                self.cuadricula(l, area(152.0), &fichas);
            }
            Pagina::Musica => {
                if self.vista.is_empty() && self.grupos.is_empty() {
                    self.vacio(l, v, '\u{E8D6}', "No se encontró ningún elemento de música", "La biblioteca de música no tiene ningún contenido musical.", Some(("Agregar carpeta", Z::Agregar(0))));
                    return;
                }
                let mut x = X - 8.0;
                for (i, t) in ["Canciones", "Álbumes", "Artistas"].iter().enumerate() {
                    let ancho = l.ancho_texto(t, Estilo::new(14.0).negrita()) + 16.0;
                    let r = Rect::new(x, 110.0, ancho, 34.0);
                    self.zonas.boton(l, r, Z::Pestana(i as u8), true, tema::CLARO);
                    let elegida = self.pestana == i as u8;
                    l.texto(t, r, if elegida { Estilo::new(14.0).negrita().centro() } else { Estilo::new(14.0).centro() }, TINTA);
                    if elegida {
                        l.redondo(Rect::new(r.x + r.w / 2.0 - 8.0, r.abajo() - 3.0, 16.0, 3.0), 1.5, self.acento());
                    }
                    x += ancho + 8.0;
                }
                if self.pestana == 0 {
                    self.boton(l, x + 24.0, 111.0, Some('\u{E8B1}'), "Reproducir todo en orden aleatorio", Z::Aleatorizar, true, true);
                    self.orden_boton(l, v.ancho - 56.0, 111.0);
                    self.lista(l, area(154.0));
                } else {
                    let artista = if self.pestana == 2 { '\u{E77B}' } else { ' ' };
                    let fichas: Vec<_> = self.grupos.iter().map(|(n, s, r)| (n.clone(), s.clone(), r.clone(), false, artista)).collect();
                    self.cuadricula(l, area(154.0), &fichas);
                }
            }
            Pagina::Cola => {
                self.abrir_archivos(l, v, "Agregar archivos", false);
                let hay = !self.vista.is_empty();
                let w = self.boton(l, X, 108.0, Some('\u{E74D}'), "Borrar", Z::BorrarCola, hay, false);
                self.boton(l, X + w + 8.0, 108.0, Some('\u{E710}'), "Agregar a", Z::AgregarA, hay, false);
                if hay {
                    self.lista(l, area(152.0));
                }
            }
            Pagina::Lista(_) | Pagina::Album(_) | Pagina::Artista(_) => {
                let hay = !self.vista.is_empty();
                let mut x = X;
                x += self.boton(l, x, 108.0, Some('\u{E768}'), "Reproducir todo", Z::ReproducirTodo, hay, true) + 8.0;
                x += self.boton(l, x, 108.0, Some('\u{E710}'), "Agregar a", Z::AgregarA, hay, false) + 8.0;
                if matches!(self.pagina, Pagina::Lista(_)) {
                    self.boton(l, x, 108.0, None, "···", Z::MasDeLista, true, false);
                }
                let segundos: u32 = self.vista.iter().map(|p| p.segundos).sum();
                let resumen = format!("{} · {}", cuantos(self.vista.len()), duracion_en_texto(segundos as f64));
                l.texto(&resumen, Rect::new(v.ancho - 356.0, 108.0, 300.0, 32.0), Estilo::new(12.0).der(), SUAVE);
                self.lista(l, area(152.0));
            }
            Pagina::Buscar => {
                if self.vista.is_empty() {
                    l.texto("No se encontraron resultados.", Rect::new(X, 110.0, 400.0, 24.0), Estilo::new(14.0), SUAVE);
                } else {
                    self.lista(l, area(108.0));
                }
            }
            Pagina::Listas => {
                if self.listas.is_empty() {
                    self.vacio(l, v, '\u{E93C}', "No tienes ninguna lista de reproducción", "", Some(("Crear una nueva lista de reproducción", Z::NuevaLista)));
                    return;
                }
                self.boton(l, X, 108.0, Some('\u{E710}'), "Nueva lista de reproducción", Z::NuevaLista, true, true);
                let fichas: Vec<_> = self.listas.iter().map(|li| (li.nombre.clone(), cuantos(li.pistas.len()), std::path::PathBuf::new(), false, '\u{E93C}')).collect();
                self.cuadricula(l, area(152.0), &fichas);
            }
            Pagina::Configuracion => self.configuracion(l, v, area(112.0)),
        }
    }

    fn fichas(&self) -> Vec<(String, String, std::path::PathBuf, bool, char)> {
        self.vista.iter().map(|p| (p.titulo.clone(), String::new(), p.ruta.clone(), p.video(), ' ')).collect()
    }

    fn orden_boton(&mut self, l: &Lienzo, derecha: f32, y: f32) {
        let texto = format!("Ordenar por: {}", ["A - Z", "Artista", "Álbum", "Fecha de modificación"][self.orden.min(3) as usize]);
        let ancho = (l.ancho_texto(&texto, Estilo::new(14.0)) + 24.0).ceil();
        self.boton(l, derecha - ancho, y, None, &texto, Z::Orden, true, false);
    }

    /// El botón partido de arriba a la derecha.
    fn abrir_archivos(&mut self, l: &Lienzo, v: &Ventana, texto: &str, con_menu: bool) {
        let r = Rect::new(v.ancho - if con_menu { 228.0 } else { 224.0 }, 48.0, 172.0, 30.0);
        l.redondo(r, 4.0, Color::rgb(0xFDFDFD));
        l.contorno(r, 4.0, BORDE);
        let principal = Rect::new(r.x, r.y, if con_menu { 138.0 } else { r.w }, r.h);
        self.zonas.boton(l, principal, Z::AbrirArchivo, true, tema::CLARO);
        l.icono('\u{E8E5}', Rect::new(r.x + 10.0, r.y, 16.0, r.h), 14.0, TINTA);
        l.texto(texto, Rect::new(r.x + 32.0, r.y, 140.0, r.h), Estilo::new(14.0), TINTA);
        if con_menu {
            let flecha = Rect::new(r.x + 139.0, r.y, 33.0, r.h);
            l.rellenar(Rect::new(flecha.x - 1.0, r.y + 1.0, 1.0, r.h - 2.0), BORDE);
            self.zonas.boton(l, flecha, Z::AbrirMas, true, tema::CLARO);
            l.icono('\u{E70D}', flecha, 10.0, TINTA);
        }
    }

    fn configuracion(&mut self, l: &Lienzo, v: &Ventana, area: Rect) {
        let ancho = v.ancho - 56.0 - (X + 3.0);
        let x = X + 3.0;
        let musica = carpetas(&self.ajustes.musica, false);
        let videos = carpetas(&self.ajustes.videos, true);
        let desplegadas = |k: usize, n: usize| if self.desplegado[k] { n as f32 * 41.0 } else { 0.0 };
        let contenido = 670.0 + desplegadas(0, musica.len()) + desplegadas(1, videos.len());
        self.desp.ajustar(area, contenido);
        l.recortar(area);
        let mut y = area.y + 20.0 - self.desp.pos;
        let zonas_visibles = |r: Rect| r.y >= area.y - 8.0 && r.abajo() <= area.abajo() + 8.0;
        let seccion = |t: &str, y: &mut f32| {
            l.texto(t, Rect::new(x, *y, 400.0, 20.0), Estilo::new(14.0).negrita(), TINTA);
            *y += 26.0;
        };
        let tarjeta = |r: Rect, g: char, t: &str, detalle: &str| {
            l.redondo(r, 4.0, Color::rgb(0xFDFDFD));
            l.contorno(r, 4.0, Color::rgb(0xEAEAEA));
            l.icono(g, Rect::new(r.x + 18.0, r.y, 20.0, r.h), 20.0, TINTA);
            if detalle.is_empty() {
                l.texto(t, Rect::new(r.x + 58.0, r.y, r.w - 320.0, r.h), Estilo::new(14.0), TINTA);
            } else {
                l.texto(t, Rect::new(r.x + 58.0, r.y + 14.0, r.w - 260.0, 20.0), Estilo::new(14.0), TINTA);
                l.texto(detalle, Rect::new(r.x + 58.0, r.y + 36.0, r.w - 260.0, 18.0), Estilo::new(12.0), SUAVE);
            }
        };
        seccion("Bibliotecas", &mut y);
        for (k, carpetas) in [&musica, &videos].into_iter().enumerate() {
            let r = Rect::new(x, y, ancho, 70.0);
            tarjeta(r, '\u{E8B7}', if k == 0 { "Ubicaciones de la biblioteca de música" } else { "Ubicaciones de la biblioteca de videos" }, "");
            if zonas_visibles(r) {
                self.zonas.poner(r, Z::Desplegar(k as u8));
                self.boton(l, r.derecha() - 232.0, r.y + 19.0, Some('\u{E8F4}'), "Agregar una carpeta", Z::Agregar(k as u8), true, false);
            }
            l.icono(if self.desplegado[k] { '\u{E70E}' } else { '\u{E70D}' }, Rect::new(r.derecha() - 40.0, r.y, 24.0, r.h), 12.0, TINTA);
            y += 72.0;
            if self.desplegado[k] {
                for (i, c) in carpetas.iter().enumerate() {
                    let fila = Rect::new(x, y, ancho, 40.0);
                    l.redondo(fila, 4.0, Color::rgb(0xFDFDFD));
                    l.contorno(fila, 4.0, Color::rgb(0xEAEAEA));
                    l.texto(&c.to_string_lossy(), Rect::new(fila.x + 58.0, fila.y, fila.w - 120.0, fila.h), Estilo::new(12.0), TINTA);
                    let quitar = Rect::new(fila.derecha() - 44.0, fila.y + 4.0, 32.0, 32.0);
                    if zonas_visibles(quitar) {
                        self.zonas.boton(l, quitar, Z::Quitar(k as u8, i), true, tema::CLARO);
                    }
                    l.icono('\u{E711}', quitar, 12.0, TINTA);
                    y += 41.0;
                }
            }
        }
        let r = Rect::new(x, y, ancho, 70.0);
        tarjeta(r, '\u{E90F}', "Actualizar bibliotecas", "");
        if zonas_visibles(r) {
            self.boton(l, r.derecha() - 130.0, r.y + 19.0, None, if self.biblioteca.buscando { "Actualizando…" } else { "Actualizar" }, Z::Actualizar, !self.biblioteca.buscando, false);
        }
        y += 92.0;

        seccion("Personalización", &mut y);
        let r = Rect::new(x, y, ancho, 70.0);
        tarjeta(r, '\u{E790}', "Color de énfasis", "");
        if zonas_visibles(r) {
            self.zonas.boton(l, r, Z::Enfasis, true, tema::CLARO);
        }
        l.circulo(r.derecha() - 130.0, r.y + 35.0, 8.0, self.acento(), None);
        l.texto(crate::ENFASIS[self.ajustes.enfasis.min(crate::ENFASIS.len() - 1)].0, Rect::new(r.derecha() - 114.0, r.y, 70.0, r.h), Estilo::new(14.0), TINTA);
        l.icono('\u{E70D}', Rect::new(r.derecha() - 40.0, r.y, 24.0, r.h), 12.0, TINTA);
        y += 92.0;

        seccion("Privacidad", &mut y);
        let r = Rect::new(x, y, ancho, 70.0);
        tarjeta(r, '\u{E80F}', "Recordar elementos multimedia recientes", "Cuando está habilitado, se guarda una lista de lo que abriste hace poco.");
        let si = self.ajustes.recordar;
        l.texto(if si { "Habilitado" } else { "Deshabilitado" }, Rect::new(r.derecha() - 170.0, r.y, 100.0, r.h), Estilo::new(14.0).der(), TINTA);
        let llave = Rect::new(r.derecha() - 58.0, r.y + 25.0, 40.0, 20.0);
        if si {
            l.redondo(llave, 10.0, self.acento());
            l.circulo(llave.derecha() - 10.0, llave.y + 10.0, 6.0, Color::rgb(0xFFFFFF), None);
        } else {
            l.contorno(llave, 10.0, SUAVE);
            l.circulo(llave.x + 10.0, llave.y + 10.0, 6.0, SUAVE, None);
        }
        if zonas_visibles(r) {
            self.zonas.boton(l, r, Z::Recordar, true, tema::CLARO);
        }
        y += 92.0;

        seccion("Acerca de", &mut y);
        tarjeta(Rect::new(x, y, ancho, 70.0), '\u{E946}', concat!("Reproductor multimedia ", env!("CARGO_PKG_VERSION")), "Parte de la suite en Rust para Windows 11.");
        l.fin_recorte();
        self.desp.pintar(l, Color::alfa(0, 0.45));
    }
}

fn cuantos(n: usize) -> String {
    if n == 1 { "1 elemento".into() } else { format!("{n} elementos") }
}

/// El disco con el triángulo de la aplicación.
pub fn logotipo(l: &Lienzo, x: f32, y: f32, radio: f32) {
    l.circulo(x, y, radio, Color::rgb(0x2B2B2B), None);
    l.circulo(x, y, radio - 1.0, Color::rgb(0xC9508B), Some(1.6));
    l.icono('\u{E768}', Rect::new(x - radio + 0.5, y - radio, radio * 2.0, radio * 2.0), radio * 0.9, Color::rgb(0xFFFFFF));
}
