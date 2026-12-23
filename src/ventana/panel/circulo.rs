//! El círculo de hoy: qué parte del tiempo se lleva cada app.

use super::*;
use bienestar::grafica::{separar, Trozo};
use std::f32::consts::TAU;

/// Radio hasta la mitad del trazo, grosor, y alto que ocupa con los nombres.
const RADIO: i32 = 78;
const GROSOR: i32 = 10;
const ALTO: i32 = 212;
/// Del círculo a los nombres, alto de cada nombre y margen con el borde de la ventana.
const APARTE: i32 = 12;
const RENGLON: i32 = 18;
const ORILLA: i32 = 12;

/// Lo que se pintó, para saber qué hay debajo del ratón.
#[derive(Default)]
pub(super) struct Circulo {
    centro: (f32, f32),
    trozos: Vec<Trozo>,
    nombres: Vec<RECT>,
}

fn f(n: i32) -> f32 {
    px(n) as f32
}

impl Circulo {
    /// El trozo que hay en un punto. También vale su nombre, y un poco alrededor del trazo.
    pub(super) fn en(&self, p: (i32, i32)) -> Option<usize> {
        if let Some(i) = self.nombres.iter().position(|r| dentro(r, p)) {
            return Some(i);
        }
        let (x, y) = (p.0 as f32 - self.centro.0, p.1 as f32 - self.centro.1);
        let cerca = (x.hypot(y) - f(RADIO)).abs() <= f(GROSOR + 4);
        let vuelta = (x.atan2(-y) / TAU).rem_euclid(1.0);
        self.trozos.iter().position(|t| cerca && vuelta >= t.desde && vuelta < t.hasta)
    }
}

/// Coloca cada nombre a la altura de su trozo, pegado a la curva y sin pisar a los demás
/// de su lado. `anchos` es lo que mide cada uno.
fn colocar_nombres(trozos: &[Trozo], anchos: &[i32], (cx, cy): (f32, f32), ancho: i32) -> Vec<RECT> {
    let lejos = f(RADIO) + f(GROSOR) / 2.0 + f(APARTE);
    let mut sitios = vec![rect(0, 0, 0, 0); trozos.len()];
    for derecha in [true, false] {
        let angulos = trozos.iter().map(|t| TAU * medio(t)).enumerate();
        let mut lado: Vec<(f32, usize)> =
            angulos.filter(|(_, a)| (a.sin() >= 0.0) == derecha).map(|(i, a)| (cy - lejos * a.cos(), i)).collect();
        lado.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut alturas: Vec<f32> = lado.iter().map(|(y, _)| *y).collect();
        let alcance = (f(ALTO) - f(RENGLON)) / 2.0;
        separar(&mut alturas, f(RENGLON), cy - alcance, cy + alcance);
        for (y, (_, i)) in alturas.into_iter().zip(lado) {
            let dy = ((y - cy).abs() - f(RENGLON) / 2.0).max(0.0);
            let dx = (lejos * lejos - dy * dy).max(0.0).sqrt().max(f(8));
            let cabe = (ancho as f32 / 2.0 - dx) as i32 - px(ORILLA);
            let mide = anchos[i].min(cabe);
            let x = if derecha { (cx + dx) as i32 } else { (cx - dx) as i32 - mide };
            sitios[i] = rect(x, (y - f(RENGLON) / 2.0) as i32, mide, px(RENGLON));
        }
    }
    sitios
}

/// Por dónde se señala un trozo, en vueltas. Si es el círculo entero, arriba a la derecha.
fn medio(t: &Trozo) -> f32 {
    if t.hasta - t.desde > 0.99 { 0.125 } else { (t.desde + t.hasta) / 2.0 }
}

impl Panel {
    /// Devuelve dónde acaba. Con el ratón encima de un trozo, en el centro sale lo suyo.
    pub(super) fn pintar_circulo(&mut self, l: &Lienzo, y: i32) -> i32 {
        let Some((total, partes)) = con_registro(|r| (r.total(), r.circulo())) else { return y };
        let colores: Vec<u32> = partes.iter().map(|p| de_grafica(p.color)).collect();
        let (trozos, nombres): (Vec<Trozo>, Vec<String>) = partes.into_iter().map(|p| (p.trozo, p.nombre)).unzip();

        let centro = (l.ancho as f32 / 2.0, y as f32 + f(ALTO) / 2.0);
        let anchos: Vec<i32> = nombres.iter().map(|n| l.medir(n, 13, false) + 1).collect();
        self.circulo = Circulo { nombres: colocar_nombres(&trozos, &anchos, centro, l.ancho), centro, trozos };
        let encima = self.raton.and_then(|p| self.circulo.en(p));
        let trozos = &self.circulo.trozos;

        if trozos.is_empty() {
            l.anillo(centro, f(RADIO), f(GROSOR), None, BORDE);
        }
        for (i, (t, r)) in trozos.iter().zip(&self.circulo.nombres).enumerate() {
            let elegido = encima == Some(i);
            let tramo = (trozos.len() > 1).then_some((t.desde, t.hasta));
            l.anillo(centro, f(RADIO), f(if elegido { GROSOR + 4 } else { GROSOR }), tramo, colores[i]);
            // Un trazo del color del trozo lo une con su nombre.
            let (a, fuera) = (TAU * medio(t), f(RADIO) + f(GROSOR) / 2.0 + f(2));
            let desde = (centro.0 + fuera * a.sin(), centro.1 - fuera * a.cos());
            let x = if a.sin() >= 0.0 { r.left - px(3) } else { r.right + px(3) };
            l.linea((desde, (x as f32, (r.top + r.bottom) as f32 / 2.0)), f(3) / 2.0, colores[i]);
            l.texto(&nombres[i], 13, false, if elegido { TEXTO } else { TENUE }, *r, LINEA);
        }

        let (tiempo, de_que) = match encima {
            Some(i) => (f64::from(trozos[i].segundos), nombres[i].as_str()),
            None => (total, "Hoy"),
        };
        let ancho = px(2 * RADIO - GROSOR - 12);
        let (x, y0) = ((l.ancho - ancho) / 2, y + px(ALTO) / 2);
        l.texto(&duracion(tiempo), 24, true, TEXTO, rect(x, y0 - px(25), ancho, px(32)), LINEA | DT_CENTER);
        l.texto(de_que, 13, false, TENUE, rect(x, y0 + px(7), ancho, px(18)), LINEA | DT_CENTER);
        y + px(ALTO)
    }
}
