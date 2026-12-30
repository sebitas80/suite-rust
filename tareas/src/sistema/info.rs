//! Nombre visible, editor e icono de cada programa.
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DestroyIcon, DrawIconEx, HICON, IDI_APPLICATION, LoadIconW};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// BGRA con alfa premultiplicado.
pub struct Pixeles {
    pub lado: u32,
    pub datos: Vec<u8>,
}

#[derive(Default)]
pub struct Info {
    pub nombre: Option<String>,
    pub editor: String,
    pub icono: Option<Pixeles>,
}

/// Identificador de aplicación de los programas empaquetados (tienda / MSIX).
pub fn id_de_aplicacion(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 256];
        let mut n = buf.len() as u32;
        let r = GetApplicationUserModelId(h, &mut n, Some(PWSTR(buf.as_mut_ptr())));
        let _ = CloseHandle(h);
        (r == ERROR_SUCCESS && n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
    }
}

/// Nombre e icono tal como aparecen en el menú Inicio.
pub fn de_aplicacion(id: &str, lado: u32) -> Option<Info> {
    unsafe {
        let ruta = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
        let item: IShellItem = SHCreateItemFromParsingName(&ruta, None).ok()?;
        let p = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let nombre = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        let fabrica: IShellItemImageFactory = windows::core::Interface::cast(&item).ok()?;
        let icono = fabrica.GetImage(SIZE { cx: lado as i32, cy: lado as i32 }, SIIGBF_ICONONLY).ok().and_then(|mapa| {
            let px = de_mapa(mapa, lado);
            let _ = DeleteObject(mapa.into());
            px
        });
        Some(Info { nombre, editor: String::new(), icono })
    }
}

pub fn de_ruta(ruta: &str, lado: u32) -> Info {
    let w = HSTRING::from(ruta);
    let (nombre, editor) = version(&w).unwrap_or_default();
    let icono = unsafe {
        let mut s = SHFILEINFOW::default();
        let tipo = if lado > 16 { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
        let ok = SHGetFileInfoW(&w, Default::default(), Some(&mut s), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | tipo);
        if ok != 0 && !s.hIcon.is_invalid() {
            let px = de_icono(s.hIcon, lado);
            let _ = DestroyIcon(s.hIcon);
            px
        } else {
            None
        }
    };
    Info { nombre, editor, icono }
}

/// Un icono guardado en una biblioteca de Windows.
pub fn icono_de_biblioteca(archivo: &str, indice: i32, lado: u32) -> Option<Pixeles> {
    unsafe {
        let mut icono = HICON::default();
        let chico = lado <= 16;
        let (grande, pequeno) = if chico { (None, Some(&mut icono as *mut _)) } else { (Some(&mut icono as *mut _), None) };
        ExtractIconExW(&HSTRING::from(archivo), indice, grande, pequeno, 1);
        if icono.is_invalid() {
            return None;
        }
        let px = de_icono(icono, lado);
        let _ = DestroyIcon(icono);
        px
    }
}

/// El icono genérico de programa, para los procesos sin icono propio.
pub fn icono_generico(lado: u32) -> Option<Pixeles> {
    unsafe { de_icono(LoadIconW(None, IDI_APPLICATION).ok()?, lado) }
}

/// (FileDescription, CompanyName) en el idioma de Windows.
fn version(ruta: &HSTRING) -> Option<(Option<String>, String)> {
    unsafe {
        let mut ignorado = 0u32;
        let largo = GetFileVersionInfoSizeExW(FILE_VER_GET_LOCALISED, ruta, &mut ignorado);
        if largo == 0 {
            return None;
        }
        let mut datos = vec![0u8; largo as usize];
        GetFileVersionInfoExW(FILE_VER_GET_LOCALISED, ruta, None, largo, datos.as_mut_ptr().cast()).ok()?;
        let consultar = |clave: &str| -> Option<(*const u16, u32)> {
            let mut p = std::ptr::null_mut();
            let mut n = 0u32;
            let clave = HSTRING::from(clave);
            VerQueryValueW(datos.as_ptr().cast(), &clave, &mut p, &mut n).as_bool().then_some((p as *const u16, n))
        };
        let idioma = consultar(r"\VarFileInfo\Translation")
            .filter(|(_, n)| *n >= 4)
            .map(|(p, _)| format!("{:04x}{:04x}", *p, *p.add(1)))
            .unwrap_or_else(|| "040904b0".into());
        let campo = |nombre: &str| -> Option<String> {
            let (p, n) = consultar(&format!(r"\StringFileInfo\{idioma}\{nombre}"))?;
            let t = std::slice::from_raw_parts(p, n as usize);
            let fin = t.iter().position(|&c| c == 0).unwrap_or(t.len());
            let s = String::from_utf16_lossy(&t[..fin]).trim().to_string();
            (!s.is_empty()).then_some(s)
        };
        Some((campo("FileDescription"), campo("CompanyName").unwrap_or_default()))
    }
}

fn cabecera(lado: u32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: lado as i32,
            biHeight: -(lado as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Dibuja el icono sobre negro y sobre blanco: la diferencia es la transparencia.
/// Sirve igual para iconos con canal alfa y para los antiguos con máscara.
unsafe fn de_icono(icono: HICON, lado: u32) -> Option<Pixeles> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let Ok(mapa) = CreateDIBSection(Some(dc), &cabecera(lado), DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let antes = SelectObject(dc, mapa.into());
        let n = (lado * lado * 4) as usize;
        let dibujar = |fondo: u8| -> Vec<u8> {
            std::ptr::write_bytes(bits as *mut u8, fondo, n);
            let _ = DrawIconEx(dc, 0, 0, icono, lado as i32, lado as i32, 0, None, DI_NORMAL);
            let _ = GdiFlush();
            std::slice::from_raw_parts(bits as *const u8, n).to_vec()
        };
        let mut negro = dibujar(0);
        let blanco = dibujar(255);
        for (p, b) in negro.chunks_exact_mut(4).zip(blanco.chunks_exact(4)) {
            p[3] = 255u8.saturating_sub(b[1].saturating_sub(p[1]));
        }
        SelectObject(dc, antes);
        let _ = DeleteObject(mapa.into());
        let _ = DeleteDC(dc);
        Some(Pixeles { lado, datos: negro })
    }
}

unsafe fn de_mapa(mapa: HBITMAP, lado: u32) -> Option<Pixeles> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut datos = vec![0u8; (lado * lado * 4) as usize];
        let mut bmi = cabecera(lado);
        let filas = GetDIBits(dc, mapa, 0, lado, Some(datos.as_mut_ptr().cast()), &mut bmi, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (filas != 0).then_some(Pixeles { lado, datos })
    }
}

/// Convierte "C:\ruta\programa.exe" en PCWSTR con terminador, para las API que lo piden.
pub fn ancha(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn pcwstr(v: &[u16]) -> PCWSTR {
    PCWSTR(v.as_ptr())
}
