//! Las órdenes (abrir, pegar, borrar, comprimir...), deshacer, la búsqueda y los recientes.
use crate::lugar::{self, Entrada, Lugar};
use crate::menus::{Objetivo, cmd};
use crate::vista::{self, Ver};
use crate::{AV_BUSQUEDA, AV_TAREA, Explorador, sistema};
use kit::ventana::{Respuesta, Ventana, avisar};
use kit::{campo, shell};
use std::collections::HashSet;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, SHARD_PATHW, SHAddToRecentDocs, SHEmptyRecycleBinW, ShellLink};
use windows::core::{HSTRING, Interface, PCWSTR};

const SIN_VENTANA: u32 = 0x0800_0000;

// ---------- Deshacer ----------

pub enum Deshacer {
    Renombrar { ahora: PathBuf, antes: String },
    /// Dónde estaba cada cosa y dónde quedó.
    Mover { antes: Vec<PathBuf>, ahora: Vec<PathBuf> },
    /// Copias y cosas nuevas: deshacer las manda a la papelera.
    Crear(Vec<PathBuf>),
    /// Rutas originales de lo que se mandó a la papelera.
    Borrar(Vec<PathBuf>),
}

pub enum Clase {
    Copia,
    Movimiento(Vec<PathBuf>),
    Creacion,
}

/// Lo que se espera que aparezca en la carpeta después de una operación.
pub struct Nuevas {
    pub antes: HashSet<PathBuf>,
    pub renombrar: bool,
    pub clase: Clase,
}

impl Nuevas {
    pub fn deshacer(self, ahora: Vec<PathBuf>) -> Option<Deshacer> {
        Some(match self.clase {
            Clase::Copia | Clase::Creacion => Deshacer::Crear(ahora),
            Clase::Movimiento(antes) => Deshacer::Mover { antes, ahora },
        })
    }
}

// ---------- Búsqueda ----------

pub struct Busquedas {
    ventana: isize,
    envio: Sender<(u64, Vec<Entrada>)>,
    llegadas: Receiver<(u64, Vec<Entrada>)>,
    numero: u64,
    parar: Arc<AtomicBool>,
    terminada: Arc<AtomicBool>,
}

/// `*` y `?` como comodines; sin ellos, que el nombre contenga el texto.
fn coincide(nombre: &str, patron: &str) -> bool {
    if !patron.contains(['*', '?']) {
        return nombre.contains(patron);
    }
    let (n, p): (Vec<char>, Vec<char>) = (nombre.chars().collect(), patron.chars().collect());
    let (mut i, mut j, mut estrella, mut desde) = (0, 0, None, 0);
    while i < n.len() {
        if j < p.len() && (p[j] == '?' || p[j] == n[i]) {
            i += 1;
            j += 1;
        } else if j < p.len() && p[j] == '*' {
            estrella = Some(j);
            desde = i;
            j += 1;
        } else if let Some(e) = estrella {
            j = e + 1;
            desde += 1;
            i = desde;
        } else {
            return false;
        }
    }
    p[j..].iter().all(|&c| c == '*')
}

fn recorrer(raiz: PathBuf, patron: String, ocultos: bool, parar: &AtomicBool, mut entregar: impl FnMut(Vec<Entrada>)) {
    let mut pendientes = std::collections::VecDeque::from([raiz]);
    let mut lote = Vec::new();
    let mut hallados = 0;
    let mut ultimo = std::time::Instant::now();
    while let Some(carpeta) = pendientes.pop_front() {
        if parar.load(Ordering::Relaxed) || hallados > 5000 {
            break;
        }
        let Ok(lista) = std::fs::read_dir(&carpeta) else { continue };
        for e in lista.flatten() {
            let Ok(m) = e.metadata() else { continue };
            let atributos = m.file_attributes();
            if atributos & 0x6 == 0x6 || (!ocultos && atributos & 0x2 != 0) {
                continue;
            }
            let nombre = e.file_name().to_string_lossy().into_owned();
            // Los puntos de reanálisis (accesos a carpetas) no se recorren: podrían dar vueltas.
            if m.is_dir() && atributos & 0x400 == 0 {
                pendientes.push_back(e.path());
            }
            if coincide(&nombre.to_lowercase(), &patron) {
                lote.push(lugar::entrada_de(e.path(), nombre, &m));
                hallados += 1;
            }
        }
        if !lote.is_empty() && (ultimo.elapsed().as_millis() > 150 || lote.len() > 200) {
            entregar(std::mem::take(&mut lote));
            ultimo = std::time::Instant::now();
        }
    }
    if !lote.is_empty() && !parar.load(Ordering::Relaxed) {
        entregar(lote);
    }
}

