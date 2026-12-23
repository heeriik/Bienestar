//! Las cuentas de las gráficas: las líneas del eje, los trozos del círculo, sus colores
//! y dónde caben sus nombres.

use crate::historial::Usos;
use std::cmp::Reverse;

/// Cuántas apps salen por separado en el círculo; las demás van juntas.
pub const SEPARADAS: usize = 5;
/// Los colores de los trozos. Dos cualesquiera se distinguen, también con daltonismo, así
/// que da igual cuáles queden juntos. El gris es el de las demás apps.
pub const COLORES: [[u8; 3]; SEPARADAS] = [[25, 97, 212], [198, 49, 112], [191, 123, 15], [18, 183, 144], [170, 136, 228]];
pub const GRIS: [u8; 3] = [107, 111, 120];
/// Parte del total desde la que una app tiene su trozo: más fino no se vería.
const MINIMO: f32 = 0.04;

/// Cada cuántos segundos va una línea del eje, y cuántas hacen falta para llegar a `maximo`.
pub fn eje(maximo: u32) -> (u32, u32) {
    let pasos = [5, 10, 15, 60, 120, 180, 240, 360].map(|minutos| minutos * 60);
    let paso = pasos.into_iter().find(|p| maximo <= p * 4).unwrap_or(pasos[7]);
    (paso, maximo.div_ceil(paso).max(1))
}

/// Un trozo del círculo. Los ángulos van en vueltas: 0 es arriba y 0,25 la derecha.
#[derive(Clone, Debug, PartialEq)]
pub struct Trozo {
    /// None son las demás apps juntas.
    pub clave: Option<String>,
    pub segundos: u32,
    pub desde: f32,
    pub hasta: f32,
}

/// Parte el círculo de mayor a menor.
pub fn trozos(usos: &Usos) -> Vec<Trozo> {
    let total = usos.values().sum::<u32>() as f32;
    let mut apps: Vec<(&String, u32)> = usos.iter().map(|(clave, s)| (clave, *s)).collect();
    apps.sort_by_key(|(_, s)| Reverse(*s));
    let solas = apps.iter().take(SEPARADAS).take_while(|(_, s)| *s > 0 && *s as f32 >= MINIMO * total).count();
    let mut partes: Vec<(Option<String>, u32)> = apps[..solas].iter().map(|(c, s)| (Some(c.to_string()), *s)).collect();
    let demas: u32 = apps[solas..].iter().map(|(_, s)| s).sum();
    if demas as f32 > 0.01 * total {
        // Si solo queda una, y hay color para ella, mejor con su nombre.
        let clave = match &apps[solas..] {
            [(una, _)] if solas < SEPARADAS => Some(una.to_string()),
            _ => None,
        };
        partes.push((clave, demas));
    }
    let suma = partes.iter().map(|(_, s)| s).sum::<u32>() as f32;
    let mut hasta = 0;
    let trozo = |(clave, segundos)| {
        let desde = hasta;
        hasta += segundos;
        Trozo { clave, segundos, desde: desde as f32 / suma, hasta: hasta as f32 / suma }
    };
    partes.into_iter().map(trozo).collect()
}

/// Reparte los colores (cada hueco guarda la clave de su app). Una app que ya tenía el
/// suyo lo conserva aunque otra la adelante.
pub fn repartir_colores(huecos: &mut [String; SEPARADAS], trozos: &[Trozo]) {
    let claves: Vec<&str> = trozos.iter().filter_map(|t| t.clave.as_deref()).collect();
    huecos.iter_mut().filter(|h| !claves.contains(&h.as_str())).for_each(String::clear);
    for clave in claves {
        if !huecos.iter().any(|h| h == clave) {
            if let Some(libre) = huecos.iter_mut().find(|h| h.is_empty()) {
                *libre = clave.into();
            }
        }
    }
}

