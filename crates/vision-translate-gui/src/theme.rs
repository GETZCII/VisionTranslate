use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68);

/// Applies VisionTranslate's dark or light visual theme to an `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) {
    let mut visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = ACCENT_BLUE;

    if dark_mode {
        visuals.panel_fill = Color32::from_rgb(15, 18, 25);
        visuals.window_fill = Color32::from_rgb(22, 27, 37);
        visuals.extreme_bg_color = Color32::from_rgb(12, 14, 20);
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(43, 51, 68));
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 36, 49);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(40, 48, 66);
    } else {
        visuals.panel_fill = Color32::from_rgb(245, 247, 251);
        visuals.window_fill = Color32::from_rgb(255, 255, 255);
        visuals.extreme_bg_color = Color32::from_rgb(252, 253, 255);
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(214, 220, 232));
    }

    ctx.set_visuals(visuals);
}

/// Renders a colored status badge inside the UI.
pub fn badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    egui::Frame::NONE
        .fill(color.linear_multiply(0.18))
        .stroke(Stroke::new(1.0_f32, color.linear_multiply(0.55)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).size(11.5).strong().color(color));
        });
}
