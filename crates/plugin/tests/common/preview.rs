//! Bild der Oberfläche ohne Host: egui_kittest rendert mit wgpu in ein PNG. Nur zum Ansehen (Scratchpad, nie ins
//! Repo); die Prüfungen der Tests hängen nicht davon ab.
use egui_kittest::wgpu::WgpuTestRenderer;
use egui_kittest::Harness;
use std::path::Path;

/// `size` in egui-Punkten, `pixels_per_point` ist der Zoom (0,9 ergibt bei 1400 × 840 ein Bild von 1260 × 756).
pub fn render_png(size: egui::Vec2, pixels_per_point: f32, path: &Path, mut app: impl FnMut(&mut egui::Ui)) {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(pixels_per_point)
        .renderer(WgpuTestRenderer::new())
        .build_ui(move |ui| app(ui));
    // Die Schrift entsteht beim ersten Bild; vor dem Rendern ein paar Bilder laufen lassen.
    for _ in 0..3 {
        harness.step();
    }
    let image = harness.render().expect("Rendern fehlgeschlagen (kein Grafikadapter?)");
    std::fs::create_dir_all(path.parent().expect("Pfad mit Ordner")).unwrap();
    image.save(path).unwrap();
}