impl Busquedas {
    pub fn nuevo(ventana: isize) -> Busquedas {
        let (envio, llegadas) = channel();
        Busquedas { ventana, envio, llegadas, numero: 0, parar: Arc::default(), terminada: Arc::new(AtomicBool::new(true)) }
    }

    pub fn buscar(&mut self, carpeta: &Path, texto: &str, ocultos: bool) {
        self.cancelar();
        self.parar = Arc::default();
        self.terminada = Arc::default();
        let (parar, terminada) = (self.parar.clone(), self.terminada.clone());
        let (envio, numero, ventana) = (self.envio.clone(), self.numero, self.ventana);
        let (raiz, patron) = (carpeta.to_owned(), texto.to_lowercase());
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            recorrer(raiz, patron, ocultos, &parar, |lote| {
                if envio.send((numero, lote)).is_ok() {
                    avisar(ventana, AV_BUSQUEDA);
                }
            });
            terminada.store(true, Ordering::Relaxed);
            avisar(ventana, AV_BUSQUEDA);
        });
    }

    pub fn cancelar(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
        self.terminada.store(true, Ordering::Relaxed);
        self.numero += 1;
    }

    pub fn recibir(&mut self) -> Vec<Entrada> {
        self.llegadas.try_iter().filter(|(n, _)| *n == self.numero).flat_map(|(_, v)| v).collect()
    }

    pub fn activa(&self) -> bool {
        !self.terminada.load(Ordering::Relaxed)
    }
}

// ---------- Rutas, accesos y recientes ----------

pub enum Destino {
    Lugar(Lugar),
    Archivo(PathBuf),
}

fn con_variables(t: &str) -> String {
    let mut partes = t.split('%');
    let mut salida = partes.next().unwrap_or_default().to_owned();
    let resto: Vec<&str> = partes.collect();
    let mut i = 0;
    while i < resto.len() {
        match std::env::var(resto[i]) {
            Ok(v) if i + 1 < resto.len() => {
                salida.push_str(&v);
                salida.push_str(resto[i + 1]);
                i += 2;
            }
            _ => {
                salida.push('%');
                salida.push_str(resto[i]);
                i += 1;
            }
        }
    }
    salida
}

/// Interpreta lo que se escribe en la barra de direcciones.
pub fn resolver(texto: &str, desde: &Lugar) -> Option<Destino> {
    let texto = con_variables(texto.trim().trim_matches('"'));
    if texto.is_empty() {
        return None;
    }
    let bajo = texto.to_lowercase();
    let especial = match bajo.as_str() {
        "inicio" => Some(Lugar::Inicio),
        "galería" | "galeria" => Some(Lugar::Galeria),
        "este equipo" | "equipo" => Some(Lugar::EsteEquipo),
        "papelera" | "papelera de reciclaje" => Some(Lugar::Shell(lugar::PAPELERA.into())),
        "red" => Some(Lugar::Shell(lugar::RED.into())),
        _ => None,
    };
    if let Some(l) = especial {
        return Some(Destino::Lugar(l));
    }
    if texto.starts_with("::") || bajo.starts_with("shell:") {
        let item = lugar::elemento_shell(&texto)?;
        let parsing = lugar::nombre_shell(&item, windows::Win32::UI::Shell::SIGDN_DESKTOPABSOLUTEPARSING)?;
        return Some(Destino::Lugar(match lugar::nombre_shell(&item, windows::Win32::UI::Shell::SIGDN_FILESYSPATH) {
            Some(r) if Path::new(&r).is_dir() => Lugar::Carpeta(r.into()),
            _ if parsing.eq_ignore_ascii_case(lugar::EQUIPO) => Lugar::EsteEquipo,
            _ => Lugar::Shell(parsing),
        }));
    }
    let mut ruta = PathBuf::from(if texto.len() == 2 && texto.ends_with(':') { format!("{texto}\\") } else { texto.replace('/', "\\") });
    if ruta.is_relative()
        && let Some(base) = lugar::ruta_de_carpeta(desde)
    {
        ruta = base.join(ruta);
    }
    if ruta.is_dir() {
        // Se normaliza para que "c:\windows\" y "C:\Windows" sean el mismo sitio.
        let limpia: PathBuf = ruta.components().collect();
        return Some(Destino::Lugar(Lugar::Carpeta(limpia)));
    }
    if ruta.is_file() {
        return Some(if lugar::es_comprimido(&ruta) { Destino::Lugar(Lugar::Shell(ruta.to_string_lossy().into_owned())) } else { Destino::Archivo(ruta) });
    }
    // Un programa del sistema, como "cmd" o "notepad".
    if !texto.contains(['\\', '/']) {
        let buscado = if bajo.ends_with(".exe") { texto.clone() } else { format!("{texto}.exe") };
        let carpetas = std::env::var_os("PATH")?;
        return std::env::split_paths(&carpetas).map(|c| c.join(&buscado)).find(|r| r.is_file()).map(Destino::Archivo);
    }
    None
}

