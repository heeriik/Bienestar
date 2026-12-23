//! Aviso encima de todo que no roba el foco: en pleno juego, perder el foco
//! sería peor que no avisar. El del límite lleva la alarma que se haya elegido; si es
//! un vídeo, se ve en el propio aviso.

use super::{
    apps,
    contador::lugar,
    estilo_moderno, instancia,
    medio::{self, Medio, MSG_MEDIO},
    pintar::*,
    px, registrar_clase, sonido, w,
    NADIE,
};
use bienestar::alarma::{es_video, nombre};
use std::{cell::RefCell, time::Instant};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        GetDC, GetStockObject, InvalidateRect, ReleaseDC, UpdateWindow, BLACK_BRUSH, DT_CALCRECT, DT_CENTER, DT_SINGLELINE,
        DT_VCENTER, DT_WORDBREAK, HDC,
    },
    UI::WindowsAndMessaging::*,
};

const CLASE: &str = "Bienestar.Aviso";
const ANCHO: i32 = 420;
/// Con vídeo el aviso es más ancho; esto es lo más alto que puede ser el vídeo.
const ANCHO_VIDEO: i32 = 560;
const ALTO_VIDEO: i32 = 340;
const MARGEN: i32 = 20;
const SANGRIA: i32 = MARGEN + 32 + 16;
const TAM_TITULO: i32 = 18;
const TAM_CUERPO: i32 = 14;
/// Un archivo corto suena como mucho tres veces, y uno largo se corta al minuto.
const VECES: u32 = 3;
const TOPE: u32 = 60;

/// Nombre e icono de la app de la que habla el aviso.
type De = Option<(String, String)>;

struct Aviso {
    hwnd: HWND,
    titulo: String,
    cuerpo: String,
    app: De,
    color: u32,
    moderno: bool,
    /// Lo que está puesto como mínimo, y desde cuándo.
    segundos: u32,
    abierto: Instant,
    /// Archivo que suena o se ve; vacío con la alarma clásica.
    suena: String,
    medio: Option<Medio>,
    /// Veces que ha sonado entero.
    veces: u32,
    /// Ventana donde se ve el vídeo y proporción de la imagen.
    pantalla: Option<HWND>,
    imagen: Option<(i32, i32)>,
}

thread_local!(static AVISO: RefCell<Option<Aviso>> = const { RefCell::new(None) });

pub fn registrar() {
    registrar_clase(CLASE, Some(proc), 0);
}

pub fn cerrar() {
    if let Some(mut a) = AVISO.take() {
        a.medio = None; // antes que la ventana donde se ve
        // SAFETY: la ventana es nuestra y de este hilo.
        unsafe { DestroyWindow(a.hwnd) };
    }
}

/// Un aviso sin alarma. Quita el anterior y se cierra a los `segundos`.
pub fn mostrar(app: De, titulo: &str, cuerpo: &str, color: u32, segundos: u32) {
    crear(app, titulo, cuerpo, color, segundos, None);
}

/// El aviso de que se acabó el tiempo. `suena` es la alarma elegida para la app.
pub fn alarma(app: De, titulo: &str, cuerpo: &str, color: u32, segundos: u32, suena: &str) {
    // Hasta que se abra no se sabe qué forma tiene; casi todos los vídeos son así.
    let supuesta = es_video(suena).then_some((16, 9));
    let Some((hwnd, pantalla)) = crear(app, titulo, cuerpo, color, segundos, supuesta) else { return };
    if suena.is_empty() {
        sonido::alarma();
        return;
    }
    sonido::callar();
    let medio = Medio::abrir(suena, hwnd, pantalla).ok();
    let va = medio.is_some();
    AVISO.with_borrow_mut(|a| a.as_mut().map(|a| (a.suena, a.medio) = (suena.into(), medio)));
    if va {
        // SAFETY: ventana propia. Mientras suena, manda lo que dure el archivo.
        unsafe { SetTimer(hwnd, 1, TOPE * 1000, None) };
    } else {
        falla();
    }
}

