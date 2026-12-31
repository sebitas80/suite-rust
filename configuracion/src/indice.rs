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
