//! Pestaña "Rendimiento": lista de recursos a la izquierda y sus gráficas a la derecha.
use crate::formato::Formato;
use crate::modelo::Modelo;
use crate::sistema::{equipo, gpu};
use crate::{Zona, Zonas};
use kit::{Color, Estilo, Lienzo, Rect, tema};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::GetTickCount64;

const PUNTOS: usize = 60;
const MARCO: Color = Color::rgb(0x757575);
const GRILLA: Color = Color::rgb(0xEBEBEB);

/// (línea, relleno)
type Tono = (Color, Color);
const CELESTE: Tono = (Color::rgb(0x006F91), Color::alfa(0x87D9F5, 0.5));
const AZUL: Tono = (Color::rgb(0x095BDE), Color::alfa(0x93C3FF, 0.5));
const VERDE: Tono = (Color::rgb(0x4A7500), Color::alfa(0xB1E96B, 0.5));
const ROSA: Tono = (Color::rgb(0xBF174F), Color::alfa(0xF7A7BD, 0.5));
const VIOLETA: Tono = (Color::rgb(0x7E13F0), Color::alfa(0xC9A1FF, 0.5));

/// Toda la página usa la letra clásica con ClearType, como la original.
fn letra(tam: f32) -> Estilo {
    Estilo::new(tam).tabla()
}

struct Entrada {
    recurso: Recurso,
    titulo: String,
    linea2: String,
    linea3: String,
    datos: Vec<f32>,
    /// Segunda curva, punteada: lo enviado por la red.
    envio: Option<Vec<f32>>,
    tono: Tono,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Recurso {
    #[default]
    Cpu,
    Memoria,
    Disco(u32),
    Red(u64),
    Gpu(usize),
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Serie {
    Cpu,
    Memoria,
    DiscoActivo(u32),
    DiscoLeer(u32),
    DiscoEscribir(u32),
    Envio(u64),
    Recepcion(u64),
    GpuTotal(usize),
    GpuMotor(usize, String),
    GpuDedicada(usize),
    GpuCompartida(usize),
}

/// Lo que se lee una sola vez, al abrir la pestaña por primera vez.
struct Fijo {
    cpu: equipo::Procesador,
    modulos: equipo::Modulos,
    discos: Vec<equipo::Disco>,
    redes: Vec<equipo::Red>,
    /// Adaptadores por los que se preguntó al cargar `redes`.
    consultadas: Vec<u64>,
    tarjetas: Vec<gpu::Tarjeta>,
    contadores: Option<gpu::Contadores>,
}

#[derive(Default)]
pub struct Rendimiento {
    pub elegido: Recurso,
    fijo: Option<Fijo>,
    historia: HashMap<Serie, VecDeque<f32>>,
    lectura: gpu::Lectura,
    vueltas: u64,
    orden: Vec<Recurso>,
    /// Desplazamiento de la lista de la izquierda cuando no entra entera.
    desplazamiento: f32,
    /// Hay que desplazar la lista para que se vea el elegido.
    ver_elegido: bool,
    /// Lo que hay escrito en el panel de la derecha, para "Copiar".
    copiable: RefCell<Vec<String>>,
}

fn gb(b: u64) -> f64 {
    b as f64 / 1073741824.0
}

/// "1,2 GB" o "854 MB", como la pestaña de memoria.
fn tam(f: &Formato, b: u64) -> String {
    if b >= 1 << 30 { format!("{} GB", f.un_decimal(gb(b))) } else { format!("{:.0} MB", b as f64 / 1048576.0) }
}

/// Bytes por segundo para los discos.
fn por_segundo(f: &Formato, b: f64) -> String {
    if b >= 1048576.0 {
        format!("{} MB/s", f.un_decimal(b / 1048576.0))
    } else if b < 512.0 {
        "0 KB/s".into()
    } else {
        format!("{:.0} KB/s", b / 1024.0)
    }
}

/// (divisor, nombre) de la unidad que corresponde a tantos bits por segundo.
fn unidad(b: f64) -> (f64, &'static str) {
    if b >= 1e9 { (1e9, "Gbps") } else if b >= 1e6 { (1e6, "Mbps") } else { (1e3, "Kbps") }
}

fn cifra_de_red(f: &Formato, v: f64) -> String {
    if v < 0.05 { "0".into() } else { f.un_decimal(v) }
}

/// Bits por segundo para la red.
fn bits(f: &Formato, b: f64) -> String {
    let (divisor, nombre) = unidad(b);
    format!("{} {nombre}", cifra_de_red(f, b / divisor))
}

/// Como `bits`, pero sin decimales cuando el número es entero (rótulos de escala).
fn escala_redonda(f: &Formato, b: f64) -> String {
    let (divisor, nombre) = unidad(b);
    let v = b / divisor;
    if (v - v.round()).abs() < 0.01 { format!("{v:.0} {nombre}") } else { bits(f, b) }
}

/// Techo "redondo" de una escala: 1, 2 o 5 por una potencia de diez.
fn techo(maximo: f32, minimo: f32) -> f32 {
    let m = maximo.max(minimo);
    let base = 10f32.powf(m.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|k| k * base).find(|&t| t >= m).unwrap_or(10.0 * base)
}

fn duracion(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}:{:02}:{:02}", s / 86400, s / 3600 % 24, s / 60 % 60, s % 60)
}

fn rendimiento_del_sistema() -> PERFORMANCE_INFORMATION {
    let mut p = PERFORMANCE_INFORMATION::default();
    unsafe {
        let _ = GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32);
    }
    p
}

