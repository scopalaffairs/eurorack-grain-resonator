//! Reine Gestenlogik der Regler, ohne egui und ohne Host: Winkel des Zeigers und jede zusammenhängende Änderung als
//! Folge `Begin`, `Set`, `End` (normalisierte Werte). Der Host sieht sie über `gestures::apply` als begin/set/end.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Begin,
    /// Normalisierter Wert 0 bis 1 der vorhandenen Parameterrange.
    Set(f32),
    End,
}

/// Sichtbarer Drehbereich: von links unten (Minimum) über 12 Uhr (Mitte) nach rechts unten (Maximum).
pub const SWEEP_DEG: f32 = 270.0;

/// Ziehen über diese Strecke in Pixeln fährt den ganzen Bereich; Shift macht es zehnmal feiner.
pub const DRAG_RANGE_PX: f32 = 200.0;
pub const FINE_FACTOR: f32 = 0.1;

/// Winkel des Zeigers in Bogenmaß, 0 bei 12 Uhr, positiv im Uhrzeigersinn. Der normalisierte Wert kommt aus der
/// vorhandenen Parameterrange, es gibt keine zweite Kennlinie.
pub fn pointer_angle(normalized: f32) -> f32 {
    (normalized.clamp(0.0, 1.0) - 0.5) * SWEEP_DEG.to_radians()
}

/// Eine Ziehgeste. Sie rechnet vom eigenen Stand weiter, nicht vom Wert, den der Host zwischendurch meldet: Wer zieht,
/// gewinnt bis zum Loslassen.
#[derive(Clone, Default)]
pub struct Gesture {
    value: Option<f32>,
}

impl Gesture {
    pub fn is_active(&self) -> bool {
        self.value.is_some()
    }

    /// Ein Schritt der Geste. `current` ist der Wert beim ersten Aufruf, `dy_px` die Bewegung seit dem letzten Aufruf
    /// (nach oben negativ, das erhöht den Wert).
    pub fn drag(&mut self, current: f32, dy_px: f32, fine: bool) -> Vec<Edit> {
        let mut edits = Vec::new();
        let value = match self.value {
            Some(v) => v,
            None => {
                edits.push(Edit::Begin);
                current.clamp(0.0, 1.0)
            }
        };
        let scale = if fine { FINE_FACTOR } else { 1.0 };
        let next = (value - dy_px / DRAG_RANGE_PX * scale).clamp(0.0, 1.0);
        self.value = Some(next);
        edits.push(Edit::Set(next));
        edits
    }

    /// Loslassen. Ohne laufende Geste, und beim zweiten Aufruf, ist die Folge leer.
    pub fn finish(&mut self) -> Vec<Edit> {
        if self.value.take().is_some() { vec![Edit::End] } else { Vec::new() }
    }

    /// Abbruch (Fokusverlust, Fenster zu): dasselbe wie Loslassen, damit nie ein `Begin` ohne `End` bleibt.
    pub fn cancel(&mut self) -> Vec<Edit> {
        self.finish()
    }

    /// Vergisst die Geste, ohne etwas zu senden: für den Fall, dass sie von außen schon beendet wurde.
    pub fn reset(&mut self) {
        self.value = None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKey {
    Up,
    Down,
    FineUp,
    FineDown,
    Home,
    End,
}

/// Eine Taste ist eine vollständige Geste. `step(aktuell, aufwärts, fein)` liefert den nächsten normalisierten Wert
/// (im Plugin `Param::next_normalized_step` und `previous_normalized_step`).
pub fn key_edits(current: f32, key: StepKey, step: impl Fn(f32, bool, bool) -> f32) -> Vec<Edit> {
    let target = match key {
        StepKey::Home => 0.0,
        StepKey::End => 1.0,
        StepKey::Up => step(current, true, false),
        StepKey::Down => step(current, false, false),
        StepKey::FineUp => step(current, true, true),
        StepKey::FineDown => step(current, false, true),
    };
    vec![Edit::Begin, Edit::Set(target.clamp(0.0, 1.0)), Edit::End]
}

/// Eingegebener Text: gültig ergibt eine vollständige Geste, ungültig nichts (der Wert bleibt, wie er ist).
pub fn entry_edits(text: &str, parse: impl Fn(&str) -> Option<f32>) -> Vec<Edit> {
    match parse(text) {
        Some(n) if n.is_finite() => vec![Edit::Begin, Edit::Set(n.clamp(0.0, 1.0)), Edit::End],
        _ => Vec::new(),
    }
}
