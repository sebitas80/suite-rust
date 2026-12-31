//! La sección Sistema.
use crate::cambios::{self, Raiz};
use crate::filas::*;
use crate::{audio, energia, pantalla};
use kit::shell;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

const CV: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const AVANZADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const NOTIFICACIONES: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const ALMACEN: &str = r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy";

fn equipo(ruta: &str, nombre: &str) -> String {
    cambios::leer_texto(Raiz::Equipo, ruta, nombre).unwrap_or_default().trim().to_string()
}

pub fn nombre_del_equipo() -> String {
    let mut n = [0u16; 256];
    let mut largo = n.len() as u32;
    unsafe {
        let _ = GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(n.as_mut_ptr())), &mut largo);
    }
    String::from_utf16_lossy(&n[..largo as usize])
}

fn compilacion() -> (u32, u32) {
    let b = equipo(CV, "CurrentBuild").parse().unwrap_or(0);
    (b, cambios::leer_u32(Raiz::Equipo, CV, "UBR").unwrap_or(0))
}

/// "Windows 11 Pro": el registro sigue diciendo 10 en Windows 11.
pub fn edicion() -> String {
    let n = equipo(CV, "ProductName");
    if compilacion().0 >= 22000 { n.replace("Windows 10", "Windows 11") } else { n }
}

fn modelo() -> String {
    let ruta = r"SYSTEM\CurrentControlSet\Control\SystemInformation";
    let m = format!("{} {}", equipo(ruta, "SystemManufacturer"), equipo(ruta, "SystemProductName"));
    m.replace("System manufacturer System Product Name", "PC de escritorio").replace("To Be Filled By O.E.M.", "").trim().to_string()
}

