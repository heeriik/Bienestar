//! Con qué avisa una app al llegar al límite. Se guarda como un texto: vacío es la
//! alarma clásica; si no, la ruta de un archivo de sonido o de vídeo.

/// Las alarmas que trae Windows en su carpeta `Media`, con el nombre que les da su Reloj.
pub const DE_WINDOWS: [(&str, &str); 10] = [
    ("Alarm01.wav", "Campanas"),
    ("Alarm02.wav", "Xilófono"),
    ("Alarm03.wav", "Acordes"),
    ("Alarm04.wav", "Toque"),
    ("Alarm05.wav", "Tintineo"),
    ("Alarm06.wav", "Transición"),
    ("Alarm07.wav", "Descendente"),
    ("Alarm08.wav", "Rebote"),
    ("Alarm09.wav", "Eco"),
    ("Alarm10.wav", "Ascendente"),
];

/// Tipos de archivo que se ofrecen al elegir uno propio.
pub const SONIDOS: [&str; 8] = ["mp3", "wav", "m4a", "aac", "wma", "flac", "ogg", "opus"];
pub const VIDEOS: [&str; 8] = ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "3gp"];

/// Carpeta y nombre del archivo de una ruta de Windows.
fn partir(ruta: &str) -> (&str, &str) {
    ruta.rsplit_once(['\\', '/']).unwrap_or(("", ruta))
}

pub fn es_video(ruta: &str) -> bool {
    let tipo = partir(ruta).1.rsplit_once('.').map_or("", |(_, t)| t);
    VIDEOS.iter().any(|v| v.eq_ignore_ascii_case(tipo))
}

/// El nombre de una alarma de Windows, o None si es un archivo del usuario.
fn de_windows(ruta: &str) -> Option<&'static str> {
    let (carpeta, archivo) = partir(ruta);
    let en_media = partir(carpeta).1.eq_ignore_ascii_case("Media");
    DE_WINDOWS.iter().find(|(a, _)| en_media && a.eq_ignore_ascii_case(archivo)).map(|(_, nombre)| *nombre)
}

/// Si es un archivo elegido por el usuario.
pub fn es_propia(ruta: &str) -> bool {
    !ruta.is_empty() && de_windows(ruta).is_none()
}

/// Cómo se enseña: "Clásica", "Campanas" o "gato.mp4".
pub fn nombre(ruta: &str) -> &str {
    if ruta.is_empty() { "Clásica" } else { de_windows(ruta).unwrap_or(partir(ruta).1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres() {
        let rutas = ["", r"C:\WINDOWS\Media\alarm02.wav", r"D:\vídeos\Mi gato.v2.MP4", "suelto.mp3"];
        assert_eq!(rutas.map(nombre), ["Clásica", "Xilófono", "Mi gato.v2.MP4", "suelto.mp3"]);
        assert_eq!(rutas.map(es_propia), [false, false, true, true]);
        // Con el mismo nombre pero en otra carpeta, es del usuario.
        assert_eq!(nombre(r"C:\Users\yo\Alarm02.wav"), "Alarm02.wav");
    }

    #[test]
    fn videos_y_sonidos() {
        assert!([r"C:\a\b.mp4", r"C:\a\b.WebM", "/a/b.mov"].iter().all(|r| es_video(r)));
        assert!(!["", r"C:\a\b.mp3", r"C:\mp4\b", r"C:\a.mp4\b.wav", "mp4"].iter().any(|r| es_video(r)));
    }
}
