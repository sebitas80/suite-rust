//! El contenido de la ventana: panel de navegación, lista de archivos, Inicio, Galería,
//! Este equipo y el panel de detalles.
use crate::lugar::{self, Entrada, Lugar};
use crate::vista::{self, CABECERA};
use crate::{ALTO_ESTADO, ANCHO_DETALLES, ARRIBA, Edicion, Explorador, Z, ordenes};
use kit::ventana::Ventana;
use kit::{Color, Estilo, Lienzo, Rect, shell, tema};
use std::path::{Path, PathBuf};
use windows::Win32::Storage::EnhancedStorage::{PKEY_Image_Dimensions, PKEY_Media_Duration};
use windows::Win32::UI::Shell::IShellItem2;
use windows::core::Interface;

const E12: Estilo = Estilo::new(12.0);
const E14: Estilo = Estilo::new(14.0);
const TINTA: Color = tema::TINTA;
const GRIS: Color = Color::rgb(0x6D6D6D);
const ENCIMA: Color = Color::rgb(0xE5F3FF);
const MARCADO: Color = Color::rgb(0xCCE8FF);
const BORDE_MARCADO: Color = Color::rgb(0x99D1FF);

impl Explorador {
    /// Vuelve a armar las filas del panel de navegación.
    pub fn armar_arbol(&mut self) {
        let unidades: Vec<(String, PathBuf)> = self.unidades.iter().filter(|u| u.espacio.is_some()).map(|u| (u.nombre.clone(), u.ruta.clone())).collect();
        self.arbol.armar(&self.ajustes.rapidos, &unidades, self.nube.as_ref(), self.ajustes.ocultos);
    }

    pub fn dibujar(&mut self, l: &Lienzo, v: &Ventana) {
        self.iconos.escala = v.escala;
        self.zonas.limpiar();
        l.rellenar(Rect::new(0.0, ARRIBA, v.ancho, v.alto - ARRIBA), tema::TARJETA);
        self.pintar_pestanas(l, v);
        self.pintar_navegacion(l, v);
        self.pintar_comandos(l, v);

        let alto = (v.alto - ARRIBA - ALTO_ESTADO).max(0.0);
        let derecha = if self.ajustes.detalles || self.ajustes.vista_previa { ANCHO_DETALLES.min(v.ancho * 0.4) } else { 0.0 };
        let x = self.ajustes.ancho_panel.min(v.ancho * 0.5);
        let area = Rect::new(x, ARRIBA, (v.ancho - x - derecha).max(0.0), alto);
        self.sitios.borrow_mut().carpetas.clear();
        self.pintar_panel(l, Rect::new(0.0, ARRIBA, x, alto));
        match self.p().lugar {
            Lugar::Inicio => self.pintar_inicio(l, area),
            Lugar::Galeria => self.pintar_galeria(l, area),
            Lugar::EsteEquipo => self.pintar_equipo(l, area),
            _ => self.pintar_lista(l, area),
        }
        if derecha > 0.0 {
            self.pintar_lateral(l, Rect::new(v.ancho - derecha, ARRIBA, derecha, alto));
        }
        self.pintar_estado(l, v);
        let carpeta = self.carpeta_actual();
        self.sitios.borrow_mut().fondo = carpeta.map(|c| (area, c));
        if let Some((m, _)) = &mut self.menu {
            m.pintar(l, v);
        }
    }

