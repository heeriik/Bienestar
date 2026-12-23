//! Los límites puestos, todos juntos, y la lista para elegir a qué otras apps ponerles uno.

use super::*;
use bienestar::registro::Tono;
use std::collections::BTreeMap;

const FILA: i32 = 48;

/// Una app con su límite, y cómo va.
struct Puesto {
    clave: String,
    app: App,
    limite: Limite,
    estado: String,
    tono: Tono,
}

impl Puesto {
    /// Qué parte del límite se ha gastado.
    fn parte(&self) -> f64 {
        self.app.gastado() / (f64::from(self.limite.minutos) * 60.0)
    }

    fn al_llegar(&self) -> String {
        match self.limite.modo {
            Modo::Descanso => format!("Al llegar, pausa de {}", en_minutos(self.limite.pausa)),
            Modo::Dia => "Al llegar, pausa hasta las 00:00".into(),
            Modo::Alarma => "Al llegar, solo alarma".into(),
        }
    }

    /// Lo que no sale en su tiempo: el total de hoy, si ya ha habido descansos, y lo que cambia
    /// mañana.
    fn ademas(&self) -> String {
        let a = &self.app;
        let hoy = (a.con_descansos() && a.hoy - a.tramo >= 60.0).then(|| format!("Hoy, {} en total", duracion(a.hoy)));
        let manana = a.pendiente.map(|p| match p {
            None => "sin límite".into(),
            Some(p) if p.minutos != self.limite.minutos => format!("límite de {}", en_minutos(p.minutos)),
            Some(p) => match p.modo {
                Modo::Descanso => format!("pausas de {}", en_minutos(p.pausa)),
                Modo::Dia => "pausa hasta las 00:00".into(),
                Modo::Alarma => format!("alarma cada {}", en_minutos(p.alarma)),
            },
        });
        match (hoy, manana) {
            (Some(hoy), Some(m)) => format!("{hoy} · mañana, {m}"),
            (None, Some(m)) => format!("Mañana, {m}"),
            (hoy, None) => hoy.unwrap_or_default(),
        }
    }
}

/// Apps conocidas y del menú Inicio: primero las usadas hoy, luego por nombre.
fn catalogo() -> Vec<(String, Ficha)> {
    let mut todas: BTreeMap<String, Ficha> = apps::instaladas();
    let mut hoy = BTreeMap::new();
    con_registro(|r| {
        for (clave, a) in &r.apps {
            hoy.insert(clave.clone(), a.hoy as i64);
            let f = Ficha { nombre: a.nombre.clone(), icono: a.icono.clone() };
            // Para el icono es mejor el programa que se vio en marcha que su acceso directo.
            let e = todas.entry(clave.clone()).or_insert_with(|| f.clone());
            if !f.icono.is_empty() {
                e.icono = f.icono;
            }
        }
    });
    let mut v: Vec<_> = todas.into_iter().collect();
    v.sort_by_cached_key(|(c, f)| (-hoy.get(c).copied().unwrap_or(0) / 60, f.nombre.to_lowercase()));
    v
}

impl Panel {
    pub(super) fn pintar_limites(&mut self, l: &Lienzo) {
        let puestos = con_registro(|r| {
            let uno = |(clave, app): (&String, &App)| {
                let (estado, tono) = r.estado(clave);
                Some(Puesto { clave: clave.clone(), app: app.clone(), limite: app.limite?, estado, tono })
            };
            r.apps.iter().filter_map(uno).collect::<Vec<_>>()
        });
        let Some(mut puestos) = puestos else { return };
        // Primero los que están más cerca de acabarse.
        puestos.sort_by(|a, b| b.parte().total_cmp(&a.parte()));

        let mut y = px(ARRIBA + 4) - self.desplazado;
        if puestos.is_empty() {
            let t = "Elige las apps en las que se te va el tiempo y ponles un límite diario. Al llegar, te avisa o las pausa.";
            y = nota(l, y, t, TENUE) + px(12);
            self.boton(l, "Elegir apps", rect(px(M), y, px(130), px(38)), true, Some(Accion::Ir(Pantalla::Elegir)));
            y += px(38);
        } else {
            for p in puestos {
                y = self.fila_limite(l, y, p);
            }
            let r = rect(px(M - 12), y + px(4), l.ancho - 2 * px(M - 12), px(52));
            if self.zona(l, r, 8, Accion::Ir(Pantalla::Elegir)) {
                l.redondo(r, 8, SUPERFICIE);
            }
            let caja = rect(px(M), r.top + px(10), px(32), px(32));
            l.redondo(caja, 7, ENCIMA);
            let mas = rect(caja.left + px(6), caja.top + px(6), px(20), px(20));
            l.trazos(mas, &[((10.0, 4.5), (10.0, 15.5)), ((4.5, 10.0), (15.5, 10.0))], TEXTO);
            l.texto("Poner un límite a otra app", 14, false, TEXTO, RECT { left: px(M + 44), right: r.right, ..r }, LINEA);
            y = r.bottom;
        }
        self.cabecera(l, "Límites", px(ARRIBA));
        self.medir_lista(l, px(ARRIBA), y + px(12));
    }

