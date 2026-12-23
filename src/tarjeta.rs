//! La tarjeta del widget de Windows 11, el que sale en el panel de Win + W. Es una
//! «Adaptive Card»: una plantilla fija y unos datos que se mandan cada vez que cambian.

use crate::registro::{duracion, Parte, Registro};
use std::{f32::consts::TAU, fmt::Write};

pub const PLANTILLA: &str = include_str!("tarjeta.json");

/// Lo que se puede pulsar en la tarjeta.
const ABRIR: &str = "abrir";
pub const HISTORIAL: &str = "historial";

/// Medidas del círculo: lado del dibujo, radio hasta la mitad del trazo y grosor.
const LADO: f32 = 128.0;
const RADIO: f32 = 59.0;
const GROSOR: f32 = 9.0;

/// Lo que se puede ocupar de alto en los tamaños mediano y grande, con un poco de margen.
/// Windows no lo dice en ningún sitio: está medido en el panel.
const MEDIANO: usize = 236;
const GRANDE: usize = 392;
/// El botón, un renglón pequeño y la fila de una app, cada uno con el hueco que lleva encima.
const BOTON: usize = 40;
const RENGLON: usize = 24;
const FILA: usize = 28;

/// Un texto entre comillas, como lo pide JSON.
fn cadena(t: &str) -> String {
    let mut s = String::from("\"");
    for c in t.chars() {
        match c {
            '"' | '\\' => s.extend(['\\', c]),
            c if c < ' ' => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            c => s.push(c),
        }
    }
    s + "\""
}

fn base64(datos: &[u8]) -> String {
    const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for tres in datos.chunks(3) {
        let n = (0..3).fold(0, |n, i| n << 8 | usize::from(*tres.get(i).unwrap_or(&0)));
        for i in 0..4 {
            s.push(if i > tres.len() { '=' } else { LETRAS[n >> (18 - 6 * i) & 63].into() });
        }
    }
    s
}

