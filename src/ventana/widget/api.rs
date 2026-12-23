//! Las piezas de Windows App SDK para hacer widgets. No vienen con Windows, así que la
//! librería `windows` no las trae: están copiadas de sus metadatos
//! (`Microsoft.Windows.Widgets.winmd`, de Microsoft.WindowsAppSDK.Widgets 2.7.2).
//!
//! El orden de las funciones es parte del acuerdo con Windows. De las que solo se usan
//! desde aquí basta con declarar hasta la última que haga falta.

#![allow(non_camel_case_types, non_snake_case)]

use std::{ffi::c_void, mem::transmute_copy, ptr::null_mut};
use windows_core::{
    factory,
    imp::{define_interface, interface_hierarchy, E_POINTER},
    IInspectable, IInspectable_Vtbl, IUnknown, IUnknownImpl, Interface, Ref, Result, RuntimeName, GUID, HRESULT, HSTRING,
};

/// Un objeto o un texto tal como cruza de un lado a otro.
type Crudo = *mut c_void;
type Leer = unsafe extern "system" fn(Crudo, *mut Crudo) -> HRESULT;
type Poner = unsafe extern "system" fn(Crudo, Crudo) -> HRESULT;
type Crear = unsafe extern "system" fn(Crudo, Crudo, *mut Crudo) -> HRESULT;

macro_rules! interfaz {
    ($nombre:ident, $tabla:ident, $id:literal, $($funcion:ident: $tipo:ty),+) => {
        define_interface!($nombre, $tabla, $id);
        interface_hierarchy!($nombre, IUnknown, IInspectable);
        #[repr(C)]
        pub struct $tabla {
            base: IInspectable_Vtbl,
            $($funcion: $tipo),+
        }
    };
}

/// Llama a una función que devuelve un texto por su último parámetro.
fn texto(leer: impl FnOnce(*mut Crudo) -> HRESULT) -> Result<HSTRING> {
    let mut t = null_mut();
    leer(&mut t).ok()?;
    // SAFETY: Windows deja aquí un HSTRING nuestro; nulo es el texto vacío.
    Ok(unsafe { std::mem::transmute::<Crudo, HSTRING>(t) })
}

/// Lo mismo con un objeto.
fn objeto<T: Interface>(leer: impl FnOnce(*mut Crudo) -> HRESULT) -> Result<T> {
    let mut o = null_mut();
    leer(&mut o).ok()?;
    if o.is_null() {
        return Err(E_POINTER.into());
    }
    // SAFETY: Windows deja aquí una referencia nuestra a un objeto de este tipo.
    Ok(unsafe { T::from_raw(o) })
}

// ------------------------------------------------------------ Lo que manda Windows

interfaz!(IWidgetContext, IWidgetContext_Vtbl, 0x903c518b_40bc_5bc6_88f7_af9d81c0cdc1, Id: Leer);

impl IWidgetContext {
    pub fn id(&self) -> Result<HSTRING> {
        // SAFETY: función del propio objeto.
        texto(|t| unsafe { (self.vtable().Id)(self.as_raw(), t) })
    }
}

interfaz!(
    IWidgetActionInvokedArgs, IWidgetActionInvokedArgs_Vtbl, 0xc593cc57_04b9_52ca_88ad_46fea21ea340,
    WidgetContext: Leer, Verb: Leer
);

impl IWidgetActionInvokedArgs {
    pub fn verbo(&self) -> Result<HSTRING> {
        // SAFETY: función del propio objeto.
        texto(|t| unsafe { (self.vtable().Verb)(self.as_raw(), t) })
    }
}

interfaz!(
    IWidgetContextChangedArgs, IWidgetContextChangedArgs_Vtbl, 0x2c226d54_2252_576b_a197_370b28d25c2f,
    WidgetContext: Leer
);

impl IWidgetContextChangedArgs {
    pub fn widget(&self) -> Result<IWidgetContext> {
        // SAFETY: función del propio objeto.
        objeto(|o| unsafe { (self.vtable().WidgetContext)(self.as_raw(), o) })
    }
}

// ------------------------------------------------------------ Lo que se le manda

interfaz!(IWidgetManager, IWidgetManager_Vtbl, 0x71cb10c0_671e_48e3_b995_207940397123, UpdateWidget: Poner);
interfaz!(IWidgetManagerStatics, IWidgetManagerStatics_Vtbl, 0x7f233b06_28e5_5e2b_8c04_a4fa747c28c7, GetDefault: Leer);

struct WidgetManager;

impl RuntimeName for WidgetManager {
    const NAME: &'static str = "Microsoft.Windows.Widgets.Providers.WidgetManager";
}

impl IWidgetManager {
    pub fn nuevo() -> Result<IWidgetManager> {
        let f = factory::<WidgetManager, IWidgetManagerStatics>()?;
        // SAFETY: función del propio objeto.
        objeto(|o| unsafe { (f.vtable().GetDefault)(f.as_raw(), o) })
    }

