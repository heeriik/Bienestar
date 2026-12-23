//! Guarda las apps, sus límites y lo usado hoy en un archivo de texto con secciones, y
//! los días anteriores en otro.

use crate::{
    catalogo::es_de_windows,
    grafica::SEPARADAS,
    historial::Historial,
    registro::{App, Limite, Modo, Registro, RATO_CORREGIR, TODO_EL_DIA},
    reloj::MAXIMO,
    sitio::Sitio,
};
use std::{
    collections::HashMap,
    fmt::Write,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::SystemTime,
};

pub struct Datos {
    carpeta: PathBuf,
    /// Dónde está el contador, en píxeles.
    pub posicion: Option<(i32, i32)>,
    /// El sitio fijo elegido, o None si se ha arrastrado a otro lado.
    pub sitio: Option<Sitio>,
    pub oculto: bool,
    pub ventana: Option<Ventana>,
}

/// Cómo se dejó la ventana principal, para abrirla igual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ventana {
    /// Izquierda, arriba, derecha y abajo cuando no está maximizada.
    pub bordes: [i32; 4],
    pub maximizada: bool,
}

impl Ventana {
    /// Lee "izquierda arriba derecha abajo maximizada".
    fn leer(t: &str) -> Option<Ventana> {
        let n: Vec<i32> = t.split(' ').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let [x, y, derecha, abajo, maximizada] = n[..] else { return None };
        (x < derecha && y < abajo).then_some(Ventana { bordes: [x, y, derecha, abajo], maximizada: maximizada == 1 })
    }
}

const ARCHIVO: &str = "datos.ini";
const HISTORIAL: &str = "historial.txt";

/// Versión del archivo. La 1 no la llevaba escrita; la 3 añadió las duraciones.
const VERSION: i64 = 3;

/// Cuándo se guardaron los datos por última vez.
pub fn guardados(carpeta: &Path) -> Option<SystemTime> {
    fs::metadata(carpeta.join(ARCHIVO)).and_then(|m| m.modified()).ok()
}

/// Copia los datos de una carpeta a otra que todavía no tenga, y dice si lo ha hecho.
pub fn traer(de: &Path, a: &Path) -> io::Result<bool> {
    if a.join(ARCHIVO).exists() || !de.join(ARCHIVO).exists() {
        return Ok(false);
    }
    fs::create_dir_all(a)?;
    if de.join(HISTORIAL).exists() {
        fs::copy(de.join(HISTORIAL), a.join(HISTORIAL))?;
    }
    // Este, el último: mientras no esté, la próxima vez se vuelve a copiar todo.
    fs::copy(de.join(ARCHIVO), a.join(ARCHIVO))?;
    Ok(true)
}

type Seccion<'a> = HashMap<&'a str, &'a str>;

fn num(s: &Seccion, k: &str) -> Option<i64> {
    s.get(k)?.parse().ok()
}

impl Datos {
    /// Lee lo guardado. El `bool` es true si es la primera vez que se abre la app.
    pub fn cargar(carpeta: PathBuf) -> (Datos, Registro, bool) {
        let leer = |archivo| fs::read(carpeta.join(archivo)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        let historial = Historial::leer(&leer(HISTORIAL).unwrap_or_default());
        let texto = leer(ARCHIVO);
        let primera_vez = texto.is_none();
        let texto = texto.unwrap_or_default();

        let mut general = Seccion::new();
        let mut secciones: Vec<(&str, Seccion)> = Vec::new();
        for l in texto.lines().map(str::trim) {
            if let Some(clave) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                secciones.push((clave, Seccion::new()));
            } else if let Some((k, v)) = l.split_once('=') {
                secciones.last_mut().map_or(&mut general, |s| &mut s.1).insert(k.trim(), v.trim());
            }
        }

        // Antes no se podía elegir cuánto dura la pausa ni cada cuánto suena la alarma:
        // al actualizar, un rato para cambiar los límites que ya estaban en marcha.
        let corregir = if num(&general, "version").unwrap_or(1) < VERSION { RATO_CORREGIR } else { 0.0 };
        // Hasta la 1.5.0, mirar el panel de widgets contaba como usar una app.
        secciones.retain(|(clave, _)| !es_de_windows(clave));
        let apps = secciones.iter().map(|(clave, s)| (clave.to_string(), App { corregir, ..leer_app(clave, s) })).collect();
        // De qué app es cada color, separadas por «/», que no cabe en el nombre de un programa.
        let mut colores: [String; SEPARADAS] = Default::default();
        for (color, clave) in colores.iter_mut().zip(general.get("colores").unwrap_or(&"").split('/')) {
            *color = clave.into();
        }
        let registro = Registro { dia: num(&general, "dia"), apps, historial, colores, ..Default::default() };
        let posicion = num(&general, "x").zip(num(&general, "y")).map(|(x, y)| (x as i32, y as i32));
        // Hasta la 1.3 solo se podía arrastrar: quien lo hizo lo sigue teniendo donde lo dejó.
        let sitio = general.get("sitio").and_then(|t| Sitio::leer(t)).or(posicion.is_none().then(Sitio::default));
        let ventana = general.get("ventana").and_then(|t| Ventana::leer(t));
        (Datos { carpeta, posicion, sitio, oculto: num(&general, "oculto") == Some(1), ventana }, registro, primera_vez)
    }

