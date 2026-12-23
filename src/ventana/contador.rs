//! El contador flotante, el icono junto al reloj y el bucle principal.

use super::{
    apps, aviso, estilo_moderno, icono, inicio, instancia, panel, panel::Pantalla, paquete, pintar::*, procesos, procesos::Frente,
    px, registrar_clase, sonido, w, NADIE,
};
use bienestar::{
    datos::{traer, Datos, Ventana},
    fechas::dia_de,
    registro::{duracion, minutos_hasta, App, Modo, Registro, Suceso, Tono, LOL},
    sitio::Sitio,
};
use std::{cell::RefCell, sync::OnceLock, time::{Instant, SystemTime}};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        GetMonitorInfoW, InvalidateRect, MonitorFromRect, DT_BOTTOM, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, MONITORINFO,
        MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY,
    },
    System::{SystemInformation::GetLocalTime, Threading::CreateMutexW},
    UI::{
        Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
        Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW},
        WindowsAndMessaging::*,
    },
};

pub const CLASE: &str = "Bienestar.Contador";
const ANCHO: i32 = 220;
const ALTO: i32 = 104;
/// Hueco entre el contador y el borde de la pantalla en los sitios fijos.
const MARGEN: i32 = 16;

const MSG_BANDEJA: u32 = WM_APP + 1;
/// Pide enseñar la ventana; con wParam 1, en el historial.
pub const MSG_MOSTRAR: u32 = WM_APP + 2;
const MENU_PANEL: usize = 1;
const MENU_HISTORIAL: usize = 2;
const MENU_MOSTRAR: usize = 3;
const MENU_SITIO: usize = 4;
const MENU_SALIR: usize = 5;

struct Estado {
    hwnd: HWND,
    r: Registro,
    datos: Datos,
    reloj: Instant,
    pasos: u32,
    /// Punto del contador por el que se está arrastrando.
    agarre: Option<(i32, i32)>,
    moderno: bool,
    /// App que se está intentando pausar y cuántas veces seguidas.
    intentos: (String, u32),
    /// Lo que dice el icono junto al reloj, si ya está puesto.
    rotulo: String,
    /// La huella de lo que se ve en el contador.
    pintado: u64,
}

thread_local!(static ESTADO: RefCell<Option<Estado>> = const { RefCell::new(None) });

