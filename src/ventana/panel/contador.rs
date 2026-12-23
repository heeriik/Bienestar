//! Dónde va el contador flotante, o quitarlo.

use super::*;
use bienestar::sitio::Sitio;

/// Lo más que ocupa el dibujo de la pantalla.
const ANCHO: i32 = 288;
const ALTO: i32 = 180;

impl Lugar {
    /// En pocas palabras, para el menú de la ventana.
    pub(super) fn resumen(&self) -> &'static str {
        match self.sitio {
            _ if !self.visible => "Oculto: Bienestar sigue en segundo plano",
            Some(s) => s.nombre(),
            None => "Donde lo has dejado tú",
        }
    }
}

impl Panel {
    pub(super) fn pintar_contador(&mut self, l: &Lienzo) {
        let Some(g) = lugar() else { return };
        let util = l.ancho - 2 * px(M);
        let arriba = px(64);
        let mut y = arriba + px(4) - self.desplazado;

        let r = rect(px(M - 12), y, util + px(24), px(44));
        if self.zona(l, r, 8, Accion::VerContador) {
            l.redondo(r, 8, SUPERFICIE);
        }
        self.casilla(l, rect(px(M), y + px(12), px(20), px(20)), g.visible, false);
        l.texto("Mostrar el contador", 14, true, TEXTO, rect(px(M + 34), y, util - px(34), px(44)), LINEA);
        y += px(50);
        let t = "Si lo quitas, Bienestar sigue contando, avisando y guardando el historial en segundo plano. Para abrirla, pulsa su \
                 icono junto al reloj de Windows; si no lo ves, está en la flecha ^.";
        y = nota(l, y, t, TENUE) + px(14);

        l.texto("Dónde va", 13, false, TENUE, rect(px(M), y, util, px(20)), LINEA);
        y = self.pintar_pantalla(l, y + px(30), &g) + px(14);
        l.texto(g.resumen(), 14, true, TEXTO, rect(px(M), y, util, px(20)), LINEA | DT_CENTER);
        let t = if g.visible { "Pulsa un sitio, o arrastra el contador a donde quieras." } else { "Pulsa un sitio para volver a mostrarlo ahí." };
        l.texto(t, 13, false, TENUE, rect(px(M), y + px(24), util, px(20)), LINEA | DT_CENTER);

        self.cabecera(l, "Contador flotante", arriba, Pantalla::Hoy);
        self.medir_lista(l, arriba, y + px(60));
    }

    /// La pantalla en pequeño, con el contador donde está y los sitios donde puede ir.
    fn pintar_pantalla(&mut self, l: &Lienzo, y: i32, g: &Lugar) -> i32 {
        let p = g.pantalla;
        let (ancho, alto) = ((p.right - p.left) as f32, (p.bottom - p.top) as f32);
        let escala = (px(ANCHO) as f32 / ancho).min(px(ALTO) as f32 / alto);
        let mapa = rect((l.ancho - (ancho * escala) as i32) / 2, y, (ancho * escala) as i32, (alto * escala) as i32);
        // De la pantalla de verdad al dibujo, sin salirse de él.
        let en_mapa = |r: RECT| {
            let x = |x: i32| mapa.left + (((x - p.left) as f32 * escala).round() as i32).clamp(0, mapa.right - mapa.left);
            let y = |y: i32| mapa.top + (((y - p.top) as f32 * escala).round() as i32).clamp(0, mapa.bottom - mapa.top);
            RECT { left: x(r.left), top: y(r.top), right: x(r.right), bottom: y(r.bottom) }
        };
        // Lo que queda fuera de la parte libre es la barra de tareas.
        l.redondo(mapa, 10, BORDE);
        l.redondo(en_mapa(g.libre), 10, SUPERFICIE);

        let aqui = en_mapa(g.contador);
        for s in Sitio::todos() {
            let (a, h) = ((mapa.right - mapa.left) / 3, (mapa.bottom - mapa.top) / 3);
            let celda = rect(mapa.left + s.0 * a, mapa.top + s.1 * h, a, h);
            let encima = self.zona(l, celda, 8, Accion::Colocar(s));
            let r = en_mapa(g.en(s));
            // Si el contador ya está ahí, o casi, su hueco no hace falta.
            let tapado = g.visible && se_pisan(&r, &aqui);
            if encima {
                l.redondo(r, 4, ENCIMA);
            }
            if encima || !tapado {
                l.contorno(r, 4, 1, if encima { TEXTO } else { DEMAS });
            }
        }
        if g.visible {
            l.redondo(aqui, 4, ACENTO);
        }
        mapa.bottom
    }
}
