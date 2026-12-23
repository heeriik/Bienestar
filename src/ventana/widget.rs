//! El widget del panel de Windows 11 (Win + W). Cuando Windows lo necesita, abre otra
//! Bienestar solo para esto: lee lo que guarda la principal, le manda la tarjeta y la pone
//! al día mientras se ve. Nunca escribe en los datos, y se cierra sola cuando sobra.

mod api;

use super::{
    contador::{self, CLASE, MSG_MOSTRAR},
    paquete, w,
};
use api::*;
use bienestar::{
    datos::{guardados, Datos},
    registro::{Lol, Registro},
    tarjeta,
};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    sync::{Condvar, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};
use windows::{
    core::{implement, IUnknown, Interface, Ref, Result, BOOL, GUID, HSTRING},
    Win32::{
        Foundation::CLASS_E_NOAGGREGATION,
        System::Com::{
            CoInitializeEx, CoRegisterClassObject, CoRevokeClassObject, CoSuspendClassObjects, IClassFactory, IClassFactory_Impl,
            CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, REGCLS_MULTIPLEUSE,
        },
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW,
};

/// Con esto abre Windows el programa. Va también en `paquete/AppxManifest.xml`, igual que el
/// número de la clase.
pub const ARGUMENTO: &str = "-RegisterProcessAsComServer";
const NUMERO: GUID = GUID::from_u128(0xed5f9f2f_c37c_4b34_bf15_69e7107059df);

/// Cada cuánto se mira si hay tiempo nuevo con el widget a la vista.
const CADA: Duration = Duration::from_secs(5);
/// Si en este rato no la usa nadie, se cierra.
const DE_SOBRA: Duration = Duration::from_secs(30);

struct Estado {
    /// Cuántas cosas de este programa tiene cogidas Windows.
    cogidas: usize,
    /// Los widgets que se están viendo, con lo último que se les mandó.
    a_la_vista: BTreeMap<String, String>,
    /// Los datos de Bienestar y de cuándo son.
    registro: Option<Registro>,
    guardados: Option<SystemTime>,
}

static ESTADO: Mutex<Estado> =
    Mutex::new(Estado { cogidas: 0, a_la_vista: BTreeMap::new(), registro: None, guardados: None });
/// Avisa de que ha cambiado `ESTADO`.
static CAMBIO: Condvar = Condvar::new();

fn estado() -> MutexGuard<'static, Estado> {
    ESTADO.lock().unwrap()
}

fn cambiar(f: impl FnOnce(&mut Estado)) {
    f(&mut estado());
    CAMBIO.notify_all();
}

impl Estado {
    /// La tarjeta con lo último que haya guardado Bienestar.
    fn tarjeta(&mut self) -> String {
        let carpeta = paquete::carpeta();
        let ultimos = guardados(carpeta);
        if ultimos.is_some() && ultimos != self.guardados {
            let (_, r, falta) = Datos::cargar(carpeta.into());
            // Si justo se estaba guardando y no se ha podido leer, se prueba a la siguiente.
            if !falta {
                (self.registro, self.guardados) = (Some(r), ultimos);
            }
        }
        let r = self.registro.get_or_insert_default();
        let hoy = contador::dia_actual();
        if r.dia != Some(hoy) {
            r.avanzar(hoy, 0, 0.0, None, Lol::default()); // lo guardado es de otro día
        }
        tarjeta::datos(r, abierta().is_some())
    }
}

/// La Bienestar principal, si está en marcha.
fn abierta() -> Option<*mut c_void> {
    // SAFETY: cadena válida durante la llamada.
    let v = unsafe { FindWindowW(w(CLASE).as_ptr(), std::ptr::null()) };
    (!v.is_null()).then_some(v)
}

fn mandar(id: &HSTRING, datos: &str) -> Result<()> {
    IWidgetManager::nuevo()?.actualizar(&IWidgetUpdateRequestOptions::nueva(id, tarjeta::PLANTILLA, datos)?)
}

/// Manda la tarjeta a un widget. Con `se_ve`, además, se irá poniendo al día.
fn poner(id: &HSTRING, se_ve: bool) -> Result<()> {
    let mut datos = String::new();
    cambiar(|e| {
        datos = e.tarjeta();
        let clave = id.to_string();
        if se_ve || e.a_la_vista.contains_key(&clave) {
            e.a_la_vista.insert(clave, datos.clone());
        }
    });
    mandar(id, &datos)
}

