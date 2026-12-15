//! Personal color labels, independent of fluorescence and safety indicators.
use crate::model::ColorTag;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

pub fn color(tag: ColorTag) -> Option<Color32> {
    Some(match tag {
        ColorTag::None => return None,
        ColorTag::Red => Color32::from_rgb(255, 95, 87),
        ColorTag::Orange => Color32::from_rgb(255, 159, 67),
        ColorTag::Yellow => Color32::from_rgb(255, 214, 74),
        ColorTag::Green => Color32::from_rgb(72, 205, 107),
        ColorTag::Blue => Color32::from_rgb(74, 151, 255),
        ColorTag::Purple => Color32::from_rgb(189, 121, 248),
        ColorTag::Gray => Color32::from_rgb(154, 161, 175),
    })
}

pub fn dot(ui: &mut egui::Ui, tag: ColorTag) {
    if let Some(color) = color(tag) {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 5.0, color);
        response.on_hover_text(format!("Color tag: {}", tag.label()));
    }
}

/// Select a dot to apply a color; selecting it again or pressing Clear removes it.
/// The caller controls persistence (immediate on details, staged on the edit form).
pub fn picker(ui: &mut egui::Ui, tag: &mut ColorTag) -> bool {
    let original = *tag;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Color tag").size(11.0).strong());
        for choice in ColorTag::COLORS {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
            let selected = *tag == choice;
            if selected || response.hovered() || response.has_focus() {
                ui.painter().circle_stroke(rect.center(), 10.0,
                    Stroke::new(if selected { 1.8 } else { 1.0 }, if selected { Color32::WHITE } else { Color32::GRAY }));
            }
            ui.painter().circle_filled(rect.center(), 7.0, color(choice).unwrap());
            if selected {
                let c = rect.center();
                ui.painter().add(egui::Shape::line(vec![c + Vec2::new(-3.2, 0.0), c + Vec2::new(-0.7, 2.8), c + Vec2::new(3.8, -3.2)], Stroke::new(1.6, Color32::from_rgb(25, 27, 34))));
            }
            let response = response.on_hover_text(if selected { format!("Remove {} tag", choice.label()) } else { format!("Set {} tag", choice.label()) });
            if response.clicked() { *tag = if selected { ColorTag::None } else { choice }; }
        }
        if ui.add_enabled(*tag != ColorTag::None, egui::Button::new("Clear")).clicked() {
            *tag = ColorTag::None;
        }
        ui.label(RichText::new(tag.label()).size(10.0).color(Color32::GRAY));
    });
    *tag != original
}
