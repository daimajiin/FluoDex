//! Compact, font-independent specimen hazard indicators.
use eframe::egui::{self, Color32, FontId, Pos2, Stroke, Vec2};

pub const BADGE_HEIGHT: f32 = 20.0;
const BADGE_WIDTH: f32 = 35.0;
const FILL: Color32 = Color32::from_rgb(21, 25, 33);

#[derive(Clone, Copy)]
enum Hazard { Radioactivity, Toxicity, Hygroscopic }

// The level comes from the user's saved 0–3 rating, not a mineral-name lookup.
fn level_style(level: i32) -> Option<(Color32, &'static str)> {
    match level {
        1 => Some((Color32::from_rgb(242, 211, 82), "Low")),
        2 => Some((Color32::from_rgb(255, 156, 65), "Medium")),
        3 => Some((Color32::from_rgb(255, 95, 106), "High")),
        _ => None,
    }
}

pub fn has_risk(radioactivity: i32, toxicity: i32, hygroscopic: bool) -> bool {
    level_style(radioactivity).is_some() || level_style(toxicity).is_some() || hygroscopic
}

pub fn draw_risks(ui: &mut egui::Ui, radioactivity: i32, toxicity: i32, hygroscopic: bool) {
    for (hazard, level, title) in [
        (Hazard::Radioactivity, radioactivity, "Radioactivity"),
        (Hazard::Toxicity, toxicity, "Toxicity"),
    ] {
        if let Some((color, label)) = level_style(level) {
            draw_badge(ui, hazard, color, Some(level), &format!("{title}: {level}/3 · {label}"));
        }
    }
    if hygroscopic {
        draw_hygroscopic(ui);
    }
}

fn draw_hygroscopic(ui: &mut egui::Ui) {
    draw_badge(ui, Hazard::Hygroscopic, Color32::from_rgb(112, 190, 245), None, "Hygroscopic");
}

fn draw_badge(ui: &mut egui::Ui, hazard: Hazard, color: Color32, level: Option<i32>, tooltip: &str) {
    let width = if level.is_some() { BADGE_WIDTH } else { BADGE_HEIGHT };
    // Hover only: the badges must not steal the gallery card's click target.
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, BADGE_HEIGHT), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(4.0), FILL);
    painter.rect_stroke(rect, egui::Rounding::same(4.0), Stroke::new(1.0_f32, color.gamma_multiply(0.7)));
    let center = if level.is_some() {
        Pos2::new(rect.left() + 10.0, rect.center().y)
    } else { rect.center() };
    paint_symbol(painter, center, hazard, color);
    if let Some(level) = level {
        painter.text(Pos2::new(rect.right() - 9.0, rect.center().y), egui::Align2::CENTER_CENTER,
            level.to_string(), FontId::proportional(11.0), color);
    }
    response.on_hover_text(tooltip);
}

fn paint_symbol(painter: &egui::Painter, center: Pos2, hazard: Hazard, color: Color32) {
    match hazard {
        Hazard::Radioactivity => {
            // Three 60-degree lobes and a central dot, painted as geometry.
            for i in 0..3 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 3.0;
                let mut points = vec![center];
                for j in 0..=8 {
                    let a = angle - std::f32::consts::FRAC_PI_6 + j as f32 * std::f32::consts::PI / 24.0;
                    points.push(center + Vec2::new(a.cos(), a.sin()) * 7.0);
                }
                painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
            }
            painter.circle_filled(center, 3.1, FILL);
            painter.circle_filled(center, 1.8, color);
        }
        Hazard::Toxicity => {
            // Biohazard (☣): three outward-facing crescents and the connecting ring.
            // Paint geometry instead of a glyph so every platform shows the same symbol.
            let directions = [
                Vec2::new(0.0, -1.0),
                Vec2::new(0.8660254, 0.5),
                Vec2::new(-0.8660254, 0.5),
            ];
            painter.circle_stroke(center, 3.9, Stroke::new(1.25_f32, color));
            for direction in directions {
                painter.circle_filled(center + direction * 3.5, 4.25, color);
            }
            for direction in directions {
                painter.circle_filled(center + direction * 4.85, 3.65, FILL);
            }
            painter.circle_filled(center, 1.65, FILL);
        }
        Hazard::Hygroscopic => {
            painter.add(egui::Shape::convex_polygon(vec![
                center + Vec2::new(0.0, -7.0), center + Vec2::new(5.0, 1.0),
                center + Vec2::new(4.0, 5.0), center + Vec2::new(0.0, 7.0),
                center + Vec2::new(-4.0, 5.0), center + Vec2::new(-5.0, 1.0),
            ], color, Stroke::NONE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_have_distinct_colors_and_zero_is_hidden() {
        assert!(level_style(0).is_none());
        assert!(level_style(-1).is_none());
        assert!(level_style(4).is_none());
        let styles: Vec<_> = (1..=3).map(|n| level_style(n).unwrap()).collect();
        assert_eq!([styles[0].1, styles[1].1, styles[2].1], ["Low", "Medium", "High"]);
        assert_ne!(styles[0].0, styles[1].0);
        assert_ne!(styles[1].0, styles[2].0);
        assert_ne!(styles[0].0, styles[2].0);
    }

    #[test]
    fn any_indicator_is_enough_to_show_the_gallery_row() {
        for r in 0..=3 {
            for t in 0..=3 {
                for hygroscopic in [false, true] {
                    assert_eq!(has_risk(r, t, hygroscopic), r > 0 || t > 0 || hygroscopic);
                }
            }
        }
    }
}