    pub fn actualizar(&self, tarjeta: &IWidgetUpdateRequestOptions) -> Result<()> {
        // SAFETY: los dos objetos siguen vivos durante la llamada.
        unsafe { (self.vtable().UpdateWidget)(self.as_raw(), tarjeta.as_raw()).ok() }
    }
}

interfaz!(
    IWidgetUpdateRequestOptions, IWidgetUpdateRequestOptions_Vtbl, 0xb09ca8f7_7424_5687_baaf_7dd6fa639672,
    WidgetId: Leer, Template: Leer, SetTemplate: Poner, Data: Leer, SetData: Poner
);
interfaz!(
    IWidgetUpdateRequestOptionsFactory, IWidgetUpdateRequestOptionsFactory_Vtbl, 0xe0e00af8_1d10_57a8_9419_3f568e854daa,
    CreateInstance: Crear
);

struct WidgetUpdateRequestOptions;

impl RuntimeName for WidgetUpdateRequestOptions {
    const NAME: &'static str = "Microsoft.Windows.Widgets.Providers.WidgetUpdateRequestOptions";
}

impl IWidgetUpdateRequestOptions {
    /// La tarjeta de un widget: su plantilla y los datos con los que se rellena.
    pub fn nueva(id: &HSTRING, plantilla: &str, datos: &str) -> Result<IWidgetUpdateRequestOptions> {
        let f = factory::<WidgetUpdateRequestOptions, IWidgetUpdateRequestOptionsFactory>()?;
        let (plantilla, datos) = (HSTRING::from(plantilla), HSTRING::from(datos));
        // SAFETY: funciones de objetos válidos; los textos siguen vivos y Windows los copia.
        unsafe {
            let t: IWidgetUpdateRequestOptions = objeto(|o| (f.vtable().CreateInstance)(f.as_raw(), transmute_copy(id), o))?;
            (t.vtable().SetTemplate)(t.as_raw(), transmute_copy(&plantilla)).ok()?;
            (t.vtable().SetData)(t.as_raw(), transmute_copy(&datos)).ok()?;
            Ok(t)
        }
    }
}

// ------------------------------------------------------------ Lo que hace Bienestar

interfaz!(
    IWidgetProvider, IWidgetProvider_Vtbl, 0x5c5774cc_72a0_452d_b9ed_075c0dd25eed,
    CreateWidget: Poner, DeleteWidget: unsafe extern "system" fn(Crudo, Crudo, Crudo) -> HRESULT, OnActionInvoked: Poner,
    OnWidgetContextChanged: Poner, Activate: Poner, Deactivate: Poner
);

impl RuntimeName for IWidgetProvider {
    const NAME: &'static str = "Microsoft.Windows.Widgets.Providers.IWidgetProvider";
}

/// Lo que pide Windows a quien pone un widget.
pub trait IWidgetProvider_Impl: IUnknownImpl {
    fn CreateWidget(&self, widget: Ref<IWidgetContext>) -> Result<()>;
    fn DeleteWidget(&self, id: Ref<HSTRING>, estado: Ref<HSTRING>) -> Result<()>;
    fn OnActionInvoked(&self, que: Ref<IWidgetActionInvokedArgs>) -> Result<()>;
    fn OnWidgetContextChanged(&self, que: Ref<IWidgetContextChangedArgs>) -> Result<()>;
    fn Activate(&self, widget: Ref<IWidgetContext>) -> Result<()>;
    fn Deactivate(&self, id: Ref<HSTRING>) -> Result<()>;
}

macro_rules! entrada {
    ($funcion:ident($($p:ident),+)) => {
        unsafe extern "system" fn $funcion<T: IWidgetProvider_Impl, const D: isize>(yo: Crudo, $($p: Crudo),+) -> HRESULT {
            // SAFETY: `yo` apunta a la tabla que hizo `implement`, a `D` punteros del objeto;
            // lo que llega de Windows sigue vivo durante la llamada.
            unsafe {
                let yo = &*yo.cast::<*const ()>().offset(D).cast::<T>();
                IWidgetProvider_Impl::$funcion(yo, $(transmute_copy(&$p)),+).into()
            }
        }
    };
}

entrada!(CreateWidget(widget));
entrada!(DeleteWidget(id, estado));
entrada!(OnActionInvoked(que));
entrada!(OnWidgetContextChanged(que));
entrada!(Activate(widget));
entrada!(Deactivate(id));

impl IWidgetProvider_Vtbl {
    pub const fn new<T: IWidgetProvider_Impl, const D: isize>() -> Self {
        Self {
            base: IInspectable_Vtbl::new::<T, IWidgetProvider, D>(),
            CreateWidget: CreateWidget::<T, D>,
            DeleteWidget: DeleteWidget::<T, D>,
            OnActionInvoked: OnActionInvoked::<T, D>,
            OnWidgetContextChanged: OnWidgetContextChanged::<T, D>,
            Activate: Activate::<T, D>,
            Deactivate: Deactivate::<T, D>,
        }
    }

    pub fn matches(iid: &GUID) -> bool {
        *iid == IWidgetProvider::IID
    }
}
