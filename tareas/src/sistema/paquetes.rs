//! Aplicaciones de la tienda: nombre, editor y tareas de inicio, sacados de su manifiesto.
use super::info::{ancha, pcwstr};
use windows::Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily};
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::core::PWSTR;

pub struct Paquete {
    pub familia: String,
    pub carpeta: String,
    nombre_completo: String,
    manifiesto: String,
}

pub struct Tarea {
    pub nombre: String,
    /// Identificador de la aplicación dentro del paquete ("App").
    pub aplicacion: String,
    /// Ejecutable, relativo a la carpeta del paquete.
    pub ejecutable: String,
}

/// "Nombre_1.2.3.0_x64__editor" → "Nombre_editor".
pub fn familia_de(nombre_completo: &str) -> Option<String> {
    let partes: Vec<&str> = nombre_completo.split('_').collect();
    (partes.len() >= 5).then(|| format!("{}_{}", partes[0], partes[partes.len() - 1]))
}

fn leer(carpeta: &str) -> Option<String> {
    std::fs::read_to_string(format!(r"{carpeta}\AppxManifest.xml")).ok()
}

pub fn de_familia(familia: &str) -> Option<Paquete> {
    let f = ancha(familia);
    let mut cuantos = 0u32;
    let mut largo = 0u32;
    unsafe {
        let _ = GetPackagesByPackageFamily(pcwstr(&f), &mut cuantos, None, &mut largo, None);
        if cuantos == 0 {
            return None;
        }
        let mut nombres = vec![PWSTR::null(); cuantos as usize];
        let mut texto = vec![0u16; largo as usize];
        if GetPackagesByPackageFamily(pcwstr(&f), &mut cuantos, Some(nombres.as_mut_ptr()), &mut largo, Some(PWSTR(texto.as_mut_ptr()))).0 != 0 {
            return None;
        }
        let completo = nombres[0].to_string().ok()?;
        let c = ancha(&completo);
        let mut n = 0u32;
        let _ = GetPackagePathByFullName(pcwstr(&c), &mut n, None);
        let mut ruta = vec![0u16; n as usize];
        if n == 0 || GetPackagePathByFullName(pcwstr(&c), &mut n, Some(PWSTR(ruta.as_mut_ptr()))).0 != 0 {
            return None;
        }
        let carpeta = String::from_utf16_lossy(&ruta[..n as usize - 1]);
        Some(Paquete { familia: familia.to_string(), nombre_completo: completo, manifiesto: leer(&carpeta)?, carpeta })
    }
}

/// El paquete al que pertenece un ejecutable de la carpeta WindowsApps.
pub fn de_ruta(ruta: &str) -> Option<Paquete> {
    let bajo = ruta.to_ascii_lowercase();
    let i = bajo.find(r"\windowsapps\")? + r"\windowsapps\".len();
    let completo = ruta[i..].split('\\').next()?;
    let familia = familia_de(completo)?;
    // La versión con la que se midió puede haberse actualizado: entonces vale la instalada.
    let carpeta = ruta[..i + completo.len()].to_string();
    match leer(&carpeta) {
        Some(manifiesto) => Some(Paquete { familia, nombre_completo: completo.to_string(), manifiesto, carpeta }),
        None => de_familia(&familia),
    }
}

pub(super) fn sin_entidades(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// El valor de un atributo dentro de una etiqueta.
pub(super) fn atributo<'a>(etiqueta: &'a str, nombre: &str) -> Option<&'a str> {
    let marca = format!(" {nombre}=\"");
    let i = etiqueta.replace(['\r', '\n', '\t'], " ").find(&marca)? + marca.len();
    etiqueta[i..].split('"').next()
}

impl Paquete {
    fn elemento(&self, nombre: &str) -> Option<&str> {
        let abre = format!("<{nombre}>");
        let i = self.manifiesto.find(&abre)? + abre.len();
        self.manifiesto[i..].split('<').next()
    }

    /// Los textos "ms-resource:..." se piden a Windows en el idioma del equipo.
    fn texto(&self, s: &str) -> String {
        let s = sin_entidades(s);
        let Some(recurso) = s.strip_prefix("ms-resource:") else { return s };
        let paquete = self.nombre_completo.split('_').next().unwrap_or_default();
        let direccion = if recurso.starts_with("//") {
            s.clone()
        } else if let Some(r) = recurso.strip_prefix('/') {
            format!("ms-resource://{paquete}/{r}")
        } else if recurso.contains('/') {
            format!("ms-resource://{paquete}/{recurso}")
        } else {
            format!("ms-resource://{paquete}/Resources/{recurso}")
        };
        let origen = ancha(&format!("@{{{}?{direccion}}}", self.nombre_completo));
        let mut salida = [0u16; 512];
        match unsafe { SHLoadIndirectString(pcwstr(&origen), &mut salida, None) } {
            Ok(()) => String::from_utf16_lossy(&salida[..salida.iter().position(|&c| c == 0).unwrap_or(0)]),
            Err(_) => String::new(),
        }
    }

