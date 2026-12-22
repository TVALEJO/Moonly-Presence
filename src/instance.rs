//! Una sola instancia, y avisos entre procesos para mostrar o cerrar la que ya está abierta.
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, ReleaseMutex, SetEvent, WaitForMultipleObjects,
    WaitForSingleObject,
};
use windows::core::HSTRING;

/// `MOONLY_INSTANCE` separa las pruebas de la app que ya esté en uso.
fn name(kind: &str) -> HSTRING {
    let suffix = std::env::var("MOONLY_INSTANCE").unwrap_or_default();
    HSTRING::from(format!("Local\\MoonlyPresence{suffix}.{kind}"))
}

fn event(kind: &str) -> windows::core::Result<HANDLE> {
    // SAFETY: el nombre vive durante la llamada; se crea o se abre un evento de reinicio automático.
    unsafe { CreateEventW(None, false, false, &name(kind)) }
}

/// Mientras existe, esta es la única instancia. Debe soltarse en el hilo que la obtuvo.
pub struct Guard(HANDLE);

impl Guard {
    /// Espera como máximo `wait` a que termine la instancia anterior.
    pub fn acquire(wait: Duration) -> Option<Self> {
        // SAFETY: el identificador se comprueba y se cierra si no se obtiene la exclusión.
        unsafe {
            let handle = CreateMutexW(None, false, &name("Lock")).ok()?;
            let result = WaitForSingleObject(handle, wait.as_millis() as u32);
            if result == WAIT_OBJECT_0 || result == WAIT_ABANDONED {
                return Some(Self(handle));
            }
            let _ = CloseHandle(handle);
            None
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y pertenece a este valor.
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Show,
    Quit,
}

pub fn send(signal: Signal) {
    let kind = if signal == Signal::Show {
        "Show"
    } else {
        "Quit"
    };
    if let Ok(handle) = event(kind) {
        // SAFETY: el identificador acaba de crearse. Si nadie más lo tiene abierto, no pasa nada.
        unsafe {
            let _ = SetEvent(handle);
            let _ = CloseHandle(handle);
        }
    }
}

/// Llama a `received` desde otro hilo cada vez que llega un aviso.
pub fn listen(received: impl Fn(Signal) + Send + 'static) {
    let (Ok(show), Ok(quit)) = (event("Show"), event("Quit")) else {
        return;
    };
    let handles = [show.0 as usize, quit.0 as usize];
    std::thread::spawn(move || {
        let handles = handles.map(|handle| HANDLE(handle as *mut _));
        loop {
            // SAFETY: los eventos permanecen abiertos hasta que termina el proceso.
            let result = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
            match result.0.wrapping_sub(WAIT_OBJECT_0.0) {
                0 => received(Signal::Show),
                1 => received(Signal::Quit),
                _ => return,
            }
        }
    });
}
