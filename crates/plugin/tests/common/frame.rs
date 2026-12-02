//! Rückrufe zum Host, die jede Größenanfrage mitschreiben (für `host_frame` und den Editor).
use nice_plug::editor::dpi::Size;
use nice_plug::editor::HostCallbacks;
use std::error::Error;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Recorded {
    /// Gewünschte Fenstergröße in logischen Punkten.
    pub resizes: Mutex<Vec<(f64, f64)>>,
    pub destroyed: Mutex<u32>,
}

pub struct RecordingCallbacks(pub Arc<Recorded>);

impl HostCallbacks for RecordingCallbacks {
    fn request_resize(&mut self, new_size: Size, scale_factor: f64) -> Result<(), Box<dyn Error>> {
        let logical = new_size.to_logical::<f64>(scale_factor);
        self.0.resizes.lock().unwrap().push((logical.width, logical.height));
        Ok(())
    }

    fn destroyed(&mut self) {
        *self.0.destroyed.lock().unwrap() += 1;
    }
}

pub fn recording() -> (Arc<Recorded>, Box<dyn HostCallbacks>) {
    let recorded = Arc::new(Recorded::default());
    (recorded.clone(), Box::new(RecordingCallbacks(recorded)))
}