/// Enseña la ventana de Bienestar, y la abre si hace falta.
fn abrir(historial: bool) -> Result<()> {
    let Some(v) = abierta() else { return paquete::abrir(if historial { paquete::HISTORIAL } else { "" }) };
    // SAFETY: ventana de Bienestar; `pid` es una salida válida.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(v, &mut pid);
        AllowSetForegroundWindow(pid);
        PostMessageW(v, MSG_MOSTRAR, historial.into(), 0);
    }
    Ok(())
}

// ------------------------------------------------------------ Lo que llama Windows

#[implement(IWidgetProvider)]
struct Proveedor;

impl Proveedor {
    fn nuevo() -> Proveedor {
        cambiar(|e| e.cogidas += 1);
        Proveedor
    }
}

impl Drop for Proveedor {
    fn drop(&mut self) {
        cambiar(|e| e.cogidas -= 1);
    }
}

impl IWidgetProvider_Impl for Proveedor_Impl {
    fn CreateWidget(&self, widget: Ref<IWidgetContext>) -> Result<()> {
        poner(&widget.ok()?.id()?, false)
    }

    fn DeleteWidget(&self, id: Ref<HSTRING>, _estado: Ref<HSTRING>) -> Result<()> {
        self.Deactivate(id)
    }

    fn OnActionInvoked(&self, que: Ref<IWidgetActionInvokedArgs>) -> Result<()> {
        abrir(que.ok()?.verbo()? == tarjeta::HISTORIAL)
    }

    fn OnWidgetContextChanged(&self, que: Ref<IWidgetContextChangedArgs>) -> Result<()> {
        poner(&que.ok()?.widget()?.id()?, false)
    }

    fn Activate(&self, widget: Ref<IWidgetContext>) -> Result<()> {
        poner(&widget.ok()?.id()?, true)
    }

    fn Deactivate(&self, id: Ref<HSTRING>) -> Result<()> {
        cambiar(|e| {
            e.a_la_vista.remove(&id.to_string());
        });
        Ok(())
    }
}

#[implement(IClassFactory)]
struct Fabrica;

impl IClassFactory_Impl for Fabrica_Impl {
    fn CreateInstance(&self, fuera: Ref<IUnknown>, que: *const GUID, donde: *mut *mut c_void) -> Result<()> {
        if !fuera.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let p: IUnknown = Proveedor::nuevo().into();
        // SAFETY: Windows pasa un identificador y un sitio donde dejar el objeto.
        unsafe { p.query(que, donde).ok() }
    }

    fn LockServer(&self, coger: BOOL) -> Result<()> {
        cambiar(|e| if coger.as_bool() { e.cogidas += 1 } else { e.cogidas = e.cogidas.saturating_sub(1) });
        Ok(())
    }
}

/// Atiende a Windows hasta que deje de hacer falta.
pub fn atender() -> Result<()> {
    // SAFETY: lo primero que hace este programa; la fábrica vive hasta que se retira.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let fabrica: IClassFactory = Fabrica.into();
        let puesta = CoRegisterClassObject(&NUMERO, &fabrica, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)?;
        loop {
            esperar();
            // Desde aquí, a quien llame se le abre otro programa. Si alguien se ha colado
            // justo antes, se le atiende.
            CoSuspendClassObjects()?;
            if estado().cogidas == 0 {
                return CoRevokeClassObject(puesta);
            }
            windows::Win32::System::Com::CoResumeClassObjects()?;
        }
    }
}

/// Vuelve cuando nadie ha usado el programa durante un rato.
fn esperar() {
    let mut libre = Instant::now();
    loop {
        let mut e = estado();
        let en_uso = e.cogidas > 0;
        if !en_uso && libre.elapsed() >= DE_SOBRA {
            return;
        }
        e = if en_uso && e.a_la_vista.is_empty() {
            CAMBIO.wait(e).unwrap()
        } else {
            CAMBIO.wait_timeout(e, CADA).unwrap().0
        };
        if en_uso {
            libre = Instant::now();
        }
        if e.a_la_vista.is_empty() {
            continue;
        }
        let datos = e.tarjeta();
        let viejos: Vec<String> = e.a_la_vista.iter().filter(|(_, d)| **d != datos).map(|(id, _)| id.clone()).collect();
        for id in &viejos {
            e.a_la_vista.insert(id.clone(), datos.clone());
        }
        drop(e); // Windows puede llamar mientras se le manda
        for id in viejos {
            if mandar(&HSTRING::from(id.as_str()), &datos).is_err() {
                cambiar(|e| {
                    e.a_la_vista.remove(&id);
                });
            }
        }
    }
}
