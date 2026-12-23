//! La ventana principal: lo usado hoy, elegir apps, ponerles límite y elegir la alarma. En
//! `panel/` están el círculo de hoy, el historial y el sitio del contador.
//! Cada cosa pulsable se apunta en `zonas` al pintarla.

mod circulo;
mod contador;
mod historial;

use super::{
    apps,
    apps::Ficha,
    aviso,
    contador::{con_registro, guardar, lugar, poner_en, punto, ver, Lugar},
    estilo_moderno, inicio, instancia,
    pintar::*,
    procesos::texto_de,
    px, registrar_clase, sonido, w, NADIE,
};
use bienestar::{
    alarma::{es_propia, es_video, nombre, SONIDOS, VIDEOS},
    fechas::lunes_de,
    registro::{duracion, App, Limite, Modo, LOL},
    reloj::{Parte, Reloj},
    sitio::Sitio,
};
use circulo::Circulo;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        InvalidateRect, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
    },
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::{
        Controls::{
            Dialogs::{
                GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
                OPENFILENAMEW,
            },
            WM_MOUSELEAVE,
        },
        Input::KeyboardAndMouse::{
            GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT,
            VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
        },
        WindowsAndMessaging::*,
    },
};

const CLASE: &str = "Bienestar.Panel";
const ANCHO: i32 = 440;
const ALTO: i32 = 720;
const M: i32 = 24;
const PIE: i32 = 76;
const LINEA: u32 = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;

/// Elegir un archivo y probar el aviso abren otras ventanas. Se hacen al recibir este
/// mensaje, cuando PANEL ya no está prestado.
const MSG_ABRIR: u32 = WM_APP + 1;
const ABRIR_ARCHIVO: usize = 0;
const ABRIR_PRUEBA: usize = 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Pantalla {
    Hoy,
    Elegir,
    Limite,
    Alarma,
    Historial,
    Contador,
}

/// Los tres tiempos que se pueden poner: el límite, lo que dura la pausa y cada
/// cuánto se repite la alarma.
#[derive(Clone, Copy, PartialEq)]
enum Cual {
    Limite,
    Pausa,
    Alarma,
}

#[derive(Clone, PartialEq)]
enum Accion {
    Ir(Pantalla),
    Editar(String),
    Marcar(String),
    Continuar,
    Minutos(u32),
    /// Escribir en las horas o los minutos de un reloj.
    Escribir(Cual, Parte),
    /// Flecha de arriba (true) o de abajo.
    Mover(Cual, Parte, bool),
    Modo(Modo),
    Guardar,
    Quitar,
    ConWindows,
    /// Elegir una alarma, y oírla.
    Suena(String),
    Archivo,
    Probar,
    /// La alarma ya está elegida.
    Listo,
    /// Ver un día en el historial.
    Dia(i64),
    /// Ir a la semana siguiente (true) o a la anterior.
    Semana(bool),
    /// Ver la semana entera (true) o un solo día.
    PorSemana(bool),
    /// Enseñar el contador o quitarlo.
    VerContador,
    Colocar(Sitio),
}

/// La barra de desplazamiento, en píxeles de la ventana.
#[derive(Clone, Copy, Default)]
struct Barra {
    /// Dónde empieza y cuánto mide el recorrido.
    desde: i32,
    alto: i32,
    /// Dónde empieza y cuánto mide lo que se arrastra.
    y: i32,
    largo: i32,
}

struct Panel {
    pantalla: Pantalla,
    /// De dónde se vino al límite, para volver ahí.
    anterior: Pantalla,
    desplazado: i32,
    sobra: i32,
    giro: i32,
    barra: Barra,
    /// Arrastrando la barra: a qué distancia de su borde de arriba se agarró.
    agarre: Option<i32>,
    /// Lo que se pulsó; solo cuenta si se suelta encima.
    pulsado: Option<Accion>,
    raton: Option<(i32, i32)>,
    zonas: Vec<(RECT, Accion)>,
    foco: Option<Accion>,
    buscar: String,
    /// Apps que se pueden elegir, en el orden en que salen.
    catalogo: Vec<(String, Ficha)>,
    elegidas: BTreeSet<String>,
    /// Uno por cada `Cual`, en su orden.
    relojes: [Reloj; 3],
    /// Dónde se está escribiendo.
    campo: Option<(Cual, Parte)>,
    modo: Modo,
    /// La alarma elegida.
    suena: String,
    /// El archivo del usuario, aunque ahora esté elegida otra, y si ya no está.
    propia: String,
    falta: bool,
    circulo: Circulo,
    /// El día elegido en el historial, y si se ve su semana entera.
    dia: i64,
    por_semana: bool,
    con_windows: bool,
    primera_vez: bool,
}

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

fn en_minutos(m: u32) -> String {
    duracion(f64::from(m) * 60.0)
}

