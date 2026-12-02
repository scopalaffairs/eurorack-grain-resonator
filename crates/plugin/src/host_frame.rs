//! Die Fenstergröße gegenüber dem Host. Live richtet seinen Rahmen nach `getSize` und `resizeView`, nicht nach dem
//! Inhalt. nice-plug-egui meldet auf macOS aber die Layoutgröße in egui-Punkten (1400 × 840) und kündigt einen
//! Zoomwechsel dem Host nie an (`baseview::Window::resize` ruft die Host-Rückrufe nicht). Bei 90 Prozent stand die
//! Oberfläche deshalb in einem Rahmen von 100 Prozent (Live-Befund vom 8. November).
//!
//! `FrameEditor` umhüllt den egui-Editor: `size()` meldet die Fenstergröße beim aktuellen Zoom, und `HostLink` gibt dem
//! Editor einen Weg, dem Host einen Größenwechsel anzukündigen.

use crate::editor::ErgrEditor;
use crate::ui::layout::window_size;
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::{NativeSize, Size};
use nice_plug::editor::{Editor, HostCallbacks, HostMethods, ParentWindowHandle, ResizeHint, SpawnedEditor};
use nice_plug::plugin::TrackInfo;
use nice_plug_egui::{EguiEditor, EguiEditorState};
use std::error::Error;
use std::mem;
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::{self, ThreadId};

/// Ein Wert, den nur der Thread anfasst, der ihn angelegt hat. Die Host-Rückrufe tragen kein `Send`, weil baseview sie
/// im Fensterthread hält; der Editor muss aber `Send` sein. Ein anderer Thread bekommt den Wert nie zu sehen.
struct GuiOnly<T> {
    value: Option<T>,
    thread: ThreadId,
}

// Sicher, weil `with` und `drop` den Wert nur im Anlegethread berühren.
unsafe impl<T> Send for GuiOnly<T> {}

impl<T> GuiOnly<T> {
    fn new(value: T) -> Self {
        Self { value: Some(value), thread: thread::current().id() }
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        if thread::current().id() != self.thread {
            return None;
        }
        self.value.as_mut().map(f)
    }
}

impl<T> Drop for GuiOnly<T> {
    fn drop(&mut self) {
        // Aus einem fremden Thread wird nicht freigegeben, sondern liegen gelassen.
        if thread::current().id() != self.thread {
            mem::forget(self.value.take());
        }
    }
}

type Slot = Mutex<Option<GuiOnly<Box<dyn HostCallbacks>>>>;

/// Der Weg vom Editor zum Host. Leer, bis ein Fenster öffnet.
#[derive(Clone, Default)]
pub struct HostLink(Arc<Slot>);

impl HostLink {
    /// Übernimmt die Rückrufe des Hosts beim Öffnen des Fensters (im Fensterthread).
    pub fn adopt(&self, callbacks: Box<dyn HostCallbacks>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(GuiOnly::new(callbacks));
    }

    /// Bittet den Host, den Rahmen auf `size` zu setzen. `false`, wenn kein Host da ist, der Aufruf nicht aus dem
    /// Fensterthread kommt oder der Host ablehnt.
    pub fn request_resize(&self, size: Size, scale_factor: f64) -> bool {
        self.forward(|c| c.request_resize(size, scale_factor).is_ok()).unwrap_or(false)
    }

    /// Die Rückrufe für baseview: dieselben Aufrufe wie vorher, nur über den gemeinsamen Platz.
    pub fn forwarder(&self) -> Box<dyn HostCallbacks> {
        Box::new(Forwarder(self.clone()))
    }

    /// `None`, wenn nichts zu erreichen war. Ein gerade benutzter Platz (Wiedereintritt) gilt ebenso als unerreichbar.
    fn forward<R>(&self, f: impl FnOnce(&mut dyn HostCallbacks) -> R) -> Option<R> {
        let mut slot = match self.0.try_lock() {
            Ok(slot) => slot,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        slot.as_mut()?.with(|c| f(c.as_mut()))
    }
}

struct Forwarder(HostLink);

impl HostCallbacks for Forwarder {
    fn request_resize(&mut self, new_size: Size, scale_factor: f64) -> Result<(), Box<dyn Error>> {
        self.0.forward(|c| c.request_resize(new_size, scale_factor)).unwrap_or(Ok(()))
    }

    fn destroyed(&mut self) {
        self.0.forward(|c| c.destroyed());
    }
}

/// Der egui-Editor mit der richtigen Größe gegenüber dem Host.
pub struct FrameEditor {
    inner: EguiEditor<ErgrEditor>,
    state: Arc<EguiEditorState>,
    link: HostLink,
}

impl FrameEditor {
    pub fn new(inner: EguiEditor<ErgrEditor>, state: Arc<EguiEditorState>, link: HostLink) -> Self {
        Self { inner, state, link }
    }
}

impl Editor for FrameEditor {
    type Handle = <EguiEditor<ErgrEditor> as Editor>::Handle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        let host = host.map(|h| {
            self.link.adopt(h.callbacks);
            HostMethods { callbacks: self.link.forwarder(), main_thread_caller: h.main_thread_caller }
        });
        self.inner.spawn(parent, wait_for_parent, fallback_scale_factor, gui_context, host)
    }

    fn size(&self) -> NativeSize<u32> {
        // macOS meldet logische Punkte. Das Fenster ist Layoutgröße mal Zoom; die Größe in egui-Punkten, die
        // nice-plug-egui sonst meldet, ist davon unabhängig vom Zoom immer dieselbe.
        #[cfg(target_os = "macos")]
        {
            let (width, height) = window_size(self.state.user_scale_factor());
            NativeSize::new(width, height)
        }
        // Dort ist die Größe physisch, und nice-plug-egui rechnet den Zoom in den Skalierungsfaktor ein.
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (&self.state, window_size);
            self.inner.size()
        }
    }

    fn resize_hint(&self) -> ResizeHint {
        self.inner.resize_hint()
    }

    fn track_info_updated(&self, info: TrackInfo) {
        self.inner.track_info_updated(info);
    }

    unsafe fn assume_standalone_in_process(&self) {
        // Safety: gleiche Zusage wie beim umhüllten Editor.
        unsafe { self.inner.assume_standalone_in_process() }
    }
}
