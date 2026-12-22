//! eframe muestra siempre la ventana tras el primer fotograma. Para arrancar en la bandeja
//! sin parpadeos, se vuelve invisible con DWM hasta que se puede ocultar de verdad.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};

pub struct Cloak(HWND);

impl Cloak {
    pub fn new(window: &impl HasWindowHandle) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let cloak = Self(HWND(handle.hwnd.get() as *mut _));
        cloak.set(true);
        Some(cloak)
    }

    fn set(&self, on: bool) {
        let value = i32::from(on);
        // SAFETY: la ventana es de este proceso y `value` vive durante la llamada.
        let _ = unsafe { DwmSetWindowAttribute(self.0, DWMWA_CLOAK, (&raw const value).cast(), 4) };
    }
}

impl Drop for Cloak {
    fn drop(&mut self) {
        self.set(false);
    }
}