impl Rendimiento {
    /// Carga los datos del equipo. Se llama la primera vez que se abre la pestaña.
    pub fn abrir(&mut self, m: &Modelo) {
        if self.fijo.is_some() {
            return;
        }
        let numeros: Vec<u32> = m.totales.discos.iter().map(|d| d.numero).collect();
        let luids: Vec<u64> = m.totales.redes.iter().map(|r| r.luid).collect();
        let tarjetas = gpu::tarjetas();
        self.fijo = Some(Fijo {
            cpu: equipo::procesador(),
            modulos: equipo::modulos(),
            discos: equipo::discos(&numeros),
            redes: equipo::redes(&luids),
            consultadas: luids,
            contadores: gpu::Contadores::nuevos(),
            tarjetas,
        });
    }

    fn anotar(&mut self, s: Serie, v: f32) {
        let h = self.historia.entry(s).or_default();
        if h.len() == PUNTOS {
            h.pop_front();
        }
        h.push_back(v);
    }

    /// Guarda una muestra. CPU, memoria, discos y red salen de lo que ya se leyó; la GPU solo
    /// se consulta después de haber abierto la pestaña, para no gastar memoria antes.
    pub fn muestrear(&mut self, m: &Modelo, a_la_vista: bool) {
        self.vueltas += 1;
        let t = &m.totales;
        self.anotar(Serie::Cpu, t.cpu / 100.0);
        let total = t.memoria_total.max(1) as f32;
        self.anotar(Serie::Memoria, (total - t.memoria_libre as f32) / total);
        for d in &t.discos {
            self.anotar(Serie::DiscoActivo(d.numero), d.activo / 100.0);
            self.anotar(Serie::DiscoLeer(d.numero), d.lectura as f32);
            self.anotar(Serie::DiscoEscribir(d.numero), d.escritura as f32);
        }
        for r in &t.redes {
            self.anotar(Serie::Envio(r.luid), r.envio as f32);
            self.anotar(Serie::Recepcion(r.luid), r.recepcion as f32);
        }
        let Some(fijo) = &mut self.fijo else { return };
        // Se conectó o se quitó un adaptador; y mientras se mira uno, se refrescan su señal y sus direcciones.
        let luids: Vec<u64> = t.redes.iter().map(|r| r.luid).collect();
        if luids != fijo.consultadas || (a_la_vista && matches!(self.elegido, Recurso::Red(_)) && self.vueltas % 5 == 0) {
            fijo.redes = equipo::redes(&luids);
            fijo.consultadas = luids;
        }
        let Some(c) = &fijo.contadores else { return };
        self.lectura = c.leer(&fijo.tarjetas);
        let mut nuevas = Vec::new();
        for (i, (uso, tarjeta)) in self.lectura.tarjetas.iter().zip(&fijo.tarjetas).enumerate() {
            nuevas.push((Serie::GpuTotal(i), uso.total / 100.0));
            for (motor, v) in &uso.motores {
                nuevas.push((Serie::GpuMotor(i, motor.clone()), v / 100.0));
            }
            nuevas.push((Serie::GpuDedicada(i), uso.dedicada as f32 / tarjeta.dedicada.max(1) as f32));
            nuevas.push((Serie::GpuCompartida(i), uso.compartida as f32 / tarjeta.compartida.max(1) as f32));
        }
        for (s, v) in nuevas {
            self.anotar(s, v);
        }
    }

    pub fn elegir(&mut self, n: usize) {
        if let Some(&r) = self.orden.get(n) {
            self.elegido = r;
        }
    }

    /// Flechas arriba y abajo.
    pub fn mover(&mut self, paso: isize) {
        if let Some(i) = self.orden.iter().position(|&r| r == self.elegido) {
            let j = (i as isize + paso).clamp(0, self.orden.len() as isize - 1);
            self.elegido = self.orden[j as usize];
            self.ver_elegido = true;
        }
    }

    /// Rueda del ratón; el límite se aplica al pintar.
    pub fn desplazar(&mut self, d: f32) {
        self.desplazamiento += d;
    }

    fn serie(&self, s: &Serie) -> Vec<f32> {
        self.historia.get(s).map(|h| h.iter().copied().collect()).unwrap_or_default()
    }

