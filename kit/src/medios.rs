//! Reproducción de audio y video con Media Foundation (el motor de los reproductores de Windows).
//! El video se copia a una textura y lo dibuja el lienzo, para poder poner controles encima.
use crate::imagenes::Pixeles;
use crate::ventana::avisar;
use std::path::Path;
use windows::Win32::Foundation::{HMODULE, RECT, SIZE};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{BSTR, HSTRING, Interface, Result, implement};

/// Los avisos del motor llegan como `Evento::Aviso(AVISO + código)`.
pub const AVISO: u32 = 0x1000;
pub const FIN: u32 = AVISO + MF_MEDIA_ENGINE_EVENT_ENDED.0 as u32;
pub const ERROR: u32 = AVISO + MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32;
pub const CARGADO: u32 = AVISO + MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32;
pub const LISTO: u32 = AVISO + MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32;

#[implement(IMFMediaEngineNotify)]
struct Aviso {
    ventana: isize,
}

impl IMFMediaEngineNotify_Impl for Aviso_Impl {
    fn EventNotify(&self, evento: u32, _p1: usize, _p2: u32) -> Result<()> {
        let e = evento as i32;
        if [MF_MEDIA_ENGINE_EVENT_ENDED, MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA, MF_MEDIA_ENGINE_EVENT_CANPLAY].iter().any(|x| x.0 == e) {
            avisar(self.ventana, AVISO + evento);
        }
        Ok(())
    }
}

/// Dispositivo gráfico que comparten el lienzo y el video.
pub fn dispositivo_de_video() -> Option<ID3D11Device> {
    unsafe {
        let banderas = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let mut d = None;
        for (tipo, banderas) in [(D3D_DRIVER_TYPE_HARDWARE, banderas), (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT)] {
            if D3D11CreateDevice(None, tipo, HMODULE::default(), banderas, None, D3D11_SDK_VERSION, Some(&mut d), None, None).is_ok() {
                break;
            }
        }
        let d: ID3D11Device = d?;
        // Media Foundation lo usa desde sus propios hilos.
        let hilos: ID3D10Multithread = d.cast().ok()?;
        let _ = hilos.SetMultithreadProtected(true);
        Some(d)
    }
}

pub struct Motor {
    motor: IMFMediaEngine,
    _administrador: Option<IMFDXGIDeviceManager>,
    ultimo_cuadro: i64,
}

