//! Cuenta el tiempo de cada app y decide cuándo avisar y cuándo ponerla en pausa.
//!
//! Como en Android, una app suma tiempo solo mientras está en primer plano.

use crate::{
    grafica::{repartir_colores, trozos, Trozo, COLORES, GRIS, SEPARADAS},
    historial::{Historial, Usos},
};
use std::collections::BTreeMap;

/// Margen para guardar lo que haya a medias antes de la pausa.
pub const SEGUNDOS_MARGEN: f64 = 60.0;
/// Un límite recién puesto se puede corregir libremente durante este rato.
pub const RATO_CORREGIR: f64 = 600.0;
/// Pausa sin hora de vuelta: hasta que empiece el siguiente día.
pub const TODO_EL_DIA: i64 = i64::MAX;

/// El LoL va aparte: son varios programas y no se debe cortar una partida.
pub const LOL: &str = "leagueclient.exe";

/// Qué pasa al llegar al límite, de menos a más estricto.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Modo {
    Alarma,
    /// Pausa de un rato; después el límite vuelve a empezar.
    Descanso,
    /// Pausa hasta el día siguiente.
    Dia,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limite {
    pub minutos: u32,
    pub modo: Modo,
    /// Minutos que dura cada descanso. Se guarda aunque el modo sea otro, para que
    /// siga ahí al volver a él; igual que `alarma`.
    pub pausa: u32,
    /// En modo alarma, cada cuántos minutos se repite.
    pub alarma: u32,
}

impl Default for Limite {
    fn default() -> Limite {
        Limite { minutos: 60, modo: Modo::Descanso, pausa: 15, alarma: 5 }
    }
}

impl Limite {
    fn segundos_pausa(&self) -> i64 {
        i64::from(self.pausa) * 60
    }