    /// Cuadrícula de un recuadro. Las líneas verticales avanzan con los datos.
    fn cuadricula(&self, l: &Lienzo, r: Rect) {
        for i in 1..10 {
            let y = r.y + ((r.h - 1.0) * i as f32 / 10.0).ceil();
            l.rellenar(Rect::new(r.x, y, r.w, 1.0), GRILLA);
        }
        let paso = (r.w - 1.0) / (PUNTOS - 1) as f32;
        let mut x = r.x + paso * (3 - self.vueltas % 3) as f32;
        while x < r.derecha() - 1.0 {
            l.rellenar(Rect::new(x.round(), r.y, 1.0, r.h), GRILLA);
            x += paso * 3.0;
        }
    }

    /// Curva dentro de un recuadro cuyo borde ocupa su primera y última fila y columna.
    fn curva(&self, l: &Lienzo, r: Rect, datos: &[f32], tono: Tono, rellena: bool, punteada: bool) {
        l.curva(r.encoger(0.5), datos.iter().copied(), PUNTOS, tono.0, rellena.then_some(tono.1), punteada);
    }

    /// Gráfica grande con sus rótulos arriba y abajo.
    #[allow(clippy::too_many_arguments)]
    fn grafica(&self, l: &Lienzo, r: Rect, rotulo: &str, maximo: &str, series: &[(&[f32], bool)], tono: Tono, pie: bool) {
        let chico = letra(12.0);
        l.texto(rotulo, Rect::new(r.x, r.y - 16.0, r.w - 90.0, 14.0), chico, tema::TINTA_SUAVE);
        l.texto(maximo, Rect::new(r.x, r.y - 16.0, r.w, 14.0), chico.der(), tema::TINTA_SUAVE);
        self.cuadricula(l, r);
        for (datos, punteada) in series {
            self.curva(l, r, datos, tono, !punteada, *punteada);
        }
        l.contorno(r, 0.0, MARCO);
        if pie {
            l.texto("60 segundos", Rect::new(r.x, r.abajo() + 2.0, 200.0, 14.0), chico, tema::TINTA_SUAVE);
            l.texto("0", Rect::new(r.x, r.abajo() + 2.0, r.w, 14.0), chico.der(), tema::TINTA_SUAVE);
        }
    }

    /// Línea de referencia al 90 % de una escala que se ajusta sola, con su valor.
    fn referencia(&self, l: &Lienzo, r: Rect, tono: Tono, texto: &str) {
        let y = r.y + ((r.h - 1.0) * 0.1).floor();
        l.rellenar(Rect::new(r.x, y, r.w, 1.0), tono.0);
        // El valor va encima de la línea si hay lugar; en las gráficas bajas, debajo.
        let ty = if y - r.y > 20.0 { y - 16.0 } else { y + 3.0 };
        l.texto(texto, Rect::new(r.x, ty, r.w - 6.0, 14.0), letra(11.0).der(), tema::TINTA_SUAVE);
    }

    /// Cifra grande con su rótulo.
    fn cifra(&self, l: &Lienzo, x: f32, y: f32, rotulo: &str, valor: &str) {
        self.copiable.borrow_mut().push(format!("{rotulo}: {valor}"));
        l.texto(rotulo, Rect::new(x, y, 220.0, 15.0), letra(12.0), tema::TINTA_SUAVE);
        l.texto(valor, Rect::new(x, y + 15.0, 260.0, 28.0), letra(20.0), tema::TINTA);
    }

    /// Columna de datos "nombre: valor".
    fn ficha(&self, l: &Lienzo, x: f32, xv: f32, y: f32, filas: &[(&str, String)]) {
        let e = letra(12.0);
        for (i, (nombre, valor)) in filas.iter().enumerate() {
            let y = y + 18.0 * i as f32;
            l.texto(nombre, Rect::new(x, y, xv - x, 15.0), e, tema::TINTA_SUAVE);
            l.texto(valor, Rect::new(xv, y, 320.0, 15.0), e, tema::TINTA_TABLA);
            if !valor.is_empty() {
                self.copiable.borrow_mut().push(format!("{nombre} {valor}"));
            }
        }
    }

    fn encabezado(&self, l: &Lienzo, p: Rect, titulo: &str, detalle: &str, margen: f32) {
        self.copiable.borrow_mut().extend([titulo.to_string(), detalle.to_string()]);
        l.texto(titulo,Rect::new(p.x, p.y + 10.0, p.w * 0.5, 38.0), letra(28.0), tema::TINTA);
        l.texto(detalle, Rect::new(p.x + p.w * 0.35, p.y + 15.0, p.w * 0.65 - margen, 38.0), letra(16.0).der(), tema::TINTA);
    }

