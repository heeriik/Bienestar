//! Mira qué app está en primer plano y pone apps en pausa.
//! Nunca abre ni toca el proceso de una partida de LoL: solo lee su nombre de la lista.

use super::{apps, w};
use bienestar::{
    catalogo::{clave_de_exe, es_cliente_lol, es_de_la_app, LOL_PARTIDA},
    programas::{Lista, Programas},
    registro::Lol,
};
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT, WAIT_OBJECT_0},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    Storage::{
        FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        Packaging::Appx::GetApplicationUserModelId,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
        SystemInformation::GetTickCount,
        Threading::{
            OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        },
    },
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::{
            EnumChildWindows, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
            PostMessageW, ShowWindowAsync, SW_MINIMIZE, WM_CLOSE,
        },
    },
};

/// Sin tocar nada este rato, se entiende que no hay nadie delante.
const AUSENTE_MS: u32 = 5 * 60 * 1000;

pub struct Frente {
    pub clave: String,
    pub hwnd: HWND,
    pub exe: String,
    pub pid: u32,
    /// Las apps de la Tienda viven dentro de una ventana de Windows.
    tienda: bool,
}

pub fn texto_de(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

fn procesos() -> Lista {
    let mut todos = Lista::new();
    // SAFETY: la estructura lleva su tamaño y la lista se cierra al terminar.
    unsafe {
        let lista = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if lista == INVALID_HANDLE_VALUE {
            return todos;
        }
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..std::mem::zeroed() };
        let mut hay = Process32FirstW(lista, &mut p) != 0;
        while hay {
            todos.insert(p.th32ProcessID, texto_de(&p.szExeFile));
            hay = Process32NextW(lista, &mut p) != 0;
        }
        CloseHandle(lista);
    }
    todos
}

thread_local!(static PROGRAMAS: RefCell<Programas> = RefCell::default());

/// La app que hay delante y, con `con_lol`, qué hay abierto del LoL.
pub fn mirar(con_lol: bool) -> (Lol, Option<Frente>) {
    PROGRAMAS.with_borrow_mut(|p| p.paso(con_lol, procesos, frente))
}

fn pid_de(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: salida válida; con una ventana que ya no existe deja 0.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

/// Ruta completa de un programa en marcha.
fn ruta_de(pid: u32) -> Option<String> {
    // SAFETY: permiso solo para consultar; `n` lleva el tamaño del búfer.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        ok.then(|| texto_de(&b))
    }
}

/// Con qué identificador conoce Windows a un programa de la Tienda en marcha.
fn id_de(pid: u32) -> Option<String> {
    // SAFETY: permiso solo para consultar; `n` lleva el tamaño del búfer.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut b = [0u16; 512];
        let mut n = b.len() as u32;
        let error = GetApplicationUserModelId(p, &mut n, b.as_mut_ptr());
        CloseHandle(p);
        (error == 0).then(|| texto_de(&b))
    }
}

/// Si la Bienestar que está abierta es otro archivo, se está actualizando: la cierra
/// y devuelve true. Si es este mismo, la deja como está.
pub fn relevar(contador: HWND) -> bool {
    let pid = pid_de(contador);
    let Some(suya) = ruta_de(pid) else { return false };
    let mia = std::env::current_exe().unwrap_or_default();
    if suya.eq_ignore_ascii_case(&mia.to_string_lossy()) {
        return false;
    }
    // SAFETY: el proceso se abre con permiso para esperar y terminar, y se suelta al final.
    unsafe {
        let p = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
        if p.is_null() {
            return false;
        }
        PostMessageW(contador, WM_CLOSE, 0, 0);
        if WaitForSingleObject(p, 1500) != WAIT_OBJECT_0 {
            TerminateProcess(p, 0);
            WaitForSingleObject(p, 1500);
        }
        CloseHandle(p);
    }
    true
}

/// `nombre` dice cómo se llama el archivo de un programa.
fn frente(nombre: &mut dyn FnMut(u32) -> Option<String>) -> Option<Frente> {
    // SAFETY: no recibe punteros; puede devolver nulo.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() || (ausente() && !pantalla_completa(hwnd)) {
        return None;
    }
    let mut pid = pid_de(hwnd);
    if pid == std::process::id() {
        return None; // mirar Bienestar no cuenta, se llame como se llame su archivo
    }
    let mut exe = nombre(pid)?;
    let tienda = exe.eq_ignore_ascii_case("ApplicationFrameHost.exe");
    if tienda {
        let mut par = (pid, 0);
        // SAFETY: `par` vive durante la llamada, que no vuelve hasta acabar.
        unsafe { EnumChildWindows(hwnd, Some(otro_proceso), (&raw mut par) as LPARAM) };
        pid = par.1;
        exe = nombre(pid)?;
    }
    Some(Frente { clave: clave_de_exe(&exe)?, hwnd, exe, pid, tienda })
}

