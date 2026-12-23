//! La ventana principal: el menú a la izquierda y, a la derecha, la sección elegida. En
//! `panel/` está lo que enseña cada una.
//! Cada cosa pulsable se apunta en `zonas` al pintarla.

mod ajustes;
mod circulo;
mod contador;
mod historial;
mod hoy;
mod limite;
mod limites;
mod menu;

use super::{
    apps,
    apps::Ficha,
    aviso,
    contador::{con_registro, guardar, lugar, poner_en, punto, recordar_ventana, ver, ventana_guardada, Lugar},
    estilo_moderno, inicio, instancia,
    pintar::*,
    procesos::texto_de,
    px, registrar_clase, sonido, w, NADIE,
};
use bienestar::{
    alarma::{es_propia, SONIDOS, VIDEOS},
    datos::Ventana,
    registro::{duracion, App, Limite, Modo},
    reloj::{Parte, Reloj},
    sitio::Sitio,
};
use circulo::Circulo;
use menu::SECCIONES;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    path::Path,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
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
const ESTILO: u32 = WS_OVERLAPPEDWINDOW;
/// Lo que mide por dentro la primera vez que se abre, y lo menos que puede medir.
const TAMANO: (i32, i32) = (1000, 700);
const MINIMO: (i32, i32) = (500, 480);
/// Lo más que se estira el contenido, y desde qué ancho va en dos columnas.
const TOPE: i32 = 1000;
const DOS_COLUMNAS: i32 = 740;
/// Lo que mide la primera de las dos, y lo que las separa.
const PRIMERA: i32 = 300;
const HUECO: i32 = 40;
/// Margen a los lados, y alto de la cabecera y de la barra de abajo.
const M: i32 = 24;
const ARRIBA: i32 = 64;
const PIE: i32 = 76;
const LINEA: u32 = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;

/// Elegir un archivo y probar el aviso abren otras ventanas. Se hacen al recibir este
/// mensaje, cuando PANEL ya no está prestado.
const MSG_ABRIR: u32 = WM_APP + 1;
const ABRIR_ARCHIVO: usize = 0;
const ABRIR_PRUEBA: usize = 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Pantalla {
    // Las secciones del menú.
    Hoy,
    Historial,
    Limites,
    Contador,
    Ajustes,
    // Las que se abren desde ellas.
    Elegir,
    Limite,
    Alarma,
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
    /// A la pantalla de la que se vino.
    Volver,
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
    /// Lo que ocupa el menú.
    menu: i32,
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
    /// La huella de lo que se ve.
    pintado: u64,
}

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

/// La vuelve a pintar si lo que enseña ha cambiado con el tiempo: se llama cada segundo.
pub fn poner_al_dia() {
    let v = VENTANA.get();
    // SAFETY: igual que en `refrescar`.
    if v.is_null() || unsafe { IsIconic(v) } != 0 {
        return;
    }
    let mut l = Lienzo::ensayo(v);
    let cambia = con(|p| {
        p.pintar(&mut l);
        l.huella() != p.pintado
    });
    if cambia == Some(true) {
        refrescar();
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

/// Lo que mide la ventana entera para que por dentro mida esto.
fn con_marco((ancho, alto): (i32, i32)) -> (i32, i32) {
    let mut r = rect(0, 0, px(ancho), px(alto));
    // SAFETY: `r` vive durante la llamada.
    unsafe { AdjustWindowRectEx(&mut r, ESTILO, 0, 0) };
    (r.right - r.left, r.bottom - r.top)
}

pub fn abrir() {
    if !VENTANA.get().is_null() {
        // SAFETY: igual que en `refrescar`.
        unsafe {
            if IsIconic(VENTANA.get()) != 0 {
                ShowWindow(VENTANA.get(), SW_RESTORE);
            }
        }
        al_frente(VENTANA.get());
        return;
    }
    let (clase, titulo) = (w(CLASE), w("Bienestar"));
    // SAFETY: cadenas válidas, salidas válidas y ventana propia.
    unsafe {
        let mut z: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut z).cast(), 0);
        let (ancho, alto) = con_marco(TAMANO);
        let (ancho, alto) = (ancho.min(z.right - z.left - px(16)), alto.min(z.bottom - z.top - px(16)));
        let v = CreateWindowExW(
            0,
            clase.as_ptr(),
            titulo.as_ptr(),
            ESTILO,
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
        let como = colocar(v);
        PANEL.set(Some(Panel {
            menu: 0,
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
            con_windows: inicio::activado(),
            pintado: 0,
        }));
        VENTANA.set(v);
        ShowWindow(v, como);
        al_frente(v);
    }
}

/// La pone donde y como se dejó. Si eso ya no está a la vista, Windows la acerca. Devuelve
/// cómo hay que enseñarla.
fn colocar(v: HWND) -> SHOW_WINDOW_CMD {
    let Some(Ventana { bordes: [left, top, right, bottom], maximizada }) = ventana_guardada() else { return SW_SHOW };
    // SAFETY: estructura con su tamaño puesto; la ventana sigue sin verse.
    unsafe {
        let p = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            showCmd: SW_HIDE as u32,
            rcNormalPosition: RECT { left, top, right, bottom },
            ..std::mem::zeroed()
        };
        SetWindowPlacement(v, &p);
    }
    if maximizada { SW_SHOWMAXIMIZED } else { SW_SHOW }
}