    pub fn guardar(&self, r: &mut Registro) -> io::Result<()> {
        fs::create_dir_all(&self.carpeta)?;
        // El historial va primero: si algo se corta entre los dos, al volver a abrir el día
        // sigue en el otro archivo y se apunta de nuevo.
        let historial = self.guardar_historial(&mut r.historial);
        let mut t = format!("version={VERSION}\n");
        if let Some(d) = r.dia {
            let _ = writeln!(t, "dia={d}");
        }
        if let Some((x, y)) = self.posicion {
            let _ = writeln!(t, "x={x}\ny={y}");
        }
        if let Some(Sitio(c, f)) = self.sitio {
            let _ = writeln!(t, "sitio={c} {f}");
        }
        let _ = writeln!(t, "oculto={}", i32::from(self.oculto));
        if let Some(Ventana { bordes: [x, y, derecha, abajo], maximizada }) = self.ventana {
            let _ = writeln!(t, "ventana={x} {y} {derecha} {abajo} {}", i32::from(maximizada));
        }
        r.circulo(); // pone al día los colores, aunque la ventana no se haya abierto
        let _ = writeln!(t, "colores={}", r.colores.join("/"));
        for (clave, a) in &r.apps {
            escribir_app(&mut t, clave, a);
        }
        let ruta = self.carpeta.join(ARCHIVO);
        if fs::read(&ruta).is_ok_and(|b| b == t.as_bytes()) {
            return historial; // ya está todo guardado
        }
        // Escribir aparte y cambiar, para no perder los datos si se va la luz.
        let tmp = ruta.with_extension("tmp");
        fs::write(&tmp, t)?;
        fs::rename(&tmp, &ruta)?;
        historial
    }

    /// Añade los días que falten al final del archivo. Si no se puede, quedan para la próxima.
    fn guardar_historial(&self, h: &mut Historial) -> io::Result<()> {
        let nuevas = h.por_escribir();
        if !nuevas.is_empty() {
            let mut f = fs::OpenOptions::new().create(true).append(true).open(self.carpeta.join(HISTORIAL))?;
            f.write_all(nuevas.as_bytes())?;
            f.sync_all()?;
            h.escrito();
        }
        Ok(())
    }
}

fn leer_limite(s: &Seccion, k: &str) -> Option<Limite> {
    // "modo minutos pausa alarma"; los dos últimos faltan en archivos antiguos.
    let mut partes = s.get(k)?.split(' ');
    let modo = match partes.next()? {
        "alarma" => Modo::Alarma,
        "descanso" => Modo::Descanso,
        _ => Modo::Dia,
    };
    let mut minutos = || Some(partes.next()?.parse::<u32>().ok()?.clamp(1, MAXIMO));
    let base = Limite::default();
    Some(Limite { minutos: minutos()?, modo, pausa: minutos().unwrap_or(base.pausa), alarma: minutos().unwrap_or(base.alarma) })
}

