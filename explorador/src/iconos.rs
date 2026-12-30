//! Iconos y miniaturas de Windows, pedidos en otro hilo y guardados por clave.
use crate::lugar::{Entrada, extension};
use kit::cargador::Cargador;
use kit::imagenes::{self, EnPantalla, Pixeles};
use kit::{Lienzo, Rect};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::{SIIGBF, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT};
use windows::core::HSTRING;

/// (qué, lado en píxeles, con miniatura del contenido)
type Clave = (String, u32, bool);

pub struct Iconos {
    cargador: Cargador<(Clave, PathBuf), Option<Pixeles>>,
    listos: HashMap<Clave, Option<EnPantalla>>,
    pedidos: HashSet<Clave>,
    pub escala: f32,
}

impl Iconos {
    pub fn nuevo(ventana: isize, aviso: u32) -> Iconos {
        let cargador = Cargador::nuevo(ventana, aviso, |(clave, ruta): &(Clave, PathBuf)| {
            let banderas: SIIGBF = if clave.2 { SIIGBF_RESIZETOFIT } else { SIIGBF_ICONONLY };
            imagenes::miniatura_de(&HSTRING::from(ruta.as_path()), clave.1, banderas)
        });
        Iconos { cargador, listos: HashMap::new(), pedidos: HashSet::new(), escala: 1.0 }
    }

    pub fn recibir(&mut self) {
        for ((clave, _), px) in self.cargador.recibir() {
            self.listos.insert(clave, px.map(EnPantalla::nueva));
        }
    }

    /// Al cambiar de carpeta se descartan las miniaturas; los iconos se conservan.
    pub fn olvidar_miniaturas(&mut self) {
        self.cargador.olvidar();
        self.listos.retain(|c, _| !c.2);
        self.pedidos = self.listos.keys().cloned().collect();
    }

    fn dibujar(&mut self, l: &Lienzo, clave: Clave, ruta: &Path, r: Rect, opacidad: f32) -> bool {
        if let Some(listo) = self.listos.get(&clave) {
            let Some(img) = listo.as_ref().and_then(|p| p.imagen(l).map(|i| (i, p.px.ancho as f32, p.px.alto as f32))) else {
                return false;
            };
            let (img, w, h) = img;
            // Centrada, sin agrandar más de su tamaño.
            let k = (r.w * self.escala / w).min(r.h * self.escala / h).min(1.0) / self.escala;
            let (w, h) = ((w * k).round(), (h * k).round());
            l.imagen(&img, Rect::new((r.x + (r.w - w) / 2.0).round(), (r.y + (r.h - h) / 2.0).round(), w, h), opacidad);
            return true;
        }
        if self.pedidos.insert(clave.clone()) {
            self.cargador.pedir((clave, ruta.to_owned()));
        }
        false
    }

    /// El icono de una entrada (o su miniatura, en las vistas grandes).
    pub fn entrada(&mut self, l: &Lienzo, e: &Entrada, r: Rect, miniatura: bool, opacidad: f32) {
        let lado = (r.w.max(r.h) * self.escala).round() as u32;
        let ext = extension(&e.ruta);
        let con_miniatura = miniatura && !e.carpeta && lado >= 32;
        let que = if con_miniatura || e.icono_propio {
            e.ruta.to_string_lossy().into_owned()
        } else if e.carpeta {
            // Las carpetas grandes muestran lo que tienen dentro.
            if miniatura && lado >= 48 { e.ruta.to_string_lossy().into_owned() } else { "<carpeta>".into() }
        } else {
            format!(".{ext}")
        };
        let con_miniatura = con_miniatura || (miniatura && e.carpeta && lado >= 48);
        self.dibujar(l, (que, lado, con_miniatura), &e.ruta, r, opacidad);
    }

    /// El icono de una ruta o de algo del sistema ("::{...}").
    pub fn ruta(&mut self, l: &Lienzo, ruta: &str, r: Rect) {
        let lado = (r.w * self.escala).round() as u32;
        self.dibujar(l, (ruta.to_owned(), lado, false), Path::new(ruta), r, 1.0);
    }

    /// Miniatura grande para el panel de detalles y la vista previa; devuelve si ya está.
    pub fn grande(&mut self, l: &Lienzo, ruta: &Path, r: Rect) -> bool {
        let lado = (r.w.max(r.h) * self.escala).round() as u32;
        self.dibujar(l, (ruta.to_string_lossy().into_owned(), lado, true), ruta, r, 1.0)
    }
}