/// Apunta cómo está, para la próxima vez.
fn recordar(v: HWND) {
    if v != VENTANA.get() {
        return; // todavía se está creando
    }
    // SAFETY: estructura con su tamaño puesto.
    let p = unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..std::mem::zeroed() };
        GetWindowPlacement(v, &mut p);
        p
    };
    if p.showCmd != SW_SHOWMINIMIZED as u32 {
        let r = p.rcNormalPosition;
        let bordes = [r.left, r.top, r.right, r.bottom];
        recordar_ventana(Ventana { bordes, maximizada: p.showCmd == SW_SHOWMAXIMIZED as u32 });
    }
}

/// La abre en una sección concreta.
pub fn abrir_en(p: Pantalla) {
    abrir();
    con(|x| x.hacer(Accion::Ir(p)));
    refrescar();
}

fn con<R>(f: impl FnOnce(&mut Panel) -> R) -> Option<R> {
    PANEL.with(|p| p.try_borrow_mut().ok()?.as_mut().map(f))
}

fn dentro(r: &RECT, (x, y): (i32, i32)) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// De la franja donde se pinta a la ventana, que es donde está el ratón.
fn en_ventana(l: &Lienzo, r: RECT) -> RECT {
    RECT { left: r.left + l.x, right: r.right + l.x, ..r }
}

/// El contenido en dos columnas, si caben: la primera se queda quieta y la segunda se
/// desplaza. Si no, van una debajo de otra y se mueve todo.
struct Columnas {
    entera: (i32, i32),
    dos: Option<[(i32, i32); 2]>,
    desplazado: i32,
}

impl Columnas {
    /// `primera` es lo que mide la de la izquierda. Cada una lleva sus márgenes, así que
    /// dentro se pinta igual que cuando solo hay una.
    fn nuevas(l: &Lienzo, primera: i32, desplazado: i32) -> Columnas {
        let aparte = primera + px(HUECO);
        let dos = [(l.x, primera + 2 * px(M)), (l.x + aparte, l.ancho - aparte)];
        Columnas { entera: (l.x, l.ancho), dos: (l.ancho >= px(DOS_COLUMNAS)).then_some(dos), desplazado }
    }

    /// Se pone con la primera. Devuelve a qué altura empieza.
    fn primera(&self, l: &mut Lienzo) -> i32 {
        let Some([una, _]) = self.dos else { return px(ARRIBA + 4) - self.desplazado };
        l.franja(una);
        px(ARRIBA + 4)
    }

    /// Pasa a la segunda. `y` es donde seguiría si solo hubiera una.
    fn segunda(&self, l: &mut Lienzo, y: i32) -> i32 {
        let Some([_, otra]) = self.dos else { return y };
        l.franja(otra);
        px(ARRIBA + 4) - self.desplazado
    }

    fn acabar(&self, l: &mut Lienzo) {
        l.franja(self.entera);
    }
}

/// Un párrafo pequeño. Devuelve dónde empieza el siguiente.
fn nota(l: &Lienzo, y: i32, t: &str, color: u32) -> i32 {
    let util = l.ancho - 2 * px(M);
    let r = texto(l.dc, t, 13, false, color, rect(px(M), y, util, 0), DT_WORDBREAK | DT_CALCRECT);
    l.texto(t, 13, false, color, rect(px(M), y, util, r.bottom - r.top), DT_WORDBREAK);
    r.bottom + px(6)
}