    fn pintar_panel(&mut self, l: &Lienzo, area: Rect) {
        let alto: f32 = self.arbol.filas.iter().map(|f| if f.separada { 64.0 } else { 32.0 }).sum::<f32>() + 10.0;
        self.barra_arbol.ajustar(area, alto);
        if std::mem::take(&mut self.ver_en_arbol) {
            let actual = self.p().lugar.clone();
            let mut y = 5.0;
            for f in &self.arbol.filas {
                y += if f.separada { 32.0 } else { 0.0 };
                if f.lugar == actual {
                    self.barra_arbol.mostrar(y, 37.0);
                    break;
                }
                y += 32.0;
            }
        }
        let lugar = self.p().lugar.clone();
        let soltando = self.sitios.borrow().encima.clone();
        let mut y = area.y + 5.0 - self.barra_arbol.pos;
        let ancho = area.w - 20.0;
        l.recortar(area);
        for i in 0..self.arbol.filas.len() {
            let f = self.arbol.filas[i].clone();
            if f.separada {
                l.rellenar(Rect::new(10.0, y + 16.0, ancho - 14.0, 1.0), Color::rgb(0xE0E0E0));
                y += 32.0;
            }
            let r = Rect::new(2.0, y, ancho, 32.0);
            y += 32.0;
            if r.abajo() < area.y || r.y > area.abajo() {
                continue;
            }
            let visible = Rect::new(r.x, r.y.max(area.y), r.w, r.abajo().min(area.abajo()) - r.y.max(area.y));
            self.zonas.poner(visible, Z::Arbol(i));
            if let Lugar::Carpeta(c) = &f.lugar {
                self.sitios.borrow_mut().carpetas.push((visible, c.clone()));
            }
            if f.lugar == lugar {
                l.redondo(r, 4.0, Color::rgb(0xD9D9D9));
                l.contorno(r, 4.0, Color::rgb(0xCCCCCC));
            } else if self.zonas.encima(Z::Arbol(i)) || self.zonas.encima(Z::Desplegar(i)) || matches!((&soltando, &f.lugar), (Some(a), Lugar::Carpeta(b)) if a == b) {
                l.redondo(r, 4.0, ENCIMA);
            }
            let sangria = 8.0 * f.nivel as f32;
            if let Some(abierta) = f.abierta {
                let c = Rect::new(6.0 + sangria, r.y, 20.0, 32.0);
                if visible.h >= 32.0 {
                    self.zonas.poner(c, Z::Desplegar(i));
                }
                l.icono(if abierta { '\u{E70D}' } else { '\u{E76C}' }, c, 9.0, GRIS);
            }
            let caja_icono = Rect::new(34.0 + sangria, r.y + 8.0, 16.0, 16.0);
            self.iconos.ruta(l, &f.icono, caja_icono);
            let tx = 54.0 + sangria;
            let fin = r.derecha() - if f.fijada { 18.0 } else { 2.0 };
            l.texto(&f.nombre, Rect::new(tx, r.y, (fin - tx).max(0.0), 32.0), E12.tabla(), TINTA);
            if f.fijada {
                l.icono('\u{E840}', Rect::new(r.derecha() - 17.0, r.y, 14.0, 32.0), 11.0, Color::rgb(0x8A8A8A));
            }
        }
        l.fin_recorte();
        self.barra_arbol.pintar(l, Color::rgb(0x8A8A8A));
        l.rellenar(Rect::new(area.derecha() - 2.0, area.y, 1.0, area.h), Color::rgb(0xF0F0F0));
        self.zonas.poner(Rect::new(area.derecha() - 4.0, area.y, 6.0, area.h), Z::Divisor);
    }

