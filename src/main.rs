#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod ventana;

#[cfg(windows)]
fn main() {
    if std::env::args().any(|a| a == ventana::widget::ARGUMENTO) {
        // La ha abierto Windows para el widget. Si algo falla, no hay a quién contárselo.
        let _ = ventana::widget::atender();
    } else {
        ventana::contador::ejecutar();
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Bienestar solo funciona en Windows.");
}