    /// Las entradas de la lista de la izquierda.
    fn lista(&self, m: &Modelo, f: &Formato) -> Vec<Entrada> {
        let Some(fijo) = &self.fijo else { return Vec::new() };
        let t = &m.totales;
        let mut v = Vec::new();
        let ghz = fijo.cpu.mhz_base as f64 / 1000.0 * if self.lectura.rendimiento_cpu > 0.0 { self.lectura.rendimiento_cpu / 100.0 } else { 1.0 };
        let mut agregar = |recurso, titulo: String, linea2: String, linea3: String, datos, envio, tono| {
            v.push(Entrada { recurso, titulo, linea2, linea3, datos, envio, tono });
        };
        agregar(Recurso::Cpu, "CPU".into(), format!("{:.0}%  {} GHz", t.cpu, f.dos_decimales(ghz)), String::new(), self.serie(&Serie::Cpu), None, CELESTE);
        let usada = t.memoria_total.saturating_sub(t.memoria_libre);
        let memoria = format!("{}/{} GB ({:.0}%)", f.un_decimal(gb(usada)), f.un_decimal(gb(t.memoria_total)), t.memoria);
        agregar(Recurso::Memoria, "Memoria".into(), memoria, String::new(), self.serie(&Serie::Memoria), None, AZUL);
        for d in &fijo.discos {
            let activo = t.discos.iter().find(|x| x.numero == d.numero).map_or(0.0, |x| x.activo);
            agregar(Recurso::Disco(d.numero), titulo_disco(d), d.tipo.clone(), format!("{activo:.0}%"), self.serie(&Serie::DiscoActivo(d.numero)), None, VERDE);
        }
        for r in &fijo.redes {
            let x = t.redes.iter().find(|x| x.luid == r.luid).copied().unwrap_or_default();
            let (_, envio, recepcion) = self.escala_de_red(r.luid);
            // Envío y recepción comparten la unidad de la mayor.
            let (divisor, nombre) = unidad(x.envio.max(x.recepcion));
            agregar(
                Recurso::Red(r.luid),
                if r.wifi { "Wi-Fi".into() } else { "Ethernet".into() },
                r.nombre.clone(),
                format!("E: {} R: {} {nombre}", cifra_de_red(f, x.envio / divisor), cifra_de_red(f, x.recepcion / divisor)),
                recepcion,
                Some(envio),
                ROSA,
            );
        }
        for (i, g) in fijo.tarjetas.iter().enumerate() {
            let u = self.lectura.tarjetas.get(i).cloned().unwrap_or_default();
            let grados = if u.temperatura > 0.0 { format!("  ({:.0} °C)", u.temperatura) } else { String::new() };
            agregar(Recurso::Gpu(i), format!("GPU {i}"), g.nombre.clone(), format!("{:.0}%{grados}", u.total), self.serie(&Serie::GpuTotal(i)), None, VIOLETA);
        }
        v
    }

    /// Techo de la escala de un adaptador y sus dos series (envío, recepción) respecto de él.
    fn escala_de_red(&self, luid: u64) -> (f32, Vec<f32>, Vec<f32>) {
        let (envio, recepcion) = (self.serie(&Serie::Envio(luid)), self.serie(&Serie::Recepcion(luid)));
        let tope = techo(envio.iter().chain(&recepcion).fold(0.0, |a: f32, &b| a.max(b)) * 1.1, 100_000.0);
        let norma = |v: Vec<f32>| v.into_iter().map(|x| x / tope).collect();
        (tope, norma(envio), norma(recepcion))
    }

    pub fn pintar(&mut self, l: &Lienzo, area: Rect, m: &Modelo, f: &Formato, sobre: Option<Zona>, zonas: &mut Zonas) {
        let entradas = self.lista(m, f);
        self.orden = entradas.iter().map(|e| e.recurso).collect();
        if !self.orden.contains(&self.elegido) {
            self.elegido = Recurso::Cpu;
        }

        let alto_de = |r: Recurso| if matches!(r, Recurso::Cpu | Recurso::Memoria) { 60.0 } else { 66.0 };
        let total: f32 = 14.0 + self.orden.iter().map(|&r| alto_de(r)).sum::<f32>();
        if std::mem::take(&mut self.ver_elegido) {
            let arriba: f32 = self.orden.iter().take_while(|&&r| r != self.elegido).map(|&r| alto_de(r)).sum();
            self.desplazamiento = self.desplazamiento.min(arriba).max(arriba + alto_de(self.elegido) + 14.0 - area.h);
        }
        let sobrante = (total - area.h).max(0.0);
        self.desplazamiento = self.desplazamiento.clamp(0.0, sobrante);

        l.recortar(Rect::new(area.x, area.y, 230.0, area.h));
        let mut y = area.y + 7.0 - self.desplazamiento;
        for (i, e) in entradas.iter().enumerate() {
            let alto = alto_de(e.recurso);
            let caja = Rect::new(area.x + 5.0, y, 204.0, alto);
            // Lo que queda fuera de la lista no tiene que responder al ratón.
            let (arriba, abajo) = (caja.y.max(area.y), caja.abajo().min(area.abajo()));
            if abajo > arriba {
                zonas.push((Rect::new(caja.x, arriba, caja.w, abajo - arriba), Zona::Recurso(i)));
            }
            if e.recurso == self.elegido || sobre == Some(Zona::Recurso(i)) {
                l.redondo(caja, 4.0, Color::alfa(0, 0.035));
            }
            let mini = Rect::new(caja.x + 10.0, y + 10.0, 61.0, alto - 19.0);
            self.curva(l, mini, &e.datos, e.tono, true, false);
            if let Some(envio) = &e.envio {
                self.curva(l, mini, envio, e.tono, false, true);
                l.rellenar(Rect::new(mini.x, mini.y + (mini.h * 0.1).ceil(), mini.w, 1.0), e.tono.0);
            }
            l.contorno(mini, 0.0, MARCO);
            let x = caja.x + 80.0;
            l.texto(&e.titulo, Rect::new(x, y + 5.0, 124.0, 21.0), letra(16.0), tema::TINTA_TABLA);
            l.texto(&e.linea2, Rect::new(x, y + 26.0, 110.0, 15.0), letra(12.0), tema::TINTA_SUAVE);
            l.texto(&e.linea3, Rect::new(x, y + 41.0, 124.0, 15.0), letra(12.0), tema::TINTA_SUAVE);
            y += alto;
        }
        l.fin_recorte();
        if sobrante > 0.0 {
            let pulgar = area.h * area.h / total;
            let ty = area.y + (area.h - pulgar) * self.desplazamiento / sobrante;
            l.redondo(Rect::new(area.x + 213.0, ty, 2.0, pulgar), 1.0, Color::alfa(0, 0.3));
        }

        let p = Rect::new(area.x + 237.0, area.y, area.w - 237.0 - 24.0, area.h);
        self.copiable.borrow_mut().clear();
        if p.w < 260.0 || p.h < 300.0 {
            return;
        }
        match self.elegido {
            Recurso::Cpu => self.cpu(l, p, m, f),
            Recurso::Memoria => self.memoria(l, p, m, f),
            Recurso::Disco(n) => self.disco(l, p, m, f, n),
            Recurso::Red(luid) => self.red(l, p, m, f, luid),
            Recurso::Gpu(i) => self.tarjeta(l, p, f, i),
        }
    }