/// Un dibujo metido en su propia dirección, sin archivos, igual que los del Reloj de Windows.
/// El panel no pinta el texto que lleve dentro: los textos van en la plantilla, encima.
fn dibujo(ancho: f32, alto: f32, dentro: &str) -> String {
    // Al doble de su tamaño, para que en pantallas con más puntos no salga borroso.
    let (doble_ancho, doble_alto) = (ancho * 2.0, alto * 2.0);
    let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{doble_ancho}' height='{doble_alto}' viewBox='0 0 {ancho} {alto}'>{dentro}</svg>");
    format!("\"data:image/svg+xml;base64,{}\"", base64(svg.as_bytes()))
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn punto(color: [u8; 3]) -> String {
    dibujo(10.0, 16.0, &format!("<circle cx='5' cy='8' r='4' fill='{}'/>", hex(color)))
}

/// El mismo círculo que la pantalla de inicio: un trozo por app, con un hueco fino entre ellos.
fn anillo(partes: &[Parte]) -> String {
    let centro = LADO / 2.0;
    let entero = |color: &str| format!("<circle cx='{centro}' cy='{centro}' r='{RADIO}' {color}/>");
    let trazos: String = match partes {
        [] => entero("stroke='#808080' stroke-opacity='.35'"),
        [una] => entero(&format!("stroke='{}'", hex(una.color))),
        _ => partes.iter().map(|p| {
            let hueco = (1.0 / RADIO).asin();
            let (a, b) = (TAU * p.trozo.desde + hueco, TAU * p.trozo.hasta - hueco);
            let en = |v: f32| format!("{:.2} {:.2}", centro + RADIO * v.sin(), centro - RADIO * v.cos());
            let larga = u8::from(b - a > TAU / 2.0);
            format!("<path d='M{} A{RADIO} {RADIO} 0 {larga} 1 {}' stroke='{}'/>", en(a), en(b), hex(p.color))
        }).collect(),
    };
    format!("<g fill='none' stroke-width='{GROSOR}'>{trazos}</g>")
}

/// Los datos de la tarjeta, en JSON. `abierta` es si Bienestar está en marcha: sin ella no
/// se cuenta nada, y hay que decirlo.
pub fn datos(r: &mut Registro, abierta: bool) -> String {
    let partes = r.circulo();
    let total = duracion(r.total());
    let tiempo = |p: &Parte| duracion(f64::from(p.trozo.segundos));
    let lista: Vec<String> = partes.iter().map(|p| format!("{}, {}", p.nombre, tiempo(p))).collect();
    let nota = match (abierta, partes.is_empty()) {
        (false, _) => "Bienestar está cerrada y no está contando.",
        (true, true) => "Aún no hay nada de hoy.",
        (true, false) => "",
    };
    let pie = match lista.first() {
        _ if !abierta => "Bienestar está cerrada".into(),
        Some(primera) => format!("Hoy · {primera}"),
        None => "Hoy".into(),
    };
    let (boton, verbo) = if abierta { ("Ver el historial", HISTORIAL) } else { ("Abrir Bienestar", ABRIR) };
    let filas: Vec<String> = partes.iter().map(|p| {
        format!(r#"{{"nombre":{},"tiempo":{},"punto":{}}}"#, cadena(&p.nombre), cadena(&tiempo(p)), punto(p.color))
    }).collect();
    // En el grande, el círculo encoge si hay muchas apps; lo que sobre es para la lista.
    let fijo = BOTON + if nota.is_empty() { 0 } else { RENGLON };
    let sitio = GRANDE - fijo - 16;
    let lado = (sitio - (FILA * partes.len()).saturating_sub(8)).min(200);
    let px = |n: usize| cadena(&format!("{n}px"));
    // «12 h 35 min» no cabe dentro del círculo al tamaño de siempre.
    let largo = total.len() > 10;
    let campos = [
        ("total", cadena(&total)),
        ("tamano", cadena(if largo { "Medium" } else { "Large" })),
        ("tamanoGrande", cadena(if largo && lado < 190 { "Large" } else { "ExtraLarge" })),
        ("alto", px(MEDIANO - fijo)),
        ("lado", px(lado)),
        ("lista", px(sitio - lado)),
        ("pie", cadena(&pie)),
        ("resumen", cadena(&format!("Hoy, {total}. {}", lista.join("; ")))),
        ("nota", cadena(nota)),
        ("boton", cadena(boton)),
        ("verbo", cadena(verbo)),
        ("fondo", dibujo(268.0, 32.0, "<rect width='268' height='32' rx='4' fill='#808080' fill-opacity='.2'/>")),
        ("anillo", dibujo(LADO, LADO, &anillo(&partes))),
        ("apps", format!("[{}]", filas.join(","))),
    ];
    format!("{{{}}}", campos.map(|(nombre, valor)| format!("\"{nombre}\":{valor}")).join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registro::App;

    /// Se come un valor JSON y devuelve lo que queda detrás, o None si está mal escrito.
    fn valor(t: &str) -> Option<&str> {
        let t = t.trim_start();
        let lista = |cierre: char, con_nombre: bool| {
            let mut t = t[1..].trim_start();
            if let Some(resto) = t.strip_prefix(cierre) {
                return Some(resto);
            }
            loop {
                if con_nombre {
                    t = t.starts_with('"').then(|| valor(t))??.trim_start().strip_prefix(':')?;
                }
                t = valor(t)?.trim_start();
                match t.strip_prefix(',') {
                    Some(resto) => t = resto.trim_start(),
                    None => return t.strip_prefix(cierre),
                }
            }
        };
        match t.chars().next()? {
            '{' => lista('}', true),
            '[' => lista(']', false),
            '"' => {
                let mut letras = t.char_indices().skip(1);
                while let Some((i, c)) = letras.next() {
                    match c {
                        '"' => return Some(&t[i + 1..]),
                        '\\' => match letras.next()?.1 {
                            '"' | '\\' => {}
                            'u' => (0..4).try_for_each(|_| letras.next()?.1.is_ascii_hexdigit().then_some(()))?,
                            _ => return None,
                        },
                        c if c < ' ' => return None,
                        _ => {}
                    }
                }
                None
            }
            _ => ["true", "false", "null"].iter().find_map(|p| t.strip_prefix(p)),
        }
    }

    fn registro(v: &[(&str, &str, f64)]) -> Registro {
        let app = |(clave, nombre, hoy): &(&str, &str, f64)| (clave.to_string(), App { nombre: nombre.to_string(), hoy: *hoy, ..App::default() });
        Registro { dia: Some(7), apps: v.iter().map(app).collect(), ..Registro::default() }
    }

    /// Deshace `dibujo`, para mirar el SVG: el círculo y los puntos de las apps.
    fn svgs(datos: &str) -> Vec<String> {
        let valor = |c: u8| match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("«{}» no es base64", c as char),
        };
        let desde_el_circulo = datos.split_once("\"anillo\"").unwrap().1;
        desde_el_circulo.split("svg+xml;base64,").skip(1).map(|t| {
            let t = t.split('"').next().unwrap();
            assert_eq!(t.len() % 4, 0);
            let (mut n, mut bits, mut s) = (0u32, 0, Vec::new());
            for c in t.trim_end_matches('=').bytes() {
                n = n << 6 | u32::from(valor(c));
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    s.push((n >> bits) as u8);
                }
            }
            String::from_utf8(s).unwrap()
        }).collect()
    }

    #[test]
    fn base64_como_todos() {
        // Los ejemplos de la norma, RFC 4648.
        for (de, a) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(de.as_bytes()), a);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn el_json_esta_bien_escrito() {
        assert_eq!(valor(PLANTILLA).map(str::trim), Some(""));
        let raros = [("a.exe", "Di \"hola\" \\ \n\t\u{1}", 4000.0), ("b.exe", "Ñandú 🦤 {${total}}", 3000.0), ("c.exe", "", 2000.0)];
        for r in [&raros[..], &raros[..1], &[]] {
            for abierta in [true, false] {
                let d = datos(&mut registro(r), abierta);
                assert_eq!(valor(&d), Some(""), "{d}");
            }
        }
        for mal in ["{", "[1 2]", "\"a", "{\"a\" 1}", "\"\n\"", "\"\\x\"", ""] {
            assert_ne!(valor(mal), Some(""), "{mal}");
        }
    }

    #[test]
    fn la_plantilla_solo_pide_lo_que_se_manda() {
        let d = datos(&mut registro(&[("a.exe", "A", 60.0)]), true);
        let mut pedidos = 0;
        for trozo in PLANTILLA.split("${").skip(1) {
            let nombre = trozo.trim_end_matches(|c| c != '}').split(['}', ' ']).next().unwrap();
            if nombre.chars().all(char::is_alphabetic) {
                assert!(d.contains(&format!("\"{nombre}\":")), "falta {nombre}");
                pedidos += 1;
            }
        }
        for nombre in PLANTILLA.split("$root.").skip(1).map(|t| t.split(|c: char| !c.is_alphabetic()).next().unwrap()) {
            assert!(d.contains(&format!("\"{nombre}\":")), "falta {nombre}");
        }
        assert!(pedidos > 12);
    }

    #[test]
    fn cuenta_lo_de_hoy() {
        let d = datos(&mut registro(&[("a.exe", "Chrome", 7500.0), ("b.exe", "Word", 1800.0)]), true);
        assert!(d.contains(r#""total":"2 h 35 min""#) && d.contains(r#""pie":"Hoy · Chrome, 2 h 5 min""#));
        assert!(d.contains(r#""resumen":"Hoy, 2 h 35 min. Chrome, 2 h 5 min; Word, 30 min""#));
        assert!(d.contains(r#""nota":"","boton":"Ver el historial","verbo":"historial""#));
        let vacio = datos(&mut registro(&[]), true);
        assert!(vacio.contains(r#""total":"0 min""#) && vacio.contains(r#""pie":"Hoy""#) && vacio.contains("Aún no hay nada de hoy."));
        // El total siempre cabe en el círculo.
        for (hoy, tamano) in [(35_940.0, "Large"), (45_300.0, "Medium")] {
            assert!(datos(&mut registro(&[("a.exe", "A", hoy)]), true).contains(&format!(r#""tamano":"{tamano}""#)), "{hoy}");
        }
    }

    #[test]
    fn en_el_grande_cabe_todo() {
        let muchas = ["a", "b", "c", "d", "e", "f", "g", "h"].map(|n| (n, n, 3000.0));
        for cuantas in 0..=muchas.len() {
            for abierta in [true, false] {
                let mut r = registro(&muchas[..cuantas]);
                let filas = r.circulo().len();
                let d = datos(&mut r, abierta);
                let mide = |campo: &str| -> usize {
                    let t = d.split(&format!("\"{campo}\":\"")).nth(1).unwrap();
                    t.split("px").next().unwrap().parse().unwrap()
                };
                let nota = if d.contains("\"nota\":\"\"") { 0 } else { RENGLON };
                assert_eq!(mide("alto") + nota + BOTON, MEDIANO);
                assert_eq!(mide("lado") + 16 + mide("lista") + nota + BOTON, GRANDE);
                assert!(mide("lista") + 8 >= FILA * filas && (150..=200).contains(&mide("lado")), "{cuantas}");
            }
        }
    }

    #[test]
    fn cerrada_lo_dice_y_ofrece_abrirla() {
        let d = datos(&mut registro(&[("a.exe", "Chrome", 7500.0)]), false);
        assert!(d.contains("no está contando") && d.contains(r#""boton":"Abrir Bienestar","verbo":"abrir""#));
        assert!(d.contains(r#""pie":"Bienestar está cerrada""#));
    }

    #[test]
    fn el_circulo_es_el_de_la_app() {
        // Tres cuartos y un cuarto: el corte cae arriba y a la izquierda.
        let mut r = registro(&[("a.exe", "A", 5400.0), ("b.exe", "B", 1800.0)]);
        let s = &svgs(&datos(&mut r, true));
        assert_eq!(s.len(), 3); // el círculo y dos puntos
        assert!(s[0].contains("d='M65.00 5.01 A59 59 0 1 1 5.01 65.00' stroke='#1961d4'"), "{}", s[0]);
        assert!(s[0].contains("d='M5.01 63.00 A59 59 0 0 1 63.00 5.01' stroke='#c63170'"), "{}", s[0]);
        assert!(s[0].contains("width='256' height='256' viewBox='0 0 128 128'"));
        assert!(s[1].contains("#1961d4") && s[2].contains("#c63170"));
        // El panel no pinta el texto de los dibujos.
        assert!(s.iter().all(|s| !s.contains("<text")));
        // Con una app, o ninguna, no hay cortes.
        assert!(svgs(&datos(&mut registro(&[("a.exe", "A", 60.0)]), true))[0].contains("r='59' stroke='#1961d4'"));
        assert!(svgs(&datos(&mut registro(&[]), true))[0].contains("stroke-opacity"));
    }

    #[test]
    fn el_color_es_de_la_app_aunque_cambie_el_orden() {
        let mut r = registro(&[("a.exe", "A", 5400.0), ("b.exe", "B", 1800.0)]);
        datos(&mut r, true);
        r.apps.get_mut("b.exe").unwrap().hoy = 9000.0;
        let s = svgs(&datos(&mut r, true));
        assert!(s[1].contains("#c63170") && s[2].contains("#1961d4"));
    }
}
