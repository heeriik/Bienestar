//! Poner un límite: cuánto tiempo, qué pasa al llegar y con qué avisa.

use super::*;
use bienestar::{
    alarma::{es_video, nombre},
    registro::LOL,
};

/// Medidas de un reloj, a 100 % de escala.
struct Esfera {
    /// Ancho de la caja de las horas o de los minutos, con sus flechas.
    caja: i32,
    alto: i32,
    flechas: i32,
    /// Ancho de los dos puntos.
    puntos: i32,
    /// Tamaño de letra de las cifras y alto de su línea.
    cifras: i32,
    alto_cifras: i32,
    unidades: [&'static str; 2],
}

impl Esfera {
    fn ancho(&self) -> i32 {
        px(2 * self.caja + self.puntos)
    }
}

const GRANDE: Esfera = Esfera { caja: 136, alto: 80, flechas: 40, puntos: 28, cifras: 38, alto_cifras: 56, unidades: ["horas", "minutos"] };
const PEQUENO: Esfera = Esfera { caja: 98, alto: 40, flechas: 28, puntos: 18, cifras: 18, alto_cifras: 40, unidades: ["h", "min"] };

impl Panel {
    pub(super) fn pintar_limite(&mut self, l: &mut Lienzo) {
        // Nombre, icono y app (si ya se conoce) de cada elegida.
        let fichas: Vec<(Ficha, App)> = con_registro(|r| {
            let una = |c: &String| {
                let a = r.apps.get(c).cloned().unwrap_or_default();
                let f = self.catalogo.iter().find(|(k, _)| k == c).map(|(_, f)| f.clone());
                (f.unwrap_or(Ficha { nombre: a.nombre.clone(), icono: a.icono.clone() }), a)
            };
            self.elegidas.iter().map(una).collect()
        })
        .unwrap_or_default();

        let c = Columnas::nuevas(l, px(PRIMERA), self.desplazado);
        let y = c.primera(l);
        let y = self.pintar_cuanto(l, y, &fichas);
        let y = c.segunda(l, y);
        let y = self.pintar_al_llegar(l, y, &fichas);
        c.acabar(l);
        self.cabecera(l, "Límite de tiempo", px(ARRIBA));
        self.medir_lista(l, px(ARRIBA), y + px(8));

        let y = self.pie(l);
        if fichas.iter().any(|(_, a)| a.limite.is_some()) {
            self.boton(l, "Quitar límite", rect(px(M), y, px(130), px(38)), false, Some(Accion::Quitar));
        }
        self.boton(l, "Guardar", rect(l.ancho - px(M + 130), y, px(130), px(38)), true, self.elegido().map(|_| Accion::Guardar));
    }

    /// De qué apps se trata y cuánto tiempo se les da. Devuelve dónde acaba.
    fn pintar_cuanto(&mut self, l: &Lienzo, mut y: i32, fichas: &[(Ficha, App)]) -> i32 {
        let util = l.ancho - 2 * px(M);
        if let [(f, a)] = fichas {
            l.icono(apps::icono(&f.icono), &f.nombre, px(M), y + px(4));
            let x = px(M + 44);
            l.texto(&f.nombre, 15, true, TEXTO, rect(x, y, l.ancho - px(M) - x, px(20)), LINEA);
            l.texto(&format!("Hoy llevas {}", duracion(a.hoy)), 13, false, TENUE, rect(x, y + px(21), util - px(44), px(18)), LINEA);
        } else {
            let caben = ((util + px(8)) / px(40)).min(8) as usize;
            for (i, (f, _)) in (0..).zip(fichas.iter().take(caben)) {
                l.icono(apps::icono(&f.icono), &f.nombre, px(M + 40 * i), y - px(2));
            }
            let t = format!("{} apps, cada una con su propio límite", fichas.len());
            l.texto(&t, 13, false, TENUE, rect(px(M), y + px(34), util, px(18)), LINEA);
        }
        y += px(60);

        let minutos = self.relojes[Cual::Limite as usize].minutos;
        self.pintar_reloj(l, Cual::Limite, (l.ancho - GRANDE.ancho()) / 2, y, &GRANDE);
        y += px(GRANDE.alto + 8);
        let ayuda = if self.elegido().is_some() { "Pulsa un número para escribirlo" } else { "Pon al menos 1 minuto" };
        let color = if self.elegido().is_some() { TENUE } else { AMBAR };
        l.texto(ayuda, 13, false, color, rect(px(M), y, util, px(18)), LINEA | DT_CENTER);
        y += px(28);
        let ancho = (util - 3 * px(8)) / 4;
        for (i, m) in [10, 30, 60, 120].into_iter().enumerate() {
            let r = rect(px(M) + i as i32 * (ancho + px(8)), y, ancho, px(34));
            let encima = self.zona(l, r, 8, Accion::Minutos(m));
            l.redondo(r, 8, if encima { ENCIMA } else { SUPERFICIE });
            if m == minutos {
                l.contorno(r, 8, 2, ACENTO);
            }
            l.texto(&en_minutos(m), 14, false, TEXTO, r, LINEA | DT_CENTER);
        }
        y + px(50)
    }

