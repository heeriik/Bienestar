//! Los ajustes de la app.

use super::*;

impl Panel {
    pub(super) fn pintar_ajustes(&mut self, l: &Lienzo) {
        let util = l.ancho - 2 * px(M);
        let y = self.fila_encender(l, px(ARRIBA + 4) - self.desplazado);
        l.rellenar(rect(px(M), y + px(4), util, 1), SUPERFICIE);
        let r = rect(px(M), y + px(8), util, px(48));
        l.texto("Versión", 14, true, TEXTO, r, LINEA);
        let version = env!("CARGO_PKG_VERSION");
        l.texto(version.strip_suffix(".0").unwrap_or(version), 14, false, TENUE, r, LINEA | DT_RIGHT);

        self.cabecera(l, "Ajustes", px(ARRIBA));
        self.medir_lista(l, px(ARRIBA), r.bottom + px(12));
    }

    /// También sale en la pantalla de hoy mientras esté sin activar. Devuelve dónde acaba.
    pub(super) fn fila_encender(&mut self, l: &Lienzo, y: i32) -> i32 {
        let t = "Bienestar solo cuenta mientras está abierta.";
        self.fila_interruptor(l, y, "Abrir al encender el PC", t, self.con_windows, Accion::ConWindows)
    }
}
