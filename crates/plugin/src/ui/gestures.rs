//! Offene Gesten und ihr sicheres Ende. Jede Änderung eines Reglers läuft über `apply` (begin, set, end beim Host);
//! hier steht, welche Gesten gerade offen sind, damit sie nie ohne `End` liegen bleiben: beim Loslassen außerhalb des
//! Fensters, wenn ein Regler verschwindet und wenn das Fenster schließt (`CloseGuard`).

use crate::params::{ErgrParams, OscWave};
use crate::ui::param_edit::Edit;
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::*;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Alles, was ein Regler zum Ändern braucht.
pub struct UiHost<'a> {
    pub setter: &'a ParamSetter<'a>,
    pub open: &'a OpenGestures,
}

#[derive(Default)]
struct Inner {
    open: Vec<ParamPtr>,
    touched: Vec<ParamPtr>,
}

/// Die Parameter, deren Geste begonnen und noch nicht beendet ist, und die Regler, die im laufenden Bild gezeichnet wurden.
#[derive(Default)]
pub struct OpenGestures {
    inner: Mutex<Inner>,
}

impl OpenGestures {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Am Anfang jedes Bildes: noch kein Regler berührt.
    pub fn begin_frame(&self) {
        self.lock().touched.clear();
    }

    /// Ein Regler meldet, dass er in diesem Bild gezeichnet wurde. Mehrfache Meldungen bleiben stehen: ein Test zählt
    /// damit, dass jeder Parameter genau ein Bedienelement hat.
    pub fn touch(&self, ptr: ParamPtr) {
        self.lock().touched.push(ptr);
    }

    /// Die in diesem Bild gemeldeten Regler, in der Reihenfolge der Meldung.
    pub fn touched(&self) -> Vec<ParamPtr> {
        self.lock().touched.clone()
    }

    pub fn is_open(&self, ptr: ParamPtr) -> bool {
        self.lock().open.contains(&ptr)
    }

    fn mark_open(&self, ptr: ParamPtr) {
        let mut inner = self.lock();
        if !inner.open.contains(&ptr) {
            inner.open.push(ptr);
        }
    }

    fn mark_closed(&self, ptr: ParamPtr) {
        self.lock().open.retain(|p| *p != ptr);
    }

    /// Entnimmt die offenen Gesten, die nicht weiterlaufen dürfen: Zeiger nicht mehr gedrückt oder Regler nicht gezeichnet.
    fn take_stale(&self, pointer_down: bool) -> Vec<ParamPtr> {
        let mut inner = self.lock();
        let touched = std::mem::take(&mut inner.touched);
        let (keep, stale) = inner.open.drain(..).partition(|p| pointer_down && touched.contains(p));
        inner.open = keep;
        inner.touched = touched;
        stale
    }

    fn take_all(&self) -> Vec<ParamPtr> {
        std::mem::take(&mut self.lock().open)
    }
}

/// Wendet eine `Edit`-Folge über den Host an und führt die offene Liste mit.
pub fn apply<P: Param>(host: &UiHost, param: &P, edits: &[Edit]) {
    let ptr = param.as_ptr();
    for edit in edits {
        match edit {
            Edit::Begin => {
                host.setter.begin_set_parameter(param);
                host.open.mark_open(ptr);
            }
            Edit::Set(normalized) => host.setter.set_parameter_normalized(param, *normalized),
            Edit::End => {
                host.setter.end_set_parameter(param);
                host.open.mark_closed(ptr);
            }
        }
    }
}