impl Panel {
    /// La sección del menú en la que se está.
    fn seccion(&self) -> Pantalla {
        let p = if matches!(self.pantalla, Pantalla::Limite | Pantalla::Alarma) { self.anterior } else { self.pantalla };
        if p == Pantalla::Elegir { Pantalla::Limites } else { p }
    }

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
                match p {
                    Pantalla::Historial => self.ver_dia(con_registro(|r| r.dias().1).unwrap_or(0), false),
                    Pantalla::Elegir => self.empezar_a_elegir(),
                    // Se puede haber cambiado en la Configuración de Windows.
                    Pantalla::Ajustes => self.con_windows = inicio::activado(),
                    _ => {}
                }
                self.ir(p);
            }
            Accion::Volver => self.ir(match self.pantalla {
                Pantalla::Limite => self.anterior,
                Pantalla::Alarma => Pantalla::Limite,
                _ => self.seccion(),
            }),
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
        if esperan.unwrap_or(0) > 0 {
            let t = "Hoy el límite ya está en marcha, así que este cambio lo afloja y entra a las 00:00.";
            aviso::mostrar(None, "Guardado para mañana", t, TEXTO, 8);
        }
        self.ir(self.seccion());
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
        let r = en_ventana(l, r);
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

    /// Una opción con su interruptor. Devuelve dónde acaba.
    fn fila_interruptor(&mut self, l: &Lienzo, y: i32, titulo: &str, detalle: &str, si: bool, a: Accion) -> i32 {
        let r = rect(px(M - 12), y, l.ancho - 2 * px(M - 12), px(if detalle.is_empty() { 48 } else { 60 }));
        if self.zona(l, r, 8, a) {
            l.redondo(r, 8, SUPERFICIE);
        }
        let boton = rect(l.ancho - px(M + 40), (r.top + r.bottom - px(20)) / 2, px(40), px(20));
        let bola = |x| rect(boton.left + px(x), boton.top + px(4), px(12), px(12));
        if si {
            l.redondo(boton, 10, ACENTO);
            l.redondo(bola(24), 6, FONDO);
        } else {
            l.contorno(boton, 10, 2, TENUE);
            l.redondo(bola(4), 6, TENUE);
        }
        let dentro = RECT { left: px(M), right: boton.left - px(16), ..r };
        if detalle.is_empty() {
            l.texto(titulo, 14, true, TEXTO, dentro, LINEA);
        } else {
            l.texto(titulo, 14, true, TEXTO, RECT { top: y + px(10), bottom: y + px(30), ..dentro }, LINEA);
            l.texto(detalle, 13, false, TENUE, RECT { top: y + px(31), bottom: y + px(49), ..dentro }, LINEA);
        }
        r.bottom
    }

    /// El título, con flecha para volver si la pantalla sale de otra. Tapa lo que se haya
    /// desplazado por debajo.
    fn cabecera(&mut self, l: &Lienzo, t: &str, alto: i32) {
        l.rellenar(rect(0, 0, l.ancho, alto), FONDO);
        self.tapar(0, alto);
        let mut x = px(M);
        if self.pantalla != self.seccion() {
            let r = rect(px(M - 8), px(16), px(36), px(36));
            if self.zona(l, r, 8, Accion::Volver) {
                l.redondo(r, 8, SUPERFICIE);
            }
            let f = rect(r.left + px(8), r.top + px(8), px(20), px(20));
            l.trazos(f, &[((12.5, 4.0), (6.5, 10.0)), ((6.5, 10.0), (12.5, 16.0))], TEXTO);
            x = r.right + px(8);
        }
        l.texto(t, 20, true, TEXTO, rect(x, px(16), l.ancho - x - px(M), px(36)), LINEA);
    }

    /// La barra de abajo, de lado a lado. Devuelve dónde van sus botones.
    fn pie(&mut self, l: &Lienzo) -> i32 {
        let y = l.alto - px(PIE);
        let r = rect(self.menu - l.x, y, l.entero - self.menu, px(PIE));
        l.rellenar(r, FONDO);
        l.rellenar(RECT { bottom: y + 1, ..r }, BORDE);
        self.tapar(y, l.alto);
        y + px(19)
    }

    /// Solo la llevan las pantallas donde se elige algo.
    fn alto_pie(&self) -> i32 {
        if self.pantalla == self.seccion() { 0 } else { px(PIE) }
    }

    /// Lo que quede debajo de la cabecera o del pie no se puede pulsar, ni se llega a ello con el
    /// teclado. El menú no cuenta.
    fn tapar(&mut self, desde: i32, hasta: i32) {
        let menu = self.menu;
        for (r, _) in self.zonas.iter_mut().filter(|(r, _)| r.left >= menu) {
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
        let activa = self.agarre.is_some() || self.raton.is_some_and(|p| self.en_barra(l.entero, p));
        let (ancho, color) = if activa { (px(8), TENUE) } else { (px(4), BORDE) };
        // Va en el borde de la ventana, aunque el contenido no llegue hasta ahí.
        l.redondo(rect(l.entero - l.x - ancho - px(3), y + px(3), ancho, largo - px(6)), 4, color);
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

    fn pintar(&mut self, l: &mut Lienzo) {
        self.zonas.clear();
        self.circulo = Circulo::default();
        self.menu = self.pintar_menu(l);
        // Si sobra sitio, el contenido se queda en el centro sin estirarse más.
        let hueco = l.entero - self.menu;
        let ancho = hueco.min(px(TOPE));
        l.franja((self.menu + (hueco - ancho) / 2, ancho));
        match self.pantalla {
            Pantalla::Hoy => self.pintar_hoy(l),
            Pantalla::Historial => self.pintar_historial(l),
            Pantalla::Limites => self.pintar_limites(l),
            Pantalla::Contador => self.pintar_contador(l),
            Pantalla::Ajustes => self.pintar_ajustes(l),
            Pantalla::Elegir => self.pintar_elegir(l),
            Pantalla::Limite => self.pintar_limite(l),
            Pantalla::Alarma => self.pintar_alarma(l),
        }
        self.tapar(l.alto, l.alto); // lo que se sale por abajo no se ve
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

    /// Con el teclado en el menú, las flechas pasan de una sección a otra. Devuelve si lo está.
    fn mover_en_menu(&mut self, abajo: bool) -> bool {
        let n = SECCIONES.len();
        let Some(i) = SECCIONES.iter().position(|(p, _)| self.foco == Some(Accion::Ir(*p))) else { return false };
        self.foco = Some(Accion::Ir(SECCIONES[(i + if abajo { 1 } else { n - 1 }) % n].0));
        true
    }

    /// Devuelve true si hay que cerrar la ventana.
    fn tecla(&mut self, t: u16, mayus: bool) -> bool {
        match t {
            VK_ESCAPE if self.campo.is_some() => self.escribir_en(None),
            VK_ESCAPE if self.pantalla == Pantalla::Hoy => return true,
            VK_ESCAPE if self.pantalla == self.seccion() => self.hacer(Accion::Ir(Pantalla::Hoy)),
            VK_ESCAPE => self.hacer(Accion::Volver),
            VK_TAB => self.mover_foco(mayus),
            VK_RETURN => {
                let principal = match self.pantalla {
                    Pantalla::Limites => Some(Accion::Ir(Pantalla::Elegir)),
                    Pantalla::Elegir => (!self.elegidas.is_empty()).then_some(Accion::Continuar),
                    Pantalla::Limite => Some(Accion::Guardar),
                    Pantalla::Alarma => Some(Accion::Listo),
                    _ => None,
                };
                if let Some(a) = self.foco.clone().or(principal) {
                    self.hacer(a.clone());
                    if SECCIONES.iter().any(|(p, _)| a == Accion::Ir(*p)) {
                        self.foco = Some(a); // el teclado se queda en el menú
                    }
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
            VK_UP | VK_DOWN if self.mover_en_menu(t == VK_DOWN) => {}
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
            let mut l = Lienzo::nuevo(hwnd);
            con(|p| {
                p.pintar(&mut l);
                p.pintado = l.huella();
            });
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_GETMINMAXINFO => {
            let (x, y) = con_marco(MINIMO);
            (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x, y };
            return 0;
        }
        WM_MOVE => {
            recordar(hwnd);
            return 0;
        }
        WM_SIZE => recordar(hwnd),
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
