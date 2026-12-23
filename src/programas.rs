//! Qué programas hay en marcha, preguntándoselo a Windows lo menos posible.
//!
//! Pedirle la lista entera cuesta más que todo lo demás que se hace cada segundo, y casi
//! siempre basta con recordar cómo se llama el que ya estaba delante.

use crate::{
    catalogo::{es_cliente_lol, LOL_PARTIDA},
    registro::Lol,
};
use std::collections::HashMap;

/// Cada programa en marcha: su número y cómo se llama su archivo.
pub type Lista = HashMap<u32, String>;

/// Con el LoL cerrado, cada cuántos pasos se mira si ya no lo está. Lo normal es que al
/// abrirse se ponga delante, y entonces se ve en ese mismo paso.
const CADA: u32 = 5;

#[derive(Default)]
pub struct Programas {
    /// Los que estaban delante en el último paso.
    delante: Lista,
    /// Qué había del LoL en la última lista, y cuántos pasos faltan para mirar otra vez.
    lol: (Lol, u32),
}

impl Programas {
    /// Un paso, una vez por segundo. `frente` averigua qué hay delante, preguntando cómo se
    /// llama un programa por su número. `pedir` trae la lista, y solo se usa si hace falta.
    /// Sin `con_lol` no se mira qué hay abierto del LoL.
    pub fn paso<T>(
        &mut self,
        con_lol: bool,
        pedir: impl Fn() -> Lista,
        frente: impl FnOnce(&mut dyn FnMut(u32) -> Option<String>) -> T,
    ) -> (Lol, T) {
        let antes = std::mem::take(&mut self.delante);
        let mut lista = None;
        let delante = frente(&mut |numero| {
            // Lo recordado solo vale si no ha dejado de estar delante: al cerrarse un programa,
            // Windows puede darle su número a otro.
            let nombre = match antes.get(&numero) {
                Some(n) => n,
                None => lista.get_or_insert_with(&pedir).get(&numero)?,
            };
            self.delante.insert(numero, nombre.clone());
            Some(nombre.clone())
        });
        self.lol = if con_lol { self.mirar_lol(lista, pedir) } else { Default::default() };
        (self.lol.0, delante)
    }

