//! Dibujo plano y sin parpadeos: se pinta en memoria y se copia de una vez.
//! El texto va con GDI (se ve igual que en el resto de Windows) y las formas
//! redondeadas se calculan aquí, píxel a píxel, para que los bordes salgan suaves.
//!
//! Eso cuesta, así que las ventanas solo se vuelven a pintar si van a salir distintas. Para
//! saberlo se hace un ensayo: se recorre lo mismo sin pintar nada y se comparan las huellas.

use super::{px, w};
use bienestar::{grafica::GRIS, registro::Tono};
use std::{
    cell::RefCell,
    f32::consts::TAU,
    hash::{DefaultHasher, Hash, Hasher},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{DrawIconEx, GetClientRect, DI_NORMAL, HICON},
};

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

/// Uno de los colores de `grafica`.
pub const fn de_grafica([r, g, b]: [u8; 3]) -> u32 {
    rgb(r as u32, g as u32, b as u32)
}

pub const FONDO: u32 = rgb(24, 25, 28);
pub const SUPERFICIE: u32 = rgb(36, 38, 42);
pub const ENCIMA: u32 = rgb(47, 50, 55);
pub const BORDE: u32 = rgb(54, 57, 63);
pub const TEXTO: u32 = rgb(241, 242, 244);
pub const TENUE: u32 = rgb(163, 167, 175);
pub const ACENTO: u32 = rgb(76, 195, 138);
/// El acento cuando no es lo que importa: las barras de los días sin elegir.
pub const APAGADO: u32 = rgb(53, 119, 89);
pub const AMBAR: u32 = rgb(240, 180, 70);
pub const ROJO: u32 = rgb(242, 112, 105);
/// Lo que está pero no destaca.
pub const DEMAS: u32 = de_grafica(GRIS);

/// Color de la barra según lo cerca que esté el límite.
pub fn color_barra(t: Tono) -> u32 {
    match t {
        Tono::Normal => ACENTO,
        Tono::Cerca => AMBAR,
        Tono::Fin => ROJO,
    }
}

/// Lo mismo para el texto, que en calma no lleva color.
pub fn color_texto(t: Tono) -> u32 {
    if t == Tono::Normal { TENUE } else { color_barra(t) }
}

pub fn rect(x: i32, y: i32, ancho: i32, alto: i32) -> RECT {
    RECT { left: x, top: y, right: x + ancho, bottom: y + alto }
}

/// Si dos rectángulos se pisan.
pub fn se_pisan(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Un trazo recto entre dos puntos.
pub type Linea = ((f32, f32), (f32, f32));

/// Puntas de flecha, para `trazos`.
pub const DERECHA: [Linea; 2] = [((7.5, 5.0), (12.5, 10.0)), ((12.5, 10.0), (7.5, 15.0))];
pub const IZQUIERDA: [Linea; 2] = [((12.5, 5.0), (7.5, 10.0)), ((7.5, 10.0), (12.5, 15.0))];

/// Escribe `t` y devuelve lo que ocupa. Con DT_CALCRECT en `formato` solo mide.
pub fn texto(dc: HDC, t: &str, tam: i32, negrita: bool, color: u32, mut r: RECT, formato: u32) -> RECT {
    let (t, fuente) = (w(t), w("Segoe UI"));
    let peso = if negrita { FW_SEMIBOLD } else { FW_NORMAL };
    // SAFETY: las cadenas y `r` viven durante las llamadas; la fuente se crea,
    // se quita del contexto y se borra aquí.
    unsafe {
        let f = CreateFontW(
            -px(tam), 0, 0, 0, peso as i32, 0, 0, 0,
            DEFAULT_CHARSET as _, 0, 0, CLEARTYPE_QUALITY as _, 0, fuente.as_ptr(),
        );
        let previa = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, color);
        DrawTextW(dc, t.as_ptr(), -1, &mut r, formato | DT_NOPREFIX);
        SelectObject(dc, previa);
        DeleteObject(f);
    }
    r
}