    /// Qué pasa al llegar al límite, y lo que hay que saber antes de guardar. Devuelve dónde
    /// acaba.
    fn pintar_al_llegar(&mut self, l: &Lienzo, mut y: i32, fichas: &[(Ficha, App)]) -> i32 {
        let util = l.ancho - 2 * px(M);
        let [minutos, pausa, alarma] = self.relojes.map(|r| r.minutos);
        l.texto("Al llegar al límite", 13, false, TENUE, rect(px(M), y, util, px(20)), LINEA);
        y += px(24);
        let modos = [
            (Modo::Descanso, format!("Pausar {}", en_minutos(pausa)), "Descansas y el límite vuelve a empezar.".into(), Some((Cual::Pausa, "Duración"))),
            (Modo::Dia, "Pausar hasta el día siguiente".into(), "No deja usarla hasta las 00:00.".into(), None),
            (Modo::Alarma, "Solo alarma".into(), format!("Suena al llegar y cada {} mientras sigas.", en_minutos(alarma)), Some((Cual::Alarma, "Repetir cada"))),
        ];
        for (modo, t, detalle, tiempo) in modos {
            let r = rect(px(M - 12), y, util + px(24), px(52));
            if self.zona(l, r, 8, Accion::Modo(modo)) {
                l.redondo(r, 8, SUPERFICIE);
            }
            self.casilla(l, rect(px(M), y + px(7), px(20), px(20)), self.modo == modo, true);
            l.texto(&t, 14, true, TEXTO, rect(px(M + 34), y + px(6), util - px(34), px(20)), LINEA);
            l.texto(&detalle, 13, false, TENUE, rect(px(M + 34), y + px(27), util - px(34), px(18)), LINEA);
            y += px(53);
            // La elegida enseña su tiempo y su alarma para poder cambiarlos.
            if self.modo == modo {
                let x = l.ancho - px(M) - PEQUENO.ancho();
                let titulo = |t, y| l.texto(t, 13, false, TENUE, rect(px(M + 34), y, x - px(M + 42), px(PEQUENO.alto)), LINEA);
                if let Some((cual, nombre)) = tiempo {
                    titulo(nombre, y);
                    self.pintar_reloj(l, cual, x, y, &PEQUENO);
                    y += px(PEQUENO.alto + 8);
                }
                titulo("Sonido o vídeo", y);
                self.pintar_suena(l, rect(x, y, PEQUENO.ancho(), px(PEQUENO.alto)));
                y += px(PEQUENO.alto + 10);
            }
        }

        let pasadas = fichas.iter().filter(|(_, a)| a.hoy >= f64::from(minutos) * 60.0).count();
        let mut notas = Vec::new();
        if pasadas > 0 && self.modo == Modo::Dia {
            notas.push((AMBAR, if fichas.len() == 1 { "Hoy ya llevas más que eso: se pausará enseguida." } else { "Alguna ya pasa de ese tiempo hoy: se pausará enseguida." }));
        }
        if fichas.iter().any(|(_, a)| !a.se_puede_aflojar()) {
            notas.push((TENUE, "El límite de hoy ya está en marcha: endurecerlo vale desde ahora; aflojarlo o quitarlo, desde las 00:00."));
        }
        if self.elegidas.contains(LOL) && self.modo != Modo::Alarma {
            notas.push((TENUE, "En LoL, una partida empezada nunca se corta: al acabar se cierra el cliente."));
        }
        y += px(8);
        for (color, t) in notas {
            y = nota(l, y, t, color);
        }
        y
    }

