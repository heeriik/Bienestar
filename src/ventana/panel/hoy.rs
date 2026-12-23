//! Lo usado hoy: el círculo y la lista de apps, uno al lado de la otra si caben.

use super::*;
use bienestar::{
    fechas::lunes_de,
    registro::{Parte as Trozo, Tono},
};

const FILA: i32 = 52;

/// Una app de la lista.
struct Usada {
    clave: String,
    nombre: String,
    icono: String,
    hoy: f64,
    /// Cómo va su límite, si tiene.
    estado: Option<(String, Tono)>,
}

impl Panel {
    pub(super) fn pintar_hoy(&mut self, l: &mut Lienzo) {
        let Some((trozos, total, semana, mut lista)) = con_registro(|r| {
            let hoy = r.dias().1;
            let semana: u32 = (lunes_de(hoy)..=hoy).flat_map(|d| r.usos(d).into_values()).sum();
            let usada = |(clave, a): (&String, &App)| Usada {
                clave: clave.clone(),
                nombre: a.nombre.clone(),
                icono: a.icono.clone(),
                hoy: a.hoy,
                estado: a.limite.map(|_| r.estado(clave)),
            };
            let lista: Vec<Usada> = r.apps.iter().filter(|(_, a)| a.hoy >= 60.0).map(usada).collect();
            (r.circulo(), r.total(), format!("Esta semana, {}", duracion(f64::from(semana))), lista)
        }) else {
            return;
        };
        lista.sort_by(|a, b| b.hoy.total_cmp(&a.hoy));

        let c = Columnas::nuevas(l, px(PRIMERA), self.desplazado);
        let fin = if c.dos.is_some() {
            // La lista va antes, para saber qué trozo señala el ratón.
            let y = c.segunda(l, 0);
            let (fin, filas) = self.pintar_usadas(l, y, &trozos, lista);
            let y = c.primera(l);
            self.pintar_circulo(l, y, total, &trozos, Some(filas), &semana);
            fin
        } else {
            let y = c.primera(l);
            let y = self.pintar_circulo(l, y, total, &trozos, None, &semana);
            self.pintar_usadas(l, y + px(16), &trozos, lista).0
        };
        c.acabar(l);
        self.cabecera(l, "Hoy", px(ARRIBA));
        self.medir_lista(l, px(ARRIBA), fin + px(12));
    }

    /// Las apps, de más a menos usada, cada una con el color de su trozo. Devuelve dónde
    /// acaba y qué trozo es cada fila que se ve.
    fn pintar_usadas(&mut self, l: &Lienzo, mut y: i32, trozos: &[Trozo], lista: Vec<Usada>) -> (i32, Vec<(RECT, usize)>) {
        let mut filas = Vec::new();
        let vacia = lista.is_empty();
        for u in lista {
            let r = rect(px(M - 12), y, l.ancho - 2 * px(M - 12), px(FILA));
            y = r.bottom;
            // Solo se dibujan (y se cargan los iconos de) las que se ven.
            if r.bottom <= px(ARRIBA) || r.top >= l.alto {
                continue;
            }
            // Las que no tienen trozo propio están en el de las demás.
            let trozo = |clave| trozos.iter().position(|t| t.trozo.clave.as_ref() == clave);
            let suyo = trozo(Some(&u.clave)).or_else(|| trozo(None));
            filas.extend(suyo.map(|i| (en_ventana(l, r), i)));
            if self.zona(l, r, 8, Accion::Editar(u.clave)) {
                l.redondo(r, 8, SUPERFICIE);
            }
            let medio = |alto| (r.top + r.bottom - px(alto)) / 2;
            l.redondo(rect(px(M), medio(10), px(10), px(10)), 5, suyo.map_or(DEMAS, |i| de_grafica(trozos[i].color)));
            l.icono(apps::icono(&u.icono), &u.nombre, px(M + 22), medio(32));

            let mut dentro = RECT { left: px(M + 66), right: l.ancho - px(M), ..r };
            let tiempo = duracion(u.hoy);
            l.texto(&tiempo, 14, false, TEXTO, dentro, LINEA | DT_RIGHT);
            dentro.right -= l.medir(&tiempo, 14, false) + px(12);
            if let Some((estado, tono)) = u.estado {
                l.texto(&estado, 13, false, color_texto(tono), RECT { top: r.top + px(27), bottom: r.top + px(45), ..dentro }, LINEA);
                dentro = RECT { top: r.top + px(6), bottom: r.top + px(26), ..dentro };
            }
            l.texto(&u.nombre, 14, true, TEXTO, dentro, LINEA);
        }
        let t = if vacia { "Aquí saldrán las apps que uses hoy." } else { "Pulsa una app para ponerle un límite." };
        y = nota(l, y + px(if vacia { 4 } else { 10 }), t, TENUE);
        if !self.con_windows {
            y = self.fila_encender(l, y + px(10));
        }
        (y, filas)
    }
}