/// Acceso corto al estado. Dentro de `f` no se llama a nada que pueda volver a
/// entrar en `proc`; si aun así pasara, devuelve None en vez de fallar.
fn con<R>(f: impl FnOnce(&mut Estado) -> R) -> Option<R> {
    ESTADO.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn con_registro<R>(f: impl FnOnce(&mut Registro) -> R) -> Option<R> {
    con(|e| f(&mut e.r))
}

pub fn guardar() {
    // Si el disco falla no hay nada útil que hacer: se reintenta en 15 segundos.
    con(|e| e.datos.guardar(&mut e.r).ok());
}

pub fn dia_actual() -> i64 {
    // SAFETY: `t` es una salida válida.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    dia_de(t.wYear.into(), t.wMonth.into(), t.wDay.into())
}

pub fn ejecutar() {
    let (clase, mutex) = (w(CLASE), w("Bienestar.Unico"));
    // SAFETY: cadenas válidas; el mutex se deja abierto a propósito hasta salir.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, mutex.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let otra = FindWindowW(clase.as_ptr(), std::ptr::null());
            // Si Windows abre las dos al encender, se queda la instalada.
            let sobra = paquete::la_abre_windows() && !paquete::instalada();
            if sobra || !procesos::relevar(otra) {
                if !paquete::la_abre_windows() {
                    // Ya estaba abierta: que se enseñe la que hay.
                    AllowSetForegroundWindow(ASFW_ANY);
                    PostMessageW(otra, MSG_MOSTRAR, paquete::pide_historial().into(), 0);
                }
                return;
            }
        }
    }

    let traidos = paquete::instalada() && traer(&paquete::carpeta_suelta(), paquete::carpeta()).unwrap_or(false);
    let (mut datos, r, primera_vez) = Datos::cargar(paquete::carpeta().into());
    let (x, y) = colocar(&datos);
    if datos.sitio.is_some() {
        datos.posicion = Some((x, y));
    }
    let oculto = datos.oculto;
    apps::iniciar();
    inicio::revisar(traidos);
    paquete::volver_al_actualizarse();
    registrar_clase(CLASE, Some(proc), CS_DBLCLKS);
    aviso::registrar();
    panel::registrar();

    // SAFETY: la clase está registrada, y la ventana y los mensajes son de este hilo.
    unsafe {
        let titulo = w("Bienestar - contador");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            clase.as_ptr(),
            titulo.as_ptr(),
            WS_POPUP,
            x,
            y,
            px(ANCHO),
            px(ALTO),
            NADIE,
            std::ptr::null_mut(),
            instancia(),
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        let moderno = estilo_moderno(hwnd);
        let intentos = (String::new(), 0);
        let (rotulo, pintado) = (String::new(), 0);
        ESTADO.set(Some(Estado { hwnd, r, datos, reloj: Instant::now(), pasos: 0, agarre: None, moderno, intentos, rotulo, pintado }));
        SetTimer(hwnd, 1, 1000, None);
        paso(hwnd);
        if !oculto {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        if paquete::pide_historial() {
            panel::abrir_en(Pantalla::Historial);
        } else if primera_vez || !paquete::la_abre_windows() {
            panel::abrir();
        }

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, NADIE, 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

// ------------------------------------------------------------------ Dónde va

/// La pantalla donde está un rectángulo, o la principal si está fuera de todas: entera y
/// sin la barra de tareas.
fn pantalla_de(r: &RECT) -> (RECT, RECT) {
    // SAFETY: `r` vive durante la llamada y la salida lleva su tamaño.
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTOPRIMARY), &mut m);
        (m.rcMonitor, m.rcWork)
    }
}

/// Lo que ocupa el contador en un sitio fijo.
fn hueco(s: Sitio, libre: &RECT) -> RECT {
    let tam = (px(ANCHO), px(ALTO));
    let (x, y) = s.en([libre.left, libre.top, libre.right, libre.bottom], tam, px(MARGEN));
    rect(x, y, tam.0, tam.1)
}

/// Dónde toca ponerlo: en su sitio fijo, dentro de la pantalla donde estaba, o donde se
/// dejó al arrastrarlo si eso sigue a la vista.
fn colocar(d: &Datos) -> (i32, i32) {
    let (x, y) = d.posicion.unwrap_or_default();
    let centro = rect(x + px(ANCHO) / 2, y + px(ALTO) / 2, 1, 1);
    // SAFETY: `centro` vive durante la llamada.
    let a_la_vista = unsafe { !MonitorFromRect(&centro, MONITOR_DEFAULTTONULL).is_null() };
    if d.sitio.is_none() && a_la_vista {
        return (x, y);
    }
    let r = hueco(d.sitio.unwrap_or_default(), &pantalla_de(&centro).1);
    (r.left, r.top)
}