thread_local! {
    static VENTANA: Cell<HWND> = const { Cell::new(NADIE) };
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

pub fn registrar() {
    registrar_clase(CLASE, Some(proc), 0);
}

pub fn refrescar() {
    if !VENTANA.get().is_null() {
        // SAFETY: la ventana sigue viva mientras VENTANA no sea nula.
        unsafe { InvalidateRect(VENTANA.get(), std::ptr::null(), 0) };
    }
}

/// La pone delante, porque alguien ha pedido verla. Windows solo se lo permite al programa que
/// ya está delante, y al pulsar en el widget ese es su panel: hay que juntarse un momento con él.
/// Se hace antes de pedirlo, porque si Windows se niega deja el botón de la barra de tareas en rojo.
fn al_frente(v: HWND) {
    // SAFETY: ventana propia; los hilos se separan antes de volver.
    unsafe {
        let delante = GetForegroundWindow();
        let (este, suyo) = (GetCurrentThreadId(), GetWindowThreadProcessId(delante, std::ptr::null_mut()));
        // Con uno que no responde no: se quedarían colgados los dos.
        let juntos = IsHungAppWindow(delante) == 0 && AttachThreadInput(este, suyo, 1) != 0;
        let puesta = SetForegroundWindow(v) != 0;
        if juntos {
            AttachThreadInput(este, suyo, 0);
        }
        if !puesta {
            for donde in [HWND_TOPMOST, HWND_NOTOPMOST] {
                SetWindowPos(v, donde, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}

pub fn abrir(primera_vez: bool) {
    if !VENTANA.get().is_null() {
        // SAFETY: igual que en `refrescar`.
        unsafe {
            ShowWindow(VENTANA.get(), SW_RESTORE);
        }
        al_frente(VENTANA.get());
        return;
    }
    let (clase, titulo) = (w(CLASE), w("Bienestar"));
    let estilo = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    // SAFETY: cadenas válidas, salidas válidas y ventana propia.
    unsafe {
        let mut z: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut z).cast(), 0);
        let mut r = rect(0, 0, px(ANCHO), px(ALTO));
        AdjustWindowRectEx(&mut r, estilo, 0, 0);
        let (ancho, alto) = (r.right - r.left, (r.bottom - r.top).min(z.bottom - z.top - px(16)));
        let v = CreateWindowExW(
            0,
            clase.as_ptr(),
            titulo.as_ptr(),
            estilo,
            z.left + (z.right - z.left - ancho) / 2,
            z.top + (z.bottom - z.top - alto) / 2,
            ancho,
            alto,
            NADIE,
            std::ptr::null_mut(),
            instancia(),
            std::ptr::null(),
        );
        if v.is_null() {
            return;
        }
        estilo_moderno(v);
        PANEL.set(Some(Panel {
            pantalla: Pantalla::Hoy,
            anterior: Pantalla::Hoy,
            desplazado: 0,
            sobra: 0,
            giro: 0,
            barra: Barra::default(),
            agarre: None,
            pulsado: None,
            raton: None,
            zonas: Vec::new(),
            foco: None,
            buscar: String::new(),
            catalogo: Vec::new(),
            elegidas: BTreeSet::new(),
            relojes: [Reloj::default(); 3],
            campo: None,
            modo: Modo::Descanso,
            suena: String::new(),
            propia: String::new(),
            falta: false,
            circulo: Circulo::default(),
            dia: 0,
            por_semana: false,
            con_windows: primera_vez || inicio::activado(),
            primera_vez,
        }));
        VENTANA.set(v);
        ShowWindow(v, SW_SHOW);
        al_frente(v);
    }
}

/// La abre en una pantalla concreta.
pub fn abrir_en(p: Pantalla) {
    abrir(false);
    con(|x| {
        x.hacer(Accion::Ir(Pantalla::Hoy));
        x.hacer(Accion::Ir(p));
    });
    refrescar();
}

fn con<R>(f: impl FnOnce(&mut Panel) -> R) -> Option<R> {
    PANEL.with(|p| p.try_borrow_mut().ok()?.as_mut().map(f))
}

fn dentro(r: &RECT, (x, y): (i32, i32)) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Un párrafo pequeño. Devuelve dónde empieza el siguiente.
fn nota(l: &Lienzo, y: i32, t: &str, color: u32) -> i32 {
    let util = l.ancho - 2 * px(M);
    let r = texto(l.dc, t, 13, false, color, rect(px(M), y, util, 0), DT_WORDBREAK | DT_CALCRECT);
    l.texto(t, 13, false, color, rect(px(M), y, util, r.bottom - r.top), DT_WORDBREAK);
    r.bottom + px(6)
}

/// Apps conocidas y del menú Inicio: primero las usadas hoy, luego por nombre.
fn catalogo() -> Vec<(String, Ficha)> {
    let mut todas: BTreeMap<String, Ficha> = apps::instaladas();
    let mut hoy = BTreeMap::new();
    con_registro(|r| {
        for (clave, a) in &r.apps {
            hoy.insert(clave.clone(), a.hoy as i64);
            let f = Ficha { nombre: a.nombre.clone(), icono: a.icono.clone() };
            // Para el icono es mejor el programa que se vio en marcha que su acceso directo.
            let e = todas.entry(clave.clone()).or_insert_with(|| f.clone());
            if !f.icono.is_empty() {
                e.icono = f.icono;
            }
        }
    });
    let mut v: Vec<_> = todas.into_iter().collect();
    v.sort_by_cached_key(|(c, f)| (-hoy.get(c).copied().unwrap_or(0) / 60, f.nombre.to_lowercase()));
    v
}

impl Panel {
    fn ir(&mut self, p: Pantalla) {
        if self.pantalla == Pantalla::Alarma {
            // Se calla lo que se estuviera probando.
            sonido::callar();
            aviso::cerrar();
        }
        self.pantalla = p;
        self.desplazado = 0;
        self.foco = None;
        self.escribir_en(None);
    }

    fn escribir_en(&mut self, campo: Option<(Cual, Parte)>) {
        self.relojes.iter_mut().for_each(Reloj::soltar);
        self.campo = campo;
    }

    /// El límite que marcan los relojes, o None si falta algún tiempo por poner.
    fn elegido(&self) -> Option<Limite> {
        let [minutos, pausa, alarma] = self.relojes.map(|r| r.minutos);
        let falta = match self.modo {
            Modo::Descanso => pausa == 0,
            Modo::Alarma => alarma == 0,
            Modo::Dia => false,
        };
        let l = Limite { minutos, modo: self.modo, pausa: pausa.max(1), alarma: alarma.max(1) };
        (minutos > 0 && !falta).then_some(l)
    }

    fn editar(&mut self, desde: Pantalla) {
        let previo = con_registro(|r| {
            let limites = self.elegidas.iter().filter_map(|c| r.apps.get(c));
            limites.filter_map(|a| a.pendiente.flatten().or(a.limite)).next()
        });
        let l = previo.flatten().unwrap_or_default();
        self.relojes = [l.minutos, l.pausa, l.alarma].map(Reloj::nuevo);
        (self.modo, self.anterior) = (l.modo, desde);
        let (suena, propia) = con_registro(|r| {
            let suena = self.elegidas.iter().filter_map(|c| r.apps.get(c)).map(|a| &a.suena).find(|s| !s.is_empty());
            // Si esta no lleva un archivo del usuario, se ofrece el que lleve otra.
            let propia = suena.into_iter().chain(r.apps.values().map(|a| &a.suena)).find(|s| es_propia(s));
            (suena.cloned().unwrap_or_default(), propia.cloned().unwrap_or_default())
        })
        .unwrap_or_default();
        self.suena = suena;
        self.poner_propia(propia);
        self.ir(Pantalla::Limite);
    }

    fn poner_propia(&mut self, ruta: String) {
        self.falta = !ruta.is_empty() && !Path::new(&ruta).is_file();
        self.propia = ruta;
    }

    /// Si lo elegido es un archivo del usuario que ya no está.
    fn suena_falta(&self) -> bool {
        self.falta && self.suena == self.propia
    }

    fn hacer(&mut self, a: Accion) {
        match a {
            Accion::Ir(p) => {
                if self.pantalla == Pantalla::Hoy && p == Pantalla::Elegir {
                    self.catalogo = catalogo();
                    self.elegidas.clear();
                    self.buscar.clear();
                }
                if self.pantalla == Pantalla::Hoy && p == Pantalla::Historial {
                    self.ver_dia(con_registro(|r| r.dias().1).unwrap_or(0), false);
                }
                self.ir(p);
            }
            Accion::Editar(clave) => {
                self.elegidas = BTreeSet::from([clave]);
                self.editar(self.pantalla);
            }
            Accion::Marcar(clave) => {
                if !self.elegidas.remove(&clave) {
                    self.elegidas.insert(clave);
                }
            }
            Accion::Continuar => self.editar(Pantalla::Elegir),
            Accion::Minutos(m) => {
                self.escribir_en(None);
                self.relojes[Cual::Limite as usize] = Reloj::nuevo(m);
            }
            Accion::Escribir(cual, parte) => self.escribir_en(Some((cual, parte))),
            Accion::Mover(cual, parte, mas) => {
                self.escribir_en(Some((cual, parte)));
                self.relojes[cual as usize].mover(parte, mas);
            }
            Accion::Modo(m) => {
                self.escribir_en(None);
                self.modo = m;
            }
            Accion::Guardar => {
                if let Some(l) = self.elegido() {
                    self.guardar(Some(l));
                }
            }
            Accion::Quitar => self.guardar(None),
            Accion::Suena(ruta) => {
                // Un archivo del usuario se prueba entero, con su aviso; el resto, de oído.
                if es_propia(&ruta) {
                    self.poner_propia(ruta.clone());
                    abrir_luego(ABRIR_PRUEBA);
                } else {
                    aviso::cerrar();
                    sonido::probar(&ruta);
                }
                self.suena = ruta;
            }
            Accion::Archivo => abrir_luego(ABRIR_ARCHIVO),
            Accion::Probar => abrir_luego(ABRIR_PRUEBA),
            Accion::Listo => self.ir(Pantalla::Limite),
            Accion::Dia(d) => self.ver_dia(d, false),
            Accion::Semana(mas) => self.ver_dia(self.dia + if mas { 7 } else { -7 }, self.por_semana),
            Accion::PorSemana(si) => self.por_semana = si,
            Accion::VerContador => ver(!lugar().is_some_and(|g| g.visible)),
            Accion::Colocar(s) => poner_en(s),
            Accion::ConWindows => {
                let si = !self.con_windows;
                self.con_windows = inicio::poner(si);
                if self.con_windows != si {
                    let t = "Lo tienes desactivado en Windows. Actívalo en Configuración, en Aplicaciones > Inicio.";
                    aviso::mostrar(None, "No se ha podido cambiar", t, TEXTO, 10);
                }
            }
        }
    }

    fn guardar(&mut self, l: Option<Limite>) {
        let esperan = con_registro(|r| {
            let mut n = 0;
            for clave in &self.elegidas {
                let ficha = self.catalogo.iter().find(|(c, _)| c == clave).map(|(_, f)| f.clone());
                let a = r.apps.entry(clave.clone()).or_insert_with(|| {
                    let f = ficha.unwrap_or(Ficha { nombre: clave.clone(), icono: String::new() });
                    App { nombre: f.nombre, icono: f.icono, ..App::default() }
                });
                a.poner_limite(l);
                if l.is_some() {
                    a.suena = self.suena.clone();
                }
                n += usize::from(a.pendiente.is_some());
            }
            n
        });
        guardar();
        if std::mem::take(&mut self.primera_vez) {
            self.con_windows = inicio::poner(self.con_windows);
        }
        if esperan.unwrap_or(0) > 0 {
            let t = "Hoy el límite ya está en marcha, así que este cambio lo afloja y entra a las 00:00.";
            aviso::mostrar(None, "Guardado para mañana", t, TEXTO, 8);
        }
        self.ir(if self.anterior == Pantalla::Historial { Pantalla::Historial } else { Pantalla::Hoy });
    }

    fn encima(&self) -> Option<Accion> {
        let p = self.raton?;
        self.zonas.iter().rev().find(|(r, _)| dentro(r, p)).map(|(_, a)| a.clone())
    }

    // ------------------------------------------------------------- Dibujo

    /// Apunta algo pulsable y dice si el ratón está encima.
    fn zona(&mut self, l: &Lienzo, r: RECT, radio: i32, a: Accion) -> bool {
        if self.foco.as_ref() == Some(&a) {
            l.contorno(rect(r.left - px(3), r.top - px(3), r.right - r.left + px(6), r.bottom - r.top + px(6)), radio + 3, 2, TEXTO);
        }
        self.zonas.push((r, a));
        self.raton.is_some_and(|p| dentro(&r, p))
    }

    fn boton(&mut self, l: &Lienzo, t: &str, r: RECT, principal: bool, a: Option<Accion>) {
        let activo = a.is_some();
        let encima = a.is_some_and(|a| self.zona(l, r, 8, a));
        let (fondo, texto) = match (activo, principal) {
            (false, _) => (SUPERFICIE, TENUE),
            (_, true) => (ACENTO, FONDO),
            _ => (if encima { ENCIMA } else { SUPERFICIE }, TEXTO),
        };
        l.redondo(r, 8, fondo);
        if encima && principal {
            l.contorno(r, 8, 2, TEXTO);
        }
        l.texto(t, 14, principal, texto, r, LINEA | DT_CENTER);
    }

    fn casilla(&self, l: &Lienzo, r: RECT, si: bool, redonda: bool) {
        let radio = if redonda { 10 } else { 5 };
        if !si {
            l.contorno(r, radio, 2, TENUE);
        } else if redonda {
            l.contorno(r, radio, 2, ACENTO);
            l.redondo(rect(r.left + px(5), r.top + px(5), px(10), px(10)), 5, ACENTO);
        } else {
            l.redondo(r, radio, ACENTO);
            l.trazos(r, &[((5.0, 10.5), (8.5, 14.0)), ((8.5, 14.0), (15.0, 6.5))], FONDO);
        }
    }

    /// Título con flecha para volver. Tapa lo que se haya desplazado por debajo.
    fn cabecera(&mut self, l: &Lienzo, t: &str, alto: i32, volver: Pantalla) {
        l.rellenar(rect(0, 0, l.ancho, alto), FONDO);
        self.tapar(0, alto);
        let r = rect(px(M - 8), px(16), px(36), px(36));
        if self.zona(l, r, 8, Accion::Ir(volver)) {
            l.redondo(r, 8, SUPERFICIE);
        }
        let f = rect(r.left + px(8), r.top + px(8), px(20), px(20));
        l.trazos(f, &[((12.5, 4.0), (6.5, 10.0)), ((6.5, 10.0), (12.5, 16.0))], TEXTO);
        l.texto(t, 18, true, TEXTO, rect(r.right + px(8), r.top, l.ancho - r.right - px(M + 8), r.bottom - r.top), LINEA);
    }

    fn pie(&mut self, l: &Lienzo) -> i32 {
        let y = l.alto - px(PIE);
        l.rellenar(rect(0, y, l.ancho, px(PIE)), FONDO);
        l.rellenar(rect(0, y, l.ancho, 1), BORDE);
        self.tapar(y, l.alto);
        y + px(19)
    }

    /// El historial y el contador no llevan botones abajo.
    fn alto_pie(&self) -> i32 {
        if matches!(self.pantalla, Pantalla::Historial | Pantalla::Contador) { 0 } else { px(PIE) }
    }

    /// Lo que quede debajo de la cabecera o del pie no se puede pulsar.
    fn tapar(&mut self, desde: i32, hasta: i32) {
        for (r, _) in &mut self.zonas {
            if desde == 0 {
                r.top = r.top.max(hasta);
            } else {
                r.bottom = r.bottom.min(desde);
            }
        }
        self.zonas.retain(|(r, _)| r.top < r.bottom);
    }

    /// Calcula cuánto se puede desplazar y dibuja la barra. `fin` es donde acaba el
    /// contenido, con el desplazamiento ya restado; `desde`, donde acaba la cabecera.
    fn medir_lista(&mut self, l: &Lienzo, desde: i32, fin: i32) {
        let alto = l.alto - self.alto_pie() - desde;
        self.sobra = (fin + self.desplazado - desde - alto).max(0);
        if self.desplazado > self.sobra {
            self.desplazado = self.sobra;
            refrescar();
        }
        if self.sobra == 0 {
            self.barra = Barra::default();
            return;
        }
        let largo = (alto * alto / (alto + self.sobra)).max(px(40));
        let y = desde + (alto - largo) * self.desplazado / self.sobra;
        self.barra = Barra { desde, alto, y, largo };
        let activa = self.agarre.is_some() || self.raton.is_some_and(|p| self.en_barra(l.ancho, p));
        let (ancho, color) = if activa { (px(8), TENUE) } else { (px(4), BORDE) };
        l.redondo(rect(l.ancho - ancho - px(3), y + px(3), ancho, largo - px(6)), 4, color);
    }

    /// La zona que se puede agarrar es más ancha que la barra que se ve.
    fn en_barra(&self, ancho: i32, (x, y): (i32, i32)) -> bool {
        x >= ancho - px(14) && y >= self.barra.desde && y < self.barra.desde + self.barra.alto
    }

    /// Lleva la barra a donde está el ratón.
    fn arrastrar(&mut self, y: i32) {
        if let Some(agarre) = self.agarre {
            let hueco = (self.barra.alto - self.barra.largo).max(1);
            let d = (y - agarre - self.barra.desde).clamp(0, hueco);
            self.desplazado = (d * self.sobra + hueco / 2) / hueco;
        }
    }

    /// Botón del ratón abajo. Devuelve true si se ha agarrado la barra.
    fn pulsar(&mut self, ancho: i32, p: (i32, i32)) -> bool {
        self.raton = Some(p);
        if !self.en_barra(ancho, p) {
            self.pulsado = self.encima();
            return false;
        }
        let b = self.barra;
        // Fuera de lo que se arrastra, salta ahí y se queda agarrada por el centro.
        let encima = p.1 >= b.y && p.1 < b.y + b.largo;
        self.agarre = Some(if encima { p.1 - b.y } else { b.largo / 2 });
        self.arrastrar(p.1);
        true
    }

    fn soltar(&mut self, p: (i32, i32)) {
        self.raton = Some(p);
        self.foco = None;
        let pulsado = self.pulsado.take();
        if self.agarre.take().is_some() {
            return;
        }
        match self.encima() {
            Some(a) if pulsado.as_ref() == Some(&a) => self.hacer(a),
            _ => self.escribir_en(None),
        }
    }

    fn pintar(&mut self, l: &Lienzo) {
        self.zonas.clear();
        self.circulo = Circulo::default();
        match self.pantalla {
            Pantalla::Hoy => self.pintar_hoy(l),
            Pantalla::Elegir => self.pintar_elegir(l),
            Pantalla::Limite => self.pintar_limite(l),
            Pantalla::Alarma => self.pintar_alarma(l),
            Pantalla::Historial => self.pintar_historial(l),
            Pantalla::Contador => self.pintar_contador(l),
        }
    }

    /// Una fila que lleva a otra pantalla. Devuelve dónde acaba.
    fn fila_ir(&mut self, l: &Lienzo, y: i32, titulo: &str, detalle: &str, p: Pantalla) -> i32 {
        let util = l.ancho - 2 * px(M);
        let r = rect(px(M - 12), y, util + px(24), px(52));
        let encima = self.zona(l, r, 8, Accion::Ir(p));
        if encima {
            l.redondo(r, 8, SUPERFICIE);
        }
        l.texto(titulo, 14, true, TEXTO, rect(px(M), y + px(6), util - px(32), px(20)), LINEA);
        l.texto(detalle, 13, false, TENUE, rect(px(M), y + px(27), util - px(32), px(18)), LINEA);
        l.trazos(rect(l.ancho - px(M + 16), y + px(18), px(16), px(16)), &DERECHA, if encima { TEXTO } else { TENUE });
        y + px(52)
    }

    fn pintar_hoy(&mut self, l: &Lienzo) {
        let util = l.ancho - 2 * px(M);
        let Some((semana, mut lista)) = con_registro(|r| {
            let hoy = r.dias().1;
            let semana: u32 = (lunes_de(hoy)..=hoy).flat_map(|d| r.usos(d).into_values()).sum();
            let v = r.apps.iter().filter(|(_, a)| a.limite.is_some() || a.hoy >= 60.0);
            let v = v.map(|(c, a)| (c.clone(), a.clone(), r.estado(c)));
            (semana, v.collect::<Vec<_>>())
        }) else {
            return;
        };
        let mut y = self.pintar_circulo(l, px(14) - self.desplazado) + px(12);
        let t = format!("Esta semana, {}", duracion(f64::from(semana)));
        y = self.fila_ir(l, y, "Historial", &t, Pantalla::Historial);
        let donde = lugar().map_or("", |g| g.resumen());
        y = self.fila_ir(l, y, "Contador flotante", donde, Pantalla::Contador) + px(16);

        lista.sort_by(|a, b| b.1.hoy.total_cmp(&a.1.hoy));
        let (con_limite, sin_limite): (Vec<_>, Vec<_>) = lista.into_iter().partition(|(_, a, _)| a.limite.is_some());
        if con_limite.is_empty() {
            let t = "Elige las apps en las que se te va el tiempo y ponles un límite diario. Al llegar, te avisa o las pausa.";
            l.texto(t, 14, false, TENUE, rect(px(M), y, util, px(64)), DT_WORDBREAK);
            y += px(64);
        }
        for (titulo, grupo) in [("Con límite", con_limite), ("Sin límite", sin_limite)] {
            if grupo.is_empty() {
                continue;
            }
            l.texto(titulo, 13, false, TENUE, rect(px(M), y, util, px(20)), LINEA);
            y += px(26);
            for (clave, a, (estado, tono)) in grupo {
                let alto = px(if a.limite.is_some() { 68 } else { 52 });
                let r = rect(px(M - 12), y, util + px(24), alto);
                if self.zona(l, r, 8, Accion::Editar(clave)) {
                    l.redondo(r, 8, SUPERFICIE);
                }
                let (x, derecha) = (px(M + 44), l.ancho - px(M));
                l.icono(apps::icono(&a.icono), &a.nombre, px(M), y + px(10));
                let tiempo = match a.limite {
                    Some(l) => format!("{} de {}", duracion(a.gastado()), duracion(f64::from(l.minutos) * 60.0)),
                    None => duracion(a.hoy),
                };
                let ancho_t = l.medir(&tiempo, 14, false);
                let linea = rect(x, y + px(if a.limite.is_some() { 8 } else { 16 }), derecha - x, px(20));
                l.texto(&tiempo, 14, false, TEXTO, linea, LINEA | DT_RIGHT);
                l.texto(&a.nombre, 14, true, TEXTO, RECT { right: derecha - ancho_t - px(12), ..linea }, LINEA);
                if let Some(limite) = a.limite {
                    l.barra(rect(x, y + px(34), derecha - x, px(5)), a.gastado() / (f64::from(limite.minutos) * 60.0), color_barra(tono));
                    let hoy = if a.con_descansos() && a.hoy - a.tramo >= 60.0 {
                        format!(" · hoy, {}", duracion(a.hoy))
                    } else {
                        String::new()
                    };
                    let manana = match a.pendiente {
                        Some(Some(p)) if p.minutos != limite.minutos => format!(" · mañana, {}", duracion(f64::from(p.minutos) * 60.0)),
                        Some(Some(p)) if p.modo == Modo::Descanso => format!(" · mañana, pausas de {}", en_minutos(p.pausa)),
                        Some(Some(p)) if p.modo == Modo::Alarma => format!(" · mañana, alarma cada {}", en_minutos(p.alarma)),
                        Some(Some(_)) => " · mañana, hasta las 00:00".into(),
                        Some(None) => " · mañana, sin límite".into(),
                        None => String::new(),
                    };
                    l.texto(&(estado + &hoy + &manana), 13, false, color_texto(tono), rect(x, y + px(42), derecha - x, px(20)), LINEA);
                }
                y += alto;
            }
            y += px(16);
        }
        self.medir_lista(l, 0, y);

        let y = self.pie(l);
        let r = rect(px(M), y + px(9), px(20), px(20));
        self.zona(l, rect(r.left, y, px(190), px(38)), 8, Accion::ConWindows);
        self.casilla(l, r, self.con_windows, false);
        l.texto("Abrir al encender el PC", 13, false, TENUE, rect(r.right + px(10), y, px(160), px(38)), LINEA);
        let r = rect(l.ancho - px(M + 130), y, px(130), px(38));
        self.boton(l, "Elegir apps", r, true, Some(Accion::Ir(Pantalla::Elegir)));
    }

    fn pintar_elegir(&mut self, l: &Lienzo) {
        let util = l.ancho - 2 * px(M);
        let arriba = px(120);
        let buscado = self.buscar.to_lowercase();
        let visibles: Vec<(String, Ficha)> =
            self.catalogo.iter().filter(|(_, f)| f.nombre.to_lowercase().contains(&buscado)).cloned().collect();
        let limites = con_registro(|r| {
            let v = r.apps.iter().filter_map(|(c, a)| Some((c.clone(), a.limite?.minutos)));
            v.collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();

        let mut y = arriba - self.desplazado;
        for (clave, f) in visibles {
            // Solo se dibujan (y se cargan los iconos de) las filas que se ven.
            if y + px(48) > arriba && y < l.alto - px(PIE) {
                let r = rect(px(M - 12), y, util + px(24), px(48));
                if self.zona(l, r, 8, Accion::Marcar(clave.clone())) {
                    l.redondo(r, 8, SUPERFICIE);
                }
                self.casilla(l, rect(px(M), y + px(14), px(20), px(20)), self.elegidas.contains(&clave), false);
                l.icono(apps::icono(&f.icono), &f.nombre, px(M + 34), y + px(8));
                let mut nombre = rect(px(M + 78), y, util - px(78), px(48));
                if let Some(m) = limites.get(&clave) {
                    let t = duracion(f64::from(*m) * 60.0);
                    l.texto(&t, 13, false, TENUE, nombre, LINEA | DT_RIGHT);
                    nombre.right -= l.medir(&t, 13, false) + px(12);
                }
                l.texto(&f.nombre, 14, false, TEXTO, nombre, LINEA);
            }
            y += px(48);
        }
        let t = "¿Falta alguna? Ábrela un momento y aparecerá aquí.";
        l.texto(t, 13, false, TENUE, rect(px(M), y + px(8), util, px(24)), LINEA);
        self.cabecera(l, "Elige apps", arriba, Pantalla::Hoy);
        self.medir_lista(l, arriba, y + px(44));
        let caja = rect(px(M), px(64), util, px(40));
        l.redondo(caja, 8, SUPERFICIE);
        let dentro = rect(caja.left + px(14), caja.top, util - px(28), px(40));
        if self.buscar.is_empty() {
            l.texto("Escribe para buscar", 14, false, TENUE, dentro, LINEA);
        } else {
            l.texto(&self.buscar, 14, false, TEXTO, dentro, LINEA);
            let x = (dentro.left + l.medir(&self.buscar, 14, false) + px(1)).min(dentro.right);
            l.rellenar(rect(x, caja.top + px(11), px(1), px(18)), ACENTO);
        }

        let y = self.pie(l);
        let n = self.elegidas.len();
        let t = match n {
            0 => "Marca una o varias".into(),
            1 => "1 elegida".into(),
            _ => format!("{n} elegidas"),
        };
        l.texto(&t, 14, false, TENUE, rect(px(M), y, px(200), px(38)), LINEA);
        let r = rect(l.ancho - px(M + 130), y, px(130), px(38));
        self.boton(l, "Continuar", r, true, (n > 0).then_some(Accion::Continuar));
    }

    fn pintar_limite(&mut self, l: &Lienzo) {
        let util = l.ancho - 2 * px(M);
        let arriba = px(64);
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

        let mut y = arriba + px(4) - self.desplazado;
        if let [(f, a)] = &fichas[..] {
            l.icono(apps::icono(&f.icono), &f.nombre, px(M), y + px(4));
            let x = px(M + 44);
            l.texto(&f.nombre, 15, true, TEXTO, rect(x, y, l.ancho - px(M) - x, px(20)), LINEA);
            l.texto(&format!("Hoy llevas {}", duracion(a.hoy)), 13, false, TENUE, rect(x, y + px(21), util - px(44), px(18)), LINEA);
        } else {
            let caben = 8.min(fichas.len());
            for (i, (f, _)) in fichas.iter().take(caben).enumerate() {
                l.icono(apps::icono(&f.icono), &f.nombre, px(M + 40 * i as i32), y - px(2));
            }
            let t = format!("{} apps, cada una con su propio límite", fichas.len());
            l.texto(&t, 13, false, TENUE, rect(px(M), y + px(34), util, px(18)), LINEA);
        }
        y += px(60);

        let [minutos, pausa, alarma] = self.relojes.map(|r| r.minutos);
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
        y += px(50);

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
        self.cabecera(l, "Límite de tiempo", arriba, self.anterior);
        self.medir_lista(l, arriba, y + px(8));

        let y = self.pie(l);
        if fichas.iter().any(|(_, a)| a.limite.is_some()) {
            self.boton(l, "Quitar límite", rect(px(M), y, px(130), px(38)), false, Some(Accion::Quitar));
        }
        self.boton(l, "Guardar", rect(l.ancho - px(M + 130), y, px(130), px(38)), true, self.elegido().map(|_| Accion::Guardar));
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

    fn pintar_alarma(&mut self, l: &Lienzo) {
        let util = l.ancho - 2 * px(M);
        let arriba = px(64);
        let mut y = arriba + px(8) - self.desplazado;

        l.texto("Tu sonido o vídeo", 13, false, TENUE, rect(px(M), y, util, px(20)), LINEA);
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
        y += px(50);
        let t = "Si es corto se repite, y al minuto se para. Pulsa «Entendido» en el aviso para pararlo antes.";
        l.texto(t, 13, false, TENUE, rect(px(M), y, util, px(38)), DT_WORDBREAK);
        y += px(54);

        l.texto("Incluidas", 13, false, TENUE, rect(px(M), y, util, px(20)), LINEA);
        y += px(24);
        y = self.fila_alarma(l, y, nombre(""), None, "");
        for (ruta, nombre) in sonido::de_windows() {
            y = self.fila_alarma(l, y, nombre, None, ruta);
        }
        self.cabecera(l, "Elige la alarma", arriba, Pantalla::Limite);
        self.medir_lista(l, arriba, y + px(8));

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

    // ------------------------------------------------------------- Teclado

    fn mover_foco(&mut self, atras: bool) {
        // Las flechas de los relojes se saltan: para eso están las del teclado.
        let paradas = self.zonas.iter().map(|(_, a)| a).filter(|a| !matches!(a, Accion::Mover(..)));
        let paradas: Vec<Accion> = paradas.cloned().collect();
        let n = paradas.len();
        if n == 0 {
            return;
        }
        let actual = self.campo.map(|(c, p)| Accion::Escribir(c, p)).or(self.foco.take());
        let i = actual.and_then(|f| paradas.iter().position(|a| *a == f));
        let i = match (i, atras) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        // Llegar a un reloj ya es ponerse a escribir en él.
        if let Accion::Escribir(c, p) = paradas[i] {
            self.escribir_en(Some((c, p)));
        } else {
            self.escribir_en(None);
            self.foco = Some(paradas[i].clone());
        }
    }

    /// Devuelve true si hay que cerrar la ventana.
    fn tecla(&mut self, t: u16, mayus: bool) -> bool {
        match t {
            VK_ESCAPE if self.campo.is_some() => self.escribir_en(None),
            VK_ESCAPE => match self.pantalla {
                Pantalla::Hoy => return true,
                Pantalla::Elegir | Pantalla::Historial | Pantalla::Contador => self.hacer(Accion::Ir(Pantalla::Hoy)),
                Pantalla::Limite => self.hacer(Accion::Ir(self.anterior)),
                Pantalla::Alarma => self.hacer(Accion::Listo),
            },
            VK_TAB => self.mover_foco(mayus),
            VK_RETURN => {
                let principal = match self.pantalla {
                    Pantalla::Hoy => Some(Accion::Ir(Pantalla::Elegir)),
                    Pantalla::Elegir => (!self.elegidas.is_empty()).then_some(Accion::Continuar),
                    Pantalla::Limite => Some(Accion::Guardar),
                    Pantalla::Alarma => Some(Accion::Listo),
                    Pantalla::Historial | Pantalla::Contador => None,
                };
                if let Some(a) = self.foco.clone().or(principal) {
                    self.hacer(a);
                }
            }
            VK_LEFT | VK_RIGHT if self.pantalla == Pantalla::Limite => {
                let cual = self.campo.map_or(Cual::Limite, |(c, _)| c);
                self.escribir_en(Some((cual, if t == VK_LEFT { Parte::Horas } else { Parte::Minutos })));
            }
            VK_LEFT | VK_RIGHT if self.pantalla == Pantalla::Historial => {
                let paso = if self.por_semana { 7 } else { 1 };
                self.ver_dia(self.dia + if t == VK_RIGHT { paso } else { -paso }, self.por_semana);
            }
            VK_UP | VK_DOWN if self.campo.is_some() => {
                if let Some((cual, parte)) = self.campo {
                    self.hacer(Accion::Mover(cual, parte, t == VK_UP));
                }
            }
            VK_UP => self.desplazar(-px(48)),
            VK_DOWN => self.desplazar(px(48)),
            VK_PRIOR => self.desplazar(-px(400)),
            VK_NEXT => self.desplazar(px(400)),
            VK_BACK if self.campo.is_some() => {
                if let Some((cual, parte)) = self.campo {
                    self.relojes[cual as usize].borrar(parte);
                }
            }
            VK_BACK if self.pantalla == Pantalla::Elegir => {
                self.buscar.pop();
                self.desplazado = 0;
            }
            _ => {}
        }
        false
    }

    fn letra(&mut self, c: u32) {
        if let Some(c) = char::from_u32(c).filter(|c| !c.is_control()) {
            if self.pantalla == Pantalla::Elegir && self.buscar.chars().count() < 40 {
                self.buscar.push(c);
                self.desplazado = 0;
            }
            if self.pantalla == Pantalla::Limite {
                // Empezar a teclear un número ya es escribir el límite, por las horas.
                let (cual, parte) = self.campo.unwrap_or((Cual::Limite, Parte::Horas));
                if let Some(cifra) = c.to_digit(10) {
                    self.foco = None;
                    self.campo = Some((cual, self.relojes[cual as usize].teclear(parte, cifra)));
                } else if matches!(c, ':' | '.' | ',' | 'h' | 'H') && self.campo.is_some() {
                    self.escribir_en(Some((cual, Parte::Minutos)));
                }
            }
        }
    }

    /// Rueda o panel táctil. Los táctiles mandan giros muy pequeños: lo que no llega
    /// a un píxel se guarda para el siguiente.
    fn girar(&mut self, giro: i32) {
        self.giro -= giro * px(96);
        let dy = self.giro / 120;
        self.giro -= dy * 120;
        self.desplazar(dy);
    }

    fn desplazar(&mut self, dy: i32) {
        self.desplazado = (self.desplazado + dy).clamp(0, self.sobra);
    }
}

fn abrir_luego(que: usize) {
    // SAFETY: la ventana es de este hilo; el mensaje se atiende después de esta acción.
    unsafe { PostMessageW(VENTANA.get(), MSG_ABRIR, que, 0) };
}

/// La ventana de Windows para elegir un archivo.
fn pedir_archivo(hwnd: HWND) -> Option<String> {
    let tipos = |v: &[&str]| v.iter().map(|t| format!("*.{t}")).collect::<Vec<_>>().join(";");
    let (sonidos, videos) = (tipos(&SONIDOS), tipos(&VIDEOS));
    // Parejas de nombre y tipos, cada una acabada en cero, y otro cero al final.
    let filtro = w(&format!("Sonidos y vídeos\0{sonidos};{videos}\0Sonidos\0{sonidos}\0Vídeos\0{videos}\0"));
    let titulo = w("Elige un sonido o un vídeo");
    let mut ruta = [0u16; 1024];
    // SAFETY: estructura con su tamaño puesto; los textos viven durante la llamada.
    unsafe {
        let mut o = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd,
            lpstrFilter: filtro.as_ptr(),
            lpstrFile: ruta.as_mut_ptr(),
            nMaxFile: ruta.len() as u32,
            lpstrTitle: titulo.as_ptr(),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
            ..std::mem::zeroed()
        };
        (GetOpenFileNameW(&mut o) != 0).then(|| texto_de(&ruta))
    }
}

/// Enseña el aviso tal como saldrá, con la alarma elegida.
fn probar_aviso() {
    let datos = con(|p| {
        let clave = p.elegidas.first()?.clone();
        let ficha = p.catalogo.iter().find(|(c, _)| *c == clave).map(|(_, f)| (f.nombre.clone(), f.icono.clone()));
        let ficha = ficha.or_else(|| con_registro(|r| r.apps.get(&clave).map(|a| (a.nombre.clone(), a.icono.clone())))?);
        Some((ficha?, p.suena.clone()))
    });
    if let Some((app, suena)) = datos.flatten() {
        let titulo = format!("Se acabó tu tiempo de {}", app.0);
        aviso::alarma(Some(app), &titulo, "Esto es una prueba: así te avisará al llegar al límite.", ROJO, 15, &suena);
    }
}

fn ancho_de(hwnd: HWND) -> i32 {
    // SAFETY: `r` es una salida válida.
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        r.right
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let l = Lienzo::nuevo(hwnd);
            con(|p| p.pintar(&l));
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            let ancho = ancho_de(hwnd);
            let cambia = con(|p| {
                let mirar = |p: &Panel| (p.encima(), p.raton.map(|r| (p.en_barra(ancho, r), p.circulo.en(r))));
                let antes = mirar(p);
                p.raton = Some(punto(lp));
                p.arrastrar(punto(lp).1);
                p.agarre.is_some() || antes != mirar(p)
            });
            if cambia != Some(true) {
                return 0;
            }
        }
        WM_MOUSELEAVE => {
            con(|p| p.raton = None);
        }
        WM_LBUTTONDOWN => {
            let ancho = ancho_de(hwnd);
            if con(|p| p.pulsar(ancho, punto(lp))) == Some(true) {
                SetCapture(hwnd); // para seguir arrastrando aunque el ratón se salga
            }
        }
        WM_LBUTTONUP => {
            con(|p| p.soltar(punto(lp)));
            ReleaseCapture();
        }
        WM_CAPTURECHANGED => {
            con(|p| p.agarre = None);
        }
        WM_MOUSEWHEEL => {
            let giro = i32::from((wp >> 16) as i16);
            con(|p| p.girar(giro));
        }
        WM_KEYDOWN => {
            let mayus = GetKeyState(VK_SHIFT.into()) < 0;
            if con(|p| p.tecla(wp as u16, mayus)) == Some(true) {
                DestroyWindow(hwnd);
                return 0;
            }
        }
        WM_CHAR => {
            con(|p| p.letra(wp as u32));
        }
        MSG_ABRIR => {
            if wp == ABRIR_ARCHIVO {
                let Some(ruta) = pedir_archivo(hwnd) else { return 0 };
                con(|p| {
                    p.suena = ruta.clone();
                    p.poner_propia(ruta);
                });
            }
            probar_aviso();
        }
        WM_DESTROY => {
            con(|p| p.ir(Pantalla::Hoy)); // por si se estaba probando una alarma
            VENTANA.set(NADIE);
            PANEL.set(None);
            return 0;
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
    0
}