    fn pintar_lista(&mut self, l: &Lienzo, area: Rect) {
        let forma = self.p().forma;
        let cabecera = if forma.ver == vista::Ver::Detalles { CABECERA } else { 0.0 };
        let zona = Rect::new(area.x, area.y + cabecera, area.w, (area.h - cabecera).max(0.0));
        self.zona = zona;
        self.zonas.poner(zona, Z::Contenido);
        let columnas = self.ajustes.columnas;
        if self.disp.is_none() || self.disp_para != (zona, columnas) {
            self.disp = Some(vista::disponer(&self.pestanas[self.actual].entradas, forma, zona, &columnas, ordenes::ahora()));
            self.disp_para = (zona, columnas);
        }
        let Some(d) = self.disp.take() else { return };
        let actual = self.actual;
        let p = &mut self.pestanas[actual];
        p.barra.ajustar(zona, d.alto);
        p.dx = p.dx.clamp(0.0, (d.ancho - zona.w).max(0.0));
        let (dx, dy) = (p.dx, p.barra.pos);
        let renombrando = match self.edicion {
            Some(Edicion::Nombre(i)) => Some(i),
            _ => None,
        };
        let soltando = self.sitios.borrow().encima.clone();
        {
            let p = &self.pestanas[actual];
            let soltando_en = soltando.as_ref().and_then(|s| p.entradas.iter().position(|e| e.carpeta && e.ruta == *s));
            let estado = vista::Estado {
                zona,
                dx,
                dy,
                encima: soltando_en.or(self.encima),
                extensiones: self.ajustes.extensiones,
                cortadas: &self.cortadas,
                renombrando,
                columnas: &columnas,
                rutas: matches!(p.lugar, Lugar::Busqueda(..)),
            };
            l.recortar(zona);
            vista::pintar(l, &p.entradas, &d, &p.sel, &mut self.iconos, forma, &estado);
            // Las carpetas visibles reciben lo que se suelte encima.
            let mut sitios = self.sitios.borrow_mut();
            for (i, e) in p.entradas.iter().enumerate().filter(|(_, e)| e.carpeta) {
                if let Some(r) = d.rect(i) {
                    let r = Rect::new(r.x + zona.x - dx, r.y + zona.y - dy, if forma.ver == vista::Ver::Detalles { columnas[0] } else { r.w }, r.h);
                    if r.abajo() > zona.y && r.y < zona.abajo() && !p.sel.marcados.contains(&i) {
                        sitios.carpetas.push((r, e.ruta.clone()));
                    }
                }
            }
        }
        if let Some((a, b, _)) = &self.goma {
            let r = Rect::new(a.0.min(b.0) + zona.x - dx, a.1.min(b.1) + zona.y - dy, (a.0 - b.0).abs(), (a.1 - b.1).abs());
            l.rellenar(r, Color::alfa(0x0078D4, 0.2));
            l.contorno(r, 0.0, Color::alfa(0x0078D4, 0.8));
        }
        self.disp = Some(d);
        if let Some(i) = renombrando
            && let Some(c) = self.caja_del_nombre(i)
        {
            l.rellenar(c, tema::TARJETA);
            l.contorno(c, 2.0, tema::acento());
            self.nombre.tam = 12.0;
            self.nombre.pintar(l, Rect::new(c.x + 3.0, c.y - 1.0, c.w - 6.0, c.h + 2.0), "", tema::acento());
        }
        l.fin_recorte();

        let p = &self.pestanas[actual];
        if p.entradas.is_empty() {
            let texto = p.error.clone().unwrap_or_else(|| match &p.lugar {
                Lugar::Busqueda(..) if self.busquedas.activa() => "Buscando…".into(),
                Lugar::Busqueda(..) => "Ningún elemento coincide con la búsqueda.".into(),
                _ => "Esta carpeta está vacía.".into(),
            });
            l.texto(&texto, Rect::new(zona.x + 12.0, zona.y + 14.0, zona.w - 24.0, 24.0), E12.centro(), GRIS);
        }
        if cabecera > 0.0 {
            let franja = Rect::new(area.x, area.y, area.w, CABECERA);
            l.recortar(franja);
            let sobre = match self.zonas.sobre {
                Some(Z::Columna(i)) => Some(i),
                _ => None,
            };
            let papelera = matches!(&self.p().lugar, Lugar::Shell(n) if n == lugar::PAPELERA);
            let bordes = vista::pintar_cabecera(l, franja, dx, &columnas, forma, sobre, papelera);
            let mut x = franja.x - dx;
            for (i, b) in bordes.iter().enumerate() {
                self.zonas.poner(Rect::new(x, franja.y, b - x, CABECERA), Z::Columna(i));
                x = *b;
            }
            for (i, b) in bordes.iter().enumerate() {
                self.zonas.poner(Rect::new(b - 5.0, franja.y, 9.0, CABECERA), Z::Borde(i));
            }
            l.fin_recorte();
        }
        self.pestanas[actual].barra.pintar(l, Color::rgb(0x8A8A8A));
    }

