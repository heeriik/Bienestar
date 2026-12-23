//! Lo usado cada día. Va en un archivo aparte al que solo se le añaden líneas, una por
//! día: ni se reescribe entero cada 15 segundos ni se puede perder lo de antes.

use crate::fechas::{dia_de, fecha_de};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

/// Segundos de cada app.
pub type Usos = BTreeMap<String, u32>;

#[derive(Debug, Default, PartialEq)]
pub struct Historial {
    dias: BTreeMap<i64, Usos>,
    /// Los que aún no están en el archivo.
    nuevos: BTreeSet<i64>,
}

/// "2026-12-23|chrome.exe:1234|code.exe:567". Ni `|` ni `:` caben en el nombre de un programa.
fn leer_linea(l: &str) -> Option<(i64, Usos)> {
    let mut partes = l.trim().split('|');
    let mut fecha = partes.next()?.split('-').map(|n| n.parse::<i64>().ok());
    let (a, m, d) = (fecha.next()??, fecha.next()??, fecha.next()??);
    if !(1970..=9999).contains(&a) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let uso = |p: &str| p.split_once(':').and_then(|(clave, s)| Some((clave.to_string(), s.parse().ok()?)));
    Some((dia_de(a, m, d), partes.filter_map(uso).collect()))
}

impl Historial {
    /// Si un día sale dos veces, vale la última. Lo que no se entienda se salta.
    pub fn leer(texto: &str) -> Historial {
        Historial { dias: texto.lines().filter_map(leer_linea).collect(), nuevos: BTreeSet::new() }
    }

    /// Apunta un día entero. Si ya estaba, lo cambia.
    pub fn apuntar(&mut self, dia: i64, usos: Usos) {
        if !usos.is_empty() {
            self.dias.insert(dia, usos);
            self.nuevos.insert(dia);
        }
    }

    /// Las líneas que faltan en el archivo. Empiezan con un salto por si la última que
    /// hay se quedó a medias al irse la luz.
    pub fn por_escribir(&self) -> String {
        let mut t = String::new();
        for dia in &self.nuevos {
            let (a, m, d) = fecha_de(*dia);
            let _ = write!(t, "\n{a:04}-{m:02}-{d:02}");
            for (clave, s) in &self.dias[dia] {
                let _ = write!(t, "|{clave}:{s}");
            }
            t.push('\n');
        }
        t
    }

    /// Lo de `por_escribir` ya está en el archivo.
    pub fn escrito(&mut self) {
        self.nuevos.clear();
    }

    pub fn dia(&self, d: i64) -> Option<&Usos> {
        self.dias.get(&d)
    }

    /// El día más antiguo que hay.
    pub fn primero(&self) -> Option<i64> {
        self.dias.keys().next().copied()
    }
}

/// Lo usado en varios días a la vez.
pub fn juntar(dias: &[Usos]) -> Usos {
    let mut todo = Usos::new();
    for (clave, s) in dias.iter().flatten() {
        *todo.entry(clave.clone()).or_default() += s;
    }
    todo
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn usos(v: &[(&str, u32)]) -> Usos {
        v.iter().map(|(c, s)| (c.to_string(), *s)).collect()
    }

    #[test]
    fn escribir_y_leer() {
        let mut h = Historial::default();
        let (uno, dos) = (usos(&[("a.exe", 60), ("x = [1] app.exe", 3700)]), usos(&[("a.exe", 5)]));
        h.apuntar(20_810, uno.clone());
        h.apuntar(20_809, dos.clone());
        h.apuntar(20_811, Usos::new()); // un día sin nada no ocupa línea
        let texto = h.por_escribir();
        assert_eq!(texto, "\n2026-12-22|a.exe:5\n\n2026-12-23|a.exe:60|x = [1] app.exe:3700\n");
        h.escrito();
        assert_eq!(h.por_escribir(), "");
        assert_eq!(Historial::leer(&texto), h);
        assert_eq!((h.dia(20_810), h.dia(20_809), h.dia(20_811), h.primero()), (Some(&uno), Some(&dos), None, Some(20_809)));
    }

    #[test]
    fn vale_la_ultima_y_lo_danado_se_salta() {
        // La primera se cortó a medias; luego se apuntó entera.
        let t = "2026-12-22|a.exe:12\n2026-12-22|a.exe:1234|b.exe:7\r\nbasura\n2026-13-01|a.exe:1\n|a.exe:1\n\0\0\n2026-12-23|a.exe|b.exe:x|c.exe:-1|d.exe:9\n99999999999999999-1-1|a.exe:1\n";
        let h = Historial::leer(t);
        assert_eq!(h.dias, BTreeMap::from([(20_809, usos(&[("a.exe", 1234), ("b.exe", 7)])), (20_810, usos(&[("d.exe", 9)]))]));
    }

    #[test]
    fn sumar_dias() {
        let dias = [usos(&[("a.exe", 60), ("b.exe", 1)]), Usos::new(), usos(&[("a.exe", 30)])];
        assert_eq!(juntar(&dias), usos(&[("a.exe", 90), ("b.exe", 1)]));
    }
}