    pub fn nombre(&self) -> String {
        let n = self.elemento("DisplayName").map(|t| self.texto(t)).unwrap_or_default();
        if n.is_empty() { self.familia.split('_').next().unwrap_or_default().to_string() } else { n }
    }

    pub fn editor(&self) -> String {
        self.elemento("PublisherDisplayName").map(|t| self.texto(t)).unwrap_or_default()
    }

    /// La primera aplicación del paquete, o la que usa ese ejecutable.
    pub fn aplicacion(&self, ejecutable: Option<&str>) -> Option<String> {
        let mut primera = None;
        for bloque in self.manifiesto.split("<Application ").skip(1) {
            let etiqueta = format!(" {}", bloque.split('>').next()?);
            let id = atributo(&etiqueta, "Id")?;
            if let (Some(buscado), Some(suyo)) = (ejecutable, atributo(&etiqueta, "Executable"))
                && buscado.to_ascii_lowercase().ends_with(&suyo.to_ascii_lowercase())
            {
                return Some(id.to_string());
            }
            primera.get_or_insert_with(|| id.to_string());
        }
        primera
    }

    pub fn tarea_de_inicio(&self, id: &str) -> Option<Tarea> {
        let marca = format!("TaskId=\"{id}\"");
        let i = self.manifiesto.find(&marca)?;
        // La etiqueta StartupTask empieza en el "<" anterior y acaba en el ">" siguiente.
        let desde = self.manifiesto[..i].rfind('<')?;
        let etiqueta = &self.manifiesto[desde..i + self.manifiesto[i..].find('>')?];
        let nombre = atributo(etiqueta, "DisplayName").map(|t| self.texto(t)).filter(|n| !n.is_empty()).unwrap_or_else(|| self.nombre());
        let aplicacion_desde = self.manifiesto[..i].rfind("<Application ")?;
        let cabecera = format!(" {}", self.manifiesto[aplicacion_desde + "<Application ".len()..].split('>').next()?);
        // La extensión puede nombrar su propio ejecutable.
        let extension_desde = self.manifiesto[..i].rfind("Category=\"windows.startupTask\"")?;
        let extension_desde = self.manifiesto[..extension_desde].rfind('<')?;
        let extension = self.manifiesto[extension_desde..].split('>').next()?;
        let ejecutable = atributo(extension, "Executable").or_else(|| atributo(&cabecera, "Executable")).unwrap_or_default();
        Some(Tarea { nombre, aplicacion: atributo(&cabecera, "Id")?.to_string(), ejecutable: ejecutable.to_string() })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn familia() {
        assert_eq!(familia_de("Ejemplo_1.2.3.0_x64__0123456789abc").as_deref(), Some("Ejemplo_0123456789abc"));
        assert_eq!(familia_de("cualquiera"), None);
    }

    #[test]
    fn tarea_del_manifiesto() {
        let p = Paquete {
            familia: "Prueba_abc".into(),
            carpeta: String::new(),
            nombre_completo: "Prueba_1.0.0.0_x64__abc".into(),
            manifiesto: r#"<Package><Properties><DisplayName>Mi app</DisplayName><PublisherDisplayName>Editor &amp; Hijos</PublisherDisplayName></Properties>
<Applications><Application Id="App" Executable="bin\app.exe" EntryPoint="x"><Extensions>
<desktop:Extension Category="windows.startupTask" Executable="bin\inicio.exe">
<desktop:StartupTask TaskId="Arranque" Enabled="false" DisplayName="Al entrar" />
</desktop:Extension></Extensions></Application></Applications></Package>"#
                .into(),
        };
        assert_eq!(p.nombre(), "Mi app");
        assert_eq!(p.editor(), "Editor & Hijos");
        let t = p.tarea_de_inicio("Arranque").unwrap();
        assert_eq!((t.nombre.as_str(), t.aplicacion.as_str(), t.ejecutable.as_str()), ("Al entrar", "App", r"bin\inicio.exe"));
        assert_eq!(p.aplicacion(Some(r"C:\x\bin\app.exe")).as_deref(), Some("App"));
        assert!(p.tarea_de_inicio("Otra").is_none());
    }
}
