//! Briefkasten Hintergrundthread → Audiothread (docs/design.md, Abschnitt 16.4).
//!
//! Der Audiothread sperrt nie blockierend (`try_lock`). Der Briefkasten hält die letzten zwei Vorgänger
//! am Leben und zusätzlich jedes Sample, das der Audiothread gerade hält oder in diesem Aufruf übernimmt
//! (`protected`): Ersetzt der Audiothread sein Sample, ist sein alter Verweis nie der letzte, auch wenn
//! zwischen zwei Blöcken beliebig viele Samples veröffentlicht wurden. Die Freigabe des Speichers
//! geschieht im Hintergrundthread.

use std::sync::{Arc, Mutex, PoisonError};

/// So viele ersetzte Samples bleiben im Briefkasten am Leben.
pub const KEEP_PREVIOUS: usize = 2;

#[derive(Debug)]
pub struct LoadedSample {
    pub data: Vec<f32>,
    /// Zählt ab 1 hoch; 0 bedeutet „kein Sample“ (so beginnt der Kern).
    pub generation: u32,
}

struct Slot {
    current: Option<Arc<LoadedSample>>,
    previous: Vec<Arc<LoadedSample>>,
    next_generation: u32,
    /// Generationen, die der Audiothread hält (alt) oder gerade übernimmt (neu); 0 = keine.
    protected: [u32; 2],
    status: String,
}

pub struct Mailbox {
    slot: Mutex<Slot>,
}

impl Default for Mailbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Mailbox {
    pub fn new() -> Self {
        Self {
            slot: Mutex::new(Slot { current: None, previous: Vec::new(), next_generation: 1, protected: [0; 2], status: String::from("Kein Sample geladen") }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hintergrundthread: neues Sample veröffentlichen. Ein leeres `data` lässt die Grains verstummen.
    pub fn publish(&self, data: Vec<f32>, status: String) {
        let mut slot = self.lock();
        let generation = slot.next_generation;
        slot.next_generation = slot.next_generation.wrapping_add(1).max(1);
        if let Some(old) = slot.current.replace(Arc::new(LoadedSample { data, generation })) {
            slot.previous.push(old);
        }
        while slot.previous.len() > KEEP_PREVIOUS {
            // Das älteste Sample freigeben, das der Audiothread nicht hält (hier, im Hintergrundthread).
            let protected = slot.protected;
            let Some(index) = slot.previous.iter().position(|s| !protected.contains(&s.generation)) else {
                break;
            };
            slot.previous.remove(index);
        }
        slot.status = status;
    }

    pub fn set_status(&self, status: String) {
        self.lock().status = status;
    }

    /// Fenster: Statuszeile.
    pub fn status(&self) -> String {
        self.lock().status.clone()
    }

    /// Audiothread: das aktuelle Sample, falls es neuer ist als `have_generation`. Liefert `None`, wenn
    /// nichts Neues vorliegt oder der Briefkasten gerade gesperrt ist (dann im nächsten Block erneut).
    pub fn try_take(&self, have_generation: u32) -> Option<Arc<LoadedSample>> {
        let mut slot = self.slot.try_lock().ok()?;
        // Ab hier hält der Audiothread `have_generation` höchstens noch bis zum Ende dieses Aufrufs.
        slot.protected = [have_generation, 0];
        let current = slot.current.as_ref()?;
        if current.generation == have_generation {
            return None;
        }
        let taken = Arc::clone(current);
        slot.protected[1] = taken.generation;
        Some(taken)
    }
}