fn procesador() -> String {
    equipo(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
}

fn memoria() -> String {
    let mut kb = 0u64;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        let _ = GetPhysicallyInstalledSystemMemory(&mut kb);
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    let gib = |b: u64| format!("{:.1} GB", b as f64 / f64::from(1 << 30)).replace('.', ",").replace(",0 GB", " GB");
    format!("{} ({} utilizable)", gib(kb * 1024), gib(m.ullTotalPhys))
}

/// Lo de arriba de la portada.
pub fn resumen() -> Vec<Fila> {
    vec![
        valor('\u{E7F8}', nombre_del_equipo(), modelo()),
        crate::filas::pagina('\u{E946}', edicion(), format!("{} · {}", procesador(), memoria()), "sistema/acercade"),
        crate::filas::pagina('\u{E895}', "Windows Update", "Buscar actualizaciones", "update"),
    ]
}

pub fn pagina(id: &str) -> Vec<Fila> {
    match id {
        "sistema" => vec![
            original('\u{E708}', "Concentración", "Sesiones de concentración y no molestar", "ms-settings:quiethours"),
            original('\u{E90F}', "Solucionar problemas", "Solucionadores recomendados y otros", "ms-settings:troubleshoot"),
            original('\u{E8AF}', "Proyectar en este equipo", "Permisos, PIN, detectabilidad", "ms-settings:project"),
            original('\u{E8AF}', "Escritorio remoto", "Conectarse a este equipo desde otro", "ms-settings:remotedesktop"),
        ],
        "sistema/pantalla" => pantalla::pagina(),
        "sistema/sonido" => audio::pagina(),
        "sistema/sonido/mezclador" => audio::mezclador(),
        "sistema/notificaciones" => notificaciones(),
        "sistema/energia" => energia::pagina(),
        "sistema/almacenamiento" => almacenamiento(),
        "sistema/compartir" => vec![
            reg_lista('\u{E72D}', "Uso compartido cercano", "Con quién se puede compartir", r"Software\Microsoft\Windows\CurrentVersion\CDP", "CdpSessionUserAuthzPolicy", 0, &[("Desactivado", 0), ("Solo mis dispositivos", 1), ("Todos los que estén cerca", 2)], "Policy"),
            original('\u{E8B7}', "Guardar los archivos recibidos en", "La carpeta de descargas, si no se cambia", "ms-settings:crossdevice"),
        ],
        "sistema/multitarea" => multitarea(),
        "sistema/programadores" => programadores(),
        "sistema/activacion" => vec![
            valor('\u{E73E}', "Edición", edicion()),
            valor('\u{E8D7}', "Id. del producto", equipo(CV, "ProductId")),
            original('\u{E73E}', "Estado de activación", "Ver y solucionar la activación", "ms-settings:activation"),
            boton('\u{E8D7}', "Cambiar la clave de producto", "Abre el asistente de Windows", "Cambiar", || {
                cambios::abrir_programa("slui.exe", "3");
            }),
        ],
        "sistema/recuperacion" => recuperacion(),
        "sistema/portapapeles" => portapapeles(),
        "sistema/acercade" => acerca_de(),
        _ => Vec::new(),
    }
}

/// De una clave de notificaciones de una app, un nombre que se entienda.
pub fn nombre_de_clave(clave: &str) -> String {
    let c = clave.split('!').next().unwrap_or(clave);
    let c = c.rsplit('\\').next().unwrap_or(c);
    let c = c.split('_').next().unwrap_or(c);
    let c = c.strip_suffix(".exe").unwrap_or(c);
    // Fuera los prefijos y los códigos de editor como "5319275A".
    let relleno = |p: &str| ["Microsoft", "Windows", "com", "org", "io", "gg", "net", "app"].contains(&p) || (p.len() >= 6 && p.chars().all(|c| c.is_ascii_hexdigit()));
    let partes: Vec<&str> = c.split('.').filter(|p| !relleno(p)).collect();
    if partes.is_empty() { c.to_string() } else { partes.join(" ") }
}

fn nombre_de_app(clave: &str) -> String {
    crate::apps::nombre_visible(clave).or_else(|| crate::apps::nombre_visible(&format!("{clave}!App"))).unwrap_or_else(|| nombre_de_clave(clave))
}

fn notificaciones() -> Vec<Fila> {
    let todas = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
    let mut f = vec![
        reg_avisa('\u{EA8F}', "Notificaciones", "Avisos de aplicaciones y otros remitentes", todas, "ToastEnabled", true, "Policy"),
        reg('\u{E767}', "Permitir que las notificaciones reproduzcan sonidos", "", NOTIFICACIONES, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND", true),
        reg('\u{E72E}', "Mostrar notificaciones en la pantalla de bloqueo", "", NOTIFICACIONES, "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK", true),
        reg('\u{E717}', "Mostrar recordatorios y llamadas en la pantalla de bloqueo", "", NOTIFICACIONES, "NOC_GLOBAL_SETTING_ALLOW_CRITICAL_TOASTS_ABOVE_LOCK", true),
        original('\u{E708}', "No molestar", "Reglas automáticas y prioridades", "ms-settings:notifications"),
        grupo("Notificaciones de cada aplicación"),
    ];
    let mut apps = cambios::subclaves(Raiz::Usuario, NOTIFICACIONES);
    apps.retain(|a| !a.starts_with("Windows.SystemToast"));
    let mut apps: Vec<(String, String)> = apps.into_iter().map(|a| (nombre_de_app(&a), a)).collect();
    apps.sort_by_key(|a| a.0.to_lowercase());
    for (nombre, a) in apps {
        let ruta = format!(r"{NOTIFICACIONES}\{a}");
        let si = cambios::leer_u32(Raiz::Usuario, &ruta, "Enabled").is_none_or(|v| v != 0);
        f.push(interruptor('\u{ECAA}', nombre, "", si, move |si| {
            cambios::poner_u32(Raiz::Usuario, &ruta, "Enabled", u32::from(si));
        }));
    }
    f
}

fn tamano(b: u64) -> String {
    let (v, u) = if b >= 1 << 40 { (b as f64 / (1u64 << 40) as f64, "TB") } else if b >= 1 << 30 { (b as f64 / f64::from(1 << 30), "GB") } else { (b as f64 / f64::from(1 << 20), "MB") };
    format!("{v:.1} {u}").replace('.', ",")
}

/// Cuánto ocupa una carpeta, sin meterse en enlaces y con un tope de archivos.
fn peso(carpeta: &std::path::Path, cupo: &mut u32) -> u64 {
    let Ok(lista) = std::fs::read_dir(carpeta) else { return 0 };
    let mut total = 0;
    for e in lista.flatten() {
        if *cupo == 0 {
            break;
        }
        *cupo -= 1;
        match e.file_type() {
            Ok(t) if t.is_dir() => total += peso(&e.path(), cupo),
            Ok(t) if t.is_file() => total += e.metadata().map_or(0, |m| m.len()),
            _ => {}
        }
    }
    total
}

fn almacenamiento() -> Vec<Fila> {
    let mut f = Vec::new();
    let unidades = unsafe { GetLogicalDrives() };
    for i in 0..26u8 {
        if unidades & (1 << i) == 0 {
            continue;
        }
        let letra = (b'A' + i) as char;
        let raiz = HSTRING::from(format!("{letra}:\\"));
        // Solo discos (fijos o de quitar); las de red y los CD pueden tardar.
        let tipo = unsafe { GetDriveTypeW(&raiz) };
        if tipo != 3 && tipo != 2 {
            continue;
        }
        let (mut total, mut libre) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(&raiz, None, Some(&mut total), Some(&mut libre)) }.is_err() || total == 0 {
            continue;
        }
        let mut etiqueta = [0u16; 64];
        let _ = unsafe { GetVolumeInformationW(&raiz, Some(&mut etiqueta), None, None, None, None) };
        let nombre = String::from_utf16_lossy(&etiqueta).trim_end_matches('\0').to_string();
        let nombre = if nombre.is_empty() { "Disco local".to_string() } else { nombre };
        f.push(barra('\u{EDA2}', format!("{nombre} ({letra}:)"), format!("{} libres", tamano(libre)), 1.0 - libre as f32 / total as f32, format!("{} de {}", tamano(total - libre), tamano(total))));
    }
    f.push(grupo("Limpiar"));
    let mut cupo = 20_000;
    let temporales = peso(&std::env::temp_dir(), &mut cupo);
    f.push(boton('\u{E74D}', "Archivos temporales", format!("{}{} en la carpeta temporal", if cupo == 0 { "Más de " } else { "" }, tamano(temporales)), "Liberador de espacio", || {
        cambios::abrir_programa("cleanmgr.exe", "");
    }));
    let mut papelera = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = SHQueryRecycleBinW(PCWSTR::null(), &mut papelera);
    }
    let (bytes, cuantos) = (papelera.i64Size, papelera.i64NumItems);
    f.push(boton('\u{E74D}', "Papelera de reciclaje", format!("{cuantos} elementos, {}", tamano(bytes as u64)), "Vaciar", move || {
        if cuantos > 0 && shell::preguntar(crate::hwnd(), "Configuración", "¿Vaciar la papelera de reciclaje?", "Lo que tiene se borra para siempre.", "Vaciar") {
            cambios::aplicar("papelera", "vaciada", || unsafe { SHEmptyRecycleBinW(Some(crate::hwnd()), PCWSTR::null(), 1).is_ok() });
        }
    }));
    f.push(grupo("Sensor de almacenamiento"));
    f.push(reg('\u{E9D9}', "Sensor de almacenamiento", "Libera espacio solo, borrando lo que no se necesita", ALMACEN, "01", false));
    f.push(reg_lista('\u{E823}', "Ejecutar el sensor", "", ALMACEN, "2048", 0, &[("Cuando quede poco espacio", 0), ("Todos los días", 1), ("Todas las semanas", 7), ("Todos los meses", 30)], ""));
    f.push(reg('\u{E74D}', "Borrar archivos temporales que las apps no usan", "", ALMACEN, "04", true));
    f.push(reg_lista('\u{E74D}', "Vaciar de la papelera lo que lleve ahí", "", ALMACEN, "256", 30, &[("Nunca", 0), ("1 día", 1), ("14 días", 14), ("30 días", 30), ("60 días", 60)], ""));
    f.push(reg_lista('\u{E896}', "Borrar de Descargas lo que no se abrió en", "", ALMACEN, "512", 0, &[("Nunca", 0), ("1 día", 1), ("14 días", 14), ("30 días", 30), ("60 días", 60)], ""));
    f.push(original('\u{EDA2}', "Qué ocupa el espacio y más opciones", "Categorías, unidades nuevas, dónde se guarda", "ms-settings:storagesense"));
    f
}