/// Mueve lo justo unas alturas, ordenadas de menor a mayor, para que entre una y otra
/// haya al menos `paso` y no se salgan de `desde` y `hasta`.
pub fn separar(alturas: &mut [f32], paso: f32, desde: f32, hasta: f32) {
    let mut minima = desde;
    for y in alturas.iter_mut() {
        *y = y.max(minima);
        minima = *y + paso;
    }
    let mut maxima = hasta;
    for y in alturas.iter_mut().rev() {
        *y = y.min(maxima);
        maxima = *y - paso;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usos(v: &[(&str, u32)]) -> Usos {
        v.iter().map(|(c, s)| (c.to_string(), *s)).collect()
    }

    fn claves(t: &[Trozo]) -> Vec<&str> {
        t.iter().map(|t| t.clave.as_deref().unwrap_or("demas")).collect()
    }

    #[test]
    fn lineas_del_eje() {
        let minutos = |m: u32| {
            let (paso, n) = eje(m * 60);
            (paso / 60, n)
        };
        assert_eq!([0, 3, 20, 21, 45, 60].map(minutos), [(5, 1), (5, 1), (5, 4), (10, 3), (15, 3), (15, 4)]);
        assert_eq!([61, 240, 241, 700, 900, 1440].map(minutos), [(60, 2), (60, 4), (120, 3), (180, 4), (240, 4), (360, 4)]);
        for m in 1..=1440 {
            let (paso, n) = eje(m * 60);
            assert!(paso * n >= m * 60 && paso * (n - 1) < m * 60 && n <= 4);
        }
    }

    #[test]
    fn el_circulo_se_parte_de_mayor_a_menor() {
        let t = trozos(&usos(&[("a", 100), ("b", 300), ("c", 600)]));
        assert_eq!(claves(&t), ["c", "b", "a"]);
        assert_eq!((t[0].desde, t[0].hasta, t[1].hasta, t[2].hasta), (0.0, 0.6, 0.9, 1.0));
        assert_eq!(trozos(&Usos::new()), []);
        assert_eq!(trozos(&usos(&[("a", 0)])), []);
        assert_eq!(claves(&trozos(&usos(&[("a", 1)]))), ["a"]);
    }

    #[test]
    fn las_pequenas_van_juntas() {
        // Siete apps: cinco por separado y dos juntas.
        let t = trozos(&usos(&[("a", 70), ("b", 60), ("c", 50), ("d", 40), ("e", 30), ("f", 20), ("g", 10)]));
        assert_eq!((claves(&t), t[5].segundos), (vec!["a", "b", "c", "d", "e", "demas"], 30));
        // Lo que no llega al 4 % no tiene trozo propio, y si no es casi nada, ninguno.
        assert_eq!(claves(&trozos(&usos(&[("a", 960), ("b", 20), ("c", 19)]))), ["a", "demas"]);
        let t = trozos(&usos(&[("a", 2000), ("b", 5)]));
        assert_eq!((claves(&t), t[0].hasta), (vec!["a"], 1.0));
        // Una sola no son «las demás», salvo que ya no queden colores.
        assert_eq!(claves(&trozos(&usos(&[("a", 960), ("b", 39)]))), ["a", "b"]);
        let t = trozos(&usos(&[("a", 70), ("b", 60), ("c", 50), ("d", 40), ("e", 30), ("f", 20)]));
        assert_eq!(claves(&t), ["a", "b", "c", "d", "e", "demas"]);
    }

    #[test]
    fn los_colores_no_bailan() {
        let mut huecos: [String; SEPARADAS] = Default::default();
        let mut reparte = |v: &[(&str, u32)]| {
            repartir_colores(&mut huecos, &trozos(&usos(v)));
            huecos.clone().map(|h| if h.is_empty() { "-".into() } else { h }).concat()
        };
        assert_eq!(reparte(&[("a", 50), ("b", 40), ("c", 30)]), "abc--");
        // Una adelanta a otra, y llega una nueva.
        assert_eq!(reparte(&[("a", 50), ("b", 90), ("c", 30), ("d", 60)]), "abcd-");
        // Las que salen dejan su color libre.
        assert_eq!(reparte(&[("b", 90), ("d", 60), ("e", 70), ("f", 60), ("g", 50)]), "ebfdg");
    }

    #[test]
    fn los_nombres_no_se_pisan() {
        let separa = |v: &[f32]| {
            let mut v = v.to_vec();
            separar(&mut v, 10.0, 0.0, 50.0);
            v
        };
        assert_eq!(separa(&[5.0, 20.0, 40.0]), [5.0, 20.0, 40.0]);
        assert_eq!(separa(&[20.0, 21.0, 22.0]), [20.0, 30.0, 40.0]);
        assert_eq!(separa(&[-8.0, 45.0, 48.0, 49.0]), [0.0, 30.0, 40.0, 50.0]);
        assert_eq!(separa(&[50.0; 6]), [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
        assert!(separa(&[]).is_empty());
    }
}