    fn pintar_equipo(&mut self, l: &Lienzo, area: Rect) {
        self.zona = area;
        self.zonas.poner(area, Z::Contenido);
        self.disp = None;
        let n = self.p().entradas.len();
        let por_fila = (((area.w - 14.0) / 254.0) as usize).max(1);
        let alto = 40.0 + n.div_ceil(por_fila) as f32 * 56.0;
        let actual = self.actual;
        self.pestanas[actual].barra.ajustar(area, alto);
        let y0 = area.y - self.p().barra.pos;
        l.recortar(area);
        let plegado = self.plegados[0];
        let titulo = Rect::new(area.x + 8.0, y0 + 4.0, 250.0, 28.0);
        self.zonas.poner(titulo, Z::Grupo(0));
        l.icono(if plegado { '\u{E76C}' } else { '\u{E70D}' }, Rect::new(titulo.x, titulo.y, 20.0, 28.0), 10.0, Color::rgb(0x003399));
        l.texto("Dispositivos y unidades", Rect::new(titulo.x + 22.0, titulo.y, 220.0, 28.0), E14, Color::rgb(0x003399));
        for i in 0..n {
            if plegado {
                break;
            }
            let r = Rect::new(area.x + 14.0 + (i % por_fila) as f32 * 254.0, y0 + 34.0 + (i / por_fila) as f32 * 56.0, 250.0, 52.0);
            let e = self.p().entradas[i].clone();
            self.zonas.poner(r, Z::Ficha(i));
            if e.espacio.is_some() {
                self.sitios.borrow_mut().carpetas.push((r, e.ruta.clone()));
            }
            let marcada = self.p().sel.marcados.contains(&i);
            if marcada {
                l.rellenar(r, MARCADO);
                l.contorno(r, 2.0, BORDE_MARCADO);
            } else if self.zonas.encima(Z::Ficha(i)) {
                l.redondo(r, 2.0, ENCIMA);
            }
            self.iconos.ruta(l, &e.ruta.to_string_lossy(), Rect::new(r.x + 6.0, r.y + 5.0, 42.0, 42.0));
            let x = r.x + 57.0;
            match e.espacio {
                Some((total, libre)) if total > 0 => {
                    l.texto(&e.nombre, Rect::new(x, r.y + 1.0, 188.0, 18.0), E12, TINTA);
                    let caja = Rect::new(x, r.y + 19.0, 188.0, 13.0);
                    l.rellenar(caja, Color::rgb(0xE6E6E6));
                    l.contorno(caja, 0.0, Color::rgb(0xBCBCBC));
                    let usado = (total - libre) as f64 / total as f64;
                    let color = if usado > 0.9 { Color::rgb(0xDA2626) } else { Color::rgb(0x0067C0) };
                    l.rellenar(Rect::new(caja.x + 1.0, caja.y + 1.0, (caja.w - 2.0) * usado as f32, caja.h - 2.0), color);
                    let texto = format!("{} disponibles de {}", lugar::tamano_texto(libre), lugar::tamano_texto(total));
                    l.texto(&texto, Rect::new(x, r.y + 33.0, 190.0, 18.0), E12, GRIS);
                }
                _ => {
                    l.texto(&e.nombre, Rect::new(x, r.y + 9.0, 188.0, 18.0), E12, TINTA);
                    l.texto(&e.tipo, Rect::new(x, r.y + 27.0, 188.0, 18.0), E12, GRIS);
                }
            }
        }
        l.fin_recorte();
        self.pestanas[actual].barra.pintar(l, Color::rgb(0x8A8A8A));
    }

    /// Acceso rápido y, según la pestaña, recientes o favoritos.
    pub fn cargar_inicio(&mut self) {
        // Las mismas carpetas que Windows tiene en Acceso rápido.
        let mut fichas: Vec<Entrada> = self.ajustes.rapidos.iter().map(|(p, _)| ordenes::entrada_para(p)).collect();
        let recientes = ordenes::recientes(60);
        self.rapidas = fichas.len();
        match self.pildora {
            0 => fichas.extend(recientes.into_iter().filter(|r| !r.carpeta).take(30)),
            1 => fichas.extend(self.ajustes.favoritos.iter().filter(|p| p.exists()).map(|p| ordenes::entrada_para(p))),
            _ => {}
        }
        self.fichas = fichas;
    }