fn lados(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

/// Una medida que cambia poco a poco, para la huella: menos de medio píxel no se nota.
fn medios(v: f32) -> i32 {
    (v * 2.0).round() as i32
}

/// Distancia de un punto al borde de un rectángulo de esquinas redondas.
fn borde_de(r: RECT, radio: i32) -> impl Fn(f32, f32) -> f32 {
    let (a, h) = ((r.right - r.left) as f32 / 2.0, (r.bottom - r.top) as f32 / 2.0);
    let (cx, cy) = (r.left as f32 + a, r.top as f32 + h);
    let radio = (px(radio) as f32).min(a).min(h);
    move |x, y| {
        let (dx, dy) = ((x - cx).abs() - a + radio, (y - cy).abs() - h + radio);
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radio
    }
}

/// Distancia de un punto a un trazo.
fn a_trazo((x, y): (f32, f32), &((x1, y1), (x2, y2)): &Linea) -> f32 {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let t = (((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - x1 - t * dx).hypot(y - y1 - t * dy)
}

pub struct Lienzo {
    hwnd: HWND,
    ps: PAINTSTRUCT,
    /// Nulo si es un ensayo.
    pantalla: HDC,
    mapa: HBITMAP,
    previo: HGDIOBJ,
    /// Los píxeles de `mapa`, `entero * alto`, en formato 0x00RRGGBB.
    pixeles: *mut u32,
    pub dc: HDC,
    /// Lo que mide la ventana por dentro.
    pub entero: i32,
    pub alto: i32,
    /// La franja donde se pinta: dónde empieza y cuánto mide de ancho. Todo se coloca
    /// contando desde su borde izquierdo.
    pub x: i32,
    pub ancho: i32,
    huella: RefCell<DefaultHasher>,
}

impl Lienzo {
    /// Solo dentro de WM_PAINT.
    pub fn nuevo(hwnd: HWND) -> Lienzo {
        // SAFETY: `hwnd` es la ventana que está recibiendo WM_PAINT.
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let pantalla = BeginPaint(hwnd, &mut ps);
            Lienzo::en(hwnd, ps, pantalla)
        }
    }

    /// Para ver qué huella saldría al pintar, sin dibujar nada.
    pub fn ensayo(hwnd: HWND) -> Lienzo {
        // SAFETY: sin pantalla no se usa la estructura.
        unsafe { Lienzo::en(hwnd, std::mem::zeroed(), std::ptr::null_mut()) }
    }

    /// Todo lo que crea lo libera Drop.
    unsafe fn en(hwnd: HWND, ps: PAINTSTRUCT, pantalla: HDC) -> Lienzo {
        // SAFETY: ventana propia, y salidas y estructuras válidas.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            let nada = std::ptr::null_mut();
            let mut l = Lienzo {
                hwnd,
                ps,
                pantalla,
                mapa: nada,
                previo: nada,
                pixeles: std::ptr::null_mut(),
                dc: CreateCompatibleDC(pantalla),
                entero: r.right,
                alto: r.bottom,
                x: 0,
                ancho: r.right,
                huella: RefCell::default(),
            };
            if !pantalla.is_null() {
                let mut formato: BITMAPINFO = std::mem::zeroed();
                formato.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: r.right.max(1),
                    biHeight: -r.bottom.max(1), // negativo: la primera fila es la de arriba
                    biPlanes: 1,
                    biBitCount: 32,
                    ..formato.bmiHeader
                };
                let mut pixeles = std::ptr::null_mut();
                l.mapa = CreateDIBSection(l.dc, &formato, DIB_RGB_COLORS, &mut pixeles, std::ptr::null_mut(), 0);
                l.previo = SelectObject(l.dc, l.mapa);
                l.pixeles = pixeles.cast();
            }
            l.rellenar(r, FONDO);
            l
        }
    }

    /// Un número que resume lo pintado hasta ahora: si es el mismo, se ve lo mismo.
    pub fn huella(&self) -> u64 {
        self.huella.borrow().finish()
    }

    /// Suma a la huella algo que se va a pintar. Devuelve si hay que pintarlo de verdad.
    fn apuntar(&self, que: impl Hash) -> bool {
        que.hash(&mut *self.huella.borrow_mut());
        !self.pantalla.is_null()
    }

    /// Desde ahora se pinta en la franja que empieza en `x`.
    pub fn franja(&mut self, (x, ancho): (i32, i32)) {
        self.apuntar(("franja", x));
        // SAFETY: el contexto es de este lienzo; no se pide el origen de antes.
        unsafe { SetViewportOrgEx(self.dc, x, 0, std::ptr::null_mut()) };
        (self.x, self.ancho) = (x, ancho);
    }

    pub fn rellenar(&self, r: RECT, color: u32) {
        if !self.apuntar(("relleno", lados(r), color)) {
            return;
        }
        // SAFETY: la brocha se borra justo después de usarla.
        unsafe {
            let b = CreateSolidBrush(color);
            FillRect(self.dc, &r, b);
            DeleteObject(b);
        }
    }

    /// Pinta donde `distancia` (al borde de la forma, negativa por dentro) lo diga.
    /// En el borde mezcla el color con lo que haya debajo según cuánto cubre. `cual` es lo que
    /// distingue esta forma de otra que ocupe lo mismo.
    fn forma(&self, cual: impl Hash, r: RECT, color: u32, distancia: impl Fn(f32, f32) -> f32) {
        if !self.apuntar((cual, lados(r), color)) || self.pixeles.is_null() {
            return;
        }
        // SAFETY: vacía lo que GDI tenga pendiente antes de tocar los píxeles.
        unsafe { GdiFlush() };
        let canal = |c: u32, bits: u32| ((c >> bits) & 0xff) as f32;
        for y in r.top.max(0)..r.bottom.min(self.alto) {
            for x in r.left.max(-self.x)..r.right.min(self.entero - self.x) {
                let cubre = (0.5 - distancia(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cubre <= 0.0 {
                    continue;
                }
                // SAFETY: `x` e `y` están dentro del mapa, que vive tanto como el lienzo.
                let p = unsafe { &mut *self.pixeles.add((y * self.entero + self.x + x) as usize) };
                let mezcla = |del_color, del_pixel| {
                    let (nuevo, viejo) = (canal(color, del_color), canal(*p, del_pixel));
                    ((viejo + (nuevo - viejo) * cubre).round() as u32) << del_pixel
                };
                *p = mezcla(0, 16) | mezcla(8, 8) | mezcla(16, 0);
            }
        }
    }

    pub fn redondo(&self, r: RECT, radio: i32, color: u32) {
        self.forma(("redondo", radio), r, color, borde_de(r, radio));
    }

    pub fn contorno(&self, r: RECT, radio: i32, grosor: i32, color: u32) {
        let (d, medio) = (borde_de(r, radio), px(grosor) as f32 / 2.0);
        self.forma(("contorno", radio, grosor), r, color, |x, y| (d(x, y) + medio).abs() - medio);
    }

    /// Trazos en una cuadrícula de 20 x 20 colocada en `r`.
    pub fn trazos(&self, r: RECT, lineas: &[Linea], color: u32) {
        self.trazos_de(r, lineas, 2.0, color);
    }

    /// Lo mismo, eligiendo el grosor; también va en cuadros.
    pub fn trazos_de(&self, r: RECT, lineas: &[Linea], grosor: f32, color: u32) {
        let e = (r.right - r.left) as f32 / 20.0;
        let (ox, oy) = (r.left as f32, r.top as f32);
        let puntos: Vec<[u32; 4]> = lineas.iter().map(|((a, b), (c, d))| [a, b, c, d].map(|v| v.to_bits())).collect();
        self.forma(("trazos", puntos, grosor.to_bits()), r, color, |x, y| {
            let p = ((x - ox) / e, (y - oy) / e);
            (lineas.iter().map(|t| a_trazo(p, t)).fold(f32::MAX, f32::min) - grosor / 2.0) * e
        });
    }

    /// Un trazo suelto, en píxeles de la ventana.
    pub fn linea(&self, t: Linea, grosor: f32, color: u32) {
        let ((x1, y1), (x2, y2)) = t;
        let caja = RECT {
            left: (x1.min(x2) - grosor) as i32,
            top: (y1.min(y2) - grosor) as i32,
            right: (x1.max(x2) + grosor) as i32 + 1,
            bottom: (y1.max(y2) + grosor) as i32 + 1,
        };
        let cual = ("linea", [x1, y1, x2, y2, grosor].map(medios));
        self.forma(cual, caja, color, |x, y| a_trazo((x, y), &t) - grosor / 2.0);
    }

    /// Un trozo de anillo o, sin `tramo`, el anillo entero. `radio` llega a la mitad del
    /// grosor. El tramo va en vueltas (0 es arriba y 0,25 la derecha) y deja un hueco fino
    /// en cada punta.
    pub fn anillo(&self, (cx, cy): (f32, f32), radio: f32, grosor: f32, tramo: Option<(f32, f32)>, color: u32) {
        let fuera = radio + grosor / 2.0 + 1.0;
        let caja = RECT {
            left: (cx - fuera) as i32,
            top: (cy - fuera).floor() as i32,
            right: (cx + fuera) as i32 + 1,
            bottom: (cy + fuera).ceil() as i32,
        };
        let hacia = |v: f32| ((TAU * v).sin(), -(TAU * v).cos());
        let cortes = tramo.map(|(desde, hasta)| (hacia(desde), hacia(hasta), hasta - desde > 0.5));
        let hueco = px(1) as f32;
        let cual = ("anillo", [cx, cy, radio, grosor].map(medios), tramo.map(|(a, b)| [a, b].map(|v| medios(v * TAU * radio))));
        self.forma(cual, caja, color, |x, y| {
            let (x, y) = (x - cx, y - cy);
            let borde = (x.hypot(y) - radio).abs() - grosor / 2.0;
            let Some(((ax, ay), (bx, by), mas_de_media)) = cortes else { return borde };
            // Cuánto pasa de la primera punta y cuánto le falta para la segunda.
            let (pasa, falta) = (ax * y - ay * x, x * by - y * bx);
            borde.max(hueco - if mas_de_media { pasa.max(falta) } else { pasa.min(falta) })
        });
    }

    /// Una barra de pie: redonda por arriba y recta por abajo.
    pub fn columna(&self, r: RECT, color: u32) {
        self.forma("columna", r, color, borde_de(RECT { bottom: r.bottom + px(8), ..r }, 4));
    }

    /// Barra de lo usado frente al límite.
    pub fn barra(&self, r: RECT, parte: f64, color: u32) {
        self.redondo(r, 3, BORDE);
        let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
        if parte > 0.0 {
            let lleno = ((f64::from(ancho) * parte.min(1.0)) as i32).max(alto);
            self.redondo(rect(r.left, r.top, lleno, alto), 3, color);
        }
    }

    /// Icono de una app a 32 px; si no tiene, su inicial.
    pub fn icono(&self, i: HICON, nombre: &str, x: i32, y: i32) {
        let lado = px(32);
        if i.is_null() {
            let r = rect(x, y, lado, lado);
            let inicial: String = nombre.chars().take(1).flat_map(char::to_uppercase).collect();
            self.redondo(r, 7, ENCIMA);
            self.texto(&inicial, 15, true, TEXTO, r, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
            return;
        }
        if self.apuntar(("icono", i, x, y)) {
            // SAFETY: icono válido; Windows no se lo queda.
            unsafe { DrawIconEx(self.dc, x, y, i, lado, lado, 0, std::ptr::null_mut(), DI_NORMAL) };
        }
    }

    /// Borde fino de las ventanas sin marco, con las esquinas que les pone Windows.
    pub fn marco(&self, moderno: bool) {
        self.contorno(rect(0, 0, self.ancho, self.alto), if moderno { 8 } else { 0 }, 1, BORDE);
    }

    pub fn texto(&self, t: &str, tam: i32, negrita: bool, color: u32, r: RECT, formato: u32) {
        if self.apuntar(("texto", t, tam, negrita, color, lados(r), formato)) {
            texto(self.dc, t, tam, negrita, color, r, formato);
        }
    }

    pub fn medir(&self, t: &str, tam: i32, negrita: bool) -> i32 {
        let r = texto(self.dc, t, tam, negrita, 0, rect(0, 0, 0, 0), DT_SINGLELINE | DT_CALCRECT);
        r.right
    }
}

impl Drop for Lienzo {
    fn drop(&mut self) {
        self.franja((0, self.entero));
        // SAFETY: libera exactamente lo creado en `en`.
        unsafe {
            if !self.pantalla.is_null() {
                BitBlt(self.pantalla, 0, 0, self.entero, self.alto, self.dc, 0, 0, SRCCOPY);
                SelectObject(self.dc, self.previo);
                DeleteObject(self.mapa);
                EndPaint(self.hwnd, &self.ps);
            }
            DeleteDC(self.dc);
        }
    }
}
