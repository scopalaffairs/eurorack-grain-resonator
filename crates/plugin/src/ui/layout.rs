//! Geometrie der Oberfläche in egui-Punkten bei Zoom 1 (Tabelle „Aufbau der Instrumentansicht“ der Spec) und die
//! beiden Fenstergrößen. Das Layout ist immer 1400 × 840 Punkte; der Zoom (1,0 oder 0,9) macht daraus das Fenster.

use egui::{pos2, vec2, Rect, Vec2};
use std::time::Duration;

pub const REF_SIZE: Vec2 = vec2(1400.0, 840.0);

/// Die beiden Größenstufen: 100 Prozent und 90 Prozent (Startwert).
pub const ZOOMS: [f32; 2] = [1.0, 0.9];

/// Die Stufe, mit der das Fenster zum ersten Mal öffnet (vorgeschlagener Startwert der Spec).
pub const START_ZOOM: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Header,
    Exciter,
    Oscillator,
    Grains,
    Memory,
    Resonator,
    Out,
    Signal,
    Monitor,
    Status,
    /// Nur in der Patchbay-Ansicht, anstelle von Exciter bis Out.
    Patchbay,
    Matrix,
}

impl Region {
    pub const INSTRUMENT: [Region; 10] = [
        Region::Header,
        Region::Exciter,
        Region::Oscillator,
        Region::Grains,
        Region::Memory,
        Region::Resonator,
        Region::Out,
        Region::Signal,
        Region::Monitor,
        Region::Status,
    ];
    pub const PATCHBAY_VIEW: [Region; 6] =
        [Region::Header, Region::Patchbay, Region::Matrix, Region::Signal, Region::Monitor, Region::Status];
}

pub fn rect(region: Region) -> Rect {
    let (x, y, w, h) = match region {
        Region::Header => (26.0, 20.0, 1348.0, 70.0),
        Region::Exciter => (26.0, 104.0, 230.0, 296.0),
        Region::Oscillator => (26.0, 408.0, 230.0, 204.0),
        Region::Grains => (264.0, 104.0, 334.0, 508.0),
        Region::Memory => (606.0, 104.0, 238.0, 508.0),
        Region::Resonator => (852.0, 104.0, 366.0, 508.0),
        Region::Out => (1226.0, 104.0, 148.0, 508.0),
        Region::Signal => (26.0, 624.0, 386.0, 170.0),
        Region::Monitor => (420.0, 624.0, 954.0, 170.0),
        Region::Status => (26.0, 806.0, 1348.0, 24.0),
        Region::Patchbay => (26.0, 104.0, 966.0, 508.0),
        Region::Matrix => (1000.0, 104.0, 374.0, 508.0),
    };
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Fenstergröße in logischen Pixeln bei einer Zoomstufe.
pub fn window_size(zoom: f32) -> (u32, u32) {
    ((REF_SIZE.x * zoom).round() as u32, (REF_SIZE.y * zoom).round() as u32)
}

/// Fenstergröße in physischen Pixeln bei Zoom und Bildschirmskalierung, nur wenn beide Maße ganzzahlig sind
/// (sonst rundet der Host, und das Fenster passt nicht zum Layout).
pub fn physical_size(zoom: f32, scale: f32) -> Option<(u32, u32)> {
    let whole = |v: f32| ((v - v.round()).abs() < 1e-3).then_some(v.round() as u32);
    Some((whole(REF_SIZE.x * zoom * scale)?, whole(REF_SIZE.y * zoom * scale)?))
}

/// Die größte Stufe, deren Layout in `window` (logische Pixel) passt, sonst die kleinste. Kleinere Fenster als die
/// kompakte Stufe sind nicht unterstützt (Spec).
pub fn fitting_zoom(window: Vec2) -> f32 {
    ZOOMS
        .into_iter()
        .find(|z| REF_SIZE.x * z <= window.x + 0.5 && REF_SIZE.y * z <= window.y + 0.5)
        .unwrap_or(ZOOMS[ZOOMS.len() - 1])
}

/// So lange darf ein Fenster brauchen, um dem Größenwunsch zu folgen.
pub const ZOOM_SETTLE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomCorrection {
    pub zoom: f32,
}

/// egui-baseview setzt den Zoom, bevor es das Fenster ändert, und protokolliert ein Scheitern nur. Der Tracker
/// vergleicht deshalb den gewünschten Zoom mit der tatsächlichen Fenstergröße und korrigiert höchstens einmal je
/// Wunsch, nie in einer Schleife.
pub struct ZoomTracker {
    applied: f32,
    requested_at: Option<Duration>,
}

impl ZoomTracker {
    pub fn new(zoom: f32) -> Self {
        Self { applied: zoom, requested_at: None }
    }

    pub fn request(&mut self, zoom: f32, now: Duration) {
        self.applied = zoom;
        self.requested_at = Some(now);
    }

    pub fn applied(&self) -> f32 {
        self.applied
    }

    /// `window` ist die tatsächliche Fenstergröße in logischen Pixeln, `now` eine beliebige, nicht fallende Zeit.
    pub fn settle(&mut self, window: Vec2, now: Duration) -> Option<ZoomCorrection> {
        let since = self.requested_at?;
        let fits = |z: f32| (window.x - REF_SIZE.x * z).abs() <= 1.0 && (window.y - REF_SIZE.y * z).abs() <= 1.0;
        if fits(self.applied) {
            self.requested_at = None;
            return None;
        }
        if now < since + ZOOM_SETTLE {
            return None;
        }
        self.requested_at = None;
        self.applied = fitting_zoom(window);
        Some(ZoomCorrection { zoom: self.applied })
    }
}
