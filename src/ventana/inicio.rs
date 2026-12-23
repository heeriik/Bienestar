//! "Abrir al encender el PC". La app instalada lo lleva Windows (sale en Configuración, en
//! las aplicaciones de inicio); el `.exe` suelto, una entrada en el registro del usuario.

use super::{paquete, w};
use windows::{
    core::{Result, HSTRING},
    ApplicationModel::{StartupTask, StartupTaskState},
};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const CLAVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALOR: &str = "Bienestar";
/// El de `StartupTask` en `paquete/AppxManifest.xml`.
const TAREA: &str = "Bienestar";

/// Con esto la abre Windows cuando no hay que enseñar la ventana.
pub const ARGUMENTO: &str = "--inicio";

pub fn activado() -> bool {
    if paquete::instalada() { tarea().and_then(|t| t.State()).is_ok_and(puesta) } else { hay_entrada() }
}

/// Lo pone o lo quita, y devuelve cómo queda: si se desactivó en la Configuración de
/// Windows, solo se puede volver a activar allí.
pub fn poner(si: bool) -> bool {
    if paquete::instalada() {
        return cambiar_tarea(si).unwrap_or(false);
    }
    cambiar_entrada(si);
    si
}

/// Al abrirse. El `.exe` suelto, si se movió de carpeta, apunta la nueva. La app instalada,
/// si acaba de traer los datos del suelto, se queda también con el arranque; la entrada del
/// registro no la puede quitar, porque Windows no le deja tocar lo que no es suyo.
pub fn revisar(traidos: bool) {
    if hay_entrada() && (traidos || !paquete::instalada()) {
        poner(true);
    }
}

fn puesta(e: StartupTaskState) -> bool {
    e == StartupTaskState::Enabled || e == StartupTaskState::EnabledByPolicy
}

fn tarea() -> Result<StartupTask> {
    StartupTask::GetAsync(&HSTRING::from(TAREA))?.join()
}

fn cambiar_tarea(si: bool) -> Result<bool> {
    let t = tarea()?;
    if si {
        return Ok(puesta(t.RequestEnableAsync()?.join()?));
    }
    t.Disable()?;
    Ok(puesta(t.State()?))
}

fn hay_entrada() -> bool {
    let (clave, valor) = (w(CLAVE), w(VALOR));
    // SAFETY: solo se pregunta si existe; los punteros de salida pueden ser nulos.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            valor.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == 0
    }
}

fn cambiar_entrada(si: bool) {
    let (clave, valor) = (w(CLAVE), w(VALOR));
    if !si {
        // SAFETY: cadenas válidas; si no existe, no pasa nada.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, clave.as_ptr(), valor.as_ptr()) };
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let ruta = w(&format!("\"{}\" {ARGUMENTO}", exe.display()));
    // SAFETY: el tamaño es el del texto en bytes, con su cero final.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            valor.as_ptr(),
            REG_SZ,
            ruta.as_ptr().cast(),
            (ruta.len() * 2) as u32,
        )
    };
}
