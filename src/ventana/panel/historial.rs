//! El historial: una semana en barras y las apps del día elegido, o de la semana entera, al
//! lado si caben.

use super::*;
use bienestar::{
    fechas::{dia_corto, dia_largo, dia_titulo, lunes_de, semana_titulo},
    grafica::eje,
    historial::{juntar, Usos},
};

/// Lo menos y lo más que miden de alto las barras, según lo que mida la ventana.
const BARRAS: (i32, i32) = (132, 280);
/// Alto de la franja de encima, donde se lee cuánto es una.
const FRANJA: i32 = 28;
/// Hueco a la derecha para lo que vale cada línea.
const EJE: i32 = 52;
const FILA: i32 = 48;

/// Una app de la lista: segundos, clave, nombre e icono.
type Uso = (u32, String, String, String);

impl Panel {
    pub(super) fn pintar_historial(&mut self, l: &mut Lienzo) {
        let lunes = lunes_de(self.dia);
        let datos = con_registro(|r| {
            let semana: [Usos; 7] = std::array::from_fn(|i| r.usos(lunes + i as i64));
            let elegido = if self.por_semana { juntar(&semana) } else { r.usos(self.dia) };
            let uso = |(clave, s): (String, u32)| {
                let (nombre, icono) = match r.apps.get(&clave) {
                    Some(a) => (a.nombre.clone(), a.icono.clone()),
                    None => (clave.clone(), String::new()),
                };
                (s, clave, nombre, icono)
            };
            let total: u32 = elegido.values().sum();
            let mut lista: Vec<Uso> = elegido.into_iter().filter(|(_, s)| *s >= 60).map(uso).collect();
            lista.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
            (r.dias(), semana.map(|u| u.values().sum::<u32>()), total, lista)
        });
        let Some(((primero, hoy), totales, total, lista)) = datos else { return };

        let c = Columnas::nuevas(l, (l.ancho - 2 * px(M)) * 54 / 100, self.desplazado);
        let y = c.primera(l);
        let util = l.ancho - 2 * px(M);
        let dias = totales.iter().filter(|t| **t > 0).count() as u32;
        let debajo = match dias {
            _ if !self.por_semana => dia_titulo(self.dia, hoy),
            0 => "Ningún día de uso".into(),
            1 => "1 día de uso".into(),
            n => format!("{n} días de uso, {} al día de media", duracion(f64::from(total / n))),
        };
        l.texto(&duracion(f64::from(total)), 36, true, TEXTO, rect(px(M), y, util, px(48)), LINEA);
        l.texto(&debajo, 14, false, TENUE, rect(px(M), y + px(48), util, px(20)), LINEA);
        let de_alto = if c.dos.is_some() { (l.alto - px(270)).clamp(px(BARRAS.0), px(BARRAS.1)) } else { px(BARRAS.0) };
        let y = self.pintar_barras(l, y + px(76), de_alto, &totales, (primero, hoy));
        let y = self.pintar_semana(l, y + px(4), (primero, hoy)) + px(12);

        let mut y = c.segunda(l, y);
        let mut notas = Vec::new();
        if lista.is_empty() {
            let t = if total == 0 { "No se usó ninguna app." } else { "Ninguna app llegó a 1 minuto." };
            l.texto(t, 14, false, TENUE, rect(px(M), y, l.ancho - 2 * px(M), px(24)), LINEA);
            y += px(32);
        } else {
            notas.push("Pulsa una app para ponerle un límite.".to_string());
        }
        if lunes <= primero {
            notas.push(format!("Hay datos desde el {}.", dia_largo(primero, hoy)));
        }
        if !self.con_windows {
            let t = "Bienestar solo cuenta mientras está abierta. Para no perder ningún día, activa «Abrir al encender el PC» en \
                     Ajustes.";
            notas.push(t.into());
        }
        for uso in lista {
            // Solo se dibujan (y se cargan los iconos de) las que se ven.
            if y + px(FILA) > px(ARRIBA) && y < l.alto {
                self.fila_uso(l, y, uso);
            }
            y += px(FILA);
        }
        y += px(8);
        for t in notas {
            y = nota(l, y, &t, TENUE);
        }

        c.acabar(l);
        self.cabecera(l, "Historial", px(ARRIBA));
        self.medir_lista(l, px(ARRIBA), y + px(10));
        let caja = rect(l.ancho - px(M + 152), px(18), px(152), px(32));
        l.redondo(caja, 8, SUPERFICIE);
        for (x, t, semana) in [(0, "Día", false), (76, "Semana", true)] {
            let r = rect(caja.left + px(x), caja.top, px(76), px(32));
            let encima = self.zona(l, r, 8, Accion::PorSemana(semana));
            let elegido = self.por_semana == semana;
            if elegido {
                l.redondo(rect(r.left + px(3), r.top + px(3), px(70), px(26)), 6, BORDE);
            }
            l.texto(t, 13, elegido, if elegido || encima { TEXTO } else { TENUE }, r, LINEA | DT_CENTER);
        }
    }