/// Ein Parameter nach seinem Typ. `end_set_parameter` ist über den Typ sicher; ein `ParamPtr` allein ginge nur mit `unsafe`.
pub enum ParamRef<'a> {
    Float(&'a FloatParam),
    Int(&'a IntParam),
    Bool(&'a BoolParam),
    Wave(&'a EnumParam<OscWave>),
}

impl ParamRef<'_> {
    pub fn as_ptr(&self) -> ParamPtr {
        match self {
            ParamRef::Float(p) => p.as_ptr(),
            ParamRef::Int(p) => p.as_ptr(),
            ParamRef::Bool(p) => p.as_ptr(),
            ParamRef::Wave(p) => p.as_ptr(),
        }
    }

    fn end(&self, setter: &ParamSetter) {
        match self {
            ParamRef::Float(p) => setter.end_set_parameter(*p),
            ParamRef::Int(p) => setter.end_set_parameter(*p),
            ParamRef::Bool(p) => setter.end_set_parameter(*p),
            ParamRef::Wave(p) => setter.end_set_parameter(*p),
        }
    }
}

/// Alle 30 Parameter. Ein Test hält die Liste gleich lang wie `param_map()`.
pub fn all_params(p: &ErgrParams) -> Vec<ParamRef<'_>> {
    use ParamRef::*;
    vec![
        Float(&p.material),
        Float(&p.brightness),
        Float(&p.decay),
        Float(&p.release),
        Float(&p.tune),
        Float(&p.level),
        Float(&p.impulse),
        Float(&p.noise),
        Float(&p.noise_decay),
        Float(&p.noise_sustain),
        Float(&p.grain_level),
        Float(&p.grain_position),
        Float(&p.grain_size),
        Float(&p.grain_density),
        Float(&p.grain_jitter),
        Float(&p.grain_rate),
        Float(&p.grain_key_follow),
        Int(&p.grain_root),
        Float(&p.memory),
        Float(&p.order),
        Bool(&p.freeze),
        Float(&p.memory_time),
        Bool(&p.exc_on),
        Bool(&p.osc_on),
        Bool(&p.grn_on),
        Bool(&p.mem_on),
        Bool(&p.res_on),
        Wave(&p.osc_wave),
        Float(&p.osc_level),
        Float(&p.osc_tune),
    ]
}

fn end_ptrs(ptrs: Vec<ParamPtr>, params: &ErgrParams, setter: &ParamSetter) {
    for ptr in ptrs {
        for param in all_params(params).iter().filter(|r| r.as_ptr() == ptr) {
            param.end(setter);
        }
    }
}

/// Am Ende jedes Bildes: beendet offene Gesten, deren Zeiger nicht mehr gedrückt ist oder deren Regler in diesem Bild
/// nicht gezeichnet wurde (Ansichtwechsel, Loslassen außerhalb des Fensters).
pub fn end_stale(open: &OpenGestures, params: &ErgrParams, setter: &ParamSetter, pointer_down: bool) {
    end_ptrs(open.take_stale(pointer_down), params, setter);
}

/// Beendet jede offene Geste (Fenster schließt).
pub fn end_all(open: &OpenGestures, params: &ErgrParams, setter: &ParamSetter) {
    end_ptrs(open.take_all(), params, setter);
}

/// Hängt am egui-Kontext des Fensters und beendet beim Schließen jede offene Geste. nice-plug-egui ruft
/// `NiceEguiApp::editor_closed` nie auf; der Kontext fällt aber mit dem Fenster.
pub struct CloseGuard {
    ctx: GuiContext,
    params: Arc<ErgrParams>,
    open: Arc<OpenGestures>,
}

impl CloseGuard {
    pub fn new(ctx: GuiContext, params: Arc<ErgrParams>, open: Arc<OpenGestures>) -> Self {
        Self { ctx, params, open }
    }
}

impl Drop for CloseGuard {
    fn drop(&mut self) {
        end_all(&self.open, &self.params, &self.ctx.param_setter());
    }
}

/// Legt den Wächter im Speicher des egui-Kontexts ab; er lebt, bis der Kontext (also das Fenster) freigegeben wird.
pub fn install_close_guard(egui_ctx: &egui::Context, guard: CloseGuard) {
    egui_ctx.data_mut(|data| data.insert_temp(egui::Id::new("ergr-close-guard"), Arc::new(guard)));
}