impl Motor {
    /// Sin dispositivo solo se escucha el audio.
    pub fn nuevo(ventana: isize, dispositivo: Option<&ID3D11Device>) -> Result<Motor> {
        unsafe {
            MFStartup(MF_SDK_VERSION << 16 | MF_API_VERSION, MFSTARTUP_LITE)?;
            let mut atributos = None;
            MFCreateAttributes(&mut atributos, 3)?;
            let atributos = atributos.ok_or_else(windows::core::Error::empty)?;
            let aviso: IMFMediaEngineNotify = Aviso { ventana }.into();
            atributos.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &aviso)?;
            let mut administrador = None;
            if let Some(d) = dispositivo {
                let (mut ficha, mut adm) = (0, None);
                MFCreateDXGIDeviceManager(&mut ficha, &mut adm)?;
                let adm = adm.ok_or_else(windows::core::Error::empty)?;
                adm.ResetDevice(d, ficha)?;
                atributos.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &adm)?;
                atributos.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
                administrador = Some(adm);
            }
            let fabrica: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            let banderas = if dispositivo.is_some() { 0 } else { MF_MEDIA_ENGINE_AUDIOONLY.0 as u32 };
            let motor = fabrica.CreateInstance(banderas, &atributos)?;
            Ok(Motor { motor, _administrador: administrador, ultimo_cuadro: -1 })
        }
    }

    /// Reproduce una dirección de internet.
    pub fn abrir_url(&mut self, url: &str) -> Result<()> {
        unsafe {
            self.ultimo_cuadro = -1;
            self.motor.SetSource(&BSTR::from(url))?;
            self.motor.Load()
        }
    }

    /// Carga el archivo; al estar listo llega el aviso `LISTO`.
    pub fn abrir(&mut self, ruta: &Path) -> Result<()> {
        unsafe {
            let texto = HSTRING::from(ruta);
            let flujo = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &texto)?;
            let ex: IMFMediaEngineEx = self.motor.cast()?;
            let url = BSTR::from_wide(&texto);
            self.ultimo_cuadro = -1;
            ex.SetSourceFromByteStream(&flujo, &url)?;
            self.motor.Load()
        }
    }

    pub fn soltar(&mut self) {
        unsafe {
            let _ = self.motor.Pause();
            let _ = self.motor.SetSource(&BSTR::new());
        }
    }

    pub fn reproducir(&self) {
        unsafe {
            let _ = self.motor.Play();
        }
    }

    pub fn pausar(&self) {
        unsafe {
            let _ = self.motor.Pause();
        }
    }

    pub fn alternar(&self) {
        if self.pausado() {
            self.reproducir()
        } else {
            self.pausar()
        }
    }

    pub fn pausado(&self) -> bool {
        unsafe { self.motor.IsPaused().as_bool() || self.motor.IsEnded().as_bool() }
    }

    pub fn posicion(&self) -> f64 {
        unsafe { self.motor.GetCurrentTime() }.max(0.0)
    }

    /// 0 mientras no se sabe.
    pub fn duracion(&self) -> f64 {
        let d = unsafe { self.motor.GetDuration() };
        if d.is_finite() { d.max(0.0) } else { 0.0 }
    }

    pub fn ir_a(&self, segundos: f64) {
        unsafe {
            let _ = self.motor.SetCurrentTime(segundos.clamp(0.0, self.duracion()));
        }
    }

    pub fn volumen(&self) -> f64 {
        unsafe { self.motor.GetVolume() }
    }

    pub fn poner_volumen(&self, v: f64) {
        unsafe {
            let _ = self.motor.SetVolume(v.clamp(0.0, 1.0));
        }
    }

    pub fn silencio(&self) -> bool {
        unsafe { self.motor.GetMuted().as_bool() }
    }

    pub fn silenciar(&self, si: bool) {
        unsafe {
            let _ = self.motor.SetMuted(si);
        }
    }

    pub fn poner_velocidad(&self, v: f64) {
        unsafe {
            let _ = self.motor.SetDefaultPlaybackRate(v);
            let _ = self.motor.SetPlaybackRate(v);
        }
    }

    pub fn tamano_de_video(&self) -> Option<(u32, u32)> {
        let (mut w, mut h) = (0, 0);
        unsafe { self.motor.GetNativeVideoSize(Some(&mut w), Some(&mut h)).ok()? };
        (w > 0 && h > 0).then_some((w, h))
    }

    /// El cuadro actual como imagen, a su tamaño original.
    pub fn capturar(&mut self, d: &ID3D11Device) -> Option<Pixeles> {
        let (w, h) = self.tamano_de_video()?;
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let (mut origen, mut copia) = (None, None);
            d.CreateTexture2D(&desc, None, Some(&mut origen)).ok()?;
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            d.CreateTexture2D(&desc, None, Some(&mut copia)).ok()?;
            let (origen, copia) = (origen?, copia?);
            if !self.cuadro(&origen, SIZE { cx: w as i32, cy: h as i32 }, true) {
                return None;
            }
            let contexto = d.GetImmediateContext().ok()?;
            contexto.CopyResource(&copia, &origen);
            let mut mapa = D3D11_MAPPED_SUBRESOURCE::default();
            contexto.Map(&copia, 0, D3D11_MAP_READ, 0, Some(&mut mapa)).ok()?;
            let mut datos = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                let fila = std::slice::from_raw_parts((mapa.pData as *const u8).add(y * mapa.RowPitch as usize), w as usize * 4);
                datos.extend_from_slice(fila);
            }
            contexto.Unmap(&copia, 0);
            datos.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            Some(Pixeles { ancho: w, alto: h, datos })
        }
    }

    /// ¿Hay un cuadro distinto del último copiado?
    pub fn hay_cuadro(&self) -> bool {
        unsafe { self.motor.OnVideoStreamTick() }.is_ok_and(|m| m != self.ultimo_cuadro)
    }

    /// Deja en la textura el cuadro actual si cambió desde la última vez.
    pub fn cuadro(&mut self, textura: &ID3D11Texture2D, tamano: SIZE, forzar: bool) -> bool {
        unsafe {
            let Ok(marca) = self.motor.OnVideoStreamTick() else { return false };
            if !forzar && marca == self.ultimo_cuadro {
                return false;
            }
            let destino = RECT { left: 0, top: 0, right: tamano.cx, bottom: tamano.cy };
            let negro = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
            if self.motor.TransferVideoFrame(textura, None, &destino, Some(&negro)).is_err() {
                return false;
            }
            self.ultimo_cuadro = marca;
            true
        }
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        unsafe {
            let _ = self.motor.Shutdown();
        }
    }
}

/// "1:05" o "1:02:09".
pub fn duracion_en_texto(segundos: f64) -> String {
    let s = segundos.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}