    /// Devuelve dónde acaba.
    fn fila_limite(&mut self, l: &Lienzo, y: i32, p: Puesto) -> i32 {
        let ademas = p.ademas();
        let r = rect(px(M - 12), y, l.ancho - 2 * px(M - 12), px(if ademas.is_empty() { 72 } else { 92 }));
        if r.bottom <= px(ARRIBA) || r.top >= l.alto {
            return r.bottom;
        }
        if self.zona(l, r, 8, Accion::Editar(p.clave.clone())) {
            l.redondo(r, 8, SUPERFICIE);
        }
        let (x, derecha) = (px(M + 44), l.ancho - px(M));
        l.icono(apps::icono(&p.app.icono), &p.app.nombre, px(M), y + px(12));
        let linea = |arriba: i32| rect(x, y + px(arriba), derecha - x, px(20));

        let tiempo = format!("{} de {}", duracion(p.app.gastado()), en_minutos(p.limite.minutos));
        let r1 = linea(9);
        l.texto(&tiempo, 14, false, TEXTO, r1, LINEA | DT_RIGHT);
        l.texto(&p.app.nombre, 14, true, TEXTO, RECT { right: r1.right - l.medir(&tiempo, 14, false) - px(12), ..r1 }, LINEA);
        l.barra(rect(x, y + px(35), derecha - x, px(5)), p.parte(), color_barra(p.tono));
        let mut r2 = linea(45);
        if p.tono == Tono::Fin {
            // Ya ha llegado: importa cómo está.
            l.texto(&p.estado, 13, false, color_texto(p.tono), r2, LINEA);
        } else {
            l.texto(&p.estado, 13, false, color_texto(p.tono), r2, LINEA | DT_RIGHT);
            r2.right -= l.medir(&p.estado, 13, false) + px(12);
            l.texto(&p.al_llegar(), 13, false, TENUE, r2, LINEA);
        }
        l.texto(&ademas, 13, false, TENUE, linea(64), LINEA);
        r.bottom
    }

    /// Carga las apps que hay y empieza sin ninguna marcada.
    pub(super) fn empezar_a_elegir(&mut self) {
        self.catalogo = catalogo();
        self.elegidas.clear();
        self.buscar.clear();
    }

    pub(super) fn pintar_elegir(&mut self, l: &mut Lienzo) {
        let (entera, util) = ((l.x, l.ancho), l.ancho - 2 * px(M));
        let arriba = px(ARRIBA + 56);
        let buscado = self.buscar.to_lowercase();
        let visibles: Vec<(String, Ficha)> =
            self.catalogo.iter().filter(|(_, f)| f.nombre.to_lowercase().contains(&buscado)).cloned().collect();
        let limites = con_registro(|r| {
            let v = r.apps.iter().filter_map(|(c, a)| Some((c.clone(), a.limite?.minutos)));
            v.collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();

        // De dos en dos, si caben. `mide` es lo que tiene cada una.
        let columnas = if l.ancho >= px(DOS_COLUMNAS) { 2 } else { 1 };
        let mide = (util - (columnas - 1) * px(HUECO)) / columnas;
        let mut y = arriba - self.desplazado;
        for (i, (clave, f)) in (0..).zip(visibles) {
            let r = rect(px(M - 12), arriba - self.desplazado + i / columnas * px(FILA), mide + px(24), px(FILA));
            y = r.bottom;
            // Solo se dibujan (y se cargan los iconos de) las que se ven.
            if r.bottom <= arriba || r.top >= l.alto - px(PIE) {
                continue;
            }
            l.franja((entera.0 + i % columnas * (mide + px(HUECO)), mide + 2 * px(M)));
            if self.zona(l, r, 8, Accion::Marcar(clave.clone())) {
                l.redondo(r, 8, SUPERFICIE);
            }
            self.casilla(l, rect(px(M), r.top + px(14), px(20), px(20)), self.elegidas.contains(&clave), false);
            l.icono(apps::icono(&f.icono), &f.nombre, px(M + 34), r.top + px(8));
            let mut nombre = RECT { left: px(M + 78), right: px(M) + mide, ..r };
            if let Some(m) = limites.get(&clave) {
                let t = en_minutos(*m);
                l.texto(&t, 13, false, TENUE, nombre, LINEA | DT_RIGHT);
                nombre.right -= l.medir(&t, 13, false) + px(12);
            }
            l.texto(&f.nombre, 14, false, TEXTO, nombre, LINEA);
        }
        l.franja(entera);
        let t = "¿Falta alguna? Ábrela un momento y aparecerá aquí.";
        l.texto(t, 13, false, TENUE, rect(px(M), y + px(8), util, px(24)), LINEA);
        self.cabecera(l, "Elige apps", arriba);
        self.medir_lista(l, arriba, y + px(44));
        let caja = rect(px(M), px(ARRIBA), util, px(40));
        l.redondo(caja, 8, SUPERFICIE);
        let dentro = rect(caja.left + px(14), caja.top, util - px(28), px(40));
        if self.buscar.is_empty() {
            l.texto("Escribe para buscar", 14, false, TENUE, dentro, LINEA);
        } else {
            l.texto(&self.buscar, 14, false, TEXTO, dentro, LINEA);
            let x = (dentro.left + l.medir(&self.buscar, 14, false) + px(1)).min(dentro.right);
            l.rellenar(rect(x, caja.top + px(11), px(1), px(18)), ACENTO);
        }

        let y = self.pie(l);
        let n = self.elegidas.len();
        let t = match n {
            0 => "Marca una o varias".into(),
            1 => "1 elegida".into(),
            _ => format!("{n} elegidas"),
        };
        l.texto(&t, 14, false, TENUE, rect(px(M), y, px(200), px(38)), LINEA);
        let r = rect(l.ancho - px(M + 130), y, px(130), px(38));
        self.boton(l, "Continuar", r, true, (n > 0).then_some(Accion::Continuar));
    }
}
