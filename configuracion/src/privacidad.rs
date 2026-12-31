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