    fn cpu(&self, l: &Lienzo, p: Rect, m: &Modelo, f: &Formato) {
        let Some(fijo) = &self.fijo else { return };
        let c = &fijo.cpu;
        let s = rendimiento_del_sistema();
        self.encabezado(l, p, "CPU", &c.nombre, 4.0);
        let g = Rect::new(p.x + 2.0, p.y + 69.0, p.w - 2.0, p.h - 69.0 - 182.0);
        self.grafica(l, g, "% de uso", "100 %", &[(&self.serie(&Serie::Cpu), false)], CELESTE, true);
        let (x, y) = (g.x, g.abajo() + 25.0);
        let ghz = c.mhz_base as f64 / 1000.0 * if self.lectura.rendimiento_cpu > 0.0 { self.lectura.rendimiento_cpu / 100.0 } else { 1.0 };
        self.cifra(l, x, y, "Uso", &format!("{:.0}%", m.totales.cpu));
        self.cifra(l, x + 47.0, y, "Velocidad", &format!("{} GHz", f.dos_decimales(ghz)));
        self.cifra(l, x, y + 51.0, "Procesos", &s.ProcessCount.to_string());
        self.cifra(l, x + 67.0, y + 51.0, "Subprocesos", &s.ThreadCount.to_string());
        self.cifra(l, x + 154.0, y + 51.0, "Identificadores", &s.HandleCount.to_string());
        self.cifra(l, x, y + 102.0, "Tiempo activo", &duracion(unsafe { GetTickCount64() }));
        let cache = |b: u64| if b >= 1 << 20 { format!("{} MB", f.un_decimal(b as f64 / 1048576.0)) } else { format!("{} kB", b / 1024) };
        self.ficha(
            l,
            x + 244.0,
            x + 372.0,
            y,
            &[
                ("Velocidad de base:", format!("{} GHz", f.dos_decimales(c.mhz_base as f64 / 1000.0))),
                ("Sockets:", c.sockets.to_string()),
                ("Núcleos:", c.nucleos.to_string()),
                ("Procesadores lógicos:", c.logicos.to_string()),
                ("Virtualización:", if c.virtualizacion { "Habilitado".into() } else { "Deshabilitado".into() }),
                ("Caché L1:", cache(c.l1)),
                ("Caché L2:", cache(c.l2)),
                ("Caché L3:", cache(c.l3)),
            ],
        );
    }

