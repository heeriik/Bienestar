//! Apps instaladas (las del menú Inicio) y sus iconos.

use super::w;
use bienestar::catalogo::clave_de_acceso;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ},
        UI::Shell::{IShellItem, IShellLinkW, SHCreateItemFromParsingName, ShellLink, SIGDN_NORMALDISPLAY},
    },
};
use windows_sys::Win32::UI::{
    Shell::{ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON},
    WindowsAndMessaging::HICON,
};

/// Lo que se sabe de una app antes de usarla: nombre y de dónde sacar el icono.
#[derive(Clone)]
pub struct Ficha {
    pub nombre: String,
    pub icono: String,
}

pub fn iniciar() {
    // SAFETY: una vez, en el único hilo del programa.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

/// Cómo se llama en Inicio una app de la Tienda, por su identificador de Windows.
pub fn en_inicio(id: &str) -> Option<String> {
    let ruta = w(&format!(r"shell:AppsFolder\{id}"));
    // SAFETY: `ruta` vive durante la llamada, y el nombre se copia antes de soltarlo.
    unsafe {
        let app: IShellItem = SHCreateItemFromParsingName(PCWSTR(ruta.as_ptr()), None).ok()?;
        let nombre = app.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let t = nombre.to_string().unwrap_or_default();
        CoTaskMemFree(Some(nombre.0.cast()));
        let t = t.trim();
        (!t.is_empty()).then(|| t.into())
    }
}

fn accesos(carpeta: &Path, salida: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
        let ruta = e.path();
        if ruta.is_dir() {
            accesos(&ruta, salida);
        } else if ruta.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            salida.push(ruta);
        }
    }
}

struct Acceso {
    destino: String,
    argumentos: String,
    icono: String,
}

/// Cambia `%ProgramFiles%` y similares por su valor.
fn sin_variables(t: &str) -> String {
    let mut partes = t.split('%');
    let mut s = partes.next().unwrap_or_default().to_string();
    while let Some(variable) = partes.next() {
        s += &std::env::var(variable).unwrap_or_default();
        s += partes.next().unwrap_or_default();
    }
    s
}

fn leer_acceso(ruta: &Path) -> windows::core::Result<Acceso> {
    let archivo = w(&ruta.to_string_lossy());
    let texto = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
    let (mut destino, mut argumentos, mut icono, mut indice) = ([0u16; 1024], [0u16; 1024], [0u16; 1024], 0);
    // SAFETY: COM está iniciado y los búferes viven durante las llamadas.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistFile>()?.Load(PCWSTR(archivo.as_ptr()), STGM_READ)?;
        l.GetPath(&mut destino, std::ptr::null_mut(), 0)?;
        l.GetArguments(&mut argumentos)?;
        let _ = l.GetIconLocation(&mut icono, &mut indice); // si falla, vale el del programa
    }
    let destino = texto(&destino);
    let icono = match sin_variables(&texto(&icono)) {
        i if Path::new(&i).is_file() => format!("{i},{indice}"),
        _ => destino.clone(),
    };
    Ok(Acceso { destino, argumentos: texto(&argumentos), icono })
}

pub fn instaladas() -> BTreeMap<String, Ficha> {
    let var = |v| std::env::var_os(v).map(PathBuf::from).unwrap_or_default();
    let windows = var("WINDIR").to_string_lossy().into_owned();
    let mut rutas = Vec::new();
    for base in ["PROGRAMDATA", "APPDATA"] {
        accesos(&var(base).join(r"Microsoft\Windows\Start Menu\Programs"), &mut rutas);
    }
    let mut apps = BTreeMap::new();
    for ruta in rutas {
        let nombre = ruta.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let Ok(a) = leer_acceso(&ruta) else { continue };
        if let Some(clave) = clave_de_acceso(&nombre, &a.destino, &a.argumentos, &windows) {
            let ficha = Ficha { nombre, icono: a.icono };
            // "Word" antes que "Word (modo seguro)".
            let e = apps.entry(clave).or_insert_with(|| ficha.clone());
            if ficha.nombre.len() < e.nombre.len() {
                *e = ficha;
            }
        }
    }
    apps
}

thread_local!(static ICONOS: RefCell<HashMap<String, HICON>> = RefCell::new(HashMap::new()));

/// Icono de un archivo, o de "archivo,número". Se carga la primera vez que se dibuja.
pub fn icono(archivo: &str) -> HICON {
    if archivo.is_empty() {
        return std::ptr::null_mut();
    }
    ICONOS.with_borrow_mut(|m| *m.entry(archivo.into()).or_insert_with(|| cargar(archivo)))
}

fn cargar(archivo: &str) -> HICON {
    // SAFETY: cadenas y salidas válidas; si algo falla, el icono queda nulo.
    unsafe {
        if let Some((ruta, n)) = archivo.rsplit_once(',').and_then(|(r, n)| Some((r, n.parse().ok()?))) {
            let mut i = std::ptr::null_mut();
            ExtractIconExW(w(ruta).as_ptr(), n, &mut i, std::ptr::null_mut(), 1);
            return i;
        }
        let mut i: SHFILEINFOW = std::mem::zeroed();
        SHGetFileInfoW(w(archivo).as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON);
        i.hIcon
    }
}
