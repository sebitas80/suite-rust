//! Cambiar tamaño e inclinar, propiedades de la imagen y editar colores.
use crate::colores::{a_hsv, de_hex, de_hsv};
use crate::dibujo::sin_noche;
use crate::{Accion, Paint, Z};
use kit::campo::Campo;
use kit::controles::{boton, radio};
use kit::{Color, Estilo, Evento, Lienzo, Rect, Respuesta, Ventana, tema};

pub enum Dialogo {
    /// Horizontal, vertical, inclinación horizontal y vertical.
    Tamano { campos: [Campo; 4], pixeles: bool, proporcion: bool, foco: usize },
    /// Ancho y alto del lienzo.
    Propiedades { campos: [Campo; 2], foco: usize },
    Colores { h: f32, s: f32, v: f32, hex: Campo },
}

fn campo(texto: impl ToString) -> Campo {
    let t = texto.to_string();
    let mut c = Campo::default();
    c.poner(&t, t.chars().count());
    c
}

/// El aire entre el borde de un campo y su texto.
const RELLENO: f32 = 8.0;

/// Un campo en su recuadro, con la raya de color cuando se escribe en él.
fn recuadro(l: &Lienzo, c: Rect, campo: &mut Campo, ayuda: &str, acento: Color) {
    l.redondo(c, 4.0, tema::TARJETA);
    l.contorno(c, 4.0, tema::BORDE_TARJETA);
    if campo.enfocado {
        l.rellenar(Rect::new(c.x + 3.0, c.abajo() - 2.0, c.w - 6.0, 2.0), acento);
    }
    campo.pintar(l, Rect::new(c.x + RELLENO, c.y, c.w - 2.0 * RELLENO, c.h), ayuda, acento);
}

fn numero(c: &Campo) -> Option<f32> {
    c.cadena().trim().replace(',', ".").parse().ok().filter(|n: &f32| n.is_finite())
}

impl Paint {
    pub fn abrir_tamano(&mut self) {
        let mut campos = [campo(100), campo(100), campo(0), campo(0)];
        campos[0].enfocado = true;
        self.dialogo = Some(Dialogo::Tamano { campos, pixeles: false, proporcion: true, foco: 0 });
    }

    pub fn abrir_propiedades(&mut self) {
        self.asentar();
        let mut campos = [campo(self.doc.ancho()), campo(self.doc.alto())];
        campos[0].enfocado = true;
        self.dialogo = Some(Dialogo::Propiedades { campos, foco: 0 });
    }

    pub fn abrir_colores(&mut self) {
        let c = if self.segundo { self.color2 } else { self.color1 };
        let (h, s, v) = a_hsv(c);
        self.dialogo = Some(Dialogo::Colores { h, s, v, hex: campo(format!("#{c:06X}")) });
    }

    /// El tamaño de lo que se va a cambiar: la selección o el lienzo.
    fn medida(&self) -> (f32, f32) {
        match &self.seleccion {
            Some(s) => (s.caja.ancho() as f32, s.caja.alto() as f32),
            None => (self.doc.ancho() as f32, self.doc.alto() as f32),
        }
    }

    /// Con "mantener proporciones", el otro lado sigue al que se escribe.
    fn acompanar(&mut self) {
        let (w, h) = self.medida();
        let Some(Dialogo::Tamano { campos, pixeles, proporcion: true, foco }) = &mut self.dialogo else { return };
        if *foco > 1 {
            return;
        }
        let Some(n) = numero(&campos[*foco]) else { return };
        let otro = 1 - *foco;
        let valor = if !*pixeles { n } else if *foco == 0 { n * h / w } else { n * w / h };
        campos[otro] = campo(valor.round());
    }

    fn aceptar_dialogo(&mut self) {
        let Some(d) = self.dialogo.take() else { return };
        match d {
            Dialogo::Tamano { campos, pixeles, .. } => {
                let (w, h) = self.medida();
                let v: Vec<f32> = campos.iter().map(|c| numero(c).unwrap_or(f32::NAN)).collect();
                let lado = |n: f32, base: f32| if n.is_nan() || n <= 0.0 { base } else if pixeles { n } else { base * n / 100.0 };
                let (nw, nh) = (lado(v[0], w).round().clamp(1.0, 16384.0) as i32, lado(v[1], h).round().clamp(1.0, 16384.0) as i32);
                let (sx, sy) = (if v[2].is_nan() { 0.0 } else { v[2].clamp(-89.0, 89.0) }, if v[3].is_nan() { 0.0 } else { v[3].clamp(-89.0, 89.0) });
                let fondo = crate::mapa::opaco(self.color2);
                if (nw, nh) != (w as i32, h as i32) || sx != 0.0 || sy != 0.0 {
                    self.transformar(move |m| {
                        let m = m.escalar(nw, nh);
                        if sx != 0.0 || sy != 0.0 { m.sesgar(sx, sy, fondo) } else { m }
                    });
                }
            }
            Dialogo::Propiedades { campos, .. } => {
                let lado = |c: &Campo, base: i32| numero(c).filter(|&n| n >= 1.0).map_or(base, |n| n.min(16384.0) as i32);
                let (w, h) = (lado(&campos[0], self.doc.ancho()), lado(&campos[1], self.doc.alto()));
                self.cambiar_lienzo(w, h);
            }
            Dialogo::Colores { h, s, v, .. } => {
                let c = de_hsv(h, s, v);
                if self.segundo {
                    self.color2 = c;
                } else {
                    self.color1 = c;
                }
                if !self.propios.contains(&c) {
                    if self.propios.len() == 10 {
                        self.propios.remove(0);
                    }
                    self.propios.push(c);
                    self.guardar_ajustes();
                }
                self.redibujar_texto();
            }
        }
    }