    fn memoria(&self, l: &Lienzo, p: Rect, m: &Modelo, f: &Formato) {
        let Some(fijo) = &self.fijo else { return };
        let (mo, t, s) = (&fijo.modulos, &m.totales, rendimiento_del_sistema());
        let pagina = s.PageSize as u64;
        let usada = t.memoria_total.saturating_sub(t.memoria_libre);
        self.encabezado(l, p, "Memoria", &format!("{} GB {}", f.un_decimal(gb(mo.instalada)), mo.tipo), 0.0);
        let g = Rect::new(p.x + 2.0, p.y + 69.0, p.w - 2.0, p.h - 69.0 - 272.0);
        let maximo = format!("{} GB", f.un_decimal(gb(t.memoria_total)));
        self.grafica(l, g, "Uso de memoria", &maximo, &[(&self.serie(&Serie::Memoria), false)], AZUL, true);

        // En uso, modificada, en espera y libre.
        let barra = Rect::new(g.x, g.abajo() + 39.0, g.w, 52.0);
        l.texto("Composición de memoria", Rect::new(barra.x, barra.y - 18.0, barra.w, 14.0), letra(12.0), tema::TINTA_SUAVE);
        let total = t.memoria_total.max(1) as f32;
        let parte = |b: u64| (barra.w * b as f32 / total).floor();
        let en_uso = parte(usada);
        l.rellenar(Rect::new(barra.x, barra.y, en_uso, barra.h), AZUL.1);
        l.rellenar(Rect::new(barra.x + en_uso, barra.y, 1.0, barra.h), AZUL.0);
        l.rellenar(Rect::new(barra.x + en_uso + parte(self.lectura.modificada).max(2.0), barra.y, 1.0, barra.h), AZUL.0);
        let espera = self.lectura.en_cache.saturating_sub(self.lectura.modificada);
        let libre = t.memoria_libre.saturating_sub(espera);
        if self.lectura.en_cache > 0 && libre > 0 {
            l.rellenar(Rect::new(barra.derecha() - parte(libre) - 1.0, barra.y, 1.0, barra.h), AZUL.0);
        }
        l.contorno(barra, 0.0, AZUL.0);

        let (x, y) = (g.x, barra.abajo() + 25.0);
        // La memoria comprimida vive en el proceso "Memory Compression".
        let comprimida = m.entradas.iter().find(|e| e.exe == "Memory Compression").map_or(0, |e| e.valores.memoria);
        self.cifra(l, x, y, "En uso (comprimido)", &format!("{} ({})", tam(f, usada), tam(f, comprimida)));
        self.cifra(l, x + 160.0, y, "Disponible", &tam(f, t.memoria_libre));
        let confirmada = format!("{}/{} GB", f.un_decimal(gb(s.CommitTotal as u64 * pagina)), f.un_decimal(gb(s.CommitLimit as u64 * pagina)));
        self.cifra(l, x, y + 51.0, "Confirmada", &confirmada);
        self.cifra(l, x + 132.0, y + 51.0, "En caché", &tam(f, self.lectura.en_cache));
        self.cifra(l, x, y + 102.0, "Bloque paginado", &tam(f, s.KernelPaged as u64 * pagina));
        self.cifra(l, x + 111.0, y + 102.0, "Bloque no paginado", &tam(f, s.KernelNonpaged as u64 * pagina));
        self.ficha(
            l,
            x + 239.0,
            x + 387.0,
            y,
            &[
                ("Velocidad:", if mo.mts > 0 { format!("{} MT/s", mo.mts) } else { "—".into() }),
                ("Ranuras usadas:", format!("{} de {}", mo.usadas, mo.ranuras)),
                ("Factor de forma:", mo.formato.into()),
                ("Reservada para hardware:", tam(f, mo.instalada.saturating_sub(t.memoria_total))),
            ],
        );
    }

    fn disco(&self, l: &Lienzo, p: Rect, m: &Modelo, f: &Formato, n: u32) {
        let Some(d) = self.fijo.as_ref().and_then(|x| x.discos.iter().find(|d| d.numero == n)) else { return };
        let x = m.totales.discos.iter().find(|x| x.numero == n).copied().unwrap_or_default();
        self.encabezado(l, p, &titulo_disco(d), &d.modelo, 0.0);
        let g = Rect::new(p.x + 2.0, p.y + 69.0, p.w - 2.0, p.h - 69.0 - 235.0);
        self.grafica(l, g, "Tiempo de actividad", "100 %", &[(&self.serie(&Serie::DiscoActivo(n)), false)], VERDE, true);

        let (leer, escribir) = (self.serie(&Serie::DiscoLeer(n)), self.serie(&Serie::DiscoEscribir(n)));
        // La escala va en kB/s redondos.
        let tope = techo(leer.iter().chain(&escribir).fold(0.0f32, |a, &b| a.max(b)) * 1.1 / 1024.0, 100.0);
        let norma = |v: &[f32]| v.iter().map(|x| x / (tope * 1024.0)).collect::<Vec<f32>>();
        let escala = |kb: f32| if kb >= 1000.0 { format!("{} MB/s", kb / 1000.0) } else { format!("{kb:.0} kB/s") };
        let g2 = Rect::new(g.x, g.abajo() + 37.0, g.w, 67.0);
        let lineas = (VERDE.0, Color::alfa(0, 0.0));
        self.grafica(l, g2, "Velocidad de transferencia de disco", &escala(tope), &[(&norma(&leer), false), (&norma(&escribir), true)], lineas, true);
        self.referencia(l, g2, VERDE, &escala(tope * 0.9));

        let y = g2.abajo() + 25.0;
        self.cifra(l, g.x, y, "Tiempo de actividad", &format!("{:.0}%", x.activo));
        let respuesta = if x.respuesta < 0.05 { "0 ms".into() } else { format!("{} ms", f.un_decimal(x.respuesta as f64)) };
        self.cifra(l, g.x + 128.0, y, "Tiempo promedio de respuesta", &respuesta);
        self.marca(l, g.x, y + 51.0, VERDE.0, false);
        self.cifra(l, g.x + 8.0, y + 51.0, "Velocidad de lectura", &por_segundo(f, x.lectura));
        self.marca(l, g.x + 135.0, y + 51.0, VERDE.0, true);
        self.cifra(l, g.x + 143.0, y + 51.0, "Velocidad de escritura", &por_segundo(f, x.escritura));
        let si = |v: bool| if v { "Sí".to_string() } else { "No".to_string() };
        self.ficha(
            l,
            g.x + 305.0,
            g.x + 441.0,
            y,
            &[
                ("Capacidad:", format!("{:.0} GB", gb(d.capacidad))),
                ("Con formato:", format!("{:.0} GB", gb(d.formateado))),
                ("Disco del sistema:", si(d.del_sistema)),
                ("Archivo de paginación:", si(d.paginacion)),
                ("Tipo:", d.tipo.clone()),
            ],
        );
    }

