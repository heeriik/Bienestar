//! Reproduce sonidos y vídeos con Media Foundation, que viene con Windows.

use super::w;
use std::sync::OnceLock;
use windows::{
    core::{implement, Error, Interface, Result, BSTR, HRESULT},
    Win32::{
        Foundation::{E_NOTIMPL, RECT},
        Media::MediaFoundation::{
            CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFMediaEngine, IMFMediaEngineClassFactory, IMFMediaEngineEx,
            IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, MFSTARTUP_FULL, MF_MEDIA_ENGINE_AUDIOONLY,
            MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_EVENT, MF_MEDIA_ENGINE_EVENT_ENDED, MF_MEDIA_ENGINE_EVENT_ERROR,
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA, MF_MEDIA_ENGINE_PLAYBACK_HWND, MF_VERSION,
        },
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    },
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

/// Lo que va pasando, para la ventana que lo reproduce: uno de los valores de abajo
/// en wparam.
pub const MSG_MEDIO: u32 = WM_APP + 1;
/// Ya se sabe si tiene imagen y con qué proporción.
pub const LISTO: usize = 0;
pub const ACABA: usize = 1;
/// El archivo no está o Windows no sabe reproducirlo.
pub const FALLA: usize = 2;

/// Media Foundation avisa desde otro hilo; de aquí pasa a la ventana como un mensaje.
#[implement(IMFMediaEngineNotify)]
struct Eventos(isize);

impl IMFMediaEngineNotify_Impl for Eventos_Impl {
    fn EventNotify(&self, evento: u32, _: usize, _: u32) -> Result<()> {
        let que = match MF_MEDIA_ENGINE_EVENT(evento as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => LISTO,
            MF_MEDIA_ENGINE_EVENT_ENDED => ACABA,
            MF_MEDIA_ENGINE_EVENT_ERROR => FALLA,
            _ => return Ok(()),
        };
        // SAFETY: se puede llamar desde cualquier hilo; si la ventana ya no existe, el
        // mensaje se pierde sin más.
        unsafe { PostMessageW(self.0 as HWND, MSG_MEDIO, que, 0) };
        Ok(())
    }
}

type Iniciar = unsafe extern "system" fn(u32, u32) -> HRESULT;
type CrearAtributos = unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;

/// Las ediciones N de Windows no traen `mfplat.dll`: si se enlazara, Bienestar no se
/// abriría en ellas. Por eso se carga la primera vez que hace falta.
fn atributos() -> Result<IMFAttributes> {
    static CREAR: OnceLock<Option<CrearAtributos>> = OnceLock::new();
    let crear = CREAR.get_or_init(|| {
        // SAFETY: las dos funciones tienen esas firmas, y la DLL no se descarga nunca.
        unsafe {
            let dll = LoadLibraryExW(w("mfplat.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if dll.is_null() {
                return None;
            }
            let iniciar: Iniciar = std::mem::transmute(GetProcAddress(dll, c"MFStartup".as_ptr().cast())?);
            let crear: CrearAtributos = std::mem::transmute(GetProcAddress(dll, c"MFCreateAttributes".as_ptr().cast())?);
            iniciar(MF_VERSION, MFSTARTUP_FULL).is_ok().then_some(crear)
        }
    });
    let crear = crear.ok_or(Error::from(E_NOTIMPL))?;
    let mut a = None;
    // SAFETY: `a` es una salida válida.
    unsafe { crear(&mut a, 2).ok()? };
    a.ok_or(Error::from(E_NOTIMPL))
}

/// Un sonido o un vídeo en marcha. Al soltarlo, se para.
pub struct Medio(IMFMediaEngine);

impl Medio {
    /// Empieza a reproducir `ruta`. Con `pantalla`, la imagen se ve en esa ventana. Lo
    /// que pase después le llega a `ventana` con MSG_MEDIO, también si no se puede abrir.
    pub fn abrir(ruta: &str, ventana: HWND, pantalla: Option<HWND>) -> Result<Medio> {
        let a = atributos()?;
        let eventos: IMFMediaEngineNotify = Eventos(ventana as isize).into();
        // SAFETY: COM está iniciado en este hilo y las ventanas son suyas.
        unsafe {
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &eventos)?;
            let solo_sonido = match pantalla {
                Some(p) => {
                    a.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, p as usize as u64)?;
                    0
                }
                None => MF_MEDIA_ENGINE_AUDIOONLY.0 as u32,
            };
            let fabrica: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let m = Medio(fabrica.CreateInstance(solo_sonido, &a)?);
            m.0.SetSource(&BSTR::from(ruta))?;
            m.0.Play()?;
            Ok(m)
        }
    }

    /// Proporción de la imagen (ancho, alto), o None si solo tiene sonido.
    pub fn imagen(&self) -> Option<(i32, i32)> {
        let (mut ancho, mut alto) = (0, 0);
        // SAFETY: las dos salidas son válidas.
        unsafe {
            if !self.0.HasVideo().as_bool() {
                return None;
            }
            self.0.GetVideoAspectRatio(Some(&mut ancho), Some(&mut alto)).ok()?;
        }
        (ancho > 0 && alto > 0).then_some((ancho as i32, alto as i32))
    }

    /// Hay que llamarlo cuando la ventana del vídeo cambia de tamaño.
    pub fn encajar(&self, ancho: i32, alto: i32) {
        let r = RECT { left: 0, top: 0, right: ancho, bottom: alto };
        // SAFETY: `r` vive durante la llamada. Si falla, se ve con el tamaño anterior.
        let _ = unsafe { self.0.cast::<IMFMediaEngineEx>().and_then(|m| m.UpdateVideoStream(None, Some(&r), None)) };
    }

    /// Otra vez desde el principio.
    pub fn repetir(&self) {
        // SAFETY: no recibe punteros.
        let _ = unsafe { self.0.SetCurrentTime(0.0).and_then(|_| self.0.Play()) };
    }
}

impl Drop for Medio {
    fn drop(&mut self) {
        // SAFETY: después de esto ya no se usa.
        let _ = unsafe { self.0.Shutdown() };
    }
}