    /// La alarma elegida; al pulsarla se cambia.
    fn pintar_suena(&mut self, l: &Lienzo, r: RECT) {
        let encima = self.zona(l, r, 10, Accion::Ir(Pantalla::Alarma));
        l.redondo(r, 10, if encima { ENCIMA } else { SUPERFICIE });
        let falta = self.suena_falta();
        let t = if falta { "No encuentro el archivo" } else { nombre(&self.suena) };
        let dentro = rect(r.left + px(12), r.top, r.right - r.left - px(40), r.bottom - r.top);
        l.texto(t, 14, false, if falta { AMBAR } else { TEXTO }, dentro, LINEA);
        let f = rect(r.right - px(26), (r.top + r.bottom - px(16)) / 2, px(16), px(16));
        l.trazos(f, &DERECHA, if encima { TEXTO } else { TENUE });
    }

    pub(super) fn pintar_alarma(&mut self, l: &mut Lienzo) {
        let c = Columnas::nuevas(l, px(PRIMERA), self.desplazado);
        let mut y = c.primera(l);
        l.texto("Tu sonido o vídeo", 13, false, TENUE, rect(px(M), y, l.ancho - 2 * px(M), px(20)), LINEA);
        y += px(26);
        if !self.propia.is_empty() {
            let propia = self.propia.clone();
            let (detalle, color) = match (self.falta, es_video(&propia)) {
                (true, _) => ("No encuentro el archivo: sonaría la clásica", AMBAR),
                (_, true) => ("Vídeo: se ve en el aviso", TENUE),
                _ => ("Sonido", TENUE),
            };
            y = self.fila_alarma(l, y, nombre(&propia), Some((detalle, color)), &propia);
            y += px(6);
        }
        let t = if self.propia.is_empty() { "Elegir archivo" } else { "Cambiar archivo" };
        self.boton(l, t, rect(px(M), y, px(150), px(38)), false, Some(Accion::Archivo));
        let t = "Si es corto se repite, y al minuto se para. Pulsa «Entendido» en el aviso para pararlo antes.";
        y = nota(l, y + px(50), t, TENUE);

        y = c.segunda(l, y + px(10));
        l.texto("Incluidas", 13, false, TENUE, rect(px(M), y, l.ancho - 2 * px(M), px(20)), LINEA);
        y += px(24);
        y = self.fila_alarma(l, y, nombre(""), None, "");
        for (ruta, nombre) in sonido::de_windows() {
            y = self.fila_alarma(l, y, nombre, None, ruta);
        }
        c.acabar(l);
        self.cabecera(l, "Elige la alarma", px(ARRIBA));
        self.medir_lista(l, px(ARRIBA), y + px(8));

        let y = self.pie(l);
        self.boton(l, "Probar aviso", rect(px(M), y, px(130), px(38)), false, Some(Accion::Probar));
        self.boton(l, "Listo", rect(l.ancho - px(M + 130), y, px(130), px(38)), true, Some(Accion::Listo));
    }