    /// Barrita vertical que dice qué curva es cada cifra.
    fn marca(&self, l: &Lienzo, x: f32, y: f32, c: Color, punteada: bool) {
        if punteada {
            for i in 0..8 {
                l.rellenar(Rect::new(x, y + 1.0 + 5.0 * i as f32, 2.0, 3.0), c);
            }
        } else {
            l.rellenar(Rect::new(x, y + 1.0, 2.0, 40.0), c);
        }
    }

    /// Cinco barras de señal, encendidas según la calidad (0..100).
    fn senal(&self, l: &Lienzo, x: f32, y: f32, calidad: u32) {
        self.copiable.borrow_mut().push(format!("Intensidad de la señal: {calidad}%"));
        for i in 0..5u32 {
            let alto = 6.0 + 2.5 * i as f32;
            let r = Rect::new(x + 3.0 * i as f32, y + 16.0 - alto, 4.0, alto);
            let encendida = calidad > 20 * i;
            l.rellenar(r, Color::rgb(if encendida { 0xDBBAA0 } else { 0xF3F3F3 }));
            l.contorno(r, 0.0, Color::rgb(if encendida { 0xBB814E } else { 0xC8C8C8 }));
        }
    }

    fn red(&self, l: &Lienzo, p: Rect, m: &Modelo, f: &Formato, luid: u64) {
        let Some(r) = self.fijo.as_ref().and_then(|x| x.redes.iter().find(|r| r.luid == luid)) else { return };
        let x = m.totales.redes.iter().find(|x| x.luid == luid).copied().unwrap_or_default();
        self.encabezado(l, p, if r.wifi { "Wi-Fi" } else { "Ethernet" }, &r.descripcion, 0.0);
        let (tope, envio, recepcion) = self.escala_de_red(luid);
        let g = Rect::new(p.x + 2.0, p.y + 69.0, p.w - 2.0, p.h - 69.0 - 146.0);
        self.grafica(l, g, "Rendimiento", &escala_redonda(f, tope as f64), &[(&recepcion, false), (&envio, true)], ROSA, true);
        self.referencia(l, g, ROSA, &escala_redonda(f, tope as f64 * 0.9));

        let y = g.abajo() + 26.0;
        self.marca(l, g.x, y, ROSA.0, true);
        self.cifra(l, g.x + 8.0, y, "Envío", &bits(f, x.envio));
        self.marca(l, g.x, y + 51.0, ROSA.0, false);
        self.cifra(l, g.x + 8.0, y + 51.0, "Recepción", &bits(f, x.recepcion));
        let o = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
        let mut filas = vec![("Nombre del adaptador:", r.nombre.clone())];
        if r.wifi {
            filas.push(("SSID:", o(&r.ssid)));
        }
        filas.extend([("Tipo de conexión:", o(&r.conexion)), ("Dirección IPv4:", o(&r.ipv4)), ("Dirección IPv6:", o(&r.ipv6))]);
        if r.wifi {
            let fila = filas.len();
            filas.push(("Intensidad de la señal:", if r.senal > 0 { String::new() } else { "—".into() }));
            if r.senal > 0 {
                self.senal(l, g.x + 241.0, y + 18.0 * fila as f32 - 1.0, r.senal);
            }
        }
        self.ficha(l, g.x + 106.0, g.x + 243.0, y, &filas);
    }

