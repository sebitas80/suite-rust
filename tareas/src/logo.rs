//! Icono propio de la app, dibujado aquí (no se usa ninguno de Microsoft).
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

fn distancia(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

/// Cuadrado redondeado con una línea de actividad. BGRA premultiplicado.
pub fn pixeles(lado: u32) -> Vec<u8> {
    const LINEA: [(f32, f32); 6] = [(0.12, 0.56), (0.30, 0.56), (0.42, 0.28), (0.57, 0.74), (0.68, 0.48), (0.88, 0.48)];
    let n = lado as f32;
    let mut datos = Vec::with_capacity((lado * lado * 4) as usize);
    for y in 0..lado {
        for x in 0..lado {
            let p = ((x as f32 + 0.5) / n, (y as f32 + 0.5) / n);
            // Distancia al borde del cuadrado redondeado (radio 0,2).
            let q = ((p.0 - 0.5).abs() - 0.27, (p.1 - 0.5).abs() - 0.27);
            let d = (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt() + q.0.max(q.1).min(0.0) - 0.2;
            let fondo = (0.5 - d * n).clamp(0.0, 1.0);
            let linea = LINEA.windows(2).map(|s| distancia(p, s[0], s[1])).fold(f32::MAX, f32::min);
            let trazo = (0.5 - (linea - 0.045) * n).clamp(0.0, 1.0);
            let base = [0.72 - 0.22 * p.1, 0.45 - 0.2 * p.1, 0.02];
            for c in base {
                datos.push(((c + (1.0 - c) * trazo) * fondo * 255.0) as u8);
            }
            datos.push((fondo * 255.0) as u8);
        }
    }
    datos
}

pub fn icono(lado: u32) -> Option<HICON> {
    let px = pixeles(lado);
    unsafe {
        let color = CreateBitmap(lado as i32, lado as i32, 1, 32, Some(px.as_ptr().cast()));
        let mascara = CreateBitmap(lado as i32, lado as i32, 1, 1, None);
        let r = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mascara, hbmColor: color });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mascara.into());
        r.ok()
    }
}
