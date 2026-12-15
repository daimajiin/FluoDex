//! Offline schematic mountain layer. Coordinates are hand-generalized ridge axes
//! in (longitude, latitude), NOT DEM data, boundaries, elevation or mine locations.
use eframe::egui::{self, Color32, FontId, Stroke, Vec2};

const RIDGE_COLOR: Color32 = Color32::from_rgb(174, 135, 94);

struct Range {
    name: &'static str,
    axis: &'static [[f64; 2]],
    min_label_zoom: f64,
}

macro_rules! ridge {
    ($name:literal, $zoom:literal, $($point:expr),+ $(,)?) => {
        Range { name: $name, min_label_zoom: $zoom, axis: &[$($point),+] }
    };
}

// Major ranges on all continents. The line follows the approximate direction
// and extent of each range rather than outlining the full mountain system.
const RANGES: &[Range] = &[
    // North America
    ridge!("Alaska Range", 3.0, [-153.0, 62.0], [-150.0, 63.1], [-146.0, 63.4], [-143.0, 62.8]),
    ridge!("Brooks Range", 4.0, [-165.0, 68.2], [-153.0, 68.2], [-142.0, 69.0]),
    ridge!("Rocky Mountains", 1.0, [-130.0, 59.0], [-125.0, 55.0], [-119.0, 51.5], [-115.0, 48.5], [-111.0, 45.0], [-109.0, 41.0], [-106.0, 36.0], [-106.0, 33.0]),
    ridge!("Coast Mountains", 5.0, [-137.0, 59.0], [-130.0, 54.0], [-125.0, 51.0], [-123.0, 49.0]),
    ridge!("Cascades", 5.0, [-121.6, 49.0], [-121.5, 46.0], [-121.8, 43.0], [-121.5, 40.5]),
    ridge!("Sierra Nevada", 6.0, [-121.0, 40.2], [-119.7, 38.2], [-118.3, 36.2], [-118.0, 35.1]),
    ridge!("Appalachians", 2.0, [-85.0, 34.0], [-81.0, 36.5], [-78.5, 40.0], [-74.0, 43.5], [-69.0, 47.0], [-58.0, 49.0]),
    ridge!("Sierra Madre Occidental", 4.0, [-109.0, 30.0], [-107.0, 26.0], [-105.0, 23.0], [-104.0, 21.0]),
    ridge!("Sierra Madre Oriental", 5.0, [-101.0, 28.5], [-100.5, 25.0], [-99.0, 22.0], [-98.0, 19.5]),
    ridge!("Central American Cordillera", 5.0, [-93.0, 16.0], [-90.5, 14.8], [-87.0, 13.8], [-85.0, 11.0], [-83.0, 9.5]),
    // South America
    ridge!("Andes", 1.0, [-73.0, 10.0], [-74.0, 5.0], [-78.0, 0.0], [-78.0, -6.0], [-75.0, -12.0], [-70.0, -17.0], [-68.5, -23.0], [-70.0, -30.0], [-70.0, -36.0], [-71.5, -43.0], [-73.0, -49.0], [-69.0, -54.0]),
    ridge!("Guiana Highlands", 4.0, [-66.0, 5.0], [-62.0, 5.5], [-59.0, 4.5]),
    ridge!("Serra do Mar", 5.0, [-48.5, -27.0], [-47.0, -24.0], [-44.5, -23.0], [-42.0, -22.5]),
    // Europe and western Asia
    ridge!("Scandinavian Mountains", 2.0, [7.0, 60.0], [9.0, 62.0], [14.0, 65.0], [18.0, 68.0], [23.0, 70.0]),
    ridge!("Scottish Highlands", 7.0, [-5.2, 57.8], [-4.5, 57.0], [-4.0, 56.6], [-3.4, 56.8]),
    ridge!("Pyrenees", 4.0, [-1.6, 43.0], [0.0, 42.8], [2.0, 42.5], [3.0, 42.4]),
    ridge!("Alps", 3.0, [6.4, 44.1], [7.0, 45.7], [9.5, 46.5], [12.0, 47.0], [15.5, 47.5]),
    ridge!("Apennines", 5.0, [8.8, 44.5], [11.0, 43.8], [13.3, 42.6], [15.3, 40.4], [16.4, 39.2]),
    ridge!("Carpathians", 4.0, [17.0, 48.5], [20.0, 49.4], [24.0, 48.5], [25.8, 46.5], [25.0, 45.4], [22.5, 45.2]),
    ridge!("Dinaric Alps", 6.0, [14.5, 45.5], [17.5, 44.0], [19.5, 42.6], [20.4, 41.0]),
    ridge!("Balkan Mountains", 7.0, [22.5, 43.0], [25.0, 42.8], [27.5, 42.9]),
    ridge!("Ural Mountains", 1.0, [66.0, 68.0], [62.0, 65.0], [59.0, 61.0], [59.0, 56.5], [58.0, 52.0], [58.0, 50.0]),
    ridge!("Caucasus", 3.0, [39.5, 44.0], [42.5, 43.3], [45.0, 42.5], [48.5, 41.0]),
    ridge!("Taurus Mountains", 5.0, [29.5, 36.8], [32.0, 37.0], [35.5, 37.7], [40.0, 38.0]),
    ridge!("Zagros", 3.0, [45.0, 36.0], [48.0, 34.0], [50.0, 32.0], [52.0, 29.5], [56.0, 27.5]),
    ridge!("Alborz", 5.0, [49.0, 37.0], [52.0, 36.0], [55.0, 36.6]),
    // Asia
    ridge!("Hindu Kush", 4.0, [66.0, 35.0], [69.0, 35.8], [72.0, 36.4]),
    ridge!("Pamir", 4.0, [71.0, 38.5], [73.0, 38.5], [75.0, 38.0]),
    ridge!("Karakoram", 4.0, [74.0, 36.6], [76.0, 36.0], [79.0, 35.2]),
    ridge!("Himalayas", 1.0, [74.5, 34.0], [78.0, 31.7], [81.0, 30.0], [85.0, 28.1], [89.0, 27.6], [93.0, 28.0], [96.0, 29.3]),
    ridge!("Kunlun", 3.0, [76.0, 36.5], [82.0, 36.0], [90.0, 35.8], [97.0, 35.5]),
    ridge!("Tian Shan", 3.0, [68.0, 42.0], [73.0, 42.4], [79.0, 42.7], [85.0, 43.2], [95.0, 43.0]),
    ridge!("Altai", 3.0, [83.0, 50.0], [87.0, 49.0], [91.0, 47.5], [96.0, 46.0]),
    ridge!("Sayan Mountains", 5.0, [89.0, 51.5], [94.0, 52.0], [99.0, 52.8], [103.0, 52.0]),
    ridge!("Verkhoyansk Range", 3.0, [128.0, 61.0], [133.0, 65.0], [132.0, 69.0], [129.0, 72.0]),
    ridge!("Chersky Range", 4.0, [139.0, 64.0], [145.0, 65.0], [149.0, 68.0]),
    ridge!("Kamchatka ranges", 5.0, [157.0, 51.5], [159.0, 54.5], [160.0, 57.0], [164.0, 60.0]),
    ridge!("Sikhote-Alin", 5.0, [133.5, 43.0], [136.0, 46.0], [138.0, 49.0]),
    ridge!("Japanese Alps", 7.0, [137.2, 35.4], [137.7, 36.3], [137.8, 37.0]),
    ridge!("Hengduan Mountains", 5.0, [98.0, 25.0], [99.0, 28.0], [99.0, 32.0]),
    ridge!("Qinling Mountains", 6.0, [104.0, 34.0], [108.0, 33.8], [112.0, 33.7]),
    ridge!("Western Ghats", 4.0, [73.5, 19.5], [74.0, 16.5], [75.3, 13.5], [76.8, 10.0], [77.5, 8.5]),
    ridge!("Eastern Ghats", 6.0, [78.5, 12.0], [79.0, 15.0], [82.5, 18.5], [85.0, 20.0]),
    ridge!("Arakan Mountains", 6.0, [93.5, 22.5], [94.0, 19.5], [94.5, 16.5]),
    ridge!("Annamite Range", 5.0, [104.0, 20.0], [106.0, 17.0], [107.5, 14.0], [108.0, 12.0]),
    ridge!("Barisan Mountains", 5.0, [95.5, 5.0], [99.0, 1.0], [101.0, -1.5], [104.0, -5.0]),
    // Africa
    ridge!("Atlas Mountains", 2.0, [-9.0, 30.5], [-5.0, 32.0], [0.0, 34.5], [6.0, 35.0], [9.5, 36.0]),
    ridge!("Ahaggar", 5.0, [4.0, 22.0], [6.0, 23.5], [8.0, 24.0]),
    ridge!("Tibesti", 5.0, [16.5, 20.5], [18.0, 21.0], [19.5, 22.0]),
    ridge!("Ethiopian Highlands", 3.0, [37.0, 7.0], [38.0, 10.0], [39.0, 13.5]),
    ridge!("Rwenzori Mountains", 8.0, [29.8, -0.2], [30.0, 0.3], [30.1, 0.7]),
    ridge!("Eastern Arc Mountains", 5.0, [37.0, -3.5], [37.8, -6.5], [36.0, -8.0]),
    ridge!("Drakensberg", 4.0, [28.0, -31.0], [29.5, -29.0], [30.5, -26.0], [30.5, -24.0]),
    ridge!("Cape Fold Mountains", 6.0, [18.7, -34.0], [21.0, -33.5], [24.5, -33.7]),
    ridge!("Madagascar Highlands", 5.0, [48.0, -14.5], [47.5, -18.0], [46.8, -21.0], [46.0, -23.0]),
    // Oceania and Antarctica
    ridge!("Great Dividing Range", 2.0, [145.0, -16.0], [146.0, -20.0], [149.0, -24.0], [151.5, -28.0], [150.5, -33.0], [147.0, -36.5], [143.5, -37.5]),
    ridge!("MacDonnell Ranges", 6.0, [131.0, -23.8], [133.5, -23.6], [136.0, -23.3]),
    ridge!("Central Range (New Guinea)", 4.0, [137.0, -4.0], [141.0, -4.5], [145.0, -6.0], [149.0, -9.0]),
    ridge!("Southern Alps", 4.0, [167.0, -45.0], [170.0, -43.5], [172.0, -42.0]),
    ridge!("Transantarctic Mountains", 2.0, [-172.0, -84.5], [170.0, -84.0], [160.0, -79.0], [162.0, -75.0], [164.0, -71.0]),
    ridge!("Antarctic Peninsula", 4.0, [-70.0, -73.0], [-66.0, -69.0], [-63.0, -65.0]),
];