    fn tarjeta(&self, l: &Lienzo, p: Rect, f: &Formato, i: usize) {
        let Some(t) = self.fijo.as_ref().and_then(|x| x.tarjetas.get(i)) else { return };
        let u = self.lectura.tarjetas.get(i).cloned().unwrap_or_default();
        self.encabezado(l, p, "GPU", &t.nombre, 0.0);
        let abajo = p.abajo();
        // Cuatro motores: 3D y Copy siempre; los otros dos según lo que tenga la tarjeta.
        let tiene = |n: &str| u.motores.iter().any(|m| m.0 == n);
        let mut motores: Vec<(String, String)> = vec![("3d".into(), "3D".into()), ("copy".into(), "Copy".into())];
        for (clave, nombre) in [("videoencode", "Video Encode"), ("videodecode", "Video Decode"), ("compute_0", "Compute 0"), ("compute_1", "Compute 1"), ("compute", "Compute")] {
            if motores.len() < 4 && (tiene(clave) || tiene(&clave.replace('_', " "))) {
                motores.push((if tiene(clave) { clave.into() } else { clave.replace('_', " ") }, nombre.into()));
            }
        }
        let zona = Rect::new(p.x + 6.0, p.y + 77.0, p.w - 10.0, (abajo - 350.0 - (p.y + 77.0)).max(80.0));
        let ancho = ((zona.w - 8.0) / 2.0).floor();
        let alto = ((zona.h - 28.0) / 2.0).floor();
        let chico = letra(12.0);
        for (k, (clave, nombre)) in motores.iter().enumerate() {
            let (x, w) = if k % 2 == 0 { (zona.x, ancho) } else { (zona.x + ancho + 8.0, zona.w - ancho - 8.0) };
            let (y, h) = if k / 2 == 0 { (zona.y, alto) } else { (zona.y + alto + 28.0, zona.h - alto - 28.0) };
            let r = Rect::new(x, y, w, h);
            let uso = u.motores.iter().find(|m| &m.0 == clave).map_or(0.0, |m| m.1);
            l.icono('\u{E70D}', Rect::new(r.x, r.y - 19.0, 10.0, 14.0), 8.0, tema::TINTA_SUAVE);
            l.texto(nombre, Rect::new(r.x + 13.0, r.y - 19.0, r.w - 60.0, 14.0), chico, tema::TINTA_SUAVE);
            l.texto(&format!("{uso:.0}%"), Rect::new(r.x, r.y - 19.0, r.w, 14.0), chico.der(), tema::TINTA_SUAVE);
            self.cuadricula(l, r);
            self.curva(l, r, &self.serie(&Serie::GpuMotor(i, clave.clone())), VIOLETA, true, false);
            l.contorno(r, 0.0, MARCO);
        }
        let dedicada = Rect::new(p.x + 4.0, abajo - 323.0, p.w - 6.0, 67.0);
        let compartida = Rect::new(p.x + 4.0, abajo - 236.0, p.w - 6.0, 67.0);
        let en_gb = |b: u64| format!("{} GB", f.un_decimal(gb(b)));
        self.grafica(l, dedicada, "Memoria de la GPU dedicada", &en_gb(t.dedicada), &[(&self.serie(&Serie::GpuDedicada(i)), false)], VIOLETA, false);
        self.grafica(l, compartida, "Memoria de la GPU compartida", &en_gb(t.compartida), &[(&self.serie(&Serie::GpuCompartida(i)), false)], VIOLETA, false);

        let (x, y) = (p.x + 2.0, compartida.abajo() + 12.0);
        let de = |a: u64, b: u64| format!("{}/{} GB", f.un_decimal(gb(a)), f.un_decimal(gb(b)));
        self.cifra(l, x, y, "Uso", &format!("{:.0}%", u.total));
        self.cifra(l, x + 122.0, y, "Memoria de la GPU dedicada", &de(u.dedicada, t.dedicada));
        self.cifra(l, x, y + 51.0, "Memoria de la GPU", &de(u.dedicada + u.compartida, t.dedicada + t.compartida));
        self.cifra(l, x + 122.0, y + 51.0, "Memoria de la GPU compartida", &de(u.compartida, t.compartida));
        if u.temperatura > 0.0 {
            self.cifra(l, x + 122.0, y + 102.0, "Temperatura", &format!("{:.0} °C", u.temperatura));
        }
        let o = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
        self.ficha(
            l,
            x + 300.0,
            x + 508.0,
            y,
            &[
                ("Versión del controlador:", o(&t.controlador)),
                ("Fecha del controlador:", o(&t.fecha)),
                ("Versión de DirectX:", o(&t.directx)),
                ("Ubicación física:", o(&t.ubicacion)),
                ("Memoria reservada para el hardware:", format!("{:.0} MB", t.reservada as f64 / 1048576.0)),
            ],
        );
    }

    /// Texto para "Copiar".
    pub fn resumen(&self, m: &Modelo, f: &Formato) -> String {
        let panel = self.copiable.borrow();
        if !panel.is_empty() {
            return panel.join("\r\n");
        }
        // Sin panel (ventana muy chica), lo que dice la lista.
        self.lista(m, f)
            .into_iter()
            .find(|e| e.recurso == self.elegido)
            .map(|e| [e.titulo, e.linea2, e.linea3].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\r\n"))
            .unwrap_or_default()
    }
}

fn titulo_disco(d: &equipo::Disco) -> String {
    let letras: Vec<String> = d.letras.iter().map(|l| format!("{l}:")).collect();
    if letras.is_empty() { format!("Disco {}", d.numero) } else { format!("Disco {} ({})", d.numero, letras.join(" ")) }
}