pub fn destino_de_acceso(lnk: &Path) -> Option<PathBuf> {
    unsafe {
        let acceso: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        acceso.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        let mut texto = [0u16; 1024];
        acceso.GetPath(&mut texto, std::ptr::null_mut(), 4).ok()?;
        let n = texto.iter().position(|&c| c == 0)?;
        (n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&texto[..n])))
    }
}

/// Lo agrega a los recientes de Windows.
pub fn anotar_reciente(ruta: &Path) {
    let w: Vec<u16> = ruta.as_os_str().encode_wide().chain([0]).collect();
    unsafe { SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(w.as_ptr().cast())) };
}

/// Una entrada a partir de una ruta.
pub fn entrada_para(ruta: &Path) -> Entrada {
    let nombre = ruta.file_name().map_or_else(|| lugar::nombre_visible(ruta), |n| n.to_string_lossy().into_owned());
    match std::fs::metadata(ruta) {
        Ok(m) => lugar::entrada_de(ruta.to_owned(), nombre, &m),
        Err(_) => Entrada { nombre, ruta: ruta.to_owned(), ..Default::default() },
    }
}

/// Lo último abierto en Windows, lo más nuevo primero.
pub fn recientes(cuantos: usize) -> Vec<Entrada> {
    let Some(datos) = std::env::var_os("APPDATA") else { return Vec::new() };
    let mut accesos: Vec<(u64, PathBuf)> = std::fs::read_dir(PathBuf::from(datos).join(r"Microsoft\Windows\Recent"))
        .map(|l| l.flatten().filter_map(|e| Some((e.metadata().ok().filter(|m| m.is_file())?.last_write_time(), e.path()))).filter(|(_, p)| lugar::extension(p) == "lnk").collect())
        .unwrap_or_default();
    accesos.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut vistos = HashSet::new();
    let mut v = Vec::new();
    for (cuando, lnk) in accesos.into_iter().take(cuantos * 3) {
        let Some(destino) = destino_de_acceso(&lnk) else { continue };
        // Las rutas de red se saltan: comprobar si existen puede tardar mucho.
        if destino.to_string_lossy().starts_with(r"\\") || !vistos.insert(destino.clone()) || !destino.exists() {
            continue;
        }
        let mut e = entrada_para(&destino);
        e.modificado = cuando;
        v.push(e);
        if v.len() >= cuantos {
            break;
        }
    }
    v
}

/// Fotos y videos de una carpeta y sus subcarpetas, lo más nuevo primero.
pub fn medios_de(carpeta: &Path, maximo: usize) -> Vec<Entrada> {
    let mut pendientes = vec![(carpeta.to_owned(), 0)];
    let mut v = Vec::new();
    while let Some((c, nivel)) = pendientes.pop() {
        let Ok(lista) = lugar::listar_carpeta(&c) else { continue };
        for e in lista {
            if e.carpeta {
                if nivel < 4 && !e.oculto {
                    pendientes.push((e.ruta, nivel + 1));
                }
            } else if lugar::es_imagen(&e.ruta) || lugar::es_video(&e.ruta) {
                v.push(e);
            }
        }
        if v.len() >= maximo {
            break;
        }
    }
    v.sort_by_key(|e| std::cmp::Reverse(e.modificado));
    v.truncate(maximo);
    v
}