/// Crea el aviso y, si hay imagen, la ventana donde se verá.
fn crear(app: De, titulo: &str, cuerpo: &str, color: u32, segundos: u32, imagen: Option<(i32, i32)>) -> Option<(HWND, Option<HWND>)> {
    cerrar();
    let (clase, clase_video, nombre) = (w(CLASE), w("Static"), w(titulo));
    // SAFETY: las cadenas viven durante las llamadas y las ventanas son de este hilo.
    unsafe {
        let s = medir(titulo, cuerpo, app.is_some(), imagen);
        let (x, y) = donde(s.ancho, s.alto);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            clase.as_ptr(),
            nombre.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            s.ancho,
            s.alto,
            NADIE,
            std::ptr::null_mut(),
            instancia(),
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return None;
        }
        // Un texto vacío: solo es un hueco, y el ratón lo atraviesa y pulsa el aviso.
        let pantalla = s.video.map(|v| {
            CreateWindowExW(
                0,
                clase_video.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE,
                v.left,
                v.top,
                v.right - v.left,
                v.bottom - v.top,
                hwnd,
                std::ptr::null_mut(),
                instancia(),
                std::ptr::null(),
            )
        });
        let pantalla = pantalla.filter(|p| !p.is_null());
        AVISO.set(Some(Aviso {
            hwnd,
            titulo: titulo.into(),
            cuerpo: cuerpo.into(),
            app,
            color,
            moderno: estilo_moderno(hwnd),
            segundos,
            abierto: Instant::now(),
            suena: String::new(),
            medio: None,
            veces: 0,
            pantalla,
            imagen,
        }));
        SetTimer(hwnd, 1, segundos * 1000, None);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd); // que se lea ya, aunque el vídeo tarde en abrirse
        Some((hwnd, pantalla))
    }
}

// ----------------------------------------------------------------- Reparto

/// Tamaño del aviso y sitio de cada cosa, de arriba abajo.
struct Sitio {
    ancho: i32,
    alto: i32,
    video: Option<RECT>,
    titulo: RECT,
    cuerpo: RECT,
}

fn repartir(dc: HDC, titulo: &str, cuerpo: &str, con_icono: bool, imagen: Option<(i32, i32)>) -> Sitio {
    let ancho = px(if imagen.is_some() { ANCHO_VIDEO } else { ANCHO });
    let video = imagen.map(|(x, y)| {
        // Lo más grande que quepa sin deformarlo ni pasar de media pantalla.
        // SAFETY: no recibe punteros.
        let media = unsafe { GetSystemMetrics(SM_CYSCREEN) } / 2;
        let (cabe_x, cabe_y) = (ancho - 2 * px(MARGEN), px(ALTO_VIDEO).min(media));
        let (x, y) = if cabe_x * y <= cabe_y * x { (cabe_x, cabe_x * y / x) } else { (cabe_y * x / y, cabe_y) };
        rect((ancho - x) / 2, px(MARGEN), x.max(1), y.max(1))
    });
    let x = px(if con_icono { SANGRIA } else { MARGEN });
    let caja = |t: &str, tam: i32, negrita: bool, y: i32| {
        let r = rect(x, y, ancho - px(MARGEN) - x, px(400));
        RECT { bottom: texto(dc, t, tam, negrita, 0, r, DT_WORDBREAK | DT_CALCRECT).bottom, ..r }
    };
    let titulo = caja(titulo, TAM_TITULO, true, video.map_or(px(MARGEN), |v| v.bottom + px(16)));
    let cuerpo = caja(cuerpo, TAM_CUERPO, false, titulo.bottom + px(4));
    Sitio { ancho, alto: cuerpo.bottom + px(16 + 34 + MARGEN), video, titulo, cuerpo }
}

/// Lo mismo cuando no se está dibujando.
fn medir(titulo: &str, cuerpo: &str, con_icono: bool, imagen: Option<(i32, i32)>) -> Sitio {
    // SAFETY: el contexto de la pantalla se devuelve aquí mismo.
    unsafe {
        let dc = GetDC(NADIE);
        let s = repartir(dc, titulo, cuerpo, con_icono, imagen);
        ReleaseDC(NADIE, dc);
        s
    }
}

/// Arriba y centrado; si es muy alto para la pantalla, más pegado al borde. Si el contador
/// está ahí, va debajo de él siempre que quepa.
fn donde(ancho: i32, alto: i32) -> (i32, i32) {
    let mut z = rect(0, 0, 0, 0);
    // SAFETY: `z` es una salida válida.
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut z).cast(), 0) };
    let x = z.left + (z.right - z.left - ancho) / 2;
    let y = z.top + px(64).min((z.bottom - z.top - alto).max(0) / 2);
    let contador = lugar().filter(|g| g.visible).map(|g| g.contador);
    match contador.filter(|c| se_pisan(c, &rect(x, y, ancho, alto))) {
        Some(c) if c.bottom + px(16) + alto <= z.bottom => (x, c.bottom + px(16)),
        _ => (x, y),
    }
}