unsafe extern "system" fn otro_proceso(hija: HWND, par: LPARAM) -> i32 {
    // SAFETY: `par` apunta a la tupla de `frente`, viva durante toda la enumeración.
    let par = unsafe { &mut *(par as *mut (u32, u32)) };
    let pid = pid_de(hija);
    if pid == 0 || pid == par.0 {
        return 1;
    }
    par.1 = pid;
    0
}

fn ausente() -> bool {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: estructura con su tamaño puesto.
    unsafe { GetLastInputInfo(&mut i) != 0 && GetTickCount().wrapping_sub(i.dwTime) > AUSENTE_MS }
}

/// Un vídeo o un juego con mando no tocan ratón ni teclado, pero cuentan.
fn pantalla_completa(hwnd: HWND) -> bool {
    // SAFETY: salidas válidas y con su tamaño puesto.
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetWindowRect(hwnd, &mut r);
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
        let p = m.rcMonitor;
        r.left <= p.left && r.top <= p.top && r.right >= p.right && r.bottom >= p.bottom
    }
}

impl Frente {
    pub fn es_partida_lol(&self) -> bool {
        self.exe.eq_ignore_ascii_case(LOL_PARTIDA)
    }

    pub fn ruta(&self) -> Option<String> {
        ruta_de(self.pid)
    }

    /// Nombre para enseñar: el que tiene en Inicio, si es de la Tienda; el que declara el
    /// programa o, si no, el del archivo. El título de la ventana no se mira, porque suele
    /// decir qué hay abierto en ella.
    pub fn nombre(&self, ruta: &str) -> String {
        let id = id_de(self.pid).filter(|id| self.tienda || es_de_la_app(ruta, id));
        let en_inicio = id.and_then(|id| apps::en_inicio(&id));
        en_inicio.or_else(|| descripcion(ruta)).unwrap_or_else(|| self.exe[..self.exe.len() - 4].into())
    }

    /// Minimiza la ventana. Devuelve false si Windows no deja.
    pub fn minimizar(&self) -> bool {
        // SAFETY: si la ventana ya no existe, solo devuelve error.
        unsafe { ShowWindowAsync(self.hwnd, SW_MINIMIZE) != 0 }
    }
}

fn descripcion(ruta: &str) -> Option<String> {
    let ruta = w(ruta);
    // SAFETY: el búfer tiene el tamaño pedido y los punteros devueltos apuntan dentro de él.
    unsafe {
        let n = GetFileVersionInfoSizeW(ruta.as_ptr(), std::ptr::null_mut());
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(ruta.as_ptr(), 0, n, b.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let (mut p, mut tam) = (std::ptr::null_mut(), 0);
        let idiomas = w(r"\VarFileInfo\Translation");
        if VerQueryValueW(b.as_ptr().cast(), idiomas.as_ptr(), &mut p, &mut tam) == 0 || tam < 4 {
            return None;
        }
        let [idioma, codigo] = p.cast::<[u16; 2]>().read_unaligned();
        let clave = w(&format!(r"\StringFileInfo\{idioma:04x}{codigo:04x}\FileDescription"));
        if VerQueryValueW(b.as_ptr().cast(), clave.as_ptr(), &mut p, &mut tam) == 0 || tam == 0 {
            return None;
        }
        let letras: Vec<u16> = (0..tam as usize).map(|i| p.cast::<u16>().add(i).read_unaligned()).collect();
        // En una sola línea: así se guarda en el archivo de datos.
        let t = texto_de(&letras).split_whitespace().collect::<Vec<_>>().join(" ");
        (!t.is_empty()).then_some(t)
    }
}

/// Cierra el cliente del LoL, no la partida. Devuelve false si Windows no deja.
pub fn cerrar_cliente_lol() -> bool {
    let mut ok = true;
    for (pid, _) in procesos().into_iter().filter(|(_, n)| es_cliente_lol(n)) {
        // SAFETY: el proceso se abre solo con permiso para terminarlo y se suelta después.
        unsafe {
            let p = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if p.is_null() {
                // Otro error significa que ya se había cerrado solo.
                ok &= GetLastError() != ERROR_ACCESS_DENIED;
            } else {
                TerminateProcess(p, 0);
                CloseHandle(p);
            }
        }
    }
    ok
}