pub fn es_texto(p: &Path) -> bool {
    matches!(
        lugar::extension(p).as_str(),
        "txt" | "log" | "md" | "ini" | "cfg" | "json" | "xml" | "csv" | "rs" | "py" | "js" | "ts" | "html" | "css" | "bat" | "cmd" | "ps1" | "sh" | "toml" | "yaml" | "yml" | "c" | "cpp" | "h" | "java" | "cs" | "srt"
    )
}

/// El principio de un archivo de texto, para la vista previa.
pub fn principio_de(p: &Path) -> String {
    use std::io::Read;
    let mut bytes = vec![0u8; 32 * 1024];
    let n = std::fs::File::open(p).and_then(|mut f| f.read(&mut bytes)).unwrap_or(0);
    bytes.truncate(n);
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(&bytes).trim_start_matches('\u{FEFF}').to_owned()
    }
}

/// Ahora, como FILETIME.
pub fn ahora() -> u64 {
    let desde_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    116_444_736_000_000_000 + (desde_1970.as_nanos() / 100) as u64
}

/// Un nombre libre en una carpeta: "nombre.ext", "nombre (2).ext"...
pub fn libre(carpeta: &Path, nombre: &str, ext: &str) -> PathBuf {
    let con = |n: &str| if ext.is_empty() { carpeta.join(n) } else { carpeta.join(format!("{n}.{ext}")) };
    let mut ruta = con(nombre);
    let mut i = 2;
    while ruta.exists() {
        ruta = con(&format!("{nombre} ({i})"));
        i += 1;
    }
    ruta
}

fn abrir_otra_ventana(ruta: Option<&Path>) {
    if let Ok(yo) = std::env::current_exe() {
        let mut c = Command::new(yo);
        if let Some(r) = ruta {
            c.arg(r);
        }
        let _ = c.spawn();
    }
}

impl Explorador {
    pub fn poner_vista(&mut self, ver: Ver) {
        if !self.es_lista() {
            return;
        }
        self.p_mut().forma.ver = ver;
        self.guardar_forma();
    }

    pub fn poner_orden(&mut self, orden: u8, ascendente: bool) {
        let forma = self.p().forma;
        self.reordenar(crate::datos::Forma { orden, ascendente, ..forma });
    }

    fn reordenar(&mut self, forma: crate::datos::Forma) {
        if !self.es_lista() {
            return;
        }
        let marcadas = self.marcadas();
        let p = self.p_mut();
        p.forma = forma;
        vista::ordenar(&mut p.entradas, forma.orden, forma.ascendente, forma.grupo, ahora());
        p.sel.marcados = p.entradas.iter().enumerate().filter(|(_, e)| marcadas.contains(&e.ruta)).map(|(i, _)| i).collect();
        p.sel.foco = p.sel.marcados.iter().min().copied();
        self.guardar_forma();
    }

    fn guardar_forma(&mut self) {
        let p = self.p();
        if matches!(p.lugar, Lugar::Busqueda(..)) {
            self.disp = None;
            return;
        }
        let (clave, forma) = (lugar::direccion(&p.lugar), p.forma);
        self.ajustes.recordar_forma(&clave, forma);
        self.ajustes.guardar();
        self.disp = None;
    }

    fn objetos(&self, rutas: &[PathBuf]) -> (Option<String>, Vec<PathBuf>) {
        (self.dentro_shell(), rutas.to_vec())
    }

    /// Ejecuta una orden de Windows (por su nombre) sobre unas rutas.
    fn verbo(&self, rutas: &[PathBuf], verbo: &'static str) -> Respuesta {
        let (dentro, rutas) = self.objetos(rutas);
        Respuesta::luego(move |v| {
            sistema::invocar(v, None, &sistema::Objetos::nuevos(dentro.as_deref(), &rutas), verbo);
        })
    }

    fn esperar_nuevas(&mut self, clase: Clase, renombrar: bool) {
        let antes = self.p().entradas.iter().map(|e| e.ruta.clone()).collect();
        self.nuevas = Some(Nuevas { antes, renombrar, clase });
    }

