//! Testhost für die Oberfläche: zeichnet jeden begin/set/end-Aufruf auf und wendet jeden Wert wirklich auf den
//! Parameter an. `unsafe` steht nur hier (die Rohzeiger-API von nice-plug verlangt es), nie in `src/`.
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::*;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Begin(ParamPtr),
    Set(ParamPtr, f32),
    End(ParamPtr),
}

#[derive(Default)]
pub struct RecordingHost {
    calls: Mutex<Vec<Call>>,
}

impl RecordingHost {
    /// Ein Gui-Kontext, dessen Aufrufe der zurückgegebene Host aufzeichnet.
    pub fn context() -> (GuiContext, Arc<RecordingHost>) {
        let host = Arc::new(RecordingHost::default());
        (GuiContext::new(host.clone()), host)
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn push(&self, call: Call) {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner).push(call);
    }
}

impl GuiContextInner for RecordingHost {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Vst3
    }

    unsafe fn raw_begin_set_parameter(&self, param: ParamPtr) {
        self.push(Call::Begin(param));
    }

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        self.push(Call::Set(param, normalized));
        // SAFETY: Der Zeiger stammt aus einem `Param` auf dem `ErgrParams` des Tests, das den Aufruf überlebt.
        unsafe { param._internal_set_normalized_value(normalized) };
    }

    unsafe fn raw_end_set_parameter(&self, param: ParamPtr) {
        self.push(Call::End(param));
    }

    fn get_state(&self) -> PluginState {
        unreachable!("die Oberfläche liest den Pluginzustand nicht über den Host")
    }

    fn set_state(&self, _state: PluginState) {
        unreachable!("die Oberfläche setzt den Pluginzustand nicht über den Host")
    }

    fn request_restart(&self) {}
}
