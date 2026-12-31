//! Privacidad y seguridad: seguridad de Windows, datos que se comparten y permisos de las apps.
use crate::cambios::{self, Raiz};
use crate::filas::*;

const PERMISOS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const CONTENIDO: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const BUSQUEDA: &str = r"Software\Microsoft\Windows\CurrentVersion\SearchSettings";
const ENTRADA: &str = r"Software\Microsoft\InputPersonalization";

/// (clave de Windows, nombre, icono)
const LISTA: [(&str, &str, char); 22] = [
    ("location", "Ubicación", '\u{E81D}'),
    ("webcam", "Cámara", '\u{E722}'),
    ("microphone", "Micrófono", '\u{E720}'),
    ("userNotificationListener", "Notificaciones", '\u{EA8F}'),
    ("userAccountInformation", "Información de la cuenta", '\u{E77B}'),
    ("contacts", "Contactos", '\u{E77B}'),
    ("appointments", "Calendario", '\u{E787}'),
    ("phoneCall", "Llamadas", '\u{E717}'),
    ("phoneCallHistory", "Historial de llamadas", '\u{E81C}'),
    ("email", "Correo", '\u{E715}'),
    ("userDataTasks", "Tareas", '\u{E73E}'),
    ("chat", "Mensajes", '\u{E8BD}'),
    ("radios", "Radios", '\u{E701}'),
    ("bluetoothSync", "Otros dispositivos", '\u{E702}'),
    ("appDiagnostics", "Diagnóstico de aplicaciones", '\u{E9D9}'),
    ("documentsLibrary", "Documentos", '\u{E8A5}'),
    ("downloadsFolder", "Carpeta Descargas", '\u{E896}'),
    ("musicLibrary", "Biblioteca de música", '\u{E8D6}'),
    ("picturesLibrary", "Imágenes", '\u{EB9F}'),
    ("videosLibrary", "Videos", '\u{E714}'),
    ("broadFileSystemAccess", "Sistema de archivos", '\u{E8B7}'),
    ("graphicsCaptureProgrammatic", "Capturas de pantalla", '\u{E7F4}'),
];

pub fn nombre_de_permiso(clave: &str) -> &'static str {
    LISTA.iter().find(|p| p.0 == clave).map_or("Permiso", |p| p.1)
}