    fn pegar(&mut self, destino: PathBuf) -> Respuesta {
        let (archivos, cortar) = shell::archivos_del_portapapeles(self.hwnd);
        if self.carpeta_actual().as_ref() == Some(&destino) && matches!(self.p().lugar, Lugar::Carpeta(_)) {
            self.esperar_nuevas(if cortar { Clase::Movimiento(archivos.clone()) } else { Clase::Copia }, false);
        } else if cortar {
            let ahora = archivos.iter().filter_map(|a| a.file_name()).map(|n| destino.join(n)).collect();
            self.deshacer.push(Deshacer::Mover { antes: archivos.clone(), ahora });
        }
        if cortar {
            self.cortadas.clear();
        }
        Respuesta::luego(move |v| {
            if archivos.is_empty() {
                // Lo que no son archivos (de un .zip o un teléfono) lo pega Windows.
                sistema::invocar(v, Some(&destino), &sistema::Objetos::default(), "paste");
            } else {
                shell::trasladar(&archivos, &destino, cortar, v);
            }
        })
    }

    fn crear(&mut self, nombre: &'static str, ext: &'static str, contenido: &'static [u8]) -> Respuesta {
        let Some(carpeta) = self.carpeta_actual() else { return Respuesta::pintar() };
        self.esperar_nuevas(Clase::Creacion, true);
        if ext.is_empty() || contenido.is_empty() {
            let es_carpeta = ext.is_empty();
            let completo = if es_carpeta { nombre.to_owned() } else { format!("{nombre}.{ext}") };
            return Respuesta::luego(move |v| {
                shell::crear(&carpeta, &completo, es_carpeta, v);
            });
        }
        let ruta = libre(&carpeta, nombre, ext);
        let _ = std::fs::write(&ruta, contenido);
        self.refrescar();
        Respuesta::pintar()
    }