    /// Saturación y brillo según dónde está el puntero en el cuadro, o el matiz en la tira.
    fn elegir_en_cuadro(&mut self, z: Z, x: f32, y: f32) {
        let Some(r) = self.zonas.rect(z) else { return };
        let Some(Dialogo::Colores { h, s, v, hex }) = &mut self.dialogo else { return };
        let (tx, ty) = (((x - r.x) / r.w).clamp(0.0, 1.0), ((y - r.y) / r.h).clamp(0.0, 1.0));
        if z == Z::Matiz {
            *h = tx * 359.0;
        } else {
            (*s, *v) = (tx, 1.0 - ty);
        }
        *hex = campo(format!("#{:06X}", de_hsv(*h, *s, *v)));
    }

    pub fn evento_de_dialogo(&mut self, e: Evento) -> Respuesta {
        match e {
            Evento::Mover { x, y } => {
                let cambio = self.zonas.mover(x, y);
                if let Accion::Control(z) = self.accion {
                    self.elegir_en_cuadro(z, x, y);
                    return Respuesta::pintar();
                }
                return Respuesta::si(cambio);
            }
            Evento::Pulsar { x, y } | Evento::DobleClic { x, y } => match self.zonas.en(x, y) {
                Some(Z::Aceptar) => self.aceptar_dialogo(),
                Some(Z::Cancelar) => self.dialogo = None,
                Some(Z::Campo(i)) => {
                    // El campo cuenta desde donde empieza su texto.
                    let x = x - self.zonas.rect(Z::Campo(i)).map_or(0.0, |r| r.x) - RELLENO;
                    match &mut self.dialogo {
                        Some(Dialogo::Tamano { campos, foco, .. }) => {
                            *foco = i;
                            campos.iter_mut().enumerate().for_each(|(n, c)| c.enfocado = n == i);
                            campos[i].clic(x);
                        }
                        Some(Dialogo::Propiedades { campos, foco }) => {
                            *foco = i;
                            campos.iter_mut().enumerate().for_each(|(n, c)| c.enfocado = n == i);
                            campos[i].clic(x);
                        }
                        Some(Dialogo::Colores { hex, .. }) => {
                            hex.enfocado = true;
                            hex.clic(x);
                        }
                        None => {}
                    }
                }
                Some(Z::Unidad(px)) => {
                    let (w, h) = self.medida();
                    if let Some(Dialogo::Tamano { campos, pixeles, .. }) = &mut self.dialogo {
                        *pixeles = px;
                        campos[0] = campo(if px { w } else { 100.0 });
                        campos[1] = campo(if px { h } else { 100.0 });
                    }
                }
                Some(Z::Proporcion) => {
                    if let Some(Dialogo::Tamano { proporcion, .. }) = &mut self.dialogo {
                        *proporcion = !*proporcion;
                    }
                }
                Some(z @ (Z::Matiz | Z::Saturacion)) => {
                    self.accion = Accion::Control(z);
                    self.elegir_en_cuadro(z, x, y);
                }
                _ => {}
            },
            Evento::Soltar { .. } => self.accion = Accion::Nada,
            Evento::Caracter(c) => {
                match &mut self.dialogo {
                    Some(Dialogo::Tamano { campos, foco, .. }) if c.is_ascii_digit() || "-.,".contains(c) => campos[*foco].caracter(c),
                    Some(Dialogo::Propiedades { campos, foco }) if c.is_ascii_digit() => campos[*foco].caracter(c),
                    Some(Dialogo::Colores { h, s, v, hex }) if c.is_ascii_hexdigit() || c == '#' => {
                        hex.caracter(c);
                        if let Some(n) = de_hex(&hex.cadena()) {
                            (*h, *s, *v) = a_hsv(n);
                        }
                    }
                    _ => {}
                }
                self.acompanar();
            }
            Evento::Tecla { vk, ctrl, mayus } => match vk {
                0x0D => self.aceptar_dialogo(),
                0x1B => self.dialogo = None,
                0x09 => {
                    let paso = if mayus { -1i32 } else { 1 };
                    match &mut self.dialogo {
                        Some(Dialogo::Tamano { campos, foco, .. }) => {
                            *foco = (*foco as i32 + paso).rem_euclid(4) as usize;
                            campos.iter_mut().enumerate().for_each(|(n, c)| c.enfocado = n == *foco);
                        }
                        Some(Dialogo::Propiedades { campos, foco }) => {
                            *foco = 1 - *foco;
                            campos.iter_mut().enumerate().for_each(|(n, c)| c.enfocado = n == *foco);
                        }
                        _ => {}
                    }
                }
                _ => {
                    let hwnd = self.hwnd;
                    match &mut self.dialogo {
                        Some(Dialogo::Tamano { campos, foco, .. }) => campos[*foco].tecla(vk, ctrl, mayus, hwnd),
                        Some(Dialogo::Propiedades { campos, foco }) => campos[*foco].tecla(vk, ctrl, mayus, hwnd),
                        Some(Dialogo::Colores { hex, .. }) => hex.tecla(vk, ctrl, mayus, hwnd),
                        None => {}
                    };
                    self.acompanar();
                }
            },
            Evento::Refrescar => return self.al_volver(),
            _ => return Respuesta::nada(),
        }
        Respuesta::pintar()
    }

}
