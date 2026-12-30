//! Teclas multimedia y el panel de reproducción de Windows (SystemMediaTransportControls).
use kit::ventana::avisar;
use windows::Foundation::TypedEventHandler;
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Result, factory};

/// Los botones llegan como `Evento::Aviso(BOTON + botón)`.
pub const BOTON: u32 = 0x3000;
pub const TOCAR: u32 = BOTON;
pub const PAUSAR: u32 = BOTON + 1;
pub const SIGUIENTE: u32 = BOTON + 2;
pub const ANTERIOR: u32 = BOTON + 3;

pub struct Smtc(SystemMediaTransportControls);

impl Smtc {
    pub fn nuevo(ventana: isize) -> Result<Smtc> {
        let fabrica: ISystemMediaTransportControlsInterop = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        let c: SystemMediaTransportControls = unsafe { fabrica.GetForWindow(HWND(ventana as *mut _))? };
        c.SetIsEnabled(true)?;
        c.SetIsPlayEnabled(true)?;
        c.SetIsPauseEnabled(true)?;
        c.SetIsNextEnabled(true)?;
        c.SetIsPreviousEnabled(true)?;
        c.ButtonPressed(&TypedEventHandler::<SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, datos| {
            if let Some(d) = datos.as_ref() {
                let n = match d.Button()? {
                    SystemMediaTransportControlsButton::Play => TOCAR,
                    SystemMediaTransportControlsButton::Pause => PAUSAR,
                    SystemMediaTransportControlsButton::Next => SIGUIENTE,
                    SystemMediaTransportControlsButton::Previous => ANTERIOR,
                    _ => return Ok(()),
                };
                avisar(ventana, n);
            }
            Ok(())
        }))?;
        Ok(Smtc(c))
    }

    pub fn estado(&self, sonando: bool) {
        let _ = self.0.SetPlaybackStatus(if sonando { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused });
    }

    pub fn pista(&self, titulo: &str, artista: &str, video: bool) {
        let _ = (|| -> Result<()> {
            let d = self.0.DisplayUpdater()?;
            d.ClearAll()?;
            if video {
                d.SetType(MediaPlaybackType::Video)?;
                d.VideoProperties()?.SetTitle(&HSTRING::from(titulo))?;
            } else {
                d.SetType(MediaPlaybackType::Music)?;
                let m = d.MusicProperties()?;
                m.SetTitle(&HSTRING::from(titulo))?;
                m.SetArtist(&HSTRING::from(artista))?;
            }
            d.Update()
        })();
    }
}
