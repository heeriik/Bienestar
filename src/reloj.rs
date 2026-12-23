//! Un tiempo en horas y minutos que se cambia como en un reloj digital: cifra a
//! cifra o con las flechas.

/// Lo más que se puede poner: 23:59, en minutos.
pub const MAXIMO: u32 = 23 * 60 + 59;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Parte {
    Horas,
    Minutos,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reloj {
    /// El tiempo entero en minutos. Puede ser 0 mientras se está escribiendo.
    pub minutos: u32,
    /// Lo que ya se ha tecleado en la parte que se está escribiendo; la siguiente
    /// cifra va detrás. Si no hay nada, la siguiente cifra empieza de nuevo.
    previa: Option<u32>,
}

impl Reloj {
    pub fn nuevo(minutos: u32) -> Reloj {
        Reloj { minutos: minutos.min(MAXIMO), previa: None }
    }

    pub fn horas_y_minutos(&self) -> (u32, u32) {
        (self.minutos / 60, self.minutos % 60)
    }

    /// Escribe una cifra y devuelve la parte en la que se sigue escribiendo: con las
    /// horas completas se pasa solo a los minutos.
    pub fn teclear(&mut self, parte: Parte, cifra: u32) -> Parte {
        let (h, m) = self.horas_y_minutos();
        let previa = self.previa.take();
        let n = previa.unwrap_or(0) * 10 + cifra;
        let completa = previa.is_some();
        match parte {
            Parte::Horas => {
                self.minutos = n.min(23) * 60 + m;
                // Tras un 3 ya no cabe otra cifra: no hay hora 30.
                if completa || cifra > 2 {
                    return Parte::Minutos;
                }
            }
            // De 60 a 99 minutos, lo que sobra pasa a las horas: 90 es 01:30.
            Parte::Minutos => self.minutos = (h * 60 + n).min(MAXIMO),
        }
        self.previa = (!completa).then_some(cifra);
        parte
    }

    /// Borra la última cifra de una parte.
    pub fn borrar(&mut self, parte: Parte) {
        let (h, m) = self.horas_y_minutos();
        let n = if parte == Parte::Horas { h } else { m } / 10;
        self.minutos = if parte == Parte::Horas { n * 60 + m } else { h * 60 + n };
        self.previa = (n > 0).then_some(n);
    }

    /// Una pulsación de las flechas: las horas de una en una y los minutos de 5 en 5.
    pub fn mover(&mut self, parte: Parte, mas: bool) {
        self.soltar();
        let m = self.minutos;
        self.minutos = match (parte, mas) {
            (Parte::Horas, true) if m + 60 <= MAXIMO => m + 60,
            (Parte::Horas, false) if m >= 60 => m - 60,
            (Parte::Horas, _) => m,
            (Parte::Minutos, true) => ((m / 5 + 1) * 5).min(MAXIMO),
            (Parte::Minutos, false) => m.saturating_sub(1) / 5 * 5,
        };
    }

    /// Se deja de escribir: la próxima cifra empieza de nuevo.
    pub fn soltar(&mut self) {
        self.previa = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{Parte::*, *};

    /// Teclea seguido, empezando en `parte`, y devuelve lo que marca el reloj.
    fn teclea(desde: u32, mut parte: Parte, cifras: &str) -> (u32, u32) {
        let mut r = Reloj::nuevo(desde);
        for c in cifras.chars() {
            parte = r.teclear(parte, c.to_digit(10).unwrap());
        }
        r.horas_y_minutos()
    }

    #[test]
    fn se_escribe_de_izquierda_a_derecha() {
        assert_eq!(teclea(60, Horas, "0130"), (1, 30));
        assert_eq!(teclea(60, Horas, "0010"), (0, 10));
        assert_eq!(teclea(60, Horas, "245"), (23, 5)); // no hay hora 24
        assert_eq!(teclea(60, Horas, "345"), (3, 45)); // tras el 3 salta a los minutos
        assert_eq!(teclea(60, Horas, "2"), (2, 0));
    }

    #[test]
    fn los_minutos_no_tocan_las_horas_salvo_que_se_pasen() {
        assert_eq!(teclea(130, Minutos, "3"), (2, 3));
        assert_eq!(teclea(130, Minutos, "30"), (2, 30));
        assert_eq!(teclea(130, Minutos, "3045"), (2, 45)); // sigue escribiendo encima
        assert_eq!(teclea(0, Minutos, "90"), (1, 30));
        assert_eq!(teclea(MAXIMO, Minutos, "99"), (23, 59));
    }

    #[test]
    fn borrar_quita_la_ultima_cifra() {
        let mut r = Reloj::nuevo(12 * 60 + 34);
        r.borrar(Minutos);
        assert_eq!(r.horas_y_minutos(), (12, 3));
        r.teclear(Minutos, 5);
        assert_eq!(r.horas_y_minutos(), (12, 35));
        r.borrar(Horas);
        r.borrar(Horas);
        assert_eq!(r.horas_y_minutos(), (0, 35));
        assert_eq!(r.teclear(Horas, 1), Horas);
        assert_eq!(r.horas_y_minutos(), (1, 35));
    }

    #[test]
    fn flechas() {
        let mueve = |desde, parte, mas| {
            let mut r = Reloj::nuevo(desde);
            r.mover(parte, mas);
            r.minutos
        };
        assert_eq!([mueve(30, Horas, true), mueve(90, Horas, false), mueve(30, Horas, false)], [90, 30, 30]);
        assert_eq!(mueve(23 * 60 + 10, Horas, true), 23 * 60 + 10);
        assert_eq!([mueve(1, Minutos, true), mueve(12, Minutos, true), mueve(12, Minutos, false)], [5, 15, 10]);
        assert_eq!([mueve(55, Minutos, true), mueve(60, Minutos, false)], [60, 55]);
        assert_eq!([mueve(0, Minutos, false), mueve(MAXIMO, Minutos, true)], [0, MAXIMO]);
    }

    #[test]
    fn al_cambiar_de_sitio_se_empieza_de_nuevo() {
        let mut r = Reloj::nuevo(0);
        r.teclear(Minutos, 1);
        r.soltar();
        r.teclear(Minutos, 5);
        assert_eq!(r.minutos, 5);
        assert_eq!(Reloj::nuevo(99_999).minutos, MAXIMO);
    }
}