    fn mirar_lol(&self, lista: Option<Lista>, pedir: impl Fn() -> Lista) -> (Lol, u32) {
        let (antes, faltan) = self.lol;
        // Con la partida delante ya se sabe todo lo que importa, y es cuando menos conviene
        // gastar. Si está abierto pero detrás, hay que ver en qué momento se cierra.
        let jugando = self.delante.values().any(|n| n.eq_ignore_ascii_case(LOL_PARTIDA));
        let toca = if antes == Lol::default() { faltan == 0 } else { !jugando };
        match lista.or_else(|| toca.then(pedir)) {
            Some(l) => {
                let partida = l.values().any(|n| n.eq_ignore_ascii_case(LOL_PARTIDA));
                (Lol { partida, cliente: l.values().any(|n| es_cliente_lol(n)) }, CADA - 1)
            }
            None => (antes, faltan.saturating_sub(1)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalogo::clave_de_exe,
        registro::{App, Limite, Modo, Registro, LOL},
    };
    use std::cell::Cell;

    const PARTIDA: &str = "League of Legends.exe";
    const CLIENTE: &str = "LeagueClientUx.exe";

    /// Números al azar, siempre los mismos.
    fn azar() -> impl FnMut(usize) -> usize {
        let mut s = 7u64;
        move |n| {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (s >> 33) as usize % n
        }
    }

    /// Días inventados: programas que se abren, se cierran, se turnan y se van pasando los
    /// números, y límites que se ponen y se quitan. Todo sale igual que mirando siempre la lista.
    #[test]
    fn cuenta_lo_mismo_que_mirando_siempre() {
        let programas = ["chrome.exe", "code.exe", "explorer.exe", "juego.exe", CLIENTE, CLIENTE, PARTIDA, PARTIDA];
        let (mut azar, mut pc, mut delante, mut dentro) = (azar(), Lista::new(), 0, 0);
        let (mut p, mut viejo, mut nuevo) = (Programas::default(), Registro::default(), Registro::default());
        let mut vistos = std::collections::BTreeSet::new();
        for i in 0..200_000 {
            let numeros: Vec<u32> = pc.keys().copied().collect();
            let uno = |n: usize| numeros.get(n % numeros.len().max(1)).copied().unwrap_or(0);
            match azar(300) {
                0..=2 => {
                    delante = (1..).find(|n| !pc.contains_key(n)).unwrap();
                    pc.insert(delante, programas[azar(programas.len())].into());
                }
                3..=6 => {
                    let n = uno(azar(99));
                    pc.remove(&n);
                    (delante, dentro) = [delante, dentro].map(|d| if d == n { 0 } else { d }).into();
                }
                7..=10 => (delante, dentro) = (uno(azar(99)), uno(azar(99))),
                11 => {
                    let modo = [None, Some(Modo::Descanso), Some(Modo::Dia), Some(Modo::Alarma)][azar(4)];
                    let (clave, minutos) = ([LOL, "juego.exe"][azar(2)], 1 + azar(9) as u32);
                    let l = modo.map(|modo| Limite { minutos, modo, pausa: 3, alarma: 2 });
                    for r in [&mut viejo, &mut nuevo] {
                        r.apps.entry(clave.into()).or_default().poner_limite(l);
                    }
                }
                _ => {}
            }
            let nombres = [delante, dentro].map(|n| pc.get(&n).cloned());
            let lol = Lol { partida: pc.values().any(|n| n == PARTIDA), cliente: pc.values().any(|n| n == CLIENTE) };
            let con_lol = nuevo.apps.get(LOL).is_some_and(|a| a.limite.is_some());
            let (visto, preguntados) = p.paso(con_lol, || pc.clone(), |nombre| [delante, dentro].map(nombre));
            assert_eq!(preguntados, nombres, "paso {i}");

            let clave = nombres[0].as_deref().and_then(clave_de_exe);
            let avanza = |r: &mut Registro, lol| r.avanzar(100 + i / 40_000, 1_000_000 + i, 1.0, clave.as_deref(), lol);
            let sucesos = avanza(&mut viejo, lol);
            assert_eq!(avanza(&mut nuevo, visto), sucesos, "paso {i}");
            vistos.extend(sucesos.iter().map(|(clave, s)| format!("{clave} {s:?}")));
            // La última vez que se usó el LoL solo importa si tiene límite.
            let todo = |r: &Registro| {
                let apps: Vec<App> = r.apps.values().map(|a| App { ultimo: 0, ..a.clone() }).collect();
                (apps, r.estado(LOL), r.puede_salir())
            };
            assert_eq!(todo(&nuevo), todo(&viejo), "paso {i}");
        }
        // Ha pasado de todo.
        assert_eq!(vistos.len(), 8, "{vistos:?}");
    }

    #[test]
    fn el_lol_solo_se_mira_si_hace_falta() {
        let (veces, mut p) = (Cell::new(0), Programas::default());
        let mut corre = |pasos: u32, con_lol, delante: u32, hay: &[&str]| {
            veces.set(0);
            let pedir = || {
                veces.set(veces.get() + 1);
                (1..).zip(hay.iter().map(|n| n.to_string())).collect()
            };
            let lol = (0..pasos).map(|_| p.paso(con_lol, pedir, |nombre| nombre(delante)).0).last().unwrap();
            (veces.get(), lol.partida, lol.cliente)
        };
        // Sin límite en el LoL, una sola vez: para saber qué hay delante.
        assert_eq!(corre(60, false, 1, &["a.exe", CLIENTE]), (1, false, false));
        // Al ponérselo se mira ya, y mientras esté abierto, en cada paso.
        assert_eq!(corre(1, true, 1, &["a.exe", CLIENTE]), (1, false, true));
        assert_eq!(corre(60, true, 1, &["a.exe", CLIENTE]), (60, false, true));
        // Con la partida delante, no hace falta.
        assert_eq!(corre(60, true, 3, &["a.exe", CLIENTE, PARTIDA]), (1, true, true));
        assert_eq!(corre(1, true, 1, &["a.exe", CLIENTE, PARTIDA]), (1, true, true));
        // Cerrado, de vez en cuando; y si se abre sin ponerse delante, se ve enseguida.
        assert_eq!(corre(1, true, 1, &["a.exe"]), (1, false, false));
        assert_eq!(corre(60, true, 1, &["a.exe"]), (12, false, false));
        assert_eq!(corre(5, true, 1, &["a.exe", CLIENTE]), (1, false, true));
    }
}
