#![cfg(target_os = "windows")]

mod directx_atlas;
mod directx_devices;
mod directx_renderer;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{Context, Result};
use parking_lot::Mutex;
use windows::Win32::Foundation::HWND;

use directx_devices::{DirectXDevices, try_to_recover_from_device_lost};
pub use directx_renderer::D3D11Renderer;
use directx_renderer::warm_up;

/// Text rendering preferences used by the D3D11 glyph shaders.
#[derive(Clone, Copy)]
pub struct FontRenderingParams {
    pub gamma_ratios: [f32; 4],
    pub grayscale_enhanced_contrast: f32,
    pub subpixel_enhanced_contrast: f32,
    pub is_bgr: bool,
}

/// Shared D3D11 devices for windows in one graphics session.
#[derive(Clone)]
pub struct D3D11Session {
    devices: DirectXDevices,
    disable_direct_composition: bool,
    invalidate_devices: Arc<AtomicBool>,
    /// BoltTorrent: these are Windows' own devices, which draw with the processor, until the card's
    /// are there. A driver may take a third of a second to make one, and somebody waits for the
    /// window.
    stand_in: bool,
    /// BoltTorrent: a window has shown its first frame.
    presented: Arc<AtomicBool>,
}

/// BoltTorrent: held while a driver makes the card's devices. The process may not end meanwhile.
static MAKING: Mutex<()> = Mutex::new(());

/// BoltTorrent: waits for a driver that is making devices, before the process ends.
pub fn finish_making() {
    drop(MAKING.lock());
}

impl D3D11Session {
    /// Creates the device set shared by the windows of a platform instance.
    pub fn new(disable_direct_composition: bool) -> Result<Self> {
        // BoltTorrent: without composition a window has one swap chain at a time, and its picture
        // could not stay while the devices change.
        let software = (!disable_direct_composition)
            .then(DirectXDevices::software)
            .and_then(|made| {
                made.inspect_err(|e| log::warn!("No software devices to begin with: {e:#}"))
                    .ok()
            });
        let stand_in = software.is_some();
        let devices = match software {
            Some(devices) => devices,
            None => DirectXDevices::new().context("Creating DirectX devices")?,
        };
        Ok(Self {
            devices,
            disable_direct_composition,
            invalidate_devices: Arc::new(AtomicBool::new(false)),
            stand_in,
            presented: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Whether windows need a DirectComposition presentation target.
    pub fn uses_direct_composition(&self) -> bool {
        !self.disable_direct_composition
    }

    /// Creates the renderer for a window with the platform's font preferences.
    pub fn create_renderer(
        &self,
        hwnd: HWND,
        font_params: FontRenderingParams,
    ) -> Result<D3D11Renderer> {
        D3D11Renderer::new(
            hwnd,
            &self.devices,
            self.disable_direct_composition,
            font_params,
            self.invalidate_devices.clone(),
            self.presented.clone(),
        )
        .context("Creating DirectX renderer")
    }

    /// Rebuilds one window's resources using the recovered session's devices.
    pub fn recover_renderer(&self, renderer: &mut D3D11Renderer) -> Result<()> {
        renderer.handle_device_lost(&self.devices)
    }

    /// BoltTorrent: whether both draw with the same devices.
    pub fn same_devices(&self, other: &Self) -> bool {
        self.devices.device == other.devices.device
    }

    /// True for snapshots of the same session, including after device replacement.
    pub fn same_session(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.invalidate_devices, &other.invalidate_devices)
    }

    /// Returns a check for the frame thread. On device loss the callback receives
    /// the replacement session snapshot to install before drawing again.
    ///
    /// BoltTorrent: so it does when the card's devices take over from the stand-in, and it hears
    /// whether anything was lost. They are asked for once a window has its first frame.
    pub fn device_monitor(
        &self,
        on_recovered: impl Fn(&D3D11Session, bool) + Send + 'static,
    ) -> impl FnMut() -> Result<()> + Send + 'static {
        let mut graphics = self.clone();
        let mut coming: Option<JoinHandle<Result<DirectXDevices>>> = None;
        move || {
            if graphics.stand_in && coming.is_none() && graphics.presented.load(Ordering::Acquire) {
                let maker = std::thread::Builder::new().name("Graphics".to_owned());
                coming = maker
                    .spawn(|| {
                        let _making = MAKING.lock();
                        let devices = DirectXDevices::new()?;
                        // A driver that sees our shaders for the first time compiles them for a
                        // tenth of a second. It has them then when the window asks.
                        warm_up(&devices.device)?;
                        Ok(devices)
                    })
                    .inspect_err(|e| log::warn!("The window is drawn by the processor: {e}"))
                    .ok();
                graphics.stand_in = coming.is_some();
            }
            if let Some(made) = coming.take_if(|making| making.is_finished()) {
                graphics.stand_in = false;
                match made.join() {
                    Ok(Ok(devices)) => {
                        graphics.devices = devices;
                        on_recovered(&graphics, false);
                        return Ok(());
                    }
                    Ok(Err(e)) => log::warn!("The window is drawn by the processor: {e:#}"),
                    Err(_) => log::error!("The window is drawn by the processor: the driver panicked"),
                }
            }
            let device_lost = unsafe { graphics.devices.device.GetDeviceRemovedReason() };
            if let Err(error) = device_lost {
                log::error!("DirectX device lost detected: {error:?}");
            } else if !graphics.invalidate_devices.swap(false, Ordering::Acquire) {
                return Ok(());
            }

            // Recreating the device too soon after loss can leave windows blank.
            std::thread::sleep(Duration::from_millis(350));
            graphics.devices = try_to_recover_from_device_lost(|| {
                DirectXDevices::new()
                    .context("Failed to recreate new DirectX devices after device lost")
            })?;
            log::info!("DirectX devices successfully recreated.");
            (graphics.stand_in, coming) = (false, None);

            on_recovered(&graphics, true);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// BoltTorrent: a window is not kept waiting for a driver, and hears when its devices are there.
    #[test]
    fn the_card_takes_over_after_the_first_frame() -> Result<()> {
        let session = D3D11Session::new(false)?;
        assert!(session.stand_in);
        let (tell, told) = mpsc::channel();
        let mut look = session.device_monitor(move |now, lost| {
            tell.send((now.clone(), lost)).unwrap();
        });
        look()?;
        std::thread::sleep(Duration::from_millis(50));
        look()?;
        assert!(told.try_recv().is_err(), "nothing was shown yet");

        session.presented.store(true, Ordering::Release);
        let (now, lost) = (0..3000)
            .find_map(|_| {
                look().unwrap();
                std::thread::sleep(Duration::from_millis(10));
                told.try_recv().ok()
            })
            .context("the devices never came")?;
        assert!(!lost, "the stand-in was not lost");
        assert!(now.same_session(&session));
        assert!(!now.same_devices(&session));
        // Only once.
        look()?;
        assert!(told.try_recv().is_err());
        finish_making();
        Ok(())
    }
}