    /// Si cambiar este límite por `n` lo deja igual o más estricto.
    fn endurece(&self, n: &Limite) -> bool {
        let modo = match (self.modo, n.modo) {
            (Modo::Descanso, Modo::Descanso) => n.pausa >= self.pausa,
            (Modo::Alarma, Modo::Alarma) => n.alarma <= self.alarma,
            (a, b) => b >= a,
        };
        modo && n.minutos <= self.minutos
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub nombre: String,
    /// Archivo del que sacar el icono.
    pub icono: String,
    /// Con qué avisa al llegar al límite; ver `alarma`.
    pub suena: String,
    pub hoy: f64,
    /// Lo usado desde el último descanso.
    pub tramo: f64,
    /// Segundo (desde 1970) en que se usó por última vez.
    pub ultimo: i64,
    pub limite: Option<Limite>,
    /// Cambio que afloja el límite; entra al empezar el siguiente día.
    pub pendiente: Option<Option<Limite>>,
    /// Aviso más bajo ya dado hoy, en minutos (0 = límite alcanzado).
    pub aviso: Option<u32>,
    /// Si está en pausa, el segundo (desde 1970) en que se podrá volver.
    pub pausada: Option<i64>,
    /// Segundos que faltan para la pausa.
    pub margen: Option<f64>,
    pub corregir: f64,
    pub desde_alarma: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Suceso {
    /// Quedan estos minutos.
    Quedan(u32),
    /// Llegó al límite y no se pausa todavía (modo alarma o partida de LoL).
    LimiteAlcanzado,
    SigueUsando,
    EmpiezaMargen,
    Pausar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tono {
    Normal,
    Cerca,
    Fin,
}

/// Qué parte del LoL está abierta ahora mismo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lol {
    pub partida: bool,
    pub cliente: bool,
}

/// Un trozo del círculo de hoy, con su nombre y su color.
#[derive(Clone, Debug, PartialEq)]
pub struct Parte {
    pub trozo: Trozo,
    pub nombre: String,
    pub color: [u8; 3],
}

#[derive(Debug, Default)]
pub struct Registro {
    /// El de hoy; ver `fechas`.
    pub dia: Option<i64>,
    /// Segundos desde 1970 en el último paso.
    pub ahora: i64,
    pub apps: BTreeMap<String, App>,
    /// Los días anteriores.
    pub historial: Historial,
    pub lol: Lol,
    /// App en primer plano.
    pub frente: Option<String>,
    /// De qué app es cada color del círculo.
    pub colores: [String; SEPARADAS],
}

pub fn duracion(segundos: f64) -> String {
    let min = (segundos.max(0.0) / 60.0) as u32;
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Minutos enteros que faltan, contando el empezado.
pub fn minutos_hasta(segundos: i64) -> String {
    duracion((segundos.max(1) + 59) as f64)
}

impl App {
    /// Lo que cuenta para el límite: el día entero o, con descansos, lo de este tramo.
    pub fn gastado(&self) -> f64 {
        if self.con_descansos() { self.tramo } else { self.hoy }
    }

    pub fn con_descansos(&self) -> bool {
        self.limite.is_some_and(|l| l.modo == Modo::Descanso)
    }

    pub fn restante(&self) -> f64 {
        self.limite.map_or(f64::INFINITY, |l| f64::from(l.minutos) * 60.0 - self.gastado())
    }

    pub fn agotada(&self) -> bool {
        self.restante() <= 0.0
    }

    /// Con el límite ya en marcha hoy, aflojarlo espera al día siguiente. Tampoco vale
    /// aflojarlo en medio de una pausa que venga de antes de medianoche.
    pub fn se_puede_aflojar(&self) -> bool {
        self.limite.is_none() || self.corregir > 0.0 || (self.hoy < 1.0 && self.pausada.is_none())
    }

    /// Endurecer vale ya; aflojar, solo si `se_puede_aflojar`. Si no, entra mañana.
    pub fn poner_limite(&mut self, nuevo: Option<Limite>) {
        let endurece = match (self.limite, nuevo) {
            (Some(a), Some(n)) => a.endurece(&n),
            (a, _) => a.is_none(),
        };
        if !endurece && !self.se_puede_aflojar() {
            self.pendiente = Some(nuevo);
            return;
        }
        if self.limite.is_none() && nuevo.is_some() {
            self.corregir = RATO_CORREGIR;
        }
        let antes = self.limite.filter(|_| self.con_descansos());
        self.limite = nuevo;
        self.pendiente = None;
        if let Some(n) = nuevo.filter(|_| self.con_descansos()) {
            match antes {
                // Si ya está en pausa, la nueva duración cuenta desde que empezó.
                Some(a) => self.pausada = self.pausada.map(|t| t - a.segundos_pausa() + n.segundos_pausa()),
                None => self.tramo = 0.0, // el primer tramo empieza al ponerlo
            }
        }
        if !self.agotada() {
            self.empezar();
        }
    }

    /// Quita avisos y pausas: vuelve a haber tiempo por delante.
    fn empezar(&mut self) {
        self.aviso = None;
        self.pausada = None;
        self.margen = None;
        self.desde_alarma = 0.0;
    }

    fn nuevo_dia(&mut self) {
        self.hoy = 0.0;
        let cambio = self.pendiente.take();
        self.limite = cambio.unwrap_or(self.limite);
        // Con descansos, ni el tramo ni la pausa se cortan por ser medianoche.
        if cambio.is_some() || !self.con_descansos() {
            self.tramo = 0.0;
            self.empezar();
        }
    }

    /// Acaba el descanso. Dejarla ese mismo rato por voluntad propia también vale.
    fn acabar_descanso(&mut self, en_uso: bool, ahora: i64) {
        let Some(l) = self.limite.filter(|l| l.modo == Modo::Descanso) else { return };
        let vuelve = self.pausada.is_some_and(|t| t <= ahora);
        let la_dejo = self.pausada.is_none() && self.margen.is_none() && !en_uso && ahora - self.ultimo >= l.segundos_pausa();
        if self.tramo > 0.0 && (vuelve || la_dejo) {
            self.tramo = 0.0;
            self.empezar();
        }
    }

    fn pausar(&mut self, ahora: i64) {
        let descanso = self.limite.filter(|l| l.modo == Modo::Descanso);
        self.pausada.get_or_insert(descanso.map_or(TODO_EL_DIA, |l| ahora + l.segundos_pausa()));
    }

    fn avisar(&mut self, avisos: &[u32]) -> Option<Suceso> {
        let (queda, limite) = (self.restante(), self.limite?.minutos);
        let avisos = if limite < 20 { &[5] } else { avisos };
        let previo = self.aviso.unwrap_or(u32::MAX);
        // El más urgente primero. Si el límite es muy corto, ese aviso sobra.
        let a = avisos.iter().copied().find(|&a| queda <= f64::from(a) * 60.0 && limite >= a * 2)?;
        (previo > a).then(|| {
            self.aviso = Some(a);
            Suceso::Quedan(a)
        })
    }

    fn llegar(&mut self) -> bool {
        let primera = self.aviso != Some(0);
        self.aviso = Some(0);
        primera
    }

    /// Resta margen y devuelve true cuando se acaba.
    fn gastar_margen(&mut self, dt: f64) -> bool {
        let queda = (self.margen.unwrap_or(0.0) - dt).max(0.0);
        self.margen = Some(queda);
        queda <= 0.0
    }

    fn revisar(&mut self, delante: bool, dt: f64, ahora: i64) -> Option<Suceso> {
        let limite = self.limite?;
        if !self.agotada() {
            return if delante { self.avisar(&[10]) } else { None };
        }
        if limite.modo == Modo::Alarma {
            return self.revisar_alarma(limite.alarma, delante, dt);
        }
        if self.pausada.is_some() {
            return delante.then_some(Suceso::Pausar);
        }
        if self.margen.is_none() {
            return delante.then(|| {
                self.llegar();
                self.margen = Some(SEGUNDOS_MARGEN);
                Suceso::EmpiezaMargen
            });
        }
        if self.gastar_margen(dt) {
            self.margen = None;
            self.pausar(ahora);
            return delante.then_some(Suceso::Pausar);
        }
        None
    }

    fn revisar_alarma(&mut self, cada: u32, delante: bool, dt: f64) -> Option<Suceso> {
        if !delante {
            return None;
        }
        if self.llegar() {
            self.desde_alarma = 0.0;
            return Some(Suceso::LimiteAlcanzado);
        }
        self.desde_alarma += dt;
        (self.desde_alarma >= f64::from(cada) * 60.0).then(|| {
            self.desde_alarma = 0.0;
            Suceso::SigueUsando
        })
    }

    /// En una partida no se corta nada: abandonar perjudica al equipo y tiene sanción.
    /// El margen empieza cuando solo queda el cliente; da para reconectar si la
    /// partida se cayó, pero no para jugar otra.
    fn revisar_lol(&mut self, lol: Lol, delante: bool, dt: f64, ahora: i64) -> Option<Suceso> {
        let limite = self.limite?;
        if !self.agotada() {
            return if delante || lol.partida { self.avisar(&[10, 30]) } else { None };
        }
        if limite.modo == Modo::Alarma {
            return self.revisar_alarma(limite.alarma, delante, dt);
        }
        if lol.partida {
            self.margen = None;
            return self.llegar().then_some(Suceso::LimiteAlcanzado);
        }
        if !lol.cliente {
            self.margen = None;
            return None;
        }
        if self.margen.is_none() {
            self.llegar();
            self.margen = Some(SEGUNDOS_MARGEN);
            return Some(Suceso::EmpiezaMargen);
        }
        self.gastar_margen(dt).then(|| {
            self.pausar(ahora);
            Suceso::Pausar
        })
    }
}

impl Registro {
    pub fn total(&self) -> f64 {
        self.apps.values().map(|a| a.hoy).sum()
    }

    /// Lo usado un día: el de hoy va en marcha y los demás están en el historial.
    pub fn usos(&self, dia: i64) -> Usos {
        if self.dia == Some(dia) {
            let usadas = self.apps.iter().filter(|(_, a)| a.hoy >= 1.0);
            return usadas.map(|(clave, a)| (clave.clone(), a.hoy as u32)).collect();
        }
        self.historial.dia(dia).cloned().unwrap_or_default()
    }

    /// Lo de hoy repartido por apps, de mayor a menor. Cada una conserva su color mientras
    /// siga teniendo un trozo.
    pub fn circulo(&mut self) -> Vec<Parte> {
        let trozos = trozos(&self.usos(self.dias().1));
        repartir_colores(&mut self.colores, &trozos);
        let parte = |trozo: Trozo| {
            let Some(clave) = &trozo.clave else { return Parte { trozo, nombre: "Otras".into(), color: GRIS } };
            let nombre = self.apps.get(clave).map_or(clave.clone(), |a| a.nombre.clone());
            let color = self.colores.iter().position(|c| c == clave).map_or(GRIS, |i| COLORES[i]);
            Parte { trozo, nombre, color }
        };
        trozos.into_iter().map(parte).collect()
    }

    /// El primer día del que hay datos, y hoy.
    pub fn dias(&self) -> (i64, i64) {
        let hoy = self.dia.unwrap_or_default();
        (self.historial.primero().map_or(hoy, |d| d.min(hoy)), hoy)
    }

    /// Apunta en el historial el día que acaba y empieza otro. Si ese ya tenía tiempo (se
    /// atrasó el reloj o se viajó a otro país), sigue desde ahí.
    fn cambiar_dia(&mut self, acaba: i64, empieza: i64) {
        self.historial.apuntar(acaba, self.usos(acaba));
        let ya = self.historial.dia(empieza);
        for (clave, a) in &mut self.apps {
            a.nuevo_dia();
            a.hoy = ya.and_then(|u| u.get(clave)).map_or(0.0, |s| f64::from(*s));
        }
    }

    /// Avanza `dt` segundos con `frente` en primer plano y devuelve lo que haya que hacer.
    /// `ahora` son los segundos desde 1970: los descansos siguen corriendo con el PC apagado.
    pub fn avanzar(&mut self, dia: i64, ahora: i64, dt: f64, frente: Option<&str>, lol: Lol) -> Vec<(String, Suceso)> {
        self.ahora = ahora;
        if let Some(acaba) = self.dia.filter(|d| *d != dia) {
            self.cambiar_dia(acaba, dia);
        }
        self.dia = Some(dia);
        // Si el PC estuvo suspendido, dt es enorme: ese rato no fue usarlo.
        let dt = if (0.0..=10.0).contains(&dt) { dt } else { 0.0 };
        self.lol = lol;
        self.frente = frente.map(Into::into);

        let mut s = Vec::new();
        for (clave, app) in &mut self.apps {
            let delante = frente == Some(clave);
            let en_uso = delante || (clave == LOL && lol.partida);
            app.acabar_descanso(en_uso, ahora);
            if delante {
                app.hoy += dt;
                app.tramo += dt;
            }
            if en_uso {
                app.ultimo = ahora;
            }
            app.corregir = (app.corregir - dt).max(0.0);
            let suceso = if clave == LOL { app.revisar_lol(lol, delante, dt, ahora) } else { app.revisar(delante, dt, ahora) };
            s.extend(suceso.map(|x| (clave.clone(), x)));
        }
        s
    }

    /// Frase corta con la situación de una app, y lo urgente que es.
    pub fn estado(&self, clave: &str) -> (String, Tono) {
        let Some((a, l)) = self.apps.get(clave).and_then(|a| Some((a, a.limite?))) else {
            return ("Sin límite".into(), Tono::Normal);
        };
        let lol = clave == LOL;
        if !a.agotada() {
            let cerca = a.restante() <= if lol { 1800.0 } else { 600.0 };
            let queda = duracion((a.restante() / 60.0).ceil() * 60.0);
            return (format!("Quedan {queda}"), if cerca { Tono::Cerca } else { Tono::Normal });
        }
        let t = match a.margen {
            _ if l.modo == Modo::Alarma => "Límite superado".into(),
            Some(m) => format!("Se pausa en {} s", m.ceil()),
            None if lol && self.lol.partida => (if a.con_descansos() { "Última partida" } else { "Última partida por hoy" }).into(),
            None if a.con_descansos() && (lol || a.pausada.is_some()) => {
                let vuelve = a.pausada.unwrap_or(a.ultimo + l.segundos_pausa());
                format!("En pausa, vuelve en {}", minutos_hasta(vuelve - self.ahora))
            }
            None if lol || a.pausada.is_some() => "En pausa hasta las 00:00".into(),
            None => "Límite alcanzado".into(),
        };
        (t, Tono::Fin)
    }

    /// No se puede cerrar Bienestar para saltarse una pausa.
    pub fn puede_salir(&self) -> bool {
        !self.apps.iter().any(|(clave, a)| {
            let en_uso = self.frente.as_ref() == Some(clave) || (clave == LOL && (self.lol.partida || self.lol.cliente));
            a.limite.is_some_and(|l| l.modo != Modo::Alarma) && a.corregir <= 0.0 && (a.agotada() || en_uso)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Modo::*, Suceso::*, *};

    const X: &str = "x.exe";
    const NADA: Lol = Lol { partida: false, cliente: false };
    const CLIENTE: Lol = Lol { partida: false, cliente: true };
    const PARTIDA: Lol = Lol { partida: true, cliente: true };

    fn l(minutos: u32, modo: Modo) -> Option<Limite> {
        Some(Limite { minutos, modo, ..Limite::default() })
    }

    fn con(clave: &str, minutos: u32, modo: Modo) -> Registro {
        let mut r = Registro { ahora: 1_000_000, ..Registro::default() };
        r.apps.insert(clave.into(), App { limite: l(minutos, modo), ..App::default() });
        r.apps.insert("otra.exe".into(), App::default());
        r
    }

    fn corre(r: &mut Registro, seg: u32, frente: Option<&str>, lol: Lol) -> Vec<(u32, Suceso)> {
        (1..=seg).flat_map(|i| r.avanzar(100, r.ahora + 1, 1.0, frente, lol).into_iter().map(move |(_, s)| (i, s)).collect::<Vec<_>>()).collect()
    }

    #[test]
    fn avisa_da_un_minuto_y_pausa() {
        let mut r = con(X, 60, Dia);
        assert_eq!(corre(&mut r, 3661, Some(X), NADA), [(3000, Quedan(10)), (3600, EmpiezaMargen), (3660, Pausar), (3661, Pausar)]);
        assert_eq!(corre(&mut r, 100, Some("otra.exe"), NADA), []);
        // Reabrirla no da otro minuto.
        assert_eq!(corre(&mut r, 2, Some(X), NADA), [(1, Pausar), (2, Pausar)]);
        assert_eq!(r.apps["otra.exe"].hoy, 100.0);
    }

    #[test]
    fn el_margen_corre_aunque_se_cambie_de_app() {
        let mut r = con(X, 5, Dia);
        corre(&mut r, 300, Some(X), NADA);
        assert_eq!(corre(&mut r, 70, None, NADA), []);
        assert_eq!(corre(&mut r, 1, Some(X), NADA), [(1, Pausar)]);
    }

    #[test]
    fn solo_alarma_repite_y_no_pausa() {
        let mut r = con(X, 5, Alarma);
        assert_eq!(corre(&mut r, 950, Some(X), NADA), [(300, LimiteAlcanzado), (600, SigueUsando), (900, SigueUsando)]);
        assert!(r.puede_salir());
    }

    #[test]
    fn lol_no_corta_la_partida() {
        let mut r = con(LOL, 120, Dia);
        assert_eq!(corre(&mut r, 7200, Some(LOL), PARTIDA), [(5400, Quedan(30)), (6600, Quedan(10)), (7200, LimiteAlcanzado)]);
        assert_eq!(corre(&mut r, 1500, Some(LOL), PARTIDA), []);
        assert_eq!(corre(&mut r, 61, None, CLIENTE), [(1, EmpiezaMargen), (61, Pausar)]);
        corre(&mut r, 5, None, NADA);
        corre(&mut r, 40, Some(LOL), CLIENTE);
        assert_eq!(corre(&mut r, 100, Some(LOL), PARTIDA), []); // reconectó
        assert_eq!(r.apps[LOL].margen, None);
    }

    #[test]
    fn varias_apps_van_por_separado() {
        let mut r = con(X, 5, Dia);
        r.apps.get_mut("otra.exe").unwrap().poner_limite(l(10, Dia));
        corre(&mut r, 400, Some(X), NADA);
        assert_eq!(r.apps[X].pausada, Some(TODO_EL_DIA));
        assert_eq!(corre(&mut r, 600, Some("otra.exe"), NADA), [(300, Quedan(5)), (600, EmpiezaMargen)]);
        assert_eq!(r.total(), 1000.0);
    }

    #[test]
    fn dia_nuevo_y_suspension() {
        let mut r = con(X, 5, Dia);
        corre(&mut r, 400, Some(X), NADA);
        assert_eq!(r.avanzar(101, 2_000_000, 1.0, Some(X), NADA), []);
        assert_eq!((r.apps[X].hoy, r.apps[X].pausada), (1.0, None));
        r.avanzar(101, 2_009_000, 9000.0, Some(X), NADA);
        assert_eq!(r.apps[X].hoy, 1.0);
    }

    #[test]
    fn cada_dia_queda_en_el_historial() {
        let mut r = con(X, 60, Dia);
        let usos = |v: &[(&str, u32)]| v.iter().map(|(c, s)| (c.to_string(), *s)).collect::<Usos>();
        assert_eq!(r.dias(), (0, 0));
        corre(&mut r, 90, Some(X), NADA);
        corre(&mut r, 5, Some("otra.exe"), NADA);
        // El de hoy se ve en marcha y todavía no está apuntado.
        assert_eq!((r.usos(100), r.historial.dia(100), r.dias()), (usos(&[(X, 90), ("otra.exe", 5)]), None, (100, 100)));
        // Con el PC apagado dos días, no se inventa nada para el de en medio.
        r.avanzar(102, r.ahora + 1, 1.0, Some(X), NADA);
        assert_eq!((r.usos(100), r.usos(101), r.usos(102)), (usos(&[(X, 90), ("otra.exe", 5)]), usos(&[]), usos(&[(X, 1)])));
        assert_eq!((r.dias(), r.total()), ((100, 102), 1.0));
    }

    #[test]
    fn volver_a_un_dia_lo_sigue_donde_estaba() {
        let mut r = con(X, 60, Dia);
        corre(&mut r, 90, Some(X), NADA);
        r.avanzar(101, r.ahora + 1, 1.0, Some(X), NADA);
        // Se atrasa el reloj: sigue sumando a lo que ya había, y nada se cuenta dos veces.
        r.avanzar(100, r.ahora + 1, 1.0, Some(X), NADA);
        assert_eq!((r.apps[X].hoy, r.usos(101)[X], r.apps["otra.exe"].hoy), (91.0, 1, 0.0));
        r.avanzar(101, r.ahora + 1, 1.0, None, NADA);
        assert_eq!((r.usos(100)[X], r.usos(101)[X]), (91, 1));
    }

    #[test]
    fn aflojar_espera_y_endurecer_no() {
        let mut r = con(X, 60, Descanso);
        corre(&mut r, 100, Some(X), NADA);
        let a = r.apps.get_mut(X).unwrap();
        for flojo in [l(120, Dia), l(60, Alarma), l(30, Alarma), None] {
            a.poner_limite(flojo);
            assert_eq!((a.limite, a.pendiente), (l(60, Descanso), Some(flojo)));
        }
        a.poner_limite(l(30, Dia));
        assert_eq!((a.limite, a.pendiente), (l(30, Dia), None));
        a.poner_limite(None);
        r.avanzar(101, 2_000_000, 1.0, None, NADA);
        assert_eq!((r.apps[X].limite, r.apps[X].pendiente), (None, None));
    }

    #[test]
    fn descanso_de_quince_minutos_y_vuelta_a_empezar() {
        let mut r = con(X, 20, Descanso);
        let ciclo = [(600, Quedan(10)), (1200, EmpiezaMargen), (1260, Pausar)];
        assert_eq!(corre(&mut r, 1260, Some(X), NADA), ciclo);
        assert_eq!(r.estado(X).0, "En pausa, vuelve en 15 min");
        // Abrirla durante la pausa ni la alarga ni la acorta.
        assert_eq!(corre(&mut r, 2, Some(X), NADA), [(1, Pausar), (2, Pausar)]);
        assert_eq!(corre(&mut r, 897, None, NADA), []);
        assert_eq!(r.estado(X).0, "En pausa, vuelve en 1 min");
        assert_eq!(corre(&mut r, 1, Some(X), NADA), []);
        assert_eq!((r.apps[X].tramo, r.apps[X].hoy, r.apps[X].pausada), (1.0, 1263.0, None));
        assert_eq!(corre(&mut r, 1259, Some(X), NADA), ciclo.map(|(i, s)| (i - 1, s)));
    }

    #[test]
    fn dejarla_un_rato_tambien_es_descansar() {
        let mut r = con(X, 20, Descanso);
        corre(&mut r, 1100, Some(X), NADA);
        corre(&mut r, 800, Some("otra.exe"), NADA);
        assert_eq!(r.apps[X].tramo, 1100.0); // aún no son 15 minutos
        corre(&mut r, 100, Some("otra.exe"), NADA);
        assert_eq!((r.apps[X].tramo, r.apps[X].hoy, r.apps[X].aviso), (0.0, 1100.0, None));
        // Con límite para todo el día, descansar no devuelve tiempo.
        let mut r = con(X, 20, Dia);
        corre(&mut r, 1100, Some(X), NADA);
        corre(&mut r, 2000, None, NADA);
        assert_eq!(r.apps[X].restante(), 100.0);
    }

    #[test]
    fn lol_con_descansos() {
        let mut r = con(LOL, 60, Descanso);
        corre(&mut r, 3600, Some(LOL), PARTIDA);
        assert_eq!(corre(&mut r, 1200, None, PARTIDA), []); // con otra ventana delante sigue en partida
        assert_eq!(corre(&mut r, 61, Some(LOL), CLIENTE), [(1, EmpiezaMargen), (61, Pausar)]);
        assert_eq!(corre(&mut r, 100, None, NADA), []);
        assert_eq!(corre(&mut r, 61, None, CLIENTE), [(1, EmpiezaMargen), (61, Pausar)]);
        corre(&mut r, 739, None, NADA);
        assert_eq!(corre(&mut r, 100, Some(LOL), CLIENTE), []);
        assert_eq!(r.apps[LOL].tramo, 100.0);
    }

    #[test]
    fn poner_descansos_empieza_de_cero() {
        let mut r = con(X, 60, Alarma);
        let k = "otra.exe";
        corre(&mut r, 5000, Some(k), NADA);
        r.apps.get_mut(k).unwrap().poner_limite(l(10, Descanso));
        assert_eq!(corre(&mut r, 599, Some(k), NADA), [(300, Quedan(5))]);
    }

    #[test]
    fn un_limite_recien_puesto_se_puede_corregir() {
        let mut r = con(X, 60, Dia);
        let k = "otra.exe";
        corre(&mut r, 1000, Some(k), NADA);
        r.apps.get_mut(k).unwrap().poner_limite(l(5, Dia)); // se equivocó: ya llevaba más
        assert_eq!(corre(&mut r, 61, Some(k), NADA), [(1, EmpiezaMargen), (61, Pausar)]);
        assert!(r.puede_salir());
        let a = r.apps.get_mut(k).unwrap();
        a.poner_limite(l(120, Dia));
        assert_eq!((a.limite, a.pendiente, a.pausada), (l(120, Dia), None, None));
        corre(&mut r, 600, None, NADA);
        assert!(!r.apps[k].se_puede_aflojar());
    }

    #[test]
    fn no_se_puede_salir_para_saltarselo() {
        let mut r = con(X, 5, Dia);
        corre(&mut r, 10, None, NADA);
        assert!(r.puede_salir());
        corre(&mut r, 10, Some(X), NADA);
        assert!(!r.puede_salir());
        corre(&mut r, 400, Some(X), NADA);
        corre(&mut r, 10, None, NADA);
        assert!(!r.puede_salir());
    }

    #[test]
    fn estados() {
        let mut r = con(X, 60, Dia);
        let mut e = |seg, frente| {
            corre(&mut r, seg, frente, NADA);
            r.estado(X)
        };
        assert_eq!(e(1200, Some(X)), ("Quedan 40 min".into(), Tono::Normal));
        assert_eq!(e(1830, Some(X)), ("Quedan 10 min".into(), Tono::Cerca));
        assert_eq!(e(580, Some(X)), ("Se pausa en 50 s".into(), Tono::Fin));
        assert_eq!(e(60, None), ("En pausa hasta las 00:00".into(), Tono::Fin));
        assert_eq!(r.estado("otra.exe").0, "Sin límite");
    }

    #[test]
    fn la_pausa_dura_lo_que_se_elija() {
        let media_hora = Limite { minutos: 20, pausa: 30, ..Limite::default() };
        let mut r = con(X, 20, Descanso);
        r.apps.get_mut(X).unwrap().limite = Some(media_hora);
        corre(&mut r, 1260, Some(X), NADA);
        assert_eq!(r.estado(X).0, "En pausa, vuelve en 30 min");
        assert_eq!(corre(&mut r, 1799, None, NADA), []);
        assert!(r.apps[X].pausada.is_some());
        corre(&mut r, 1, None, NADA);
        assert_eq!((r.apps[X].pausada, r.apps[X].tramo), (None, 0.0));
        // Dejarla por voluntad propia pide el mismo rato.
        corre(&mut r, 600, Some(X), NADA);
        corre(&mut r, 1700, None, NADA);
        assert_eq!(r.apps[X].tramo, 600.0);
        corre(&mut r, 100, None, NADA);
        assert_eq!(r.apps[X].tramo, 0.0);
    }

    #[test]
    fn la_alarma_se_repite_cada_lo_que_se_elija() {
        let mut r = con(X, 5, Alarma);
        r.apps.get_mut(X).unwrap().limite = Some(Limite { minutos: 5, modo: Alarma, alarma: 2, ..Limite::default() });
        assert_eq!(corre(&mut r, 550, Some(X), NADA), [(300, LimiteAlcanzado), (420, SigueUsando), (540, SigueUsando)]);
    }

    #[test]
    fn cambiar_solo_las_duraciones() {
        let base = Limite { minutos: 60, ..Limite::default() };
        let mut r = con(X, 60, Descanso);
        corre(&mut r, 100, Some(X), NADA);
        let a = r.apps.get_mut(X).unwrap();
        let (corta, larga) = (Limite { pausa: 5, ..base }, Limite { pausa: 30, ..base });
        a.poner_limite(Some(corta));
        assert_eq!((a.limite, a.pendiente), (Some(base), Some(Some(corta))));
        a.poner_limite(Some(larga));
        assert_eq!((a.limite, a.pendiente, a.tramo), (Some(larga), None, 100.0));
        // Con alarma, repetirla más a menudo es lo estricto.
        let alarma = |alarma| Limite { modo: Alarma, alarma, ..base };
        assert!(alarma(5).endurece(&alarma(2)) && !alarma(5).endurece(&alarma(10)));
        assert!(alarma(5).endurece(&base) && !base.endurece(&alarma(1)));
    }

    #[test]
    fn cambiar_la_duracion_en_plena_pausa() {
        let mut r = con(X, 1, Descanso);
        corre(&mut r, 120, Some(X), NADA);
        corre(&mut r, 300, None, NADA);
        r.apps.get_mut(X).unwrap().poner_limite(Some(Limite { minutos: 1, pausa: 20, ..Limite::default() }));
        assert_eq!(r.estado(X).0, "En pausa, vuelve en 15 min");
    }

    #[test]
    fn los_descansos_no_se_cortan_a_medianoche() {
        let mut r = con(X, 20, Descanso);
        corre(&mut r, 1260, Some(X), NADA);
        let vuelve = r.apps[X].pausada;
        assert_eq!(r.avanzar(101, r.ahora + 1, 1.0, Some(X), NADA), [(X.to_string(), Pausar)]);
        assert_eq!((r.apps[X].hoy, r.apps[X].pausada), (1.0, vuelve));
        // Ni aflojarlo justo después de las 00:00 la salta.
        let mut r = con(X, 20, Descanso);
        corre(&mut r, 1260, Some(X), NADA);
        r.avanzar(101, r.ahora + 1, 1.0, None, NADA);
        let a = r.apps.get_mut(X).unwrap();
        a.poner_limite(None);
        assert_eq!((a.limite, a.pendiente), (l(20, Descanso), Some(None)));
        // El cambio guardado para mañana sí entra, y empieza de cero.
        r.avanzar(102, r.ahora + 1, 1.0, None, NADA);
        assert_eq!((r.apps[X].limite, r.apps[X].pausada), (None, None));
    }

    #[test]
    fn textos() {
        assert_eq!([duracion(3599.0), duracion(7200.0), duracion(4980.0)], ["59 min", "2 h", "1 h 23 min"]);
    }
}