fn multitarea() -> Vec<Fila> {
    let acoplar = cambios::spi_numero(SPI_GETWINARRANGING) != 0;
    let mut f = vec![
        interruptor('\u{E7C4}', "Acoplar ventanas", "Acomodar las ventanas al arrastrarlas a los bordes", acoplar, |si| {
            cambios::spi_poner(SPI_SETWINARRANGING, 0, usize::from(si), u32::from(si));
        }),
        reg('\u{E7C4}', "Sugerir qué poner al lado al acoplar", "", AVANZADO, "SnapAssist", true),
        reg('\u{E7C4}', "Mostrar diseños al pasar sobre maximizar", "", AVANZADO, "EnableSnapAssistFlyout", true),
        reg('\u{E7C4}', "Mostrar diseños al arrastrar arriba de la pantalla", "", AVANZADO, "EnableSnapBar", true),
    ];
    f.push(reg_con('\u{E8CB}', "Agitar la barra de título minimiza las demás", "", AVANZADO, "DisallowShaking", (0, 1), false, ""));
    f.push(reg_lista('\u{E8A9}', "Pestañas de Edge en Alt+Tab", "", AVANZADO, "MultiTaskingAltTabFilter", 2, &[("Las 20 más recientes", 0), ("Las 5 más recientes", 1), ("Las 3 más recientes", 2), ("Ninguna", 3)], ""));
    f.push(grupo("Escritorios"));
    f.push(reg_lista('\u{E737}', "En la barra de tareas, ver las ventanas de", "", AVANZADO, "VirtualDesktopTaskbarFilter", 1, &[("Todos los escritorios", 0), ("El escritorio actual", 1)], "TraySettings"));
    f.push(reg_lista('\u{E737}', "Con Alt+Tab, ver las ventanas de", "", AVANZADO, "VirtualDesktopAltTabFilter", 1, &[("Todos los escritorios", 0), ("El escritorio actual", 1)], ""));
    f
}