fn peak(painter: &egui::Painter, p: egui::Pos2, size: f32, stroke: Stroke) {
    painter.add(egui::Shape::line(vec![p + Vec2::new(-size, size * 0.5), p + Vec2::new(0.0, -size), p + Vec2::new(size, size * 0.5)], stroke));
}

pub fn legend(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
    peak(ui.painter(), rect.center(), 4.0, Stroke::new(1.3, RIDGE_COLOR));
    ui.label(egui::RichText::new("Mountains (schematic)").size(10.0).color(RIDGE_COLOR));
}

pub fn draw(painter: &egui::Painter, rect: egui::Rect, zoom: f64, center: [f64; 2]) {
    let world_width = rect.width() * zoom.max(1.0) as f32;
    let band_width = (3.0 + (zoom as f32).sqrt() * 1.5).clamp(4.5, 14.0);
    let band = Stroke::new(band_width, Color32::from_rgba_unmultiplied(139, 102, 67, 55));
    let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(174, 135, 94, 165));
    let peak_stroke = Stroke::new(1.15, RIDGE_COLOR);
    let mut labels: Vec<egui::Rect> = Vec::new();
    for range in RANGES {
        // Avoid drawing dense local ranges at world scale. The broad bands
        // continue to follow the same axes during pan/zoom.
        if zoom < (range.min_label_zoom / 2.5).max(1.0) { continue; }
        let points: Vec<_> = range.axis.iter().map(|p| crate::project_map(p[0], p[1], rect, zoom, center)).collect();
        // Reject ranges outside the visible viewport, including the wrap seam.
        let visible = points.windows(2).any(|pair| {
            let a = pair[0];
            let mut b = pair[1];
            if b.x - a.x > world_width * 0.5 { b.x -= world_width; }
            if a.x - b.x > world_width * 0.5 { b.x += world_width; }
            [-world_width, 0.0, world_width].into_iter().any(|shift| {
                let offset = Vec2::new(shift, 0.0);
                egui::Rect::from_two_pos(a + offset, b + offset).expand(8.0).intersects(rect)
            })
        });
        if !visible { continue; }
        crate::draw_projected_map_path(painter, range.axis.iter().copied(), rect, zoom, center, band);
        crate::draw_projected_map_path(painter, range.axis.iter().copied(), rect, zoom, center, line);
        let mut anchor_candidates = points.clone();
        for pair in points.windows(2) {
            let a = pair[0];
            let mut b = pair[1];
            // Reconnect only across the wrapping seam, never across the map.
            if b.x - a.x > world_width * 0.5 { b.x -= world_width; }
            if a.x - b.x > world_width * 0.5 { b.x += world_width; }
            let delta = b - a;
            let len = delta.length();
            if len < 9.0 { continue; }
            let count = (len / 25.0).ceil().max(1.0) as usize;
            for i in 0..count {
                let p = a + delta * ((i as f32 + 0.5) / count as f32);
                for shift in [-world_width, 0.0, world_width] {
                    let p = p + Vec2::new(shift, 0.0);
                    if rect.shrink(5.0).contains(p) {
                        peak(painter, p, 3.3, peak_stroke);
                        if zoom >= range.min_label_zoom { anchor_candidates.push(p); }
                    }
                }
            }
        }
        if zoom >= range.min_label_zoom {
            // Prefer a visible interior vertex. At high zoom a remote midpoint
            // may be off-screen even when the range itself is visible.
            let inner = rect.shrink(18.0);
            let anchor = anchor_candidates.iter().filter(|p| inner.contains(**p))
                .min_by(|a, b| a.distance(rect.center()).total_cmp(&b.distance(rect.center())));
            if let Some(anchor) = anchor {
                let font = FontId::proportional(10.0);
                let galley = painter.layout_no_wrap(range.name.to_owned(), font, RIDGE_COLOR);
                let pos = *anchor + Vec2::new(6.0, -galley.size().y - 5.0);
                let bounds = egui::Rect::from_min_size(pos, galley.size()).expand(2.0);
                if rect.contains(bounds.min) && rect.contains(bounds.max) && !labels.iter().any(|r| r.intersects(bounds)) {
                    painter.rect_filled(bounds, 2.0, Color32::from_rgba_unmultiplied(18, 23, 31, 205));
                    painter.galley(pos, galley, RIDGE_COLOR);
                    labels.push(bounds);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_axes_are_valid_geographic_coordinates() {
        assert!(RANGES.len() >= 50);
        for range in RANGES {
            assert!(range.axis.len() >= 2);
            for [lon, lat] in range.axis {
                assert!((-180.0..=180.0).contains(lon));
                assert!((-90.0..=90.0).contains(lat));
            }
        }
    }
}