    fn pintar_inicio(&mut self, l: &Lienzo, area: Rect) {
        self.zona = area;
        self.zonas.poner(area, Z::Contenido);
        self.disp = None;
        let rapidas = self.rapidas.min(self.fichas.len());
        let por_fila = (((area.w - 84.0) / 284.0) as usize).max(1);
        let filas_rapidas = if self.plegados[0] { 0 } else { rapidas.div_ceil(por_fila) };
        let filas = if self.plegados[1] { 0 } else { self.fichas.len() - rapidas };
        let alto = 44.0 + filas_rapidas as f32 * 60.0 + 19.0 + 31.0 + 50.0 + filas as f32 * 44.0 + 20.0;
        let actual = self.actual;
        self.pestanas[actual].barra.ajustar(area, alto);
        let y0 = area.y - self.p().barra.pos;
        l.recortar(area);
        let visible = |r: Rect| r.abajo() > area.y && r.y < area.abajo();
        let bases: Vec<PathBuf> = self.conocidas.iter().chain(self.nube.iter()).cloned().collect();
        let perfil = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());

        let titulo = Rect::new(area.x + 12.0, y0 + 4.0, 150.0, 40.0);
        self.zonas.boton(l, titulo, Z::Grupo(0), true, tema::CLARO);
        l.icono(if self.plegados[0] { '\u{E76C}' } else { '\u{E70D}' }, Rect::new(titulo.x + 12.0, titulo.y, 20.0, 40.0), 11.0, TINTA);
        l.texto("Acceso rápido", Rect::new(titulo.x + 46.0, titulo.y, 110.0, 40.0), E14, TINTA);
        for i in 0..rapidas {
            if self.plegados[0] {
                break;
            }
            let r = Rect::new(area.x + 84.0 + (i % por_fila) as f32 * 284.0, y0 + 44.0 + (i / por_fila) as f32 * 60.0, 270.0, 60.0);
            if !visible(r) {
                continue;
            }
            self.ficha(l, i, r);
            let e = self.fichas[i].clone();
            self.iconos.entrada(l, &e, Rect::new(r.x + 9.0, r.y + 9.0, 42.0, 42.0), true, 1.0);
            let x = r.x + 66.0;
            l.texto(e.visible(true), Rect::new(x, r.y + 9.0, 200.0, 18.0), E12, TINTA);
            let donde = match e.ruta.parent() {
                None => "Este equipo".to_owned(),
                Some(p) if p == perfil => "Almacenado localmente".to_owned(),
                Some(p) => lugar::ubicacion(p, &bases),
            };
            l.texto(&donde, Rect::new(x, r.y + 25.0, 200.0, 18.0), E12, GRIS);
            if self.ajustes.anclado(&e.ruta) {
                l.icono('\u{E840}', Rect::new(x, r.y + 42.0, 12.0, 14.0), 10.0, Color::rgb(0x8A8A8A));
            }
        }

        let y = y0 + 44.0 + filas_rapidas as f32 * 60.0 + 19.0;
        let c = Rect::new(area.x + 22.0, y, 24.0, 31.0);
        self.zonas.boton(l, c, Z::Grupo(1), true, tema::CLARO);
        l.icono(if self.plegados[1] { '\u{E76C}' } else { '\u{E70D}' }, c, 11.0, TINTA);
        let mut x = area.x + 58.0;
        for (n, glifo, texto) in [(0u8, '\u{E823}', "Recientes"), (1, '\u{E734}', "Favoritos"), (2, '\u{E716}', "Compartido")] {
            let w = l.ancho_texto(texto, E14).ceil() + 49.0;
            let r = Rect::new(x, y, w, 31.0);
            self.zonas.poner(r, Z::Pildora(n));
            let elegida = self.pildora == n;
            let fondo = if elegida { tema::acento() } else if self.zonas.encima(Z::Pildora(n)) { Color::rgb(0xEAEAEA) } else { Color::rgb(0xF5F5F5) };
            l.redondo(r, 15.5, fondo);
            let c = if elegida { Color::rgb(0xFFFFFF) } else { TINTA };
            l.icono(glifo, Rect::new(x + 12.0, y, 16.0, 31.0), 14.0, c);
            l.texto(texto, Rect::new(x + 36.0, y, w - 36.0, 31.0), E14, c);
            x += w + 8.0;
        }

