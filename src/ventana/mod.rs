//! Todo lo que habla con Windows.
mod apps;
mod aviso;
pub mod contador;
mod inicio;
mod medio;
mod panel;
mod paquete;
mod pintar;
mod procesos;
mod sonido;
pub mod widget;

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND},
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::GetDpiForSystem,
        WindowsAndMessaging::{
            LoadCursorW, LoadIconW, RegisterClassExW, HICON, IDC_ARROW, WNDCLASSEXW, WNDPROC,
        },
    },
};

/// Texto en el formato que espera Windows (UTF-16 terminado en cero).
fn w(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}

/// Píxeles a 100 % de escala -> píxeles reales de esta pantalla.
fn px(n: i32) -> i32 {
    // SAFETY: no recibe punteros.
    let dpi = unsafe { GetDpiForSystem() }.max(96) as i32;
    n * dpi / 96
}

fn instancia() -> HINSTANCE {
    // SAFETY: nulo significa "este mismo ejecutable".
    unsafe { GetModuleHandleW(std::ptr::null()) }
}

fn icono() -> HICON {
    // SAFETY: el recurso 1 es el icono que mete build.rs.
    unsafe { LoadIconW(instancia(), std::ptr::without_provenance(1)) }
}

fn registrar_clase(nombre: &str, proc: WNDPROC, estilo: u32) {
    let nombre = w(nombre);
    // SAFETY: `nombre` vive durante la llamada y Windows copia la estructura.
    unsafe {
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: estilo,
            lpfnWndProc: proc,
            hInstance: instancia(),
            hIcon: icono(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: nombre.as_ptr(),
            ..std::mem::zeroed()
        });
    }
}

/// Esquinas redondeadas y barra oscura de Windows 11. Devuelve false si no las hay.
fn estilo_moderno(hwnd: HWND) -> bool {
    let poner = |que: i32, valor: u32| {
        // SAFETY: `valor` vive durante la llamada y se pasa su tamaño.
        unsafe { DwmSetWindowAttribute(hwnd, que as _, (&raw const valor).cast(), 4) == 0 }
    };
    poner(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
    poner(DWMWA_CAPTION_COLOR, pintar::FONDO);
    poner(DWMWA_BORDER_COLOR, pintar::BORDE);
    poner(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32)
}

const NADIE: HWND = std::ptr::null_mut();