fn leer_app(clave: &str, s: &Seccion) -> App {
    let texto = |k: &str| s.get(k).map(|v| v.to_string());
    App {
        nombre: texto("nombre").unwrap_or_else(|| clave.into()),
        icono: texto("icono").unwrap_or_default(),
        suena: texto("suena").unwrap_or_default(),
        hoy: num(s, "hoy").unwrap_or(0).max(0) as f64,
        tramo: num(s, "tramo").unwrap_or(0).max(0) as f64,
        ultimo: num(s, "ultimo").unwrap_or(0),
        limite: leer_limite(s, "limite"),
        pendiente: s.contains_key("pendiente").then(|| leer_limite(s, "pendiente")),
        aviso: num(s, "aviso").and_then(|n| u32::try_from(n).ok()),
        pausada: num(s, "pausada").map(|t| if t == 1 { TODO_EL_DIA } else { t }),
        ..App::default()
    }
}

fn escribir_app(t: &mut String, clave: &str, a: &App) {
    let limite = |l: Limite| {
        let modo = match l.modo {
            Modo::Alarma => "alarma",
            Modo::Descanso => "descanso",
            Modo::Dia => "pausa",
        };
        format!("{modo} {} {} {}", l.minutos, l.pausa, l.alarma)
    };
    let _ = writeln!(t, "\n[{clave}]\nnombre={}\nicono={}\nhoy={}", a.nombre, a.icono, a.hoy as i64);
    let _ = writeln!(t, "tramo={}\nultimo={}", a.tramo as i64, a.ultimo);
    if !a.suena.is_empty() {
        let _ = writeln!(t, "suena={}", a.suena);
    }
    if let Some(l) = a.limite {
        let _ = writeln!(t, "limite={}", limite(l));
    }
    if let Some(p) = a.pendiente {
        let _ = writeln!(t, "pendiente={}", p.map_or("quitar".into(), limite));
    }
    if let Some(n) = a.aviso {
        let _ = writeln!(t, "aviso={n}");
    }
    if let Some(vuelve) = a.pausada {
        let _ = writeln!(t, "pausada={}", if vuelve == TODO_EL_DIA { 1 } else { vuelve });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carpeta(n: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("bienestar-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&c);
        c
    }

    #[test]
    fn guardar_y_cargar() {
        let dir = carpeta("ida");
        let (mut d, mut r, primera) = Datos::cargar(dir.clone());
        assert!(primera && r.apps.is_empty());
        let l = |minutos, modo| Some(Limite { minutos, modo, pausa: 30, alarma: 2 });
        let base = App { nombre: "Uno = 1 [x]".into(), icono: r"C:\a b\ñ.exe".into(), hoy: 75.0, ..App::default() };
        r.dia = Some(100);
        r.apps.insert("uno.exe".into(), base.clone());
        r.apps.insert("dos[1].exe".into(), App { limite: l(60, Modo::Dia), pendiente: Some(None), aviso: Some(0), pausada: Some(TODO_EL_DIA), ..base.clone() });
        let suena = r"C:\mis = vídeos [x]\año #1.mp4".into();
        r.apps.insert("tres.exe".into(), App { suena, limite: l(15, Modo::Alarma), pendiente: Some(l(90, Modo::Dia)), ..base.clone() });
        r.apps.insert("cuatro.exe".into(), App { limite: l(7, Modo::Descanso), pausada: Some(1_700_000_000), tramo: 420.0, ultimo: 1_699_999_990, ..base });
        assert_eq!((d.posicion, d.sitio), (None, Some(Sitio(2, 2))));
        d.posicion = Some((-50, 40));
        d.sitio = Some(Sitio(0, 1));
        d.oculto = true;
        assert_eq!(d.ventana, None);
        d.ventana = Some(Ventana { bordes: [-1500, 20, -400, 720], maximizada: true });
        d.guardar(&mut r).unwrap();
        d.guardar(&mut r).unwrap();

        let (d2, r2, primera) = Datos::cargar(dir.clone());
        assert!(!primera && d2.oculto);
        assert_eq!((d2.posicion, d2.sitio, r2.dia), (Some((-50, 40)), Some(Sitio(0, 1)), Some(100)));
        assert_eq!((r2.apps, d2.ventana), (r.apps.clone(), d.ventana));
        // Cada app sigue con su color después de cerrar.
        assert!(r.colores.contains(&"dos[1].exe".to_string()));
        assert_eq!(r2.colores, r.colores);
        // Arrastrado a mano: se queda donde está, sin sitio fijo.
        d.sitio = None;
        d.guardar(&mut r).unwrap();
        assert_eq!(Datos::cargar(dir.clone()).0.sitio, None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn solo_escribe_si_algo_cambia() {
        let dir = carpeta("quieto");
        let archivo = dir.join(ARCHIVO);
        let (mut d, mut r, _) = Datos::cargar(dir.clone());
        d.guardar(&mut r).unwrap();
        // Con una fecha vieja: si se vuelve a escribir, la pierde.
        let vieja = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        fs::File::options().write(true).open(&archivo).unwrap().set_modified(vieja).unwrap();
        let fecha = || fs::metadata(&archivo).unwrap().modified().unwrap();
        d.guardar(&mut r).unwrap();
        assert_eq!(fecha(), vieja);
        d.oculto = true;
        d.guardar(&mut r).unwrap();
        assert_ne!(fecha(), vieja);
        // Si alguien lo borra o lo cambia, vuelve a quedar bien.
        fs::remove_file(&archivo).unwrap();
        d.guardar(&mut r).unwrap();
        assert!(Datos::cargar(dir.clone()).0.oculto);
        fs::write(&archivo, "otra cosa").unwrap();
        d.guardar(&mut r).unwrap();
        assert!(Datos::cargar(dir.clone()).0.oculto);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn el_historial_sobrevive_a_cerrar_y_a_cortes() {
        let dir = carpeta("historial");
        let archivo = dir.join(HISTORIAL);
        let usa = |r: &mut Registro, dia, seg| {
            for _ in 0..seg {
                r.avanzar(dia, 0, 1.0, Some("a.exe"), Default::default());
            }
        };
        let (d, mut r, _) = Datos::cargar(dir.clone());
        r.apps.insert("a.exe".into(), App::default());
        usa(&mut r, 100, 70);
        d.guardar(&mut r).unwrap();
        assert!(!archivo.exists()); // hoy aún no ha acabado

        // Se apaga el PC y se enciende al día siguiente.
        let (d, mut r, _) = Datos::cargar(dir.clone());
        let ayer = fs::read(dir.join(ARCHIVO)).unwrap();
        usa(&mut r, 101, 5);
        d.guardar(&mut r).unwrap();
        d.guardar(&mut r).unwrap();
        assert_eq!(fs::read_to_string(&archivo).unwrap(), "\n1970-04-11|a.exe:70\n");

        // Se corta justo entre los dos archivos: el día se apunta otra vez y cuenta una.
        fs::write(dir.join(ARCHIVO), ayer).unwrap();
        let (d, mut r, _) = Datos::cargar(dir.clone());
        assert_eq!((r.usos(100)["a.exe"], r.apps["a.exe"].hoy), (70, 70.0));
        usa(&mut r, 101, 9);
        d.guardar(&mut r).unwrap();
        let (_, r, _) = Datos::cargar(dir.clone());
        assert_eq!((r.usos(100)["a.exe"], r.usos(101)["a.exe"], r.dias()), (70, 9, (100, 101)));
        assert_eq!(fs::read_to_string(&archivo).unwrap().matches("a.exe").count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn se_traen_los_datos_de_otra_carpeta_una_vez() {
        let (vieja, nueva) = (carpeta("vieja"), carpeta("nueva").join("dentro"));
        let lee = |c: &Path, archivo| fs::read_to_string(c.join(archivo)).unwrap();
        assert!(!traer(&vieja, &nueva).unwrap()); // no había nada que traer
        assert!(!nueva.exists());

        fs::create_dir_all(&vieja).unwrap();
        fs::write(vieja.join(ARCHIVO), "version=3\ndia=100\n\n[a.exe]\nhoy=70\n").unwrap();
        assert!(traer(&vieja, &nueva).unwrap()); // sin historial todavía
        assert!(!nueva.join(HISTORIAL).exists());
        fs::remove_dir_all(&nueva).unwrap();

        fs::write(vieja.join(HISTORIAL), "\n1970-04-10|a.exe:30\n").unwrap();
        assert!(traer(&vieja, &nueva).unwrap());
        let (_, r, primera) = Datos::cargar(nueva.clone());
        assert!(!primera);
        assert_eq!((r.apps["a.exe"].hoy, r.usos(99)["a.exe"]), (70.0, 30));

        // Lo de la otra sigue donde estaba, y ya no se vuelve a mirar.
        fs::write(nueva.join(ARCHIVO), "version=3\ndia=101\n").unwrap();
        assert!(!traer(&vieja, &nueva).unwrap());
        assert_eq!((lee(&nueva, ARCHIVO), lee(&vieja, ARCHIVO).contains("hoy=70")), ("version=3\ndia=101\n".into(), true));
        fs::remove_dir_all(vieja).unwrap();
        fs::remove_dir_all(nueva.parent().unwrap()).unwrap();
    }

    #[test]
    fn si_el_historial_esta_ocupado_se_reintenta() {
        let dir = carpeta("ocupado");
        let (d, mut r, _) = Datos::cargar(dir.clone());
        r.apps.insert("a.exe".into(), App { hoy: 30.0, ..App::default() });
        r.dia = Some(100);
        r.avanzar(101, 0, 1.0, None, Default::default());
        fs::create_dir_all(dir.join(HISTORIAL)).unwrap(); // una carpeta: no se puede escribir
        assert!(d.guardar(&mut r).is_err());
        assert!(dir.join(ARCHIVO).exists()); // lo demás se guarda igual
        fs::remove_dir(dir.join(HISTORIAL)).unwrap();
        d.guardar(&mut r).unwrap();
        assert_eq!(Datos::cargar(dir.clone()).1.usos(100)["a.exe"], 30);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn actualizar_desde_la_version_1() {
        let dir = carpeta("v1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("datos.ini"), "dia=5\noculto=0\n\n[a.exe]\nhoy=1300\nlimite=pausa 20\naviso=0\npausada=1").unwrap();
        let (d, mut r, _) = Datos::cargar(dir.clone());
        let a = r.apps.get_mut("a.exe").unwrap();
        let l = |modo| Some(Limite { minutos: 20, modo, pausa: 15, alarma: 5 });
        assert_eq!((a.limite, a.pausada), (l(Modo::Dia), Some(TODO_EL_DIA)));
        a.poner_limite(l(Modo::Descanso));
        assert_eq!((a.pendiente, a.pausada, a.restante()), (None, None, 1200.0));
        d.guardar(&mut r).unwrap();
        assert!(!Datos::cargar(dir.clone()).1.apps["a.exe"].se_puede_aflojar());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn actualizar_desde_la_version_2() {
        let dir = carpeta("v2");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("datos.ini"), "version=2\ndia=5\n\n[a.exe]\nhoy=1300\ntramo=60\nlimite=descanso 20\npendiente=alarma 40").unwrap();
        let (d, mut r, _) = Datos::cargar(dir.clone());
        let a = &r.apps["a.exe"];
        assert_eq!(a.limite, Some(Limite { minutos: 20, modo: Modo::Descanso, pausa: 15, alarma: 5 }));
        assert_eq!(a.pendiente, Some(Some(Limite { minutos: 40, modo: Modo::Alarma, pausa: 15, alarma: 5 })));
        assert_eq!((a.hoy, a.tramo, a.se_puede_aflojar()), (1300.0, 60.0, true));
        d.guardar(&mut r).unwrap();
        assert!(!Datos::cargar(dir.clone()).1.apps["a.exe"].se_puede_aflojar());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn la_ventana_se_lee_entera_o_nada() {
        let v = |t| Ventana::leer(t).map(|v| (v.bordes, v.maximizada));
        assert_eq!(v("10 20 910 720 0"), Some(([10, 20, 910, 720], false)));
        for mal in ["", "10 20 910 720", "10 20 910 720 0 5", "10 20 x 720 0", "910 20 10 720 0", "10 20 910 20 1"] {
            assert_eq!(v(mal), None, "{mal}");
        }
    }

    #[test]
    fn archivo_danado() {
        let dir = carpeta("mal");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("datos.ini"), b"basura\xff\n=\nx=1\n[a.exe]\nhoy=-9\nlimite=pausa\n[b.exe]\nlimite=pausa 99999").unwrap();
        let (d, r, _) = Datos::cargar(dir.clone());
        assert_eq!((r.apps["a.exe"].hoy, r.apps["a.exe"].limite, d.posicion), (0.0, None, None));
        assert_eq!(r.apps["b.exe"].limite, Some(Limite { minutos: MAXIMO, modo: Modo::Dia, ..Limite::default() }));
        fs::remove_dir_all(dir).unwrap();
    }
}