        let yc = y + 40.0;
        let fecha_x = area.x + (area.w * 0.47).max(380.0);
        l.texto("Nombre", Rect::new(area.x + 90.0, yc, 200.0, 26.0), E14, TINTA);
        l.texto("Fecha de acceso", Rect::new(fecha_x, yc, 200.0, 26.0), E14, TINTA);
        let mut y = yc + 36.0;
        if !self.plegados[1] {
            for i in rapidas..self.fichas.len() {
                let r = Rect::new(area.x + 82.0, y, (area.w - 100.0).max(200.0), 44.0);
                y += 44.0;
                if !visible(r) {
                    continue;
                }
                self.ficha(l, i, r);
                let e = self.fichas[i].clone();
                self.iconos.entrada(l, &e, Rect::new(r.x + 8.0, r.y + 6.0, 32.0, 32.0), true, 1.0);
                let ancho = (fecha_x - r.x - 64.0).max(60.0);
                l.texto(e.visible(self.ajustes.extensiones), Rect::new(r.x + 52.0, r.y + 5.0, ancho, 18.0), E12, TINTA);
                let donde = e.ruta.parent().map(|p| lugar::ubicacion(p, &bases)).unwrap_or_default();
                l.texto(&donde, Rect::new(r.x + 52.0, r.y + 21.0, ancho, 18.0), E12, GRIS);
                l.texto(&lugar::fecha_texto(e.modificado), Rect::new(fecha_x, r.y, 220.0, 44.0), E12, GRIS);
            }
            if rapidas == self.fichas.len() {
                let vacio = match self.pildora {
                    0 => "Los archivos que abras aparecerán aquí.",
                    1 => "Marca archivos como favoritos para verlos aquí.",
                    _ => "No hay archivos compartidos para mostrar.",
                };
                l.texto(vacio, Rect::new(area.x + 90.0, y + 10.0, area.w - 120.0, 24.0), E12, GRIS);
            }
        }
        l.fin_recorte();
        self.pestanas[actual].barra.pintar(l, Color::rgb(0x8A8A8A));
    }

    /// El fondo de una ficha marcada o con el puntero encima.
    fn ficha(&mut self, l: &Lienzo, i: usize, r: Rect) {
        self.zonas.poner(r, Z::Ficha(i));
        if self.fichas[i].carpeta {
            self.sitios.borrow_mut().carpetas.push((r, self.fichas[i].ruta.clone()));
        }
        if self.p().sel.marcados.contains(&i) {
            l.redondo(r, 4.0, MARCADO);
            l.contorno(r, 4.0, BORDE_MARCADO);
        } else if self.zonas.encima(Z::Ficha(i)) {
            l.redondo(r, 4.0, ENCIMA);
        }
    }

    /// Las fotos y videos de Imágenes, de la más nueva a la más vieja.
    pub fn cargar_galeria(&mut self) {
        self.fichas = self.conocidas.get(3).map(|c| ordenes::medios_de(c, 3000)).unwrap_or_default();
        self.rapidas = 0;
    }

    fn pintar_galeria(&mut self, l: &Lienzo, area: Rect) {
        self.zona = area;
        self.zonas.poner(area, Z::Contenido);
        self.disp = None;
        const LADO: f32 = 160.0;
        let por_fila = (((area.w - 20.0) / (LADO + 4.0)) as usize).max(1);
        // Tramos por mes.
        let mut tramos: Vec<(String, usize, usize)> = Vec::new();
        for (i, e) in self.fichas.iter().enumerate() {
            let mes = lugar::mes_texto(e.modificado);
            match tramos.last_mut() {
                Some(t) if t.0 == mes => t.2 = i + 1,
                _ => tramos.push((mes, i, i + 1)),
            }
        }
        let alto: f32 = tramos.iter().map(|t| 40.0 + (t.2 - t.1).div_ceil(por_fila) as f32 * (LADO + 4.0)).sum::<f32>() + 16.0;
        let actual = self.actual;
        self.pestanas[actual].barra.ajustar(area, alto);
        let mut y = area.y - self.p().barra.pos;
        l.recortar(area);
        for (mes, desde, hasta) in tramos {
            let filas = (hasta - desde).div_ceil(por_fila);
            let fin = y + 40.0 + filas as f32 * (LADO + 4.0);
            if fin > area.y && y < area.abajo() {
                l.texto(&mes, Rect::new(area.x + 14.0, y + 6.0, 300.0, 30.0), E14.negrita(), TINTA);
                for i in desde..hasta {
                    let k = i - desde;
                    let r = Rect::new(area.x + 14.0 + (k % por_fila) as f32 * (LADO + 4.0), y + 40.0 + (k / por_fila) as f32 * (LADO + 4.0), LADO, LADO);
                    if r.abajo() < area.y || r.y > area.abajo() {
                        continue;
                    }
                    self.zonas.poner(r, Z::Ficha(i));
                    l.rellenar(r, Color::rgb(0xF3F3F3));
                    let e = self.fichas[i].clone();
                    self.iconos.entrada(l, &e, r, true, 1.0);
                    if self.p().sel.marcados.contains(&i) {
                        l.contorno(r, 2.0, tema::acento());
                        l.contorno(r.encoger(1.0), 2.0, tema::acento());
                    } else if self.zonas.encima(Z::Ficha(i)) {
                        l.contorno(r, 2.0, BORDE_MARCADO);
                    }
                }
            }
            y = fin;
        }
        if self.fichas.is_empty() {
            l.texto("No hay fotos ni videos en Imágenes.", Rect::new(area.x, area.y + 30.0, area.w, 24.0), E14.centro(), GRIS);
        }
        l.fin_recorte();
        self.pestanas[actual].barra.pintar(l, Color::rgb(0x8A8A8A));
    }

    /// Panel de detalles o de vista previa, a la derecha.
    fn pintar_lateral(&mut self, l: &Lienzo, area: Rect) {
        self.zonas.poner(area, Z::Panel);
        l.rellenar(area, tema::TARJETA);
        l.rellenar(Rect::new(area.x, area.y, 1.0, area.h), Color::rgb(0xEDEDED));
        let marcadas = self.p().sel.marcados.len();
        let una: Option<Entrada> = (marcadas == 1).then(|| self.p().sel.marcados.iter().next().and_then(|&i| self.visibles().get(i).cloned())).flatten();
        if self.ajustes.vista_previa {
            self.pintar_previa(l, area, una);
            return;
        }
        let cabeza = Rect::new(area.x + 1.0, area.y, area.w - 1.0, 220.0_f32.min(area.h * 0.4));
        l.rellenar(cabeza, Color::rgb(0xF9F9F9));
        match &una {
            Some(e) => {
                if !self.iconos.grande(l, &e.ruta, Rect::new(cabeza.x + 20.0, cabeza.y + 12.0, cabeza.w - 40.0, cabeza.h - 24.0)) {
                    self.iconos.entrada(l, e, Rect::new(cabeza.x + cabeza.w / 2.0 - 48.0, cabeza.y + cabeza.h / 2.0 - 48.0, 96.0, 96.0), false, 1.0);
                }
            }
            None => {
                let lugar = self.p().lugar.clone();
                self.icono_de_lugar(l, &lugar, Rect::new(cabeza.x + cabeza.w / 2.0 - 48.0, cabeza.y + cabeza.h / 2.0 - 48.0, 96.0, 96.0));
            }
        }
        let x = area.x + 20.0;
        let w = area.w - 40.0;
        let y = cabeza.abajo() + 24.0;
        let titulo = match &una {
            Some(e) => e.visible(self.ajustes.extensiones).to_owned(),
            None if marcadas > 1 => format!("{marcadas} elementos seleccionados"),
            None => {
                let n = self.visibles().len();
                format!("{} ({n} {})", self.p().nombre, if n == 1 { "elemento" } else { "elementos" })
            }
        };
        let alto_titulo = 24.0 * (l.ancho_texto(&titulo, Estilo::new(15.0).negrita()) / w).ceil().clamp(1.0, 3.0);
        l.texto(&titulo, Rect::new(x, y, w, alto_titulo), Estilo::new(15.0).negrita().envuelto(), TINTA);
        let mut y = y + alto_titulo + 16.0;
        match una {
            Some(e) => {
                let mut datos = vec![("Tipo".to_owned(), e.tipo.clone())];
                if let Some(t) = e.tamano {
                    datos.push(("Tamaño".into(), lugar::tamano_texto(t)));
                }
                let cuando = if e.origen.is_some() { "Fecha de eliminación" } else { "Fecha de modificación" };
                datos.push((cuando.into(), lugar::fecha_texto(e.modificado)));
                datos.extend(self.propiedades_extra(&e.ruta));
                if let Some(origen) = &e.origen {
                    datos.push(("Ubicación original".into(), origen.clone()));
                } else if let Some(p) = e.ruta.parent().filter(|p| !p.as_os_str().is_empty()) {
                    datos.push(("Ubicación".into(), p.to_string_lossy().into_owned()));
                }
                for (nombre, valor) in datos.iter().filter(|d| !d.1.is_empty()) {
                    let ancho_valor = w - 130.0;
                    let lineas = (l.ancho_texto(valor, E12) / ancho_valor.max(1.0)).ceil().clamp(1.0, 4.0);
                    l.texto(nombre, Rect::new(x, y, 124.0, 18.0), E12, GRIS);
                    l.texto(valor, Rect::new(x + 130.0, y + 1.0, ancho_valor, 18.0 * lineas), E12.envuelto(), TINTA);
                    y += 18.0 * lineas + 8.0;
                }
            }
            None => {
                let tarjeta = Rect::new(area.x + 21.0, y, area.w - 42.0, 100.0);
                l.contorno(tarjeta, 4.0, Color::rgb(0xEDEDED));
                l.icono('\u{E946}', Rect::new(tarjeta.x + 10.0, tarjeta.y + 40.0, 20.0, 20.0), 14.0, GRIS);
                l.texto(
                    "Selecciona un único archivo para obtener más información y compartir el contenido de la nube.",
                    Rect::new(tarjeta.x + 41.0, tarjeta.y + 14.0, tarjeta.w - 50.0, 80.0),
                    E12.envuelto(),
                    TINTA,
                );
            }
        }
    }

    fn pintar_previa(&mut self, l: &Lienzo, area: Rect, una: Option<Entrada>) {
        let interior = Rect::new(area.x + 12.0, area.y + 12.0, area.w - 24.0, area.h - 24.0);
        let mensaje = |l: &Lienzo, t: &str| l.texto(t, Rect::new(interior.x, interior.y + interior.h / 2.0 - 20.0, interior.w, 60.0), E12.envuelto().centro(), GRIS);
        let Some(e) = una.filter(|e| !e.carpeta) else {
            mensaje(l, "Selecciona un archivo del que quieras obtener la vista previa.");
            return;
        };
        if ordenes::es_texto(&e.ruta) {
            if self.texto_previo.as_ref().is_none_or(|t| t.0 != e.ruta) {
                self.texto_previo = Some((e.ruta.clone(), ordenes::principio_de(&e.ruta)));
            }
            if let Some((_, texto)) = &self.texto_previo {
                l.recortar(interior);
                for (i, linea) in texto.lines().take((interior.h / 17.0) as usize).enumerate() {
                    l.texto(linea, Rect::new(interior.x, interior.y + i as f32 * 17.0, 2000.0, 17.0), Estilo::new(12.0).tabla(), TINTA);
                }
                l.fin_recorte();
            }
        } else if !vista::es_multimedia(&e.ruta) && lugar::extension(&e.ruta) != "pdf" {
            mensaje(l, "No hay ninguna vista previa disponible.");
        } else if !self.iconos.grande(l, &e.ruta, interior) {
            mensaje(l, "Cargando…");
        }
    }

    /// Dimensiones y duración, según el archivo (se piden una vez).
    fn propiedades_extra(&mut self, ruta: &Path) -> Vec<(String, String)> {
        if let Some((r, v)) = &self.extra
            && r == ruta
        {
            return v.clone();
        }
        let mut v = Vec::new();
        if let Some(item) = shell::elemento(ruta).and_then(|i| i.cast::<IShellItem2>().ok()) {
            unsafe {
                if let Ok(d) = item.GetString(&PKEY_Image_Dimensions) {
                    v.push(("Dimensiones".to_owned(), lugar::tomar(d).replace(['\u{200E}', '\u{202A}', '\u{202C}'], "")));
                }
                if let Ok(t) = item.GetUInt64(&PKEY_Media_Duration) {
                    let s = t / 10_000_000;
                    v.push(("Duración".to_owned(), format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)));
                }
            }
        }
        self.extra = Some((ruta.to_owned(), v.clone()));
        v
    }
}