    fn comprimir(&mut self, rutas: Vec<PathBuf>) -> Respuesta {
        let Some(carpeta) = self.carpeta_actual() else { return Respuesta::pintar() };
        let Some(primera) = rutas.first() else { return Respuesta::pintar() };
        let base = primera.file_stem().map_or_else(|| "Archivo".into(), |n| n.to_string_lossy().into_owned());
        let destino = libre(&carpeta, &base, "zip");
        self.esperar_nuevas(Clase::Creacion, true);
        let ventana = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
            let mut c = Command::new(tar);
            c.creation_flags(SIN_VENTANA).arg("-a").arg("-c").arg("-f").arg(&destino);
            for r in &rutas {
                if let (Some(padre), Some(nombre)) = (r.parent(), r.file_name()) {
                    c.arg("-C").arg(padre).arg(nombre);
                }
            }
            if !c.status().is_ok_and(|s| s.success()) {
                let _ = std::fs::remove_file(&destino);
            }
            avisar(ventana, AV_TAREA);
        });
        Respuesta::pintar()
    }

    fn extraer(&mut self, zip: PathBuf) -> Respuesta {
        let (Some(carpeta), Some(nombre)) = (zip.parent(), zip.file_stem()) else { return Respuesta::pintar() };
        let destino = libre(carpeta, &nombre.to_string_lossy(), "");
        if std::fs::create_dir(&destino).is_err() {
            return Respuesta::pintar();
        }
        self.deshacer.push(Deshacer::Crear(vec![destino.clone()]));
        self.elegir = vec![destino.clone()];
        Respuesta::luego(move |v| sistema::extraer(v, &zip, &destino))
    }

    fn deshacer_ultima(&mut self) -> Respuesta {
        let Some(d) = self.deshacer.pop() else { return Respuesta::pintar() };
        match d {
            Deshacer::Renombrar { ahora, antes } => {
                self.elegir = vec![ahora.with_file_name(&antes)];
                Respuesta::luego(move |v| {
                    shell::renombrar(&ahora, &antes, v);
                })
            }
            Deshacer::Mover { antes, ahora } => {
                self.elegir = antes.clone();
                Respuesta::luego(move |v| {
                    for (de, a) in ahora.iter().zip(&antes) {
                        if let Some(carpeta) = a.parent() {
                            shell::trasladar(std::slice::from_ref(de), carpeta, true, v);
                        }
                    }
                })
            }
            Deshacer::Crear(rutas) => Respuesta::luego(move |v| {
                shell::a_la_papelera(&rutas, v);
            }),
            Deshacer::Borrar(rutas) => {
                self.elegir = rutas.clone();
                Respuesta::luego(move |v| sistema::restaurar(v, &rutas))
            }
        }
    }

    /// `objetivo` es sobre qué actúa; `v` la ventana.
    pub fn orden(&mut self, id: u32, objetivo: Objetivo, v: &Ventana) -> Respuesta {
        let rutas: Vec<PathBuf> = match &objetivo {
            Objetivo::Elementos(r) => r.clone(),
            Objetivo::Ruta(r) => vec![r.clone()],
            _ => Vec::new(),
        };
        // Las órdenes que dependen de un número.
        match id {
            cmd::LUGAR.. => {
                if let Objetivo::Lugares(l) = objetivo
                    && let Some(l) = l.get((id - cmd::LUGAR) as usize)
                {
                    self.ir(l.clone());
                }
                return Respuesta::pintar();
            }
            _ if (cmd::VER..cmd::VER + 8).contains(&id) => {
                self.poner_vista(Ver::de((id - cmd::VER) as u8));
                return Respuesta::pintar();
            }
            _ if (cmd::ORDEN..cmd::ORDEN + 4).contains(&id) => {
                let ascendente = self.p().forma.ascendente;
                self.poner_orden((id - cmd::ORDEN) as u8, ascendente);
                return Respuesta::pintar();
            }
            _ if (cmd::GRUPO..cmd::GRUPO + 5).contains(&id) => {
                let forma = self.p().forma;
                self.reordenar(crate::datos::Forma { grupo: (id - cmd::GRUPO) as u8, ..forma });
                return Respuesta::pintar();
            }
            _ => {}
        }
        // Las entradas de la lista (o la del panel) sobre las que actúa.
        let entradas: Vec<Entrada> = match &objetivo {
            Objetivo::Ruta(r) => vec![entrada_para(r)],
            _ => self.visibles().iter().filter(|e| rutas.contains(&e.ruta)).cloned().collect(),
        };
        let carpeta = self.carpeta_actual();
        match id {
            cmd::ASCENDENTE | cmd::DESCENDENTE => {
                let orden = self.p().forma.orden;
                self.poner_orden(orden, id == cmd::ASCENDENTE);
            }
            cmd::DETALLES => {
                self.ajustes.detalles = !self.ajustes.detalles;
                self.ajustes.vista_previa = false;
                self.ajustes.guardar();
            }
            cmd::PREVIA => {
                self.ajustes.vista_previa = !self.ajustes.vista_previa;
                self.ajustes.detalles = false;
                self.ajustes.guardar();
            }
            cmd::OCULTOS => {
                self.ajustes.ocultos = !self.ajustes.ocultos;
                self.ajustes.guardar();
                self.refrescar();
            }
            cmd::EXTENSIONES => {
                self.ajustes.extensiones = !self.ajustes.extensiones;
                self.ajustes.guardar();
            }
            cmd::TODO => {
                let n = self.visibles().len();
                self.p_mut().sel.todo(n);
            }
            cmd::NINGUNO => self.p_mut().sel.vaciar(),
            cmd::INVERTIR => {
                let n = self.visibles().len();
                self.p_mut().sel.invertir(n);
            }
            cmd::ACTUALIZAR => self.refrescar(),
            cmd::ABRIR => {
                if let Objetivo::Lugar(l) = &objetivo {
                    self.ir(l.clone());
                } else if let Some(e) = entradas.iter().find(|e| e.carpeta).or(entradas.first()).cloned() {
                    if e.carpeta {
                        return self.abrir_entrada(e);
                    }
                    let todos: Vec<PathBuf> = entradas.iter().map(|e| e.ruta.clone()).collect();
                    return Respuesta::luego(move |v| todos.iter().for_each(|r| shell::abrir(v, r)));
                }
            }
            cmd::ABRIR_PESTANA => {
                if let Objetivo::Lugar(l) = &objetivo {
                    self.nueva_pestana(l.clone(), false);
                }
                for e in entradas.iter().filter(|e| e.carpeta).rev() {
                    let l = self.lugar_de(e);
                    self.nueva_pestana(l, false);
                }
            }
            cmd::ABRIR_VENTANA => {
                if let Objetivo::Lugar(l) = &objetivo {
                    abrir_otra_ventana(Some(Path::new(&lugar::direccion(l))));
                }
                entradas.iter().filter(|e| e.carpeta).for_each(|e| abrir_otra_ventana(Some(&e.ruta)));
            }
            cmd::NUEVA_VENTANA => abrir_otra_ventana(carpeta.as_deref()),
            cmd::ABRIR_CON => {
                if let Some(r) = rutas.first().cloned() {
                    return Respuesta::luego(move |v| shell::abrir_con(v, &r));
                }
            }
            cmd::EDITAR => {
                if let Some(r) = rutas.first().cloned() {
                    return Respuesta::luego(move |v| shell::editar(v, &r));
                }
            }
            cmd::UBICACION => {
                if let Some(r) = rutas.first().cloned()
                    && let Some(p) = r.parent()
                {
                    self.elegir = vec![r.clone()];
                    self.ir(Lugar::Carpeta(p.to_owned()));
                }
            }
            cmd::ANCLAR | cmd::DESANCLAR => {
                // Son las órdenes de Windows: se ve igual en su Explorador.
                let lista: Vec<PathBuf> = if rutas.is_empty() { carpeta.iter().cloned().collect() } else { rutas.clone() };
                let anclar = id == cmd::ANCLAR;
                return Respuesta::luego(move |v| {
                    let objetos = sistema::Objetos::nuevos((!anclar).then_some(lugar::FRECUENTES), &lista);
                    sistema::invocar(v, None, &objetos, if anclar { "pintohome" } else { "unpinfromhome" });
                });
            }
            cmd::FAVORITO | cmd::SIN_FAVORITO => {
                for r in &rutas {
                    self.ajustes.marcar_favorito(r, id == cmd::FAVORITO);
                }
                if self.p().lugar == Lugar::Inicio {
                    self.refrescar();
                }
            }
            cmd::COPIAR | cmd::CORTAR => {
                if rutas.is_empty() {
                    return Respuesta::pintar();
                }
                let cortar = id == cmd::CORTAR;
                self.cortadas = if cortar { rutas.iter().cloned().collect() } else { HashSet::new() };
                if self.dentro_shell().is_some() {
                    return self.verbo(&rutas, if cortar { "cut" } else { "copy" });
                }
                shell::copiar_archivos(&rutas, cortar, self.hwnd);
            }
            cmd::PEGAR => {
                let destino = match &objetivo {
                    Objetivo::Ruta(r) => Some(r.clone()),
                    // Con una sola carpeta marcada, se pega dentro.
                    Objetivo::Elementos(_) if entradas.len() == 1 && entradas[0].carpeta => Some(entradas[0].ruta.clone()),
                    _ => carpeta,
                };
                if let Some(d) = destino {
                    return self.pegar(d);
                }
            }
            cmd::RENOMBRAR => {
                if let Some(i) = self.p().sel.foco.filter(|i| self.p().sel.marcados.contains(i)).or_else(|| self.p().sel.marcados.iter().min().copied()) {
                    self.empezar_nombre(i);
                }
            }
            cmd::COMPARTIR => {
                if !rutas.is_empty() {
                    return Respuesta::luego(move |v| {
                        let _ = shell::compartir(v, &rutas);
                    });
                }
            }
            cmd::ELIMINAR | cmd::BORRAR => {
                if rutas.is_empty() || matches!(self.p().lugar, Lugar::EsteEquipo) {
                    return Respuesta::pintar();
                }
                if self.dentro_shell().is_some() {
                    return self.verbo(&rutas, "delete");
                }
                let del_todo = id == cmd::BORRAR;
                if !del_todo {
                    self.deshacer.push(Deshacer::Borrar(rutas.clone()));
                }
                return Respuesta::luego(move |v| {
                    if del_todo {
                        shell::borrar_del_todo(&rutas, v);
                    } else {
                        shell::a_la_papelera(&rutas, v);
                    }
                });
            }
            cmd::NUEVA_CARPETA => return self.crear("Nueva carpeta", "", &[]),
            cmd::NUEVO_TEXTO => return self.crear("Nuevo documento de texto", "txt", &[]),
            cmd::NUEVO_BMP => return self.crear("Nueva imagen de mapa de bits", "bmp", &[]),
            // Un ZIP vacío es solo su registro de cierre.
            cmd::NUEVO_ZIP => return self.crear("Nueva carpeta comprimida", "zip", b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0"),
            cmd::NUEVO_ACCESO => {
                if let Some(c) = carpeta {
                    let ruta = libre(&c, "Nuevo acceso directo", "lnk");
                    if std::fs::write(&ruta, []).is_ok() {
                        // El asistente de Windows completa el acceso.
                        let _ = Command::new("rundll32.exe").arg(format!("appwiz.cpl,NewLinkHere {}", ruta.display())).spawn();
                    }
                }
            }
            cmd::COMPRIMIR => return self.comprimir(rutas),
            cmd::EXTRAER => {
                if let Some(z) = rutas.first().cloned() {
                    return self.extraer(z);
                }
            }
            cmd::RUTA => {
                if !rutas.is_empty() {
                    let texto = rutas.iter().map(|r| format!("\"{}\"", r.display())).collect::<Vec<_>>().join("\r\n");
                    campo::copiar(&texto, self.hwnd);
                }
            }
            cmd::FONDO => return self.verbo(&rutas, "setdesktopwallpaper"),
            cmd::GIRAR_DER => return self.verbo(&rutas, "rotate90"),
            cmd::GIRAR_IZQ => return self.verbo(&rutas, "rotate270"),
            cmd::PROPIEDADES => {
                if !rutas.is_empty() {
                    return self.verbo(&rutas, "properties");
                }
                if let Some(c) = carpeta {
                    return Respuesta::luego(move |v| shell::propiedades(v, &c));
                }
            }
            cmd::MAS_OPCIONES => {
                let (x, y) = self.punto_menu;
                return self.menu_de_windows(x, y, &objetivo, v.escala);
            }
            cmd::DESHACER => return self.deshacer_ultima(),
            cmd::TERMINAL => {
                if let Some(c) = carpeta {
                    if Command::new("wt.exe").arg("-d").arg(&c).spawn().is_err() {
                        let _ = Command::new("powershell.exe").current_dir(&c).spawn();
                    }
                }
            }
            cmd::OPCIONES => {
                let _ = Command::new("rundll32.exe").arg("shell32.dll,Options_RunDLL 0").spawn();
            }
            cmd::RESTAURAR => {
                if !rutas.is_empty() {
                    return self.verbo(&rutas, "undelete");
                }
                // Sin selección son todos: como en Windows, primero pregunta.
                let todas: Vec<PathBuf> = self.p().entradas.iter().map(|e| e.ruta.clone()).collect();
                if !todas.is_empty() {
                    return Respuesta::luego(move |v| {
                        if shell::preguntar(v, "Papelera de reciclaje", "¿Restaurar todos los elementos?", "Volverán a las carpetas de donde se borraron.", "Restaurar") {
                            sistema::invocar(v, None, &sistema::Objetos::nuevos(Some(lugar::PAPELERA), &todas), "undelete");
                        }
                    });
                }
            }
            cmd::VACIAR => {
                return Respuesta::luego(|v| unsafe {
                    let _ = SHEmptyRecycleBinW(Some(v), PCWSTR::null(), 0);
                });
            }
            cmd::CERRAR_PESTANA => {
                if let Objetivo::Pestana(i) = objetivo {
                    return self.cerrar_pestana(i);
                }
            }
            cmd::CERRAR_OTRAS => {
                if let Objetivo::Pestana(i) = objetivo
                    && i < self.pestanas.len()
                {
                    self.cambiar_pestana(i);
                    let queda = self.pestanas.swap_remove(self.actual);
                    self.pestanas = vec![queda];
                    self.actual = 0;
                }
            }
            cmd::DUPLICAR => {
                if let Objetivo::Pestana(i) = objetivo
                    && let Some(l) = self.pestanas.get(i).map(|p| p.lugar.clone())
                {
                    self.cambiar_pestana(i);
                    self.nueva_pestana(l, true);
                }
            }
            _ => {}
        }
        Respuesta::pintar()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn busqueda_con_comodines() {
        assert!(coincide("informe final.docx", "final"));
        assert!(coincide("informe final.docx", "*.docx"));
        assert!(coincide("foto12.jpg", "foto??.*"));
        assert!(!coincide("foto1.jpg", "*.png"));
    }

    #[test]
    fn variables_en_la_direccion() {
        let v = std::env::var("SystemRoot").unwrap();
        assert_eq!(con_variables(r"%SystemRoot%\System32"), format!(r"{v}\System32"));
        assert_eq!(con_variables("100% seguro"), "100% seguro");
    }
}
