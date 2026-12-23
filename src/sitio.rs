//! Los sitios de la pantalla donde se puede poner el contador.

/// Columna y fila, de 0 a 2: (2, 2) es abajo a la derecha. El centro no se ofrece porque
/// taparía lo que se esté haciendo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sitio(pub i32, pub i32);

impl Default for Sitio {
    fn default() -> Sitio {
        Sitio(2, 2)
    }
}

impl Sitio {
    pub fn todos() -> impl Iterator<Item = Sitio> {
        (0..9).filter(|n| *n != 4).map(|n| Sitio(n % 3, n / 3))
    }

    /// Lee "columna fila".
    pub fn leer(t: &str) -> Option<Sitio> {
        let (c, f) = t.split_once(' ')?;
        let s = Sitio(c.parse().ok()?, f.parse().ok()?);
        Sitio::todos().find(|x| *x == s)
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Sitio(0, 0) => "Arriba a la izquierda",
            Sitio(1, 0) => "Arriba en el centro",
            Sitio(2, 0) => "Arriba a la derecha",
            Sitio(0, 1) => "En medio a la izquierda",
            Sitio(2, 1) => "En medio a la derecha",
            Sitio(0, _) => "Abajo a la izquierda",
            Sitio(1, _) => "Abajo en el centro",
            _ => "Abajo a la derecha",
        }
    }

    /// Dónde empieza algo de `tam` (ancho, alto) puesto aquí. `libre` es la parte de la
    /// pantalla que se puede ocupar: izquierda, arriba, derecha y abajo.
    pub fn en(self, libre: [i32; 4], tam: (i32, i32), margen: i32) -> (i32, i32) {
        let eje = |n, desde, hasta, largo| match n {
            0 => desde + margen,
            1 => (desde + hasta - largo) / 2,
            _ => hasta - largo - margen,
        };
        (eje(self.0, libre[0], libre[2], tam.0), eje(self.1, libre[1], libre[3], tam.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sitios() {
        let en = |s: Sitio| s.en([-1000, 0, 0, 800], (200, 100), 10);
        assert_eq!([en(Sitio(0, 0)), en(Sitio(1, 0)), en(Sitio(2, 2))], [(-990, 10), (-600, 10), (-210, 690)]);
        assert_eq!(en(Sitio(0, 1)), (-990, 350));
        let mut nombres: Vec<_> = Sitio::todos().map(Sitio::nombre).collect();
        nombres.sort();
        nombres.dedup();
        assert_eq!(nombres.len(), 8);
    }

    #[test]
    fn leer() {
        assert_eq!(["2 2", "0 1", "1 1", "3 0", "2", "a b", ""].map(Sitio::leer), [Some(Sitio(2, 2)), Some(Sitio(0, 1)), None, None, None, None, None]);
    }
}