fn programadores() -> Vec<Fila> {
    let consola = r"Console\%%Startup";
    let actual = cambios::leer_texto(Raiz::Usuario, consola, "DelegationConsole").unwrap_or_default();
    // (consola, terminal) de cada opción.
    const TERMINALES: [(&str, &str, &str); 3] = [
        ("Que decida Windows", "{00000000-0000-0000-0000-000000000000}", "{00000000-0000-0000-0000-000000000000}"),
        ("Host de consola de Windows", "{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}", "{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}"),
        ("Windows Terminal", "{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}", "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}"),
    ];
    let elegida = TERMINALES.iter().position(|t| t.1.eq_ignore_ascii_case(&actual)).or(Some(0));
    let politica = r"Software\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell";
    let scripts = cambios::leer_texto(Raiz::Usuario, politica, "ExecutionPolicy").unwrap_or_default();
    vec![
        reg_equipo('\u{EC7A}', "Modo de programador", "Instalar apps de cualquier origen", r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "AllowDevelopmentWithoutDevLicense", (1, 0), false),
        reg('\u{E711}', "Finalizar tarea desde la barra de tareas", "Suma \"Finalizar tarea\" al menú de cada app", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", false),
        lista('\u{E756}', "Terminal", "La que se usa para las aplicaciones de consola", TERMINALES.iter().map(|t| t.0.to_string()).collect(), elegida, move |i| {
            cambios::poner_texto(Raiz::Usuario, consola, "DelegationConsole", TERMINALES[i].1);
            cambios::poner_texto(Raiz::Usuario, consola, "DelegationTerminal", TERMINALES[i].2);
        }),
        grupo("Explorador de archivos"),
        reg_con('\u{E8A5}', "Mostrar las extensiones de los archivos", "", AVANZADO, "HideFileExt", (0, 1), false, ""),
        reg_con('\u{E8B7}', "Mostrar archivos y carpetas ocultos", "", AVANZADO, "Hidden", (1, 2), false, ""),
        reg('\u{E7BA}', "Mostrar los archivos protegidos del sistema", "No conviene: se puede romper Windows", AVANZADO, "ShowSuperHidden", false),
        reg('\u{E8B7}', "Mostrar la ruta completa en la barra de título", "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState", "FullPath", false),
        grupo("Sistema"),
        reg_equipo('\u{E8B7}', "Permitir rutas de más de 260 letras", "", r"SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", (1, 0), false),
        reg_equipo('\u{E756}', "Sudo", "Ejecutar un comando como administrador desde una consola", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo", "Enabled", (3, 0), false),
        interruptor('\u{E756}', "Permitir scripts de PowerShell locales", "La directiva de ejecución para tu usuario (RemoteSigned)", scripts.eq_ignore_ascii_case("RemoteSigned") || scripts.eq_ignore_ascii_case("Unrestricted"), move |si| {
            cambios::poner_texto(Raiz::Usuario, politica, "ExecutionPolicy", if si { "RemoteSigned" } else { "Restricted" });
        }),
        original('\u{EC7A}', "Portal de dispositivos y detección", "", "ms-settings:developers"),
    ]
}

fn recuperacion() -> Vec<Fila> {
    vec![
        original('\u{E72C}', "Restablecer este equipo", "Reinstalar Windows conservando o no tus archivos", "ms-settings:recovery"),
        boton('\u{E7E8}', "Inicio avanzado", "Reinicia para arrancar desde un disco, reparar o cambiar el firmware", "Reiniciar ahora", || {
            if shell::preguntar(crate::hwnd(), "Configuración", "¿Reiniciar en el inicio avanzado?", "Guardá tu trabajo: el equipo se reinicia enseguida.", "Reiniciar") {
                cambios::abrir_programa("shutdown.exe", "/r /o /t 0");
            }
        }),
        boton('\u{E81C}', "Restaurar sistema", "Volver a un punto de restauración", "Abrir", || {
            cambios::abrir_programa("rstrui.exe", "");
        }),
        boton('\u{E74E}', "Puntos de restauración", "Crear uno o cambiar cuánto ocupan", "Abrir", || {
            cambios::abrir_programa("SystemPropertiesProtection.exe", "");
        }),
        boton('\u{E8CB}', "Volver a la versión anterior de Windows", "Disponible unos días después de actualizar", "Abrir", || {
            cambios::abrir_programa("ms-settings:recovery", "");
        }),
    ]
}

fn portapapeles() -> Vec<Fila> {
    let ruta = r"Software\Microsoft\Clipboard";
    let sincronizar = cambios::leer_u32(Raiz::Usuario, ruta, "EnableCloudClipboard") == Some(1);
    vec![
        reg('\u{E81C}', "Historial del portapapeles", "Guarda varias cosas copiadas; se ven con Windows+V", ruta, "EnableClipboardHistory", false),
        interruptor('\u{E753}', "Sincronizar entre tus dispositivos", "Con la misma cuenta", sincronizar, move |si| {
            cambios::poner_u32(Raiz::Usuario, ruta, "EnableCloudClipboard", u32::from(si));
            cambios::poner_u32(Raiz::Usuario, ruta, "CloudClipboardAutomaticUpload", u32::from(si));
        }),
        boton('\u{E74D}', "Borrar los datos del portapapeles", "Todo menos lo que hayas fijado", "Borrar", || {
            cambios::aplicar("portapapeles", "historial borrado", || windows::ApplicationModel::DataTransfer::Clipboard::ClearHistory().unwrap_or(false));
        }),
    ]
}

fn acerca_de() -> Vec<Fila> {
    let (b, ubr) = compilacion();
    let instalado = cambios::leer_u32(Raiz::Equipo, CV, "InstallDate").map(|s| crate::tiempo::fecha_de_unix(i64::from(s))).unwrap_or_default();
    let mut info = SYSTEM_INFO::default();
    unsafe { GetNativeSystemInfo(&mut info) };
    let arquitectura = match unsafe { info.Anonymous.Anonymous.wProcessorArchitecture } {
        PROCESSOR_ARCHITECTURE_ARM64 => "Sistema operativo de 64 bits, procesador ARM",
        PROCESSOR_ARCHITECTURE_AMD64 => "Sistema operativo de 64 bits, procesador x64",
        _ => "Sistema operativo de 32 bits",
    };
    let digitalizador = unsafe { GetSystemMetrics(SM_DIGITIZER) } as u32;
    let toques = unsafe { GetSystemMetrics(SM_MAXIMUMTOUCHES) };
    let tacto = if digitalizador & 0x80 == 0 {
        "Sin entrada táctil ni de lápiz".to_string()
    } else if toques > 0 {
        format!("Entrada táctil con {toques} puntos")
    } else {
        "Entrada de lápiz".to_string()
    };
    let datos: Vec<(&str, String)> = vec![
        ("Nombre del dispositivo", nombre_del_equipo()),
        ("Modelo", modelo()),
        ("Procesador", procesador()),
        ("RAM instalada", memoria()),
        ("Gráficos", pantalla::adaptadores().join(", ")),
        ("Id. de dispositivo", equipo(r"SOFTWARE\Microsoft\SQMClient", "MachineId").trim_matches(['{', '}']).to_string()),
        ("Id. del producto", equipo(CV, "ProductId")),
        ("Tipo de sistema", arquitectura.to_string()),
        ("Lápiz y entrada táctil", tacto),
    ];
    let windows: Vec<(&str, String)> = vec![("Edición", edicion()), ("Versión", equipo(CV, "DisplayVersion")), ("Instalado el", instalado), ("Compilación del sistema operativo", format!("{b}.{ubr}"))];
    let copiar = datos.iter().chain(&windows).map(|(k, v)| format!("{k}\t{v}")).collect::<Vec<_>>().join("\r\n");
    let mut f = vec![grupo("Especificaciones del dispositivo")];
    f.extend(datos.into_iter().map(|(k, v)| valor('\u{E946}', k, v)));
    f.push(boton('\u{E8C8}', "Copiar las especificaciones", "", "Copiar", move || {
        cambios::aplicar("portapapeles", "especificaciones", || {
            kit::campo::copiar(&copiar, crate::hwnd());
            true
        });
    }));
    f.push(boton('\u{E8AC}', "Cambiar el nombre de este equipo", "Pide permiso y hay que reiniciar", "Cambiar nombre", || {
        cambios::abrir_programa("SystemPropertiesComputerName.exe", "");
    }));
    f.push(grupo("Especificaciones de Windows"));
    f.extend(windows.into_iter().map(|(k, v)| valor('\u{E782}', k, v)));
    f.push(grupo("Relacionado"));
    f.push(boton('\u{E950}', "Administrador de dispositivos", "", "Abrir", || {
        cambios::abrir_programa("devmgmt.msc", "");
    }));
    f.push(boton('\u{E713}', "Configuración avanzada del sistema", "Variables de entorno, rendimiento, perfiles", "Abrir", || {
        cambios::abrir_programa("SystemPropertiesAdvanced.exe", "");
    }));
    f
}
