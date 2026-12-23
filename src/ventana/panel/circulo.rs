//! El círculo de hoy: qué parte del tiempo se lleva cada app. Si la lista está al lado, ella
//! dice de quién es cada color; si no, los nombres van alrededor.

use super::*;
use bienestar::{
    grafica::{separar, Trozo},
    registro::Parte,
};
use std::f32::consts::TAU;

/// Radio hasta la mitad del trazo, grosor, y alto que ocupa todo.
type Medidas = (i32, i32, i32);
const CON_NOMBRES: Medidas = (78, 10, 212);
const SOLO: Medidas = (104, 12, 232);
/// Del círculo a los nombres, alto de cada nombre y margen con el borde.
const APARTE: i32 = 12;
const RENGLON: i32 = 18;
const ORILLA: i32 = 12;

/// Lo que se pintó, en la ventana, para saber qué hay debajo del ratón.
#[derive(Default)]
pub(super) struct Circulo {
    centro: (f32, f32),
    radio: f32,
    grosor: f32,
    trozos: Vec<Trozo>,
    /// Los nombres, o las filas de la lista, y de qué trozo son.
    nombres: Vec<(RECT, usize)>,
}

fn f(n: i32) -> f32 {
    px(n) as f32
}

impl Circulo {
    /// El trozo que hay en un punto. También vale su nombre, y un poco alrededor del trazo.
    pub(super) fn en(&self, p: (i32, i32)) -> Option<usize> {
        if let Some((_, i)) = self.nombres.iter().find(|(r, _)| dentro(r, p)) {
            return Some(*i);
        }
        let (x, y) = (p.0 as f32 - self.centro.0, p.1 as f32 - self.centro.1);
        let cerca = (x.hypot(y) - self.radio).abs() <= self.grosor + f(4);
        let vuelta = (x.atan2(-y) / TAU).rem_euclid(1.0);
        self.trozos.iter().position(|t| cerca && vuelta >= t.desde && vuelta < t.hasta)
    }
}

/// Coloca cada nombre a la altura de su trozo, pegado a la curva y sin pisar a los demás
/// de su lado. `anchos` es lo que mide cada uno.
fn colocar_nombres(trozos: &[Trozo], anchos: &[i32], (cx, cy): (f32, f32), ancho: i32) -> Vec<RECT> {
    let (radio, grosor, alto) = CON_NOMBRES;
    let lejos = f(radio) + f(grosor) / 2.0 + f(APARTE);
    let mut sitios = vec![rect(0, 0, 0, 0); trozos.len()];
    for derecha in [true, false] {
        let angulos = trozos.iter().map(|t| TAU * medio(t)).enumerate();
        let mut lado: Vec<(f32, usize)> =
            angulos.filter(|(_, a)| (a.sin() >= 0.0) == derecha).map(|(i, a)| (cy - lejos * a.cos(), i)).collect();
        lado.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut alturas: Vec<f32> = lado.iter().map(|(y, _)| *y).collect();
        let alcance = (f(alto) - f(RENGLON)) / 2.0;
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
    /// Con el ratón encima de un trozo, en el centro sale lo suyo. `filas` es la lista de al
    /// lado, si la hay, y `debajo`, lo que se escribe al pie. Devuelve dónde acaba.
    pub(super) fn pintar_circulo(
        &mut self, l: &Lienzo, y: i32, total: f64, partes: &[Parte], filas: Option<Vec<(RECT, usize)>>, debajo: &str,
    ) -> i32 {
        let (radio, grosor, alto) = if filas.is_some() { SOLO } else { CON_NOMBRES };
        let centro = (l.ancho as f32 / 2.0, y as f32 + f(alto) / 2.0);
        let trozos: Vec<Trozo> = partes.iter().map(|p| p.trozo.clone()).collect();
        // Con la lista al lado, los nombres sobran.
        let sitios = if filas.is_some() {
            Vec::new()
        } else {
            let anchos: Vec<i32> = partes.iter().map(|p| l.medir(&p.nombre, 13, false) + 1).collect();
            colocar_nombres(&trozos, &anchos, centro, l.ancho)
        };
        self.circulo = Circulo {
            centro: (centro.0 + l.x as f32, centro.1),
            radio: f(radio),
            grosor: f(grosor),
            trozos,
            nombres: filas.unwrap_or_else(|| sitios.iter().map(|r| en_ventana(l, *r)).zip(0..).collect()),
        };
        let encima = self.raton.and_then(|p| self.circulo.en(p));

        if partes.is_empty() {
            l.anillo(centro, f(radio), f(grosor), None, BORDE);
        }
        for (i, Parte { trozo: t, nombre, color }) in partes.iter().enumerate() {
            let (elegido, color) = (encima == Some(i), de_grafica(*color));
            let tramo = (partes.len() > 1).then_some((t.desde, t.hasta));
            l.anillo(centro, f(radio), f(if elegido { grosor + 4 } else { grosor }), tramo, color);
            let Some(r) = sitios.get(i) else { continue };
            // Un trazo del color del trozo lo une con su nombre.
            let (a, fuera) = (TAU * medio(t), f(radio) + f(grosor) / 2.0 + f(2));
            let desde = (centro.0 + fuera * a.sin(), centro.1 - fuera * a.cos());
            let x = if a.sin() >= 0.0 { r.left - px(3) } else { r.right + px(3) };
            l.linea((desde, (x as f32, (r.top + r.bottom) as f32 / 2.0)), f(3) / 2.0, color);
            l.texto(nombre, 13, false, if elegido { TEXTO } else { TENUE }, *r, LINEA);
        }

        let (tiempo, de_que) = match encima {
            Some(i) => (f64::from(partes[i].trozo.segundos), partes[i].nombre.as_str()),
            None => (total, "Hoy"),
        };
        let ancho = px(2 * radio - grosor - 12);
        let (x, y0) = ((l.ancho - ancho) / 2, y + px(alto) / 2);
        l.texto(&duracion(tiempo), if radio > 100 { 28 } else { 24 }, true, TEXTO, rect(x, y0 - px(27), ancho, px(36)), LINEA | DT_CENTER);
        l.texto(de_que, 13, false, TENUE, rect(x, y0 + px(9), ancho, px(18)), LINEA | DT_CENTER);
        l.texto(debajo, 13, false, TENUE, rect(px(M), y + px(alto + 10), l.ancho - 2 * px(M), px(20)), LINEA | DT_CENTER);
        y + px(alto + 30)
    }
}
