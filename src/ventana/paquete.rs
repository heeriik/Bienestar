//! Bienestar puede ser una app instalada (un paquete MSIX) o el `.exe` suelto. Aquí se sabe
//! cuál de las dos es, cómo se ha abierto y dónde guarda sus datos.

use super::{inicio, procesos::texto_de, w};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows::{
    core::{Result, HSTRING},
    ApplicationModel::{Activation::ActivationKind, AppInstance},
    Storage::ApplicationData,
    Win32::{
        System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER},
        UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE},
    },
};
use windows_sys::Win32::{
    Storage::Packaging::Appx::GetCurrentApplicationUserModelId,
    System::Recovery::{RegisterApplicationRestart, RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT},
};

/// Cómo acaba el nombre que le da Windows: es el `Id` de `paquete/AppxManifest.xml`. Lo de
/// delante no se sabe, porque en la Microsoft Store lo pone Microsoft.
const ID: &str = "!Bienestar";

/// Abre la ventana en el historial.
pub const HISTORIAL: &str = "--historial";

/// Cómo la llama Windows, si está instalada.
fn nombre() -> Option<&'static str> {
    static NOMBRE: OnceLock<Option<String>> = OnceLock::new();
    let nombre = NOMBRE.get_or_init(|| {
        let (mut b, mut n) = ([0u16; 256], 256);
        // SAFETY: `n` lleva el tamaño del búfer.
        let bien = unsafe { GetCurrentApplicationUserModelId(&mut n, b.as_mut_ptr()) == 0 };
        // Un .exe suelto abierto desde otra app puede heredar el paquete de esa app.
        bien.then(|| texto_de(&b)).filter(|t| t.ends_with(ID))
    });
    nombre.as_deref()
}

pub fn instalada() -> bool {
    nombre().is_some()
}

/// Donde guarda sus datos. Los de la app instalada van en la carpeta que le da Windows, que
/// la borra al desinstalarla.
pub fn carpeta() -> &'static Path {
    static CARPETA: OnceLock<PathBuf> = OnceLock::new();
    CARPETA.get_or_init(|| {
        let suya = || ApplicationData::Current()?.LocalFolder()?.Path();
        match instalada().then(suya) {
            Some(Ok(ruta)) => ruta.to_os_string().into(),
            _ => carpeta_suelta(),
        }
    })
}

/// La del `.exe` suelto. Hasta la 1.6 la usaba también la app instalada.
pub fn carpeta_suelta() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Bienestar")
}

/// Si la ha abierto Windows, al encender el PC o tras actualizarla, y no alguien que quiere
/// ver la ventana.
pub fn la_abre_windows() -> bool {
    let tarea = || AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).is_ok_and(|c| c == ActivationKind::StartupTask);
    std::env::args().any(|a| a == inicio::ARGUMENTO) || (instalada() && tarea())
}

/// Para actualizarla, la Microsoft Store cierra la que está en marcha. Con esto, Windows la
/// vuelve a abrir al acabar.
pub fn volver_al_actualizarse() {
    if instalada() {
        let argumento = w(inicio::ARGUMENTO);
        // SAFETY: cadena válida durante la llamada; Windows la copia.
        unsafe { RegisterApplicationRestart(argumento.as_ptr(), RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT) };
    }
}

pub fn pide_historial() -> bool {
    std::env::args().any(|a| a == HISTORIAL)
}

/// Abre la app instalada, como si se pulsara en el menú Inicio.
pub fn abrir(argumentos: &str) -> Result<()> {
    let app = HSTRING::from(nombre().unwrap_or_default());
    // SAFETY: llamadas a objetos válidos, con cadenas que viven mientras tanto.
    unsafe {
        let gestor: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        let _ = CoAllowSetForegroundWindow(&gestor, None);
        gestor.ActivateApplication(&app, &HSTRING::from(argumentos), AO_NONE)?;
    }
    Ok(())
}
