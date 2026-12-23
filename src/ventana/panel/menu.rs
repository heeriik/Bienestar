//! El menú de la izquierda, siempre a la vista. Si la ventana es estrecha, los nombres van
//! debajo de los iconos.

use super::*;

pub(super) const SECCIONES: [(Pantalla, &str); 5] = [
    (Pantalla::Hoy, "Hoy"),
    (Pantalla::Historial, "Historial"),
    (Pantalla::Limites, "Límites"),
    (Pantalla::Contador, "Contador"),
    (Pantalla::Ajustes, "Ajustes"),
];

const ANCHO: i32 = 200;
const ESTRECHO: i32 = 76;
/// Desde qué ancho de ventana caben los nombres al lado.
const CABEN: i32 = 680;

impl Panel {
    /// Devuelve lo que ocupa.
    pub(super) fn pintar_menu(&mut self, l: &Lienzo) -> i32 {
        let al_lado = l.entero >= px(CABEN);
        let ancho = px(if al_lado { ANCHO } else { ESTRECHO });
        l.rellenar(rect(ancho - 1, 0, 1, l.alto), SUPERFICIE);
        let margen = px(if al_lado { 8 } else { 6 });
        let mut y = px(12);
        for (p, nombre) in SECCIONES {
            let r = rect(margen, y, ancho - 2 * margen, px(if al_lado { 40 } else { 56 }));
            let encima = self.zona(l, r, 8, Accion::Ir(p));
            let elegida = p == self.seccion();
            if elegida || encima {
                l.redondo(r, 8, if elegida && encima { ENCIMA } else { SUPERFICIE });
            }
            if elegida {
                l.redondo(rect(r.left, (r.top + r.bottom - px(16)) / 2, px(3), px(16)), 2, ACENTO);
            }
            let color = if elegida || encima { TEXTO } else { TENUE };
            if al_lado {
                icono(l, p, rect(r.left + px(14), r.top + px(10), px(20), px(20)), color);
                l.texto(nombre, 14, elegida, color, RECT { left: r.left + px(46), right: r.right - px(8), ..r }, LINEA);
            } else {
                icono(l, p, rect((r.left + r.right - px(20)) / 2, r.top + px(9), px(20), px(20)), color);
                l.texto(nombre, 11, elegida, color, RECT { top: r.top + px(32), bottom: r.top + px(50), ..r }, LINEA | DT_CENTER);
            }
            y = r.bottom + px(4);
        }
        ancho
    }
}

fn icono(l: &Lienzo, p: Pantalla, r: RECT, color: u32) {
    let e = (r.right - r.left) as f32 / 20.0;
    let centro = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    let trazos = |grosor, lineas: &[Linea]| l.trazos_de(r, lineas, grosor, color);
    match p {
        // El círculo, con dos trozos.
        Pantalla::Hoy => {
            for tramo in [(0.0, 0.62), (0.62, 1.0)] {
                l.anillo(centro, 7.0 * e, 2.6 * e, Some(tramo), color);
            }
        }
        // Barras.
        Pantalla::Historial => trazos(3.0, &[((4.5, 15.5), (4.5, 11.5)), ((10.0, 15.5), (10.0, 4.5)), ((15.5, 15.5), (15.5, 8.5))]),
        // Un reloj de arena.
        Pantalla::Limites => trazos(1.6, &[
            ((4.5, 3.0), (15.5, 3.0)),
            ((4.5, 17.0), (15.5, 17.0)),
            ((6.0, 3.0), (6.0, 6.0)),
            ((6.0, 6.0), (14.0, 14.0)),
            ((14.0, 14.0), (14.0, 17.0)),
            ((14.0, 3.0), (14.0, 6.0)),
            ((14.0, 6.0), (6.0, 14.0)),
            ((6.0, 14.0), (6.0, 17.0)),
        ]),
        // Una pantalla con el contador en su esquina.
        Pantalla::Contador => {
            trazos(1.6, &[((3.0, 4.0), (17.0, 4.0)), ((17.0, 4.0), (17.0, 16.0)), ((17.0, 16.0), (3.0, 16.0)), ((3.0, 16.0), (3.0, 4.0))]);
            let en = |n: f32| (n * e).round() as i32;
            l.redondo(rect(r.left + en(9.5), r.top + en(10.0), en(5.5), en(4.0)), 1, color);
        }
        // Una rueda dentada.
        _ => {
            let dientes: [Linea; 8] = std::array::from_fn(|i| {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                ((10.0 + 6.4 * s, 10.0 + 6.4 * c), (10.0 + 7.6 * s, 10.0 + 7.6 * c))
            });
            trazos(2.8, &dientes);
            l.anillo(centro, 5.6 * e, 1.7 * e, None, color);
            l.anillo(centro, 2.2 * e, 1.6 * e, None, color);
        }
    }
}
