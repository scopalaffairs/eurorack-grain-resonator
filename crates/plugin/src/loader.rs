//! Hintergrundaufgabe: Auswahl lesen, laden, im Briefkasten veröffentlichen.

use crate::mailbox::Mailbox;
use crate::params::ErgrParams;
use crate::samples::{choice_hash, load_choice};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::PoisonError;

/// Liest die gespeicherte Auswahl aus `params`, lädt sie in der Samplerate `rate` und veröffentlicht das
/// Ergebnis. Bei einem Fehler wird ein leeres Sample veröffentlicht (die Grains verstummen) und die
/// Statuszeile nennt die Ursache; es gibt nie still einen anderen Klang.
pub fn load_into_mailbox(params: &ErgrParams, dir: Option<&Path>, rate: f32, mailbox: &Mailbox) {
    let choice = params.sample_choice.lock().unwrap_or_else(PoisonError::into_inner).clone();
    match load_choice(&choice, dir, rate) {
        Ok(audio) => mailbox.publish(audio.data, format!("Geladen: {}", audio.description)),
        Err(error) => mailbox.publish(Vec::new(), format!("Fehler: {error}")),
    }
}

/// Der Nutzer wählt einen Eintrag im Fenster: Text und gemeinsamen Hash setzen und `load` aufrufen.
/// Auch der schon gewählte Eintrag lädt neu (die Datei kann inzwischen fehlen oder ersetzt worden sein).
pub fn select_choice(params: &ErgrParams, choice_hash_shared: &AtomicU64, encoded: String, load: impl FnOnce()) {
    choice_hash_shared.store(choice_hash(&encoded), Ordering::Relaxed);
    *params.sample_choice.lock().unwrap_or_else(PoisonError::into_inner) = encoded;
    load();
}
