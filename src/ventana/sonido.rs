//! Los tonos propios, generados aquí mismo, y las alarmas que trae Windows.

use super::w;
use bienestar::alarma::DE_WINDOWS;
use std::{path::PathBuf, sync::OnceLock};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_MEMORY, SND_NODEFAULT};

const HZ: u32 = 22_050;

pub fn suave() {
    static ONDA: OnceLock<Vec<u8>> = OnceLock::new();
    tocar(ONDA.get_or_init(|| onda(&[660.0, 880.0], 1)));
}

pub fn alarma() {
    static ONDA: OnceLock<Vec<u8>> = OnceLock::new();
    tocar(ONDA.get_or_init(|| onda(&[880.0, 660.0, 880.0, 660.0], 3)));
}

/// Para oír una alarma al elegirla: un WAV del disco o, sin ruta, la clásica.
pub fn probar(ruta: &str) {
    if ruta.is_empty() {
        return alarma();
    }
    let ruta = w(ruta);
    // SAFETY: PlaySound ya ha leído el nombre cuando vuelve.
    unsafe { PlaySoundW(ruta.as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_ASYNC | SND_NODEFAULT) };
}

pub fn callar() {
    // SAFETY: sin sonido, para el que haya en marcha.
    unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
}

/// Rutas y nombres de las alarmas de Windows que hay en este PC.
pub fn de_windows() -> &'static [(String, &'static str)] {
    static LISTA: OnceLock<Vec<(String, &str)>> = OnceLock::new();
    LISTA.get_or_init(|| {
        let carpeta = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Media");
        let rutas = DE_WINDOWS.iter().map(|(archivo, nombre)| (carpeta.join(archivo), *nombre));
        rutas.filter(|(r, _)| r.is_file()).map(|(r, n)| (r.to_string_lossy().into_owned(), n)).collect()
    })
}

fn tocar(wav: &'static [u8]) {
    // SAFETY: con SND_MEMORY se pasa la memoria del WAV, que al ser 'static sigue
    // viva mientras suena.
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

fn onda(notas: &[f64], veces: usize) -> Vec<u8> {
    let mut muestras: Vec<i16> = Vec::new();
    for _ in 0..veces {
        for f in notas {
            for i in 0..HZ * 22 / 100 {
                let t = f64::from(i) / f64::from(HZ);
                let volumen = (t / 0.01).min(1.0) * (-6.0 * t).exp();
                muestras.push(((std::f64::consts::TAU * f * t).sin() * volumen * 22_000.0) as i16);
            }
        }
        muestras.extend(std::iter::repeat_n(0, HZ as usize * 35 / 100));
    }
    let bytes = muestras.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + bytes as usize);
    v.extend(b"RIFF");
    v.extend((36 + bytes).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes()); // PCM
    v.extend(1u16.to_le_bytes()); // mono
    v.extend(HZ.to_le_bytes());
    v.extend((HZ * 2).to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(bytes.to_le_bytes());
    v.extend(muestras.iter().flat_map(|m| m.to_le_bytes()));
    v
}