/// Ajusta el aviso a lo que lleve ahora.
fn recolocar() {
    let ahora = AVISO.with_borrow(|a| a.as_ref().map(|a| (a.hwnd, a.pantalla, medir(&a.titulo, &a.cuerpo, a.app.is_some(), a.imagen))));
    let Some((hwnd, pantalla, s)) = ahora else { return };
    let (x, y) = donde(s.ancho, s.alto);
    let como = SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: ventanas propias.
    unsafe {
        SetWindowPos(hwnd, NADIE, x, y, s.ancho, s.alto, como);
        if let Some((p, v)) = pantalla.zip(s.video) {
            let (ancho, alto) = (v.right - v.left, v.bottom - v.top);
            SetWindowPos(p, NADIE, v.left, v.top, ancho, alto, como);
            AVISO.with_borrow(|a| a.as_ref().and_then(|a| a.medio.as_ref()).map(|m| m.encajar(ancho, alto)));
        }
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

// ----------------------------------------------------------- Sonido y vídeo

/// Ya se sabe cómo es la imagen: el aviso toma su forma.
fn listo() {
    let cambia = AVISO.with_borrow_mut(|a| {
        let a = a.as_mut()?;
        a.pantalla?;
        let imagen = a.medio.as_ref()?.imagen();
        let sobra = if imagen.is_none() { a.pantalla.take() } else { None };
        (std::mem::replace(&mut a.imagen, imagen) != imagen).then_some(sobra)
    });
    if let Some(sobra) = cambia {
        if let Some(p) = sobra {
            // SAFETY: ventana propia. Era un archivo de vídeo que solo tiene sonido.
            unsafe { DestroyWindow(p) };
        }
        recolocar();
    }
}

/// Ha acabado: si era corto se repite, y si no, el aviso se va cuando le toque.
fn acaba() {
    let espera = AVISO.with_borrow_mut(|a| {
        let a = a.as_mut()?;
        let queda = f64::from(a.segundos) - a.abierto.elapsed().as_secs_f64();
        a.veces += 1;
        if queda > 0.0 && a.veces < VECES {
            a.medio.as_ref()?.repetir();
            return None;
        }
        Some((a.hwnd, queda))
    });
    match espera {
        // SAFETY: ventana propia.
        Some((hwnd, queda)) if queda > 0.0 => unsafe {
            SetTimer(hwnd, 1, (queda * 1000.0) as u32, None);
        },
        Some(_) => cerrar(),
        None => {}
    }
}

/// El archivo ya no está o Windows no sabe abrirlo: que al menos suene algo.
fn falla() {
    let antes = AVISO.with_borrow_mut(|a| {
        let a = a.as_mut().filter(|a| !a.suena.is_empty())?; // una sola vez
        let suena = std::mem::take(&mut a.suena);
        a.cuerpo += &format!("\nNo he podido abrir «{}», así que suena la alarma clásica.", nombre(&suena));
        a.imagen = None;
        Some((a.hwnd, a.segundos, a.medio.take(), a.pantalla.take()))
    });
    let Some((hwnd, segundos, medio, pantalla)) = antes else { return };
    drop(medio);
    // SAFETY: ventanas propias.
    unsafe {
        if let Some(p) = pantalla {
            DestroyWindow(p);
        }
        SetTimer(hwnd, 1, segundos * 1000, None);
    }
    sonido::alarma();
    recolocar();
}

// ----------------------------------------------------------------- Ventana

fn pintar(hwnd: HWND) {
    let l = Lienzo::nuevo(hwnd);
    AVISO.with_borrow(|a| {
        let Some(a) = a else { return };
        let s = repartir(l.dc, &a.titulo, &a.cuerpo, a.app.is_some(), a.imagen);
        if let Some((nombre, icono)) = &a.app {
            l.icono(apps::icono(icono), nombre, px(MARGEN), s.titulo.top);
        }
        l.texto(&a.titulo, TAM_TITULO, true, a.color, s.titulo, DT_WORDBREAK);
        l.texto(&a.cuerpo, TAM_CUERPO, false, TEXTO, s.cuerpo, DT_WORDBREAK);
        let boton = rect(l.ancho - px(MARGEN + 108), l.alto - px(MARGEN + 34), px(108), px(34));
        l.redondo(boton, 8, ENCIMA);
        l.texto("Entendido", 14, false, TEXTO, boton, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        l.marco(a.moderno);
    });
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => pintar(hwnd),
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // El hueco del vídeo, en negro hasta que se vea.
        WM_CTLCOLORSTATIC => return GetStockObject(BLACK_BRUSH) as LRESULT,
        WM_LBUTTONUP => {
            sonido::callar();
            cerrar();
        }
        WM_TIMER | WM_CLOSE => cerrar(),
        MSG_MEDIO => match wp {
            medio::LISTO => listo(),
            medio::ACABA => acaba(),
            _ => falla(),
        },
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
