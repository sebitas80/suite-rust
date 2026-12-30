//! Página "Configuración" y los ajustes que se recuerdan.
use crate::{Zona, Zonas, registro, tabla};
use kit::menu::{Elemento, Menu};
use kit::{Color, Estilo, Lienzo, Rect, tema};

const AJUSTE: &str = "Ajustes";
/// + 10 × lista + opción.
pub const CMD_OPCION: u32 = 400;

const TEMAS: [&str; 3] = ["Usar la configuración del sistema", "Claro", "Oscuro"];
const PAGINAS: [&str; 7] = ["Procesos", "Rendimiento", "Historial de aplicaciones", "Aplicaciones de arranque", "Usuarios", "Detalles", "Servicios"];
const VELOCIDADES: [&str; 4] = ["Alta", "Normal", "Baja", "Pausada"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ajustes {
    /// 0 = el del sistema, 1 = claro, 2 = oscuro.
    pub tema: u8,
    pub inicio: u8,
    pub velocidad: u8,
    pub primer_plano: bool,
    pub minimizar_al_usar: bool,
    pub ocultar_minimizado: bool,
    pub nombre_completo: bool,
    pub historial_todos: bool,
    pub preguntar_eficiencia: bool,
}

impl Default for Ajustes {
    fn default() -> Ajustes {
        Ajustes {
            tema: 0,
            inicio: 0,
            velocidad: 1,
            primer_plano: false,
            minimizar_al_usar: true,
            ocultar_minimizado: false,
            nombre_completo: false,
            historial_todos: true,
            preguntar_eficiencia: true,
        }
    }
}

impl Ajustes {
    fn de_texto(t: &str) -> Ajustes {
        let mut a = Ajustes::default();
        let v: Vec<u8> = t.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 9 {
            a.tema = v[0].min(2);
            a.inicio = v[1].min(6);
            a.velocidad = v[2].min(3);
            for (i, &x) in v[3..].iter().enumerate() {
                *a.casilla(i as u8) = x != 0;
            }
        }
        a
    }

    fn texto(&self) -> String {
        let mut copia = *self;
        let casillas: Vec<String> = (0..6).map(|i| u8::from(*copia.casilla(i)).to_string()).collect();
        format!("{},{},{},{}", self.tema, self.inicio, self.velocidad, casillas.join(","))
    }

    pub fn leer() -> Ajustes {
        registro::leer(AJUSTE).map_or_else(Ajustes::default, |t| Ajustes::de_texto(&t))
    }

    pub fn guardar(&self) {
        registro::escribir(AJUSTE, &self.texto());
    }

    /// En el orden en que aparecen en la página.
    pub fn casilla(&mut self, i: u8) -> &mut bool {
        match i {
            0 => &mut self.primer_plano,
            1 => &mut self.minimizar_al_usar,
            2 => &mut self.ocultar_minimizado,
            3 => &mut self.nombre_completo,
            4 => &mut self.historial_todos,
            _ => &mut self.preguntar_eficiencia,
        }
    }

    /// Milisegundos entre lecturas; 0 = en pausa.
    pub fn intervalo(&self) -> u32 {
        [500, 1000, 4000, 0][usize::from(self.velocidad.min(3))]
    }

    /// Aplica lo elegido en una de las listas.
    pub fn elegir(&mut self, cmd: u32) {
        let n = cmd - CMD_OPCION;
        let v = (n % 10) as u8;
        match n / 10 {
            0 => self.tema = v,
            1 => self.inicio = v,
            _ => self.velocidad = v,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Control {
    Tema,
    Inicio,
    Velocidad,
    Grupo(u8),
    Casilla(u8),
    Restablecer,
}

pub struct Pagina {
    pub desplazamiento: f32,
    abiertos: [bool; 3],
    total: f32,
    visible: f32,
    /// Dónde quedaron las tres listas, para abrirlas encima.
    listas: [Rect; 3],
}

impl Default for Pagina {
    fn default() -> Pagina {
        Pagina { desplazamiento: 0.0, abiertos: [true; 3], total: 0.0, visible: 0.0, listas: [Rect::default(); 3] }
    }
}

const TARJETA: Color = Color::rgb(0xFBFBFB);
const CABEZA: f32 = 68.0;
const RENGLON: f32 = 49.0;

struct Dibujo<'a> {
    l: &'a Lienzo,
    /// Parte visible: las zonas no responden fuera de ella.
    marco: Rect,
    sobre: Option<Zona>,
    zonas: &'a mut Zonas,
}

impl Dibujo<'_> {
    fn zona(&mut self, r: Rect, c: Control) {
        let y = r.y.max(self.marco.y);
        let alto = r.abajo().min(self.marco.abajo()) - y;
        if alto > 0.0 {
            self.zonas.push((Rect::new(r.x, y, r.w, alto), Zona::Ajuste(c)));
        }
    }

    fn tarjeta(&self, r: Rect) {
        self.l.redondo(r, 4.0, TARJETA);
        self.l.contorno(r, 4.0, tema::BORDE_TARJETA);
    }

    fn titulo(&self, x: f32, y: f32, texto: &str) {
        self.l.texto(texto, Rect::new(x, y, 600.0, 19.0), Estilo::new(14.0).negrita(), tema::TINTA);
    }

    fn encabezado(&self, r: Rect, glifo: char, titulo: &str, subtitulo: &str) {
        self.l.icono(glifo, Rect::new(r.x + 23.0, r.y + 24.0, 20.0, 20.0), 18.0, tema::TINTA);
        let ancho = (r.w - 110.0).max(0.0);
        self.l.texto(titulo, Rect::new(r.x + 66.0, r.y + 15.0, ancho, 19.0), Estilo::new(14.0), tema::TINTA);
        self.l.texto(subtitulo, Rect::new(r.x + 66.0, r.y + 34.0, ancho, 16.0), Estilo::new(12.0), tema::TINTA_SUAVE);
    }

    fn lista(&mut self, tarjeta: Rect, ancho: f32, texto: &str, c: Control) -> Rect {
        let caja = Rect::new(tarjeta.derecha() - 29.0 - ancho, tarjeta.y + 13.0, ancho, 40.0);
        let r = caja.encoger(4.0);
        self.l.redondo(r, 4.0, if self.sobre == Some(Zona::Ajuste(c)) { tema::EMERGENTE } else { tema::TARJETA });
        self.l.contorno(r, 4.0, tema::BORDE_TARJETA);
        self.l.rellenar(Rect::new(r.x + 3.0, r.abajo() - 1.0, r.w - 6.0, 1.0), Color::alfa(0, 0.16));
        self.l.texto(texto, Rect::new(r.x + 12.0, r.y, r.w - 40.0, r.h), Estilo::new(14.0), tema::TINTA);
        self.l.icono('\u{E70D}', Rect::new(r.derecha() - 28.0, r.y, 20.0, r.h), 10.0, tema::TINTA_SUAVE);
        self.zona(r, c);
        caja
    }

    /// Una casilla en su renglón; `None` en `control` = deshabilitada.
    fn casilla(&mut self, renglon: Rect, texto: &str, marcada: bool, control: Option<Control>, acento: Color) {
        self.l.rellenar(Rect::new(renglon.x + 1.0, renglon.y, renglon.w - 2.0, 1.0), tema::BORDE_TARJETA);
        let caja = Rect::new(renglon.x + 64.0, renglon.y + 15.0, 20.0, 20.0);
        let habilitada = control.is_some();
        if marcada {
            self.l.redondo(caja, 4.0, if habilitada { acento } else { tema::TINTA_APAGADA });
            self.l.icono('\u{E73E}', caja, 12.0, tema::TARJETA);
        } else {
            let sobre = control.is_some_and(|c| self.sobre == Some(Zona::Ajuste(c)));
            self.l.redondo(caja, 4.0, if sobre { tema::FONDO } else { tema::TARJETA });
            self.l.contorno(caja, 4.0, if habilitada { Color::rgb(0x8A8A8A) } else { tema::BORDE_TARJETA });
        }
        let ancho = self.l.ancho_texto(texto, Estilo::new(14.0));
        let c = if habilitada { tema::TINTA } else { tema::TINTA_APAGADA };
        self.l.texto(texto, Rect::new(renglon.x + 92.0, renglon.y + 1.0, ancho + 8.0, renglon.h - 1.0), Estilo::new(14.0), c);
        if let Some(control) = control {
            self.zona(Rect::new(caja.x, renglon.y + 9.0, ancho + 36.0, 32.0), control);
        }
    }

    fn boton(&mut self, r: Rect, texto: &str, control: Option<Control>) {
        let sobre = control.is_some_and(|c| self.sobre == Some(Zona::Ajuste(c)));
        self.l.redondo(r, 4.0, if sobre { tema::EMERGENTE } else { TARJETA });
        self.l.contorno(r, 4.0, tema::BORDE_TARJETA);
        let c = if control.is_some() { tema::TINTA } else { tema::TINTA_APAGADA };
        self.l.texto(texto, r, Estilo::new(14.0).centro(), c);
        if let Some(control) = control {
            self.zona(r, control);
        }
    }
}

impl Pagina {
    pub fn alternar(&mut self, grupo: u8) {
        if let Some(a) = self.abiertos.get_mut(usize::from(grupo)) {
            *a = !*a;
        }
    }

    pub fn desplazar(&mut self, d: f32) {
        self.desplazamiento = (self.desplazamiento + d).clamp(0.0, (self.total - self.visible).max(0.0));
    }

    pub fn arrastrar(&mut self, dy: f32) {
        tabla::arrastrar_barra(&mut self.desplazamiento, self.total, self.visible, dy);
    }

    /// La lista desplegada de un control, con la opción actual encima de su caja.
    pub fn menu(&self, c: Control, a: &Ajustes) -> Option<Menu> {
        const ALTO: f32 = 36.0;
        let (n, opciones, actual): (usize, &[&str], u8) = match c {
            Control::Tema => (0, &TEMAS, a.tema),
            Control::Inicio => (1, &PAGINAS, a.inicio),
            Control::Velocidad => (2, &VELOCIDADES, a.velocidad),
            _ => return None,
        };
        let caja = self.listas[n];
        let y = caja.y + caja.h / 2.0 - 3.0 - ALTO * f32::from(actual) - ALTO / 2.0;
        let elementos = opciones
            .iter()
            .enumerate()
            .map(|(i, t)| Elemento::item(CMD_OPCION + (n * 10 + i) as u32, *t).opcion(i == usize::from(actual)))
            .collect();
        Some(Menu::de_barra(caja.x, y.max(4.0), elementos).con_alto(ALTO).con_ancho(caja.w))
    }

    /// `area`: todo lo que queda bajo la barra de título y a la derecha de la navegación.
    pub fn pintar(&mut self, l: &Lienzo, area: Rect, a: &Ajustes, acento: Color, sobre: Option<Zona>, zonas: &mut Zonas) {
        let ancho = (area.w - 48.0).clamp(300.0, 1250.0);
        let x = area.x + ((area.w - ancho) / 2.0).floor() + 1.0;
        l.texto("Configuración", Rect::new(x, area.y + 6.0, ancho, 52.0), Estilo::new(20.0).negrita(), tema::TINTA);

        let marco = Rect::new(area.x, area.y + 58.0, area.w, (area.h - 58.0).max(0.0));
        self.visible = marco.h;
        self.desplazar(0.0);
        let origen = marco.y - self.desplazamiento;
        let mut d = Dibujo { l, marco, sobre, zonas };
        let tarjeta = |y: f32, alto: f32| Rect::new(x, origen + y, ancho, alto);
        l.recortar(marco);

        d.titulo(x, origen, "Apariencia");
        let r = tarjeta(29.0, 69.0);
        d.tarjeta(r);
        d.encabezado(r, '\u{E790}', "Tema de la aplicación", "Selecciona el tema de la aplicación que se va a mostrar");
        self.listas[0] = d.lista(r, 262.0, TEMAS[usize::from(a.tema)], Control::Tema);

        d.titulo(x, origen + 120.0, "General");
        let r = tarjeta(149.0, 69.0);
        d.tarjeta(r);
        d.encabezado(r, '\u{E8A1}', "Página de inicio predeterminada", "Especifica qué página está visible al iniciar Administrador de tareas");
        self.listas[1] = d.lista(r, 138.0, PAGINAS[usize::from(a.inicio)], Control::Inicio);
        let r = tarjeta(226.0, 69.0);
        d.tarjeta(r);
        d.encabezado(r, '\u{EC4A}', "Velocidad de actualización en tiempo real", "Elige la frecuencia con la que actualizar el informe de uso de recursos del sistema");
        self.listas[2] = d.lista(r, 138.0, VELOCIDADES[usize::from(a.velocidad)], Control::Velocidad);

        let mut copia = *a;
        let grupos: [(char, &str, &str, [&str; 3], u8); 2] = [
            (
                '\u{E923}',
                "Administración de ventanas",
                "Especifica el comportamiento predeterminado de la ventana Administrador de tareas.",
                ["Siempre en primer plano", "Minimizar al usar", "Ocultar al estar minimizado"],
                0,
            ),
            (
                '\u{E8FD}',
                "Otras opciones",
                "Mostrar nombre de cuenta completo, mostrar historial de todos los procesos, configuración del cuadro de diálogo de confirmación",
                ["Mostrar nombre de cuenta completo", "Mostrar historial de todos los procesos", "Preguntarme antes de aplicar el modo Eficiencia"],
                3,
            ),
        ];
        let mut y = 303.0;
        for (i, (glifo, titulo, subtitulo, casillas, primera)) in grupos.into_iter().enumerate() {
            let abierto = self.abiertos[i];
            let alto = if abierto { CABEZA + 3.0 * RENGLON + 2.0 } else { CABEZA };
            let r = tarjeta(y, alto);
            d.tarjeta(r);
            d.encabezado(r, glifo, titulo, subtitulo);
            grupo(&mut d, r, i as u8, abierto);
            if abierto {
                for (k, texto) in casillas.into_iter().enumerate() {
                    let renglon = Rect::new(r.x, r.y + CABEZA + k as f32 * RENGLON, r.w, RENGLON);
                    let n = primera + k as u8;
                    d.casilla(renglon, texto, *copia.casilla(n), Some(Control::Casilla(n)), acento);
                }
            }
            y += alto + 8.0;
        }

        y += 14.0;
        d.titulo(x, origen + y, "Avanzado");
        y += 29.0;
        let abierto = self.abiertos[2];
        let cabeza = 84.0;
        let alto = if abierto { cabeza + 4.0 * RENGLON + 2.0 } else { cabeza };
        let r = tarjeta(y, alto);
        d.tarjeta(r);
        d.encabezado(
            r,
            '\u{E950}',
            "Opciones de volcado de memoria del kernel activo",
            "Anular si no hay memoria suficiente, capturar páginas de Hipervisor, incluir páginas no esenciales, capturar páginas de usuario",
        );
        l.texto("Todavía no disponible", Rect::new(r.x + 66.0, r.y + 52.0, 400.0, 18.0), Estilo::new(12.0), tema::TINTA_APAGADA);
        grupo(&mut d, r, 2, abierto);
        if abierto {
            let opciones = ["Anular si no hay memoria suficiente", "Capturar páginas de hipervisor", "Incluir páginas no esenciales", "Capturar páginas de usuario"];
            for (k, texto) in opciones.into_iter().enumerate() {
                let renglon = Rect::new(r.x, r.y + cabeza + k as f32 * RENGLON, r.w, RENGLON);
                d.casilla(renglon, texto, k == 0, None, acento);
            }
        }
        y += alto + 22.0;

        d.titulo(x, origen + y, "Restablecer configuración");
        let cambiado = (*a != Ajustes::default()).then_some(Control::Restablecer);
        d.boton(Rect::new(x, origen + y + 36.0, 419.0, 32.0), "Restablecer toda la configuración a los valores predeterminados", cambiado);
        d.titulo(x, origen + y + 82.0, "Comentarios");
        d.boton(Rect::new(x, origen + y + 118.0, 142.0, 32.0), "Enviar comentarios", None);
        self.total = y + 150.0 + 98.0;

        l.fin_recorte();
        let barra = Rect::new(marco.x, marco.y, marco.w, marco.h);
        tabla::barra(l, barra, marco, (self.total, self.visible, self.desplazamiento), sobre, d.zonas);
    }
}

/// La cabeza de una tarjeta que se abre y se cierra.
fn grupo(d: &mut Dibujo, r: Rect, i: u8, abierto: bool) {
    let cabeza = Rect::new(r.x, r.y, r.w, CABEZA);
    let c = Control::Grupo(i);
    if d.sobre == Some(Zona::Ajuste(c)) {
        d.l.redondo(Rect::new(r.derecha() - 41.0, r.y + 19.0, 32.0, 32.0), 4.0, tema::RESALTE);
    }
    d.l.icono(if abierto { '\u{E70E}' } else { '\u{E70D}' }, Rect::new(r.derecha() - 41.0, r.y + 19.0, 32.0, 32.0), 11.0, tema::TINTA);
    d.zona(cabeza, c);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let mut a = Ajustes::default();
        assert_eq!(Ajustes::de_texto(&a.texto()), a);
        a.elegir(CMD_OPCION + 2);
        a.elegir(CMD_OPCION + 14);
        a.elegir(CMD_OPCION + 23);
        *a.casilla(5) = false;
        assert_eq!((a.tema, a.inicio, a.velocidad, a.intervalo()), (2, 4, 3, 0));
        assert_eq!(Ajustes::de_texto(&a.texto()), a);
        assert_eq!(Ajustes::de_texto("basura"), Ajustes::default());
    }
}
