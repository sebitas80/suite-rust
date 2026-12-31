//! El árbol de páginas, como el de Windows 11: (identificador, título, icono, descripción).
//! La madre de `sistema/pantalla` es `sistema`; las páginas que tienen hijas se arman solas.

pub type Pagina = (&'static str, &'static str, char, &'static str);

pub const SECCIONES: [(&str, &str, char); 12] = [
    ("inicio", "Inicio", '\u{E80F}'),
    ("sistema", "Sistema", '\u{E7F8}'),
    ("dispositivos", "Bluetooth y dispositivos", '\u{E702}'),
    ("red", "Red e Internet", '\u{E774}'),
    ("personalizacion", "Personalización", '\u{E771}'),
    ("apps", "Aplicaciones", '\u{E71D}'),
    ("cuentas", "Cuentas", '\u{E77B}'),
    ("hora", "Hora e idioma", '\u{E775}'),
    ("juegos", "Juegos", '\u{E7FC}'),
    ("accesibilidad", "Accesibilidad", '\u{E776}'),
    ("privacidad", "Privacidad y seguridad", '\u{E72E}'),
    ("update", "Windows Update", '\u{E895}'),
];

pub const PAGINAS: &[Pagina] = &[
    ("sistema/pantalla", "Pantalla", '\u{E7F4}', "Monitores, brillo, luz nocturna, perfil de pantalla"),
    ("sistema/sonido", "Sonido", '\u{E767}', "Niveles de volumen, salida, entrada, dispositivos de sonido"),
    ("sistema/sonido/mezclador", "Mezclador de volumen", '\u{E9E9}', "Volumen de cada aplicación"),
    ("sistema/notificaciones", "Notificaciones", '\u{EA8F}', "Alertas de aplicaciones y del sistema, no molestar"),
    ("sistema/energia", "Energía y batería", '\u{E945}', "Suspensión, uso de batería, plan de energía"),
    ("sistema/almacenamiento", "Almacenamiento", '\u{EDA2}', "Espacio de almacenamiento, unidades, reglas de configuración"),
    ("sistema/compartir", "Uso compartido cercano", '\u{E72D}', "Ubicaciones de descarga y con quién compartir"),
    ("sistema/multitarea", "Multitarea", '\u{E7C4}', "Acoplar ventanas, escritorios, cambio de tareas"),
    ("sistema/programadores", "Para programadores", '\u{EC7A}', "Opciones de desarrollo y del Explorador"),
    ("sistema/activacion", "Activación", '\u{E73E}', "Estado de activación, suscripciones, clave de producto"),
    ("sistema/recuperacion", "Recuperación", '\u{E777}', "Restablecer, inicio avanzado, volver atrás"),
    ("sistema/portapapeles", "Portapapeles", '\u{E77F}', "Historial de cortar y copiar, sincronizar, borrar"),
    ("sistema/acercade", "Acerca de", '\u{E946}', "Especificaciones del dispositivo y de Windows"),
    ("dispositivos/bluetooth", "Dispositivos", '\u{E702}', "Bluetooth: agregar, conectar y quitar dispositivos"),
    ("dispositivos/impresoras", "Impresoras y escáneres", '\u{E749}', "Preferencias, solucionar problemas, cola"),
    ("dispositivos/camaras", "Cámaras", '\u{E722}', "Cámaras conectadas y su configuración"),
    ("dispositivos/mouse", "Mouse", '\u{E962}', "Botones, velocidad del puntero, desplazamiento"),
    ("dispositivos/paneltactil", "Panel táctil", '\u{EFA5}', "Toques, gestos, sensibilidad"),
    ("dispositivos/teclado", "Teclado", '\u{E765}', "Repetición, parpadeo del cursor, Impr Pant"),
    ("dispositivos/autoplay", "Reproducción automática", '\u{E8B7}', "Qué pasa al conectar unidades y tarjetas"),
    ("dispositivos/usb", "USB", '\u{ECF0}', "Notificaciones y ahorro de energía"),
    ("red/wifi", "Wi-Fi", '\u{E701}', "Redes disponibles, redes conocidas"),
    ("red/ethernet", "Ethernet", '\u{E839}', "Direcciones, velocidad, propiedades"),
    ("red/vpn", "VPN", '\u{E705}', "Conexiones de red privada virtual"),
    ("red/cobertura", "Zona con cobertura móvil", '\u{E704}', "Compartir esta conexión"),
    ("red/avion", "Modo avión", '\u{E709}', "Apagar las comunicaciones inalámbricas"),
    ("red/proxy", "Proxy", '\u{E968}', "Servidor proxy para Ethernet y Wi-Fi"),
    ("red/avanzada", "Configuración de red avanzada", '\u{E90F}', "Todos los adaptadores, restablecer la red"),
    ("personalizacion/fondo", "Fondo", '\u{EB9F}', "Imagen de fondo, color sólido, presentación"),
    ("personalizacion/colores", "Colores", '\u{E790}', "Modo claro u oscuro, color de énfasis, transparencia"),
    ("personalizacion/temas", "Temas", '\u{E771}', "Instalar, crear y administrar temas"),
    ("personalizacion/bloqueo", "Pantalla de bloqueo", '\u{EE3F}', "Imagen, aplicaciones y sugerencias"),
    ("personalizacion/protector", "Protector de pantalla", '\u{E7F4}', "Cuál y después de cuánto"),
    ("personalizacion/inicio", "Inicio", '\u{E80F}', "Aplicaciones y archivos recientes, carpetas"),
    ("personalizacion/barra", "Barra de tareas", '\u{E90E}', "Iconos, comportamiento, esquina"),
    ("personalizacion/fuentes", "Fuentes", '\u{E8D2}', "Instalar y ver las tipografías"),
    ("apps/instaladas", "Aplicaciones instaladas", '\u{E71D}', "Desinstalar y administrar aplicaciones"),
    ("apps/predeterminadas", "Aplicaciones predeterminadas", '\u{E7AC}', "Qué abre cada tipo de archivo"),
    ("apps/inicio", "Inicio", '\u{E7E8}', "Aplicaciones que arrancan al iniciar sesión"),
    ("apps/opcionales", "Características opcionales", '\u{E710}', "Componentes de Windows que se suman o sacan"),
    ("apps/avanzadas", "Configuración avanzada de aplicaciones", '\u{E713}', "De dónde instalar, alias, archivar"),
    ("cuentas/informacion", "Tu información", '\u{E77B}', "Nombre, tipo de cuenta, foto"),
    ("cuentas/sesion", "Opciones de inicio de sesión", '\u{E8D7}', "Windows Hello, contraseña, PIN, bloqueo"),
    ("cuentas/correo", "Correo y cuentas", '\u{E715}', "Cuentas que usan el correo y las apps"),
    ("cuentas/otros", "Otros usuarios", '\u{E716}', "Familia y otras cuentas de este equipo"),
    ("cuentas/copia", "Copia de seguridad de Windows", '\u{E896}', "Archivos, aplicaciones y preferencias"),
    ("cuentas/trabajo", "Acceso al trabajo o escuela", '\u{E821}', "Conectar con una organización"),
    ("hora/fecha", "Fecha y hora", '\u{E823}', "Zona horaria, sincronización, calendario"),
    ("hora/idioma", "Idioma y región", '\u{E774}', "Idioma de Windows, formatos regionales"),
    ("hora/escritura", "Escritura", '\u{E765}', "Sugerencias, autocorrección, revisión"),
    ("hora/voz", "Voz", '\u{E720}', "Idioma de voz, reconocimiento, voces"),
    ("juegos/barra", "Barra de juego", '\u{E7FC}', "Botón del mando y atajos"),
    ("juegos/capturas", "Capturas", '\u{E722}', "Carpeta y grabación de fondo"),
    ("juegos/modo", "Modo de juego", '\u{EC4A}', "Optimiza el equipo mientras juegas"),
    ("accesibilidad/texto", "Tamaño del texto", '\u{E8E9}', "Texto más grande en Windows y las apps"),
    ("accesibilidad/efectos", "Efectos visuales", '\u{E9CA}', "Animaciones, transparencia, barras de desplazamiento"),
    ("accesibilidad/puntero", "Puntero del mouse y entrada táctil", '\u{E962}', "Tamaño y color del puntero"),
    ("accesibilidad/cursor", "Cursor de texto", '\u{E933}', "Aspecto y grosor"),
    ("accesibilidad/lupa", "Lupa", '\u{E8A3}', "Ampliar la pantalla"),
    ("accesibilidad/filtros", "Filtros de color", '\u{E790}', "Para ver mejor los colores"),
    ("accesibilidad/contraste", "Temas de contraste", '\u{E793}', "Temas con más contraste"),
    ("accesibilidad/narrador", "Narrador", '\u{E720}', "Lector de pantalla"),
    ("accesibilidad/audio", "Audio", '\u{E767}', "Audio mono, avisos visuales"),
    ("accesibilidad/subtitulos", "Subtítulos", '\u{E7F0}', "Estilos y subtítulos en vivo"),
    ("accesibilidad/teclado", "Teclado", '\u{E765}', "Teclas especiales, filtro y de alternancia"),
    ("accesibilidad/mouse", "Mouse", '\u{E962}', "Teclas de mouse"),
    ("accesibilidad/ojos", "Control ocular", '\u{E7B3}', "Usar la vista para manejar el equipo"),
    ("privacidad/seguridad", "Seguridad de Windows", '\u{EA18}', "Antivirus, firewall y protección de la cuenta"),
    ("privacidad/general", "General", '\u{E713}', "Id. de publicidad, sugerencias, seguimiento"),
    ("privacidad/voz", "Voz", '\u{E720}', "Reconocimiento de voz en línea"),
    ("privacidad/entrada", "Entrada manuscrita y escritura", '\u{EDFB}', "Diccionario personal"),
    ("privacidad/diagnostico", "Diagnósticos y comentarios", '\u{E9D9}', "Datos que se envían a Microsoft"),
    ("privacidad/actividad", "Historial de actividades", '\u{E81C}', "Lo que hiciste en este equipo"),
    ("privacidad/busqueda", "Permisos de búsqueda", '\u{E721}', "SafeSearch, búsqueda en la nube, historial"),
    ("privacidad/permisos", "Permisos de las aplicaciones", '\u{E73E}', "Ubicación, cámara, micrófono y más"),
    ("update/historial", "Historial de actualizaciones", '\u{E81C}', "Lo que se instaló y cuándo"),
    ("update/opciones", "Opciones avanzadas", '\u{E713}', "Horas activas, reinicios, otras actualizaciones"),
];

pub fn seccion(id: &str) -> &str {
    id.split('/').next().unwrap_or(id)
}

pub fn madre(id: &str) -> Option<&str> {
    id.rfind('/').map(|i| &id[..i])
}

pub fn hijas(id: &str) -> impl Iterator<Item = &'static Pagina> + '_ {
    PAGINAS.iter().filter(move |p| madre(p.0) == Some(id))
}

pub fn titulo(id: &str) -> String {
    if let Some(p) = id.strip_prefix("privacidad/permisos/") {
        return crate::privacidad::nombre_de_permiso(p).to_string();
    }
    SECCIONES
        .iter()
        .find(|s| s.0 == id)
        .map(|s| s.1)
        .or_else(|| PAGINAS.iter().find(|p| p.0 == id).map(|p| p.1))
        .unwrap_or("Configuración")
        .to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_pagina_tiene_madre_y_no_se_repite() {
        let mut vistas = std::collections::HashSet::new();
        for p in PAGINAS {
            assert!(vistas.insert(p.0), "{} repetida", p.0);
            let m = madre(p.0).expect("sin madre");
            assert!(SECCIONES.iter().any(|s| s.0 == m) || PAGINAS.iter().any(|q| q.0 == m), "{}: madre {m} no existe", p.0);
        }
        assert_eq!(titulo("sistema/sonido/mezclador"), "Mezclador de volumen");
        assert_eq!(hijas("sistema/sonido").count(), 1);
    }
}