    /// Una barra por día. Al pulsarla se elige; con el ratón encima se lee cuánto es.
    fn pintar_barras(&mut self, l: &Lienzo, y: i32, de_alto: i32, totales: &[u32; 7], (primero, hoy): (i64, i64)) -> i32 {
        let lunes = lunes_de(self.dia);
        let (izquierda, derecha) = (px(M), l.ancho - px(M));
        let ancho = (derecha - izquierda - px(EJE)) / 7;
        let techo = y + px(FRANJA);
        let suelo = techo + de_alto;
        let maximo = totales.iter().copied().max().unwrap_or(0);
        let (paso, lineas) = eje(maximo);
        let alto = |s: u32| (i64::from(de_alto) * i64::from(s) / i64::from(paso * lineas)) as i32;
        for i in (1..=lineas).filter(|_| maximo > 0) {
            let y = suelo - alto(paso * i);
            l.rellenar(rect(izquierda, y, 7 * ancho, 1), SUPERFICIE);
            let r = rect(derecha - px(EJE), y - px(9), px(EJE), px(18));
            l.texto(&duracion(f64::from(paso * i)), 12, false, TENUE, r, LINEA | DT_RIGHT);
        }
        let mut lectura = None;
        for (i, total) in (0..).zip(totales) {
            let (d, x) = (lunes + i as i64, izquierda + i * ancho);
            let r = rect(x, techo, ancho, suelo - techo + px(26));
            let hay = (primero..=hoy).contains(&d);
            let encima = hay && self.zona(l, r, 8, Accion::Dia(d));
            if encima {
                l.redondo(r, 8, SUPERFICIE);
            }
            if hay && (encima || self.foco == Some(Accion::Dia(d))) {
                lectura = Some((x + ancho / 2, duracion(f64::from(*total))));
            }
            let elegido = self.por_semana || d == self.dia;
            if *total > 0 {
                let (a, h) = (px(22), alto(*total).max(px(2)));
                let color = if elegido { ACENTO } else { APAGADO };
                l.columna(rect(x + (ancho - a) / 2, suelo - h, a, h), color);
            }
            let color = match (hay, elegido) {
                (false, _) => BORDE,
                (_, true) => TEXTO,
                _ => TENUE,
            };
            let negrita = d == self.dia && !self.por_semana;
            l.texto(&dia_corto(d), 13, negrita, color, rect(x, suelo + px(4), ancho, px(20)), LINEA | DT_CENTER);
        }
        l.rellenar(rect(izquierda, suelo, 7 * ancho, 1), BORDE);
        if let Some((x, t)) = lectura {
            let mide = l.medir(&t, 13, true) + px(18);
            let r = rect((x - mide / 2).max(px(M - 8)), y, mide, px(FRANJA - 4));
            l.redondo(r, 6, BORDE);
            l.texto(&t, 13, true, TEXTO, r, LINEA | DT_CENTER);
        }
        suelo + px(26)
    }

    /// Qué semana es, con flechas para ir a las que tienen datos.
    fn pintar_semana(&mut self, l: &Lienzo, y: i32, (primero, hoy): (i64, i64)) -> i32 {
        let (lunes, centro) = (lunes_de(self.dia), l.ancho / 2);
        let (antes, despues) = (lunes > lunes_de(primero), lunes < lunes_de(hoy));
        l.texto(&semana_titulo(lunes, hoy), 14, false, TEXTO, rect(centro - px(112), y, px(224), px(36)), LINEA | DT_CENTER);
        for (mas, x, puede) in [(false, centro - px(152), antes), (true, centro + px(116), despues)] {
            let r = rect(x, y, px(36), px(36));
            if puede && self.zona(l, r, 8, Accion::Semana(mas)) {
                l.redondo(r, 8, SUPERFICIE);
            }
            let punta = rect(r.left + px(8), r.top + px(8), px(20), px(20));
            l.trazos(punta, if mas { &DERECHA } else { &IZQUIERDA }, if puede { TEXTO } else { BORDE });
        }
        y + px(36)
    }

    fn fila_uso(&mut self, l: &Lienzo, y: i32, (segundos, clave, nombre, icono): Uso) {
        let r = rect(px(M - 12), y, l.ancho - 2 * px(M - 12), px(FILA));
        if self.zona(l, r, 8, Accion::Editar(clave)) {
            l.redondo(r, 8, SUPERFICIE);
        }
        l.icono(apps::icono(&icono), &nombre, px(M), y + px(8));
        let mut dentro = rect(px(M + 44), y, l.ancho - px(2 * M + 44), px(FILA));
        let tiempo = duracion(f64::from(segundos));
        l.texto(&tiempo, 14, false, TEXTO, dentro, LINEA | DT_RIGHT);
        dentro.right -= l.medir(&tiempo, 14, false) + px(12);
        l.texto(&nombre, 14, true, TEXTO, dentro, LINEA);
    }

    /// Elige un día del historial, o su semana, sin salirse de los que tienen datos.
    pub(super) fn ver_dia(&mut self, d: i64, por_semana: bool) {
        let (primero, hoy) = con_registro(|r| r.dias()).unwrap_or((d, d));
        (self.dia, self.por_semana) = (d.clamp(primero, hoy), por_semana);
    }
}