    /// Una alarma de la lista. Devuelve dónde empieza la siguiente.
    fn fila_alarma(&mut self, l: &Lienzo, y: i32, nombre: &str, detalle: Option<(&str, u32)>, ruta: &str) -> i32 {
        let util = l.ancho - 2 * px(M);
        let alto = px(if detalle.is_some() { 52 } else { 42 });
        let r = rect(px(M - 12), y, util + px(24), alto);
        let encima = self.zona(l, r, 8, Accion::Suena(ruta.into()));
        if encima {
            l.redondo(r, 8, SUPERFICIE);
        }
        self.casilla(l, rect(px(M), y + (alto - px(20)) / 2, px(20), px(20)), self.suena == ruta, true);
        let (x, ancho) = (px(M + 34), util - px(34 + 32));
        match detalle {
            Some((t, color)) => {
                l.texto(nombre, 14, true, TEXTO, rect(x, y + px(6), ancho, px(20)), LINEA);
                l.texto(t, 13, false, color, rect(x, y + px(27), ancho, px(18)), LINEA);
            }
            None => l.texto(nombre, 14, false, TEXTO, rect(x, y, ancho, alto), LINEA),
        }
        // Un triángulo: al pulsarla, suena.
        let f = rect(l.ancho - px(M + 20), y + (alto - px(20)) / 2, px(20), px(20));
        let puntas = [(7.0, 5.0), (15.0, 10.0), (7.0, 15.0)];
        let lados = [(puntas[0], puntas[1]), (puntas[1], puntas[2]), (puntas[2], puntas[0])];
        l.trazos(f, &lados, if encima { TEXTO } else { TENUE });
        y + alto
    }

    /// Un reloj digital: horas : minutos. Cada parte se pulsa para escribirla y lleva
    /// sus flechas a la derecha.
    fn pintar_reloj(&mut self, l: &Lienzo, cual: Cual, x: i32, y: i32, e: &Esfera) {
        let centrado = DT_SINGLELINE | DT_VCENTER | DT_CENTER;
        let (h, m) = self.relojes[cual as usize].horas_y_minutos();
        let [de_horas, de_minutos] = e.unidades;
        let entre = px(e.caja + e.puntos);
        l.texto(":", e.cifras, true, TENUE, rect(x + px(e.caja), y, px(e.puntos), px(e.alto_cifras)), centrado);
        for (x, parte, n, unidad) in [(x, Parte::Horas, h, de_horas), (x + entre, Parte::Minutos, m, de_minutos)] {
            let r = rect(x, y, px(e.caja), px(e.alto));
            let encima = self.zona(l, r, 10, Accion::Escribir(cual, parte));
            l.redondo(r, 10, if encima { ENCIMA } else { SUPERFICIE });
            if self.campo == Some((cual, parte)) {
                l.contorno(r, 10, 2, ACENTO);
            }
            let hueco = px(e.caja - e.flechas);
            let t = format!("{n:02}");
            if e.alto_cifras < e.alto {
                // La unidad, debajo de las cifras.
                l.texto(&t, e.cifras, true, TEXTO, rect(x, y, hueco, px(e.alto_cifras)), centrado);
                let resto = e.alto - e.alto_cifras;
                l.texto(unidad, 13, false, TENUE, rect(x, y + px(e.alto_cifras - 6), hueco, px(resto)), centrado);
            } else {
                let (izquierda, ancho) = (x + px(12), l.medir(&t, e.cifras, true));
                l.texto(&t, e.cifras, true, TEXTO, rect(izquierda, y, hueco, px(e.alto)), DT_SINGLELINE | DT_VCENTER);
                l.texto(unidad, 13, false, TENUE, rect(izquierda + ancho + px(4), y + px(1), hueco, px(e.alto)), DT_SINGLELINE | DT_VCENTER);
            }
            let alto = px(e.alto - 6) / 2;
            for (mas, y) in [(true, y + px(3)), (false, y + px(3) + alto)] {
                let f = rect(r.right - px(e.flechas), y, px(e.flechas - 3), alto);
                let encima = self.zona(l, f, 7, Accion::Mover(cual, parte, mas));
                if encima {
                    l.redondo(f, 7, BORDE);
                }
                let (punta, base) = if mas { (7.5, 12.5) } else { (12.5, 7.5) };
                let lado = px(16);
                let hueco = rect((f.left + f.right - lado) / 2, (f.top + f.bottom - lado) / 2, lado, lado);
                l.trazos(hueco, &[((5.0, base), (10.0, punta)), ((10.0, punta), (15.0, base))], if encima { TEXTO } else { TENUE });
            }
        }
    }
}