pub fn pagina(id: &str) -> Vec<Fila> {
    if let Some(p) = id.strip_prefix("privacidad/permisos/") {
        return un_permiso(p);
    }
    match id {
        "privacidad" => vec![
            original('\u{E72E}', "Buscar mi dispositivo", "Ver dónde está si se pierde", "ms-settings:findmydevice"),
            original('\u{E72E}', "Cifrado del dispositivo", "Proteger los archivos del disco", "ms-settings:deviceencryption"),
        ],
        "privacidad/seguridad" => seguridad(),
        "privacidad/general" => general(),
        "privacidad/voz" => vec![
            reg('\u{E720}', "Reconocimiento de voz en línea", "Para dictar y hablar con las aplicaciones", r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", false),
            original('\u{E946}', "Qué se envía", "", "ms-settings:privacy-speech"),
        ],
        "privacidad/entrada" => entrada(),
        "privacidad/diagnostico" => diagnostico(),
        "privacidad/actividad" => vec![
            reg_equipo('\u{E81C}', "Guardar el historial de actividades", "Lo que hacés en este equipo", r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", (1, 0), true),
            original('\u{E74D}', "Borrar el historial de actividades", "", "ms-settings:privacy-activityhistory"),
        ],
        "privacidad/busqueda" => busqueda(),
        "privacidad/permisos" => LISTA.iter().map(|p| {
            let si = global(p.0);
            crate::filas::pagina(p.2, p.1, if si { "Permitido" } else { "Bloqueado" }, format!("privacidad/permisos/{}", p.0))
        }).collect(),
        _ => Vec::new(),
    }
}

fn seguridad() -> Vec<Fila> {
    let abrir = |icono: char, titulo: &str, detalle: &str, pagina: &'static str| {
        boton(icono, titulo, detalle, "Abrir", move || {
            cambios::abrir_programa(&format!("windowsdefender://{pagina}"), "");
        })
    };
    vec![
        abrir('\u{EA18}', "Protección contra virus y amenazas", "Analizar el equipo y ver amenazas", "threat"),
        abrir('\u{E77B}', "Protección de cuentas", "Windows Hello y bloqueo dinámico", "account"),
        abrir('\u{E839}', "Firewall y protección de red", "Quién puede entrar y salir", "network"),
        abrir('\u{E71D}', "Control de aplicaciones y navegador", "SmartScreen y protección basada en reputación", "appbrowser"),
        abrir('\u{E950}', "Seguridad del dispositivo", "Aislamiento del núcleo y chip de seguridad", "devicesecurity"),
        abrir('\u{E95E}', "Rendimiento y estado del dispositivo", "", "perfhealth"),
        boton('\u{E839}', "Aplicaciones permitidas por el firewall", "La ventana clásica", "Abrir", || {
            cambios::abrir_programa("control.exe", "firewall.cpl");
        }),
        boton('\u{E72E}', "Certificados del usuario", "", "Abrir", || {
            cambios::abrir_programa("certmgr.msc", "");
        }),
    ]
}

fn general() -> Vec<Fila> {
    let idioma_oculto = cambios::leer_u32(Raiz::Usuario, r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut") == Some(1);
    let sugerencias = cambios::leer_u32(Raiz::Usuario, CONTENIDO, "SubscribedContent-338393Enabled") != Some(0);
    vec![
        reg('\u{E8FB}', "Anuncios personalizados con el id. de publicidad", "Para que las apps muestren anuncios según tu actividad", r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", false),
        interruptor('\u{E774}', "Que los sitios web vean tu lista de idiomas", "Para mostrar contenido en tu idioma", !idioma_oculto, |si| {
            cambios::poner_u32(Raiz::Usuario, r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", u32::from(!si));
        }),
        reg('\u{E8A9}', "Que Windows siga qué aplicaciones abrís", "Para mejorar Inicio y la búsqueda", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", true),
        interruptor('\u{E946}', "Mostrar contenido sugerido en la Configuración", "", sugerencias, |si| {
            for n in ["SubscribedContent-338393Enabled", "SubscribedContent-353694Enabled", "SubscribedContent-353696Enabled"] {
                cambios::poner_u32(Raiz::Usuario, CONTENIDO, n, u32::from(si));
            }
        }),
        reg('\u{E82F}', "Sugerencias y consejos al usar Windows", "", CONTENIDO, "SubscribedContent-338389Enabled", true),
        reg('\u{E82F}', "Mostrar la bienvenida después de actualizar", "", CONTENIDO, "SubscribedContent-310093Enabled", true),
        reg('\u{E8FB}', "Sugerir formas de terminar de configurar el equipo", "", r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", true),
        reg('\u{E71D}', "Instalar solas las aplicaciones sugeridas", "", CONTENIDO, "SilentInstalledAppsEnabled", true),
    ]
}

fn entrada() -> Vec<Fila> {
    let si = cambios::leer_u32(Raiz::Usuario, ENTRADA, "RestrictImplicitInkCollection") != Some(1);
    vec![
        interruptor('\u{EDFB}', "Diccionario personal de escritura a mano y teclado", "Las palabras que usás, para sugerirlas mejor", si, |si| {
            cambios::poner_u32(Raiz::Usuario, ENTRADA, "RestrictImplicitInkCollection", u32::from(!si));
            cambios::poner_u32(Raiz::Usuario, ENTRADA, "RestrictImplicitTextCollection", u32::from(!si));
            cambios::poner_u32(Raiz::Usuario, &format!(r"{ENTRADA}\TrainedDataStore"), "HarvestContacts", u32::from(si));
            cambios::poner_u32(Raiz::Usuario, r"Software\Microsoft\Personalization\Settings", "AcceptedPrivacyPolicy", u32::from(si));
        }),
        reg('\u{E9D9}', "Mejorar el reconocimiento con lo que escribís", "Enviar datos a Microsoft", r"Software\Microsoft\Input\TIPC", "Enabled", false),
    ]
}

fn diagnostico() -> Vec<Fila> {
    let directiva = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";
    let nivel = cambios::leer_u32(Raiz::Equipo, directiva, "AllowTelemetry").unwrap_or(1);
    vec![
        interruptor('\u{E9D9}', "Enviar datos de diagnóstico opcionales", "Además de los obligatorios (pide permiso de administrador)", nivel == 3, move |si| {
            cambios::poner_u32(Raiz::Equipo, directiva, "AllowTelemetry", if si { 3 } else { 1 });
        }),
        reg('\u{E8FB}', "Experiencias personalizadas", "Consejos y anuncios según los datos de diagnóstico", r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", false),
        reg_lista('\u{ED15}', "Frecuencia de las preguntas de Windows", "Cada cuánto pide tu opinión", r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", u32::MAX, &[("Que decida Windows", u32::MAX), ("Nunca", 0), ("Una vez", 1)], ""),
        boton('\u{E8A5}', "Visor de datos de diagnóstico", "Ver lo que se envía", "Abrir", || {
            cambios::abrir_programa("ms-settings:privacy-feedback", "");
        }),
        original('\u{E74D}', "Borrar los datos de diagnóstico", "", "ms-settings:privacy-feedback"),
    ]
}

fn busqueda() -> Vec<Fila> {
    vec![
        reg_lista('\u{E72E}', "SafeSearch", "Filtrar contenido para adultos en los resultados web", BUSQUEDA, "SafeSearchMode", 1, &[("Estricto", 2), ("Moderado", 1), ("Desactivado", 0)], ""),
        reg('\u{E753}', "Buscar en la nube con la cuenta de Microsoft", "", BUSQUEDA, "IsMSACloudSearchEnabled", true),
        reg('\u{E753}', "Buscar en la nube con la cuenta del trabajo o escuela", "", BUSQUEDA, "IsAADCloudSearchEnabled", true),
        reg('\u{E81C}', "Historial de búsqueda en este dispositivo", "", BUSQUEDA, "IsDeviceSearchHistoryEnabled", true),
        reg('\u{E82F}', "Mostrar destacados de búsqueda", "Lo del día en el cuadro de búsqueda", BUSQUEDA, "IsDynamicSearchBoxEnabled", true),
        original('\u{E721}', "Qué carpetas se buscan", "Indexación de archivos", "ms-settings:cortana-windowssearch"),
    ]
}

// ---------- permisos ----------

fn permitido(raiz: Raiz, ruta: &str) -> bool {
    cambios::leer_texto(raiz, ruta, "Value").is_none_or(|v| v != "Deny")
}

fn global(permiso: &str) -> bool {
    let r = format!(r"{PERMISOS}\{permiso}");
    permitido(Raiz::Usuario, &r) && permitido(Raiz::Equipo, &r)
}

fn interruptor_de_permiso(icono: char, titulo: impl Into<String>, detalle: impl Into<String>, raiz: Raiz, ruta: String) -> Fila {
    let si = permitido(raiz, &ruta);
    interruptor(icono, titulo, detalle, si, move |si| {
        cambios::poner_texto(raiz, &ruta, "Value", if si { "Allow" } else { "Deny" });
    })
}

/// De `Microsoft.WindowsCamera_8wekyb3d8bbwe` o `C:#...#app.exe`, un nombre que se entienda.
pub fn nombre_de_app(clave: &str) -> String {
    if clave.contains('#') {
        return clave.rsplit('#').next().unwrap_or(clave).trim_end_matches(".exe").to_string();
    }
    let paquete = clave.split('_').next().unwrap_or(clave);
    let sin = paquete.strip_prefix("Microsoft.").unwrap_or(paquete);
    sin.strip_prefix("Windows.").unwrap_or(sin).to_string()
}

/// El nombre que muestra Windows para un paquete, o el que se saque de su clave.
fn nombre_del_paquete(familia: &str) -> String {
    crate::apps::nombre_de_familia(familia).unwrap_or_else(|| nombre_de_app(familia))
}

fn un_permiso(permiso: &str) -> Vec<Fila> {
    let Some(&(_, nombre, icono)) = LISTA.iter().find(|p| p.0 == permiso) else { return Vec::new() };
    let base = format!(r"{PERMISOS}\{permiso}");
    let mut f = vec![
        interruptor_de_permiso(icono, format!("Acceso a {} en este equipo", nombre.to_lowercase()), "Para todos los usuarios (pide permiso de administrador)", Raiz::Equipo, base.clone()),
        interruptor_de_permiso(icono, "Permitir que las aplicaciones accedan", "", Raiz::Usuario, base.clone()),
    ];
    let mut apps = cambios::subclaves(Raiz::Usuario, &base);
    apps.retain(|a| a != "NonPackaged");
    let mut apps: Vec<(String, String)> = apps.into_iter().map(|a| (nombre_del_paquete(&a), a)).collect();
    apps.sort_by_key(|a| a.0.to_lowercase());
    if !apps.is_empty() {
        f.push(grupo("Aplicaciones"));
        for (nombre, a) in apps {
            f.push(interruptor_de_permiso('\u{ECAA}', nombre, "", Raiz::Usuario, format!(r"{base}\{a}")));
        }
    }
    let de_escritorio = format!(r"{base}\NonPackaged");
    let programas = cambios::subclaves(Raiz::Usuario, &de_escritorio);
    if !programas.is_empty() {
        f.push(interruptor_de_permiso('\u{E7F8}', "Permitir que las aplicaciones de escritorio accedan", "", Raiz::Usuario, de_escritorio));
        f.push(grupo("Las de escritorio que lo usaron"));
        for p in programas {
            f.push(valor('\u{E756}', nombre_de_app(&p), ""));
        }
    }
    f
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_que_se_entienden() {
        assert_eq!(nombre_de_app("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
        assert_eq!(nombre_de_app(r"C:#Program Files#Zoom#bin#Zoom.exe"), "Zoom");
        assert_eq!(nombre_de_permiso("webcam"), "Cámara");
    }
}
