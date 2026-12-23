//! Bienestar puede ser una app instalada (un paquete MSIX) o el `.exe` suelto. Aquí se sabe
//! cuál de las dos es y cómo se ha abierto.

use super::{inicio, procesos::texto_de};
use std::sync::OnceLock;
use windows::{
    core::{Result, HSTRING},
    ApplicationModel::{Activation::ActivationKind, AppInstance},
    Win32::{
        System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER},
        UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE},
    },
};
use windows_sys::Win32::Storage::Packaging::Appx::{GetCurrentApplicationUserModelId, GetCurrentPackageFullName};

/// Cómo empieza el nombre completo del paquete; ver `paquete/AppxManifest.xml`.
const NOMBRE: &str = "Bienestar_";

/// Abre la ventana en el historial.
pub const HISTORIAL: &str = "--historial";

pub fn instalada() -> bool {
    static SI: OnceLock<bool> = OnceLock::new();
    *SI.get_or_init(|| {
        let (mut b, mut n) = ([0u16; 256], 256);
        // SAFETY: `n` lleva el tamaño del búfer.
        let bien = unsafe { GetCurrentPackageFullName(&mut n, b.as_mut_ptr()) == 0 };
        // Un .exe suelto abierto desde otra app puede heredar el paquete de esa app.
        bien && texto_de(&b).starts_with(NOMBRE)
    })
}

/// Si la ha abierto Windows al encender el PC, y no alguien que quiere ver la ventana.
pub fn al_encender() -> bool {
    if instalada() {
        let como = AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind());
        return como.is_ok_and(|c| c == ActivationKind::StartupTask);
    }
    std::env::args().any(|a| a == inicio::ARGUMENTO)
}

pub fn pide_historial() -> bool {
    std::env::args().any(|a| a == HISTORIAL)
}

/// Abre la app instalada, como si se pulsara en el menú Inicio.
pub fn abrir(argumentos: &str) -> Result<()> {
    let (mut b, mut n) = ([0u16; 256], 256);
    // SAFETY: `n` lleva el tamaño del búfer; lo demás son llamadas a objetos válidos.
    unsafe {
        GetCurrentApplicationUserModelId(&mut n, b.as_mut_ptr());
        let app = HSTRING::from(texto_de(&b));
        let gestor: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        let _ = CoAllowSetForegroundWindow(&gestor, None);
        gestor.ActivateApplication(&app, &HSTRING::from(argumentos), AO_NONE)?;
    }
    Ok(())
}
