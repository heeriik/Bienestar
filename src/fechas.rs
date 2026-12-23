//! Fechas. Un día es un número: los que han pasado desde el 1 de enero de 1970.

const SEMANA: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
const MESES: [&str; 12] = [
    "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre",
    "diciembre",
];

/// Número de una fecha. El día empieza a las 00:00.
pub fn dia_de(anio: i64, mes: i64, dia: i64) -> i64 {
    let a = if mes <= 2 { anio - 1 } else { anio };
    let era = a.div_euclid(400);
    let ade = a.rem_euclid(400);
    let dda = (153 * ((mes + 9) % 12) + 2) / 5 + dia - 1;
    let dde = ade * 365 + ade / 4 - ade / 100 + dda;
    era * 146_097 + dde - 719_468
}

/// Al revés que `dia_de`: año, mes y día.
pub fn fecha_de(d: i64) -> (i64, i64, i64) {
    let d = d + 719_468;
    let era = d.div_euclid(146_097);
    let dde = d.rem_euclid(146_097);
    let ade = (dde - dde / 1_460 + dde / 36_524 - dde / 146_096) / 365;
    let dda = dde - (ade * 365 + ade / 4 - ade / 100);
    let m = (5 * dda + 2) / 153;
    let mes = if m < 10 { m + 3 } else { m - 9 };
    (era * 400 + ade + i64::from(mes <= 2), mes, dda - (153 * m + 2) / 5 + 1)
}

/// El lunes de la semana de un día.
pub fn lunes_de(d: i64) -> i64 {
    d - (d + 3).rem_euclid(7) // el día 0 fue jueves
}

fn de_la_semana(d: i64) -> &'static str {
    SEMANA[(d - lunes_de(d)) as usize]
}

fn mes(m: i64) -> &'static str {
    MESES[(m - 1) as usize]
}

fn corto(t: &str) -> String {
    t.chars().take(3).collect()
}

/// "lun", "mar", "mié"…
pub fn dia_corto(d: i64) -> String {
    corto(de_la_semana(d))
}

/// "miércoles 23 de diciembre". El año solo sale si no es el de `hoy`.
pub fn dia_largo(d: i64, hoy: i64) -> String {
    let (a, m, n) = fecha_de(d);
    let anio = if a == fecha_de(hoy).0 { String::new() } else { format!(" de {a}") };
    format!("{} {n} de {}{anio}", de_la_semana(d), mes(m))
}

/// Lo mismo como título: "Hoy, miércoles 23 de diciembre".
pub fn dia_titulo(d: i64, hoy: i64) -> String {
    let t = dia_largo(d, hoy);
    match hoy - d {
        0 => format!("Hoy, {t}"),
        1 => format!("Ayer, {t}"),
        _ => t[..1].to_uppercase() + &t[1..], // ningún día empieza por letra con tilde
    }
}

/// "Esta semana, 21 – 27 dic".
pub fn semana_titulo(lunes: i64, hoy: i64) -> String {
    let ((a1, m1, n1), (a2, m2, n2)) = (fecha_de(lunes), fecha_de(lunes + 6));
    let cual = match lunes_de(hoy) - lunes {
        0 => "Esta semana, ",
        7 => "Semana pasada, ",
        _ => "",
    };
    let desde = if m1 == m2 { n1.to_string() } else { format!("{n1} {}", corto(mes(m1))) };
    let anio = if [a1, a2].contains(&fecha_de(hoy).0) { String::new() } else { format!(" de {a2}") };
    format!("{cual}{desde} – {n2} {}{anio}", corto(mes(m2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        assert_eq!((dia_de(1970, 1, 1), dia_de(2026, 12, 23)), (0, 20_810));
        assert_eq!(dia_de(2027, 1, 1), dia_de(2026, 12, 31) + 1);
        assert_eq!(dia_de(2028, 3, 1), dia_de(2028, 2, 28) + 2);
        for d in dia_de(1899, 12, 1)..dia_de(2101, 2, 1) {
            let (a, m, n) = fecha_de(d);
            assert!(dia_de(a, m, n) == d && (1..=12).contains(&m) && (1..=31).contains(&n), "{d}: {a}-{m}-{n}");
        }
    }

    #[test]
    fn dias_de_la_semana() {
        let hoy = dia_de(2026, 12, 23); // miércoles
        assert_eq!(fecha_de(lunes_de(hoy)), (2026, 12, 21));
        assert_eq!([lunes_de(hoy - 2), lunes_de(hoy + 4)], [lunes_de(hoy); 2]);
        assert_eq!(lunes_de(hoy + 5), lunes_de(hoy) + 7);
        let semana: Vec<_> = (0..7).map(|i| dia_corto(lunes_de(hoy) + i)).collect();
        assert_eq!(semana, ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"]);
    }

    #[test]
    fn titulos_de_dias() {
        let hoy = dia_de(2026, 12, 23);
        let t = |d| dia_titulo(d, hoy);
        assert_eq!(t(hoy), "Hoy, miércoles 23 de diciembre");
        assert_eq!(t(hoy - 1), "Ayer, martes 22 de diciembre");
        assert_eq!(t(hoy - 4), "Sábado 19 de diciembre");
        assert_eq!(t(dia_de(2025, 9, 1)), "Lunes 1 de septiembre de 2025");
    }

    #[test]
    fn titulos_de_semanas() {
        let t = |d, hoy| semana_titulo(lunes_de(d), hoy);
        let hoy = dia_de(2026, 12, 23);
        assert_eq!(t(hoy, hoy), "Esta semana, 21 – 27 dic");
        assert_eq!(t(hoy - 7, hoy), "Semana pasada, 14 – 20 dic");
        assert_eq!(t(dia_de(2026, 12, 1), hoy), "30 nov – 6 dic");
        assert_eq!(t(dia_de(2025, 12, 17), hoy), "15 – 21 dic de 2025");
        // Las semanas que cruzan de año no lo repiten.
        let enero = dia_de(2027, 1, 2);
        assert_eq!(t(enero, enero), "Esta semana, 28 dic – 3 ene");
    }
}