/// Lo lleva a donde le toca; también cuando cambia la pantalla.
fn recolocar() {
    let Some((hwnd, (x, y))) = con(|e| (e.hwnd, colocar(&e.datos))) else { return };
    // SAFETY: ventana propia.
    unsafe { SetWindowPos(hwnd, NADIE, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    con(|e| {
        if e.datos.sitio.is_some() {
            e.datos.posicion = Some((x, y));
        }
    });
}

/// Pone el contador en un sitio fijo y lo enseña.
pub fn poner_en(s: Sitio) {
    con(|e| e.datos.sitio = Some(s));
    recolocar();
    ver(true);
}

/// Enseña el contador o lo quita. Sin él, todo sigue igual en segundo plano.
pub fn ver(si: bool) {
    let hwnd = con(|e| {
        e.datos.oculto = !si;
        e.hwnd
    });
    if let Some(hwnd) = hwnd {
        // SAFETY: ventana propia.
        unsafe { ShowWindow(hwnd, if si { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        guardar();
    }
}

/// Cómo está colocado el contador, para enseñarlo en la ventana principal.
pub struct Lugar {
    pub visible: bool,
    pub sitio: Option<Sitio>,
    /// La pantalla donde está: entera y sin la barra de tareas.
    pub pantalla: RECT,
    pub libre: RECT,
    pub contador: RECT,
}

impl Lugar {
    /// Lo que ocuparía en otro sitio.
    pub fn en(&self, s: Sitio) -> RECT {
        hueco(s, &self.libre)
    }
}

pub fn lugar() -> Option<Lugar> {
    let (hwnd, visible, sitio) = con(|e| (e.hwnd, !e.datos.oculto, e.datos.sitio))?;
    // SAFETY: `r` es una salida válida.
    let contador = unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        r
    };
    let (pantalla, libre) = pantalla_de(&contador);
    Some(Lugar { visible, sitio, pantalla, libre, contador })
}

/// Cómo se dejó la ventana principal.
pub fn ventana_guardada() -> Option<Ventana> {
    con(|e| e.datos.ventana).flatten()
}

pub fn recordar_ventana(v: Ventana) {
    con(|e| e.datos.ventana = Some(v));
}

// ----------------------------------------------------------------- Cada segundo

/// Apunta una app la primera vez que se ve, con su nombre y su icono.
fn conocer(f: &Frente) {
    let falta = con(|e| e.r.apps.get(&f.clave).is_none_or(|a| a.icono.is_empty())).unwrap_or(false);
    if !falta {
        return;
    }
    let ruta = if f.es_partida_lol() { None } else { f.ruta() }.unwrap_or_default();
    let nombre = if f.clave == LOL { "League of Legends".into() } else { f.nombre(&ruta) };
    con(|e| {
        let a = e.r.apps.entry(f.clave.clone()).or_insert_with(|| App { nombre, ..App::default() });
        a.icono = ruta;
    });
}

/// Se ejecuta una vez por segundo, todo el día: lo que cuesta solo se hace si hace falta.
fn paso(hwnd: HWND) {
    let con_lol = con(|e| e.r.apps.get(LOL).is_some_and(|a| a.limite.is_some())).unwrap_or(false);
    let (lol, frente) = procesos::mirar(con_lol);
    if let Some(f) = &frente {
        conocer(f);
    }
    let dia = dia_actual();
    let ahora = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let sucesos = con(|e| {
        let dt = e.reloj.elapsed().as_secs_f64();
        e.reloj = Instant::now();
        let clave = frente.as_ref().map(|f| f.clave.as_str());
        let s = e.r.avanzar(dia, ahora, dt, clave, lol);
        if !s.iter().any(|(c, x)| *x == Suceso::Pausar && *c == e.intentos.0) {
            e.intentos = (String::new(), 0);
        }
        e.pasos += 1;
        s
    })
    .unwrap_or_default();
    if !sucesos.is_empty() || con(|e| e.pasos % 15 == 0) == Some(true) {
        guardar();
    }
    for (clave, s) in sucesos {
        atender(&clave, s, frente.as_ref());
    }
    rotular(hwnd);
    panel::poner_al_dia();
    if con(|e| !e.datos.oculto) == Some(true) {
        let l = Lienzo::ensayo(hwnd);
        pintar_contador(&l);
        if con(|e| e.pintado) != Some(l.huella()) {
            // SAFETY: ventana propia.
            unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
        }
    }
}

/// Lo que enseña un aviso de la app de la que habla.
fn de(a: &App) -> (String, String) {
    (a.nombre.clone(), a.icono.clone())
}

fn atender(clave: &str, s: Suceso, frente: Option<&Frente>) {
    let Some(Some((app, partida))) = con(|e| Some((e.r.apps.get(clave)?.clone(), e.r.lol.partida))) else { return };
    let Some(l) = app.limite else { return };
    let (n, limite) = (&app.nombre, duracion(f64::from(l.minutos) * 60.0));
    let descanso = format!("Después toca un descanso de {}.", duracion(f64::from(l.pausa) * 60.0));
    let (lol, partida) = (clave == LOL, clave == LOL && partida);
    let se_acabo = |t: String, cuerpo: &str, seg| aviso::alarma(Some(de(&app)), &t, cuerpo, ROJO, seg, &app.suena);
    match s {
        Suceso::Quedan(min) => {
            sonido::suave();
            let cuerpo = match (lol, min) {
                (true, 30) => "Es más o menos lo que dura una partida. Si empiezas otra, que sea la última.",
                (true, 10) if partida && l.modo == Modo::Descanso => "Al acabar esta partida toca descansar.",
                (true, 10) if partida => "Esta es la última por hoy.",
                (true, 10) => "Ya no da para otra partida. Buen momento para dejarlo.",
                _ if l.modo == Modo::Dia => "Después se pausa hasta las 00:00. Ve terminando lo que tengas a medias.",
                _ if l.modo == Modo::Descanso => &descanso,
                _ => "Ve terminando lo que tengas a medias.",
            };
            aviso::mostrar(Some(de(&app)), &format!("Quedan {min} min de {n}"), cuerpo, AMBAR, 12);
        }
        Suceso::LimiteAlcanzado => {
            let sigue = if partida && l.modo != Modo::Alarma {
                "Termina esta partida con calma; al acabar se cierra el cliente."
            } else {
                "Toca parar por hoy."
            };
            se_acabo(format!("Se acabó tu tiempo de {n}"), &format!("Llegaste a {limite}. {sigue}"), 15);
        }
        Suceso::SigueUsando => {
            let cuerpo = format!("Tu límite era {limite}. Toca parar por hoy.");
            se_acabo(format!("Llevas {} de {n}", duracion(app.hoy)), &cuerpo, 15);
        }
        Suceso::EmpiezaMargen => {
            let sigue = if lol { "El cliente se cierra en 1 minuto." } else { "Se pausa en 1 minuto: guarda lo que tengas a medias." };
            se_acabo(format!("Se acabó tu tiempo de {n}"), &format!("Llegaste a {limite}. {sigue}"), 20);
        }
        Suceso::Pausar => pausar(clave, &app, &limite, frente),
    }
}

fn pausar(clave: &str, app: &App, limite: &str, frente: Option<&Frente>) {
    let hecho = if clave == LOL { procesos::cerrar_cliente_lol() } else { frente.is_some_and(Frente::minimizar) };
    let intento = con(|e| {
        if e.intentos.0 != clave {
            e.intentos = (clave.into(), 0);
        }
        e.intentos.1 += 1;
        e.intentos.1
    });
    let n = &app.nombre;
    if intento == Some(1) && hecho {
        let vuelve = con(|e| e.r.apps.get(clave)?.pausada.map(|t| t - e.r.ahora)).flatten();
        let cuerpo = match vuelve {
            Some(s) if app.con_descansos() => format!("Llegaste a {limite}. Podrás volver en {}.", minutos_hasta(s)),
            _ => format!("Llegaste a {limite}. Podrás volver a las 00:00."),
        };
        aviso::mostrar(Some(de(app)), &format!("{n} está en pausa"), &cuerpo, TEXTO, 8);
    } else if intento == Some(4) {
        // Tres segundos después sigue delante: no se deja.
        sonido::alarma();
        let cuerpo = "Windows no me deja pausarla. Suele pasar si se abrió como administrador. Ciérrala tú.";
        aviso::mostrar(Some(de(app)), &format!("Cierra {n}"), cuerpo, ROJO, 20);
    }
}

/// Pone al día lo que dice el icono junto al reloj. Si todavía no está, lo pone: al encender
/// el PC, la barra de tareas puede tardar en aceptarlo.
fn rotular(hwnd: HWND) {
    let nuevo = con(|e| Some(format!("Bienestar: {} hoy", duracion(e.r.total()))).filter(|t| *t != e.rotulo)).flatten();
    let Some(nuevo) = nuevo else { return };
    if bandeja(hwnd, NIM_MODIFY, &nuevo) || bandeja(hwnd, NIM_ADD, &nuevo) {
        con(|e| e.rotulo = nuevo);
    }
}

/// Devuelve si Windows ha podido.
fn bandeja(hwnd: HWND, accion: u32, texto: &str) -> bool {
    // SAFETY: estructura con su tamaño puesto; Windows copia el contenido.
    unsafe {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: MSG_BANDEJA,
            hIcon: icono(),
            ..std::mem::zeroed()
        };
        for (hueco, letra) in d.szTip[..127].iter_mut().zip(texto.encode_utf16()) {
            *hueco = letra;
        }
        Shell_NotifyIconW(accion, &d) != 0
    }
}

fn menu(hwnd: HWND) {
    let Some((puede, visible)) = con(|e| (e.r.puede_salir(), !e.datos.oculto)) else { return };
    // SAFETY: el menú se crea y destruye aquí; las cadenas viven durante las llamadas.
    let elegido = unsafe {
        let salir = if puede { "Salir" } else { "Salir (hay un límite en marcha)" };
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, MENU_PANEL, w("Abrir Bienestar").as_ptr());
        AppendMenuW(m, MF_STRING, MENU_HISTORIAL, w("Ver el historial").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(m, MF_STRING, MENU_MOSTRAR, w(if visible { "Ocultar contador" } else { "Mostrar contador" }).as_ptr());
        AppendMenuW(m, MF_STRING, MENU_SITIO, w("Cambiar de sitio…").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(m, if puede { MF_STRING } else { MF_STRING | MF_GRAYED }, MENU_SALIR, w(salir).as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd); // sin esto el menú no se cierra al hacer clic fuera
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null());
        DestroyMenu(m);
        id as usize
    };
    match elegido {
        MENU_PANEL => panel::abrir(),
        MENU_HISTORIAL => panel::abrir_en(Pantalla::Historial),
        MENU_SITIO => panel::abrir_en(Pantalla::Contador),
        MENU_MOSTRAR => {
            ver(!visible);
            if visible {
                let t = "Bienestar sigue contando en segundo plano. Para volver a verlo, usa su icono junto al reloj de Windows.";
                aviso::mostrar(None, "Contador oculto", t, TEXTO, 10);
            }
        }
        // SAFETY: ventana propia.
        MENU_SALIR => unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        },
        _ => {}
    }
}

/// La app con límite que se está usando; si no hay, el total del día.
fn pintar_contador(l: &Lienzo) {
    con(|e| {
        let (m, linea) = (px(16), DT_SINGLELINE | DT_END_ELLIPSIS);
        let util = l.ancho - 2 * m;
        let clave = if e.r.lol.partida { Some(LOL) } else { e.r.frente.as_deref() };
        let app = clave.and_then(|c| Some((c, e.r.apps.get(c)?))).filter(|(_, a)| a.limite.is_some());

        let titulo = app.map_or("Hoy", |(_, a)| &a.nombre);
        l.texto(titulo, 13, false, TENUE, rect(m, px(11), util, px(18)), linea | DT_VCENTER);

        let grande = duracion(app.map_or(e.r.total(), |(_, a)| a.gastado()));
        let r = rect(m, px(27), util, px(34));
        l.texto(&grande, 24, true, TEXTO, r, linea | DT_BOTTOM);
        let Some((clave, a)) = app else {
            let n = e.r.apps.values().filter(|a| a.limite.is_some()).count();
            let t = match n {
                0 => "Doble clic para poner límites".into(),
                1 => "1 app con límite".into(),
                _ => format!("{n} apps con límite"),
            };
            l.texto(&t, 13, false, TENUE, rect(m, px(68), util, px(20)), linea | DT_VCENTER);
            return;
        };
        let limite = f64::from(a.limite.map_or(0, |l| l.minutos)) * 60.0;
        let x = m + l.medir(&grande, 24, true) + px(7);
        // «1 h 15 min de 1 h 15 min» no cabe: entonces el límite se escribe como en un reloj.
        let mut de = format!("de {}", duracion(limite));
        if l.medir(&de, 13, false) > r.right - x {
            let minutos = limite as i64 / 60;
            de = format!("de {}:{:02} h", minutos / 60, minutos % 60);
        }
        l.texto(&de, 13, false, TENUE, RECT { left: x, bottom: r.bottom - px(4), ..r }, linea | DT_BOTTOM);
        let (estado, tono): (String, Tono) = e.r.estado(clave);
        l.barra(rect(m, px(66), util, px(5)), a.gastado() / limite, color_barra(tono));
        l.texto(&estado, 13, false, color_texto(tono), rect(m, px(75), util, px(20)), linea | DT_VCENTER);
    });
    l.marco(con(|e| e.moderno).unwrap_or(false));
}

fn mensaje_barra_creada() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: cadena válida durante la llamada.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w("TaskbarCreated").as_ptr()) })
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => paso(hwnd),
        WM_PAINT => {
            let l = Lienzo::nuevo(hwnd);
            pintar_contador(&l);
            con(|e| e.pintado = l.huella());
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,

        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            con(|e| e.agarre = Some(punto(lp)));
        }
        WM_MOUSEMOVE => {
            if let Some((x, y)) = con(|e| e.agarre).flatten() {
                let mut p = POINT { x: 0, y: 0 };
                GetCursorPos(&mut p);
                SetWindowPos(hwnd, NADIE, p.x - x, p.y - y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        WM_LBUTTONUP => {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            let movido = con(|e| {
                let aqui = Some((r.left, r.top));
                let movido = e.agarre.take().is_some() && std::mem::replace(&mut e.datos.posicion, aqui) != aqui;
                if movido {
                    e.datos.sitio = None; // se queda donde se ha soltado
                }
                movido
            });
            if movido == Some(true) {
                guardar();
            }
            ReleaseCapture();
        }
        WM_CAPTURECHANGED => {
            con(|e| e.agarre = None);
        }
        WM_LBUTTONDBLCLK => panel::abrir(),
        WM_RBUTTONUP => menu(hwnd),

        MSG_BANDEJA => match lp as u32 {
            WM_LBUTTONUP => panel::abrir(),
            WM_RBUTTONUP => menu(hwnd),
            _ => {}
        },
        MSG_MOSTRAR if wp == 1 => panel::abrir_en(Pantalla::Historial),
        MSG_MOSTRAR => panel::abrir(),

        // Cambia la resolución, o la barra de tareas de tamaño o de lado.
        WM_DISPLAYCHANGE => recolocar(),
        WM_SETTINGCHANGE if wp == SPI_SETWORKAREA as usize => recolocar(),

        // Alt+F4 o "Salir" no sirven para saltarse un límite; apagar Windows sí.
        WM_CLOSE => {
            if con(|e| e.r.puede_salir()).unwrap_or(false) {
                DestroyWindow(hwnd);
            }
        }
        WM_ENDSESSION if wp != 0 => {
            guardar();
            if lp as u32 & ENDSESSION_CLOSEAPP != 0 {
                DestroyWindow(hwnd); // no se apaga el PC: se va a actualizar Bienestar
            }
        }
        WM_DESTROY => {
            aviso::cerrar(); // si hay un vídeo en marcha, se para antes de salir
            guardar();
            bandeja(hwnd, NIM_DELETE, "");
            PostQuitMessage(0);
        }
        // Se reinició el Explorador, y el icono se fue con él.
        m if m == mensaje_barra_creada() => {
            con(|e| e.rotulo.clear());
            rotular(hwnd);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

/// Coordenadas del ratón que vienen en un mensaje.
pub fn punto(lp: LPARAM) -> (i32, i32) {
    ((lp as i16).into(), ((lp >> 16) as i16).into())
}
