//! DEM-derived offline terrain footprint and illustrated mountain symbols.
//! The named ridge axes below are used only for labels, never for terrain coverage.
use eframe::egui::{self, Color32, FontId, TextureHandle, TextureOptions, Vec2};
use image::RgbImage;
#[cfg(test)]
use image::GrayImage;

const RIDGE_COLOR: Color32 = Color32::from_rgb(218, 204, 174);
const GRID_WIDTH: u32 = 4320;
const GRID_HEIGHT: u32 = 2160;
const CELLS_PER_DEGREE: f64 = 12.0;
// Inter-anchor spacing is additionally enforced by the precomputed sparse
// geographic point set. At a given zoom only a fraction of index bins
// contain an icon, not one icon in every visible terrain cell.
const SYMBOL_SPACING: f64 = 24.0;
const INK_VARIANTS: u32 = 6;
const INK_CLASSES: u32 = 4;
const ATLAS_CELL: u32 = 128;
const SYMBOL_SIZE: f32 = 32.0;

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

// Approximate label axes for major named ranges. These do not determine the
// mountain mask or symbol placement.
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

struct SymbolLevel {
    step: u32,
    /// RGB channels encode [height class, cell x offset, cell y offset].
    anchors: RgbImage,
}

pub struct MountainLayer {
    footprint: TextureHandle,
    ink_atlas: TextureHandle,
    levels: Vec<SymbolLevel>,
}

const LOD_ASSETS: &[(u32, &[u8])] = &[
    (1, include_bytes!("../assets/mountain_symbols_1.png")),
    (2, include_bytes!("../assets/mountain_symbols_2.png")),
    (4, include_bytes!("../assets/mountain_symbols_4.png")),
    (8, include_bytes!("../assets/mountain_symbols_8.png")),
    (16, include_bytes!("../assets/mountain_symbols_16.png")),
    (32, include_bytes!("../assets/mountain_symbols_32.png")),
    (64, include_bytes!("../assets/mountain_symbols_64.png")),
    (128, include_bytes!("../assets/mountain_symbols_128.png")),
    (256, include_bytes!("../assets/mountain_symbols_256.png")),
];

#[cfg(test)]
fn decode_classes() -> GrayImage {
    let image = image::load_from_memory(include_bytes!("../assets/mountain_classes.png"))
        .expect("Bundled terrain classes are valid").into_luma8();
    assert_eq!(image.dimensions(), (GRID_WIDTH, GRID_HEIGHT));
    image
}

fn decode_levels() -> Vec<SymbolLevel> {
    LOD_ASSETS.iter().map(|&(step, bytes)| {
        let anchors = image::load_from_memory(bytes)
            .expect("Bundled terrain symbol level is valid").into_rgb8();
        assert_eq!(anchors.dimensions(), (GRID_WIDTH.div_ceil(step), GRID_HEIGHT.div_ceil(step)));
        SymbolLevel { step, anchors }
    }).collect()
}

fn symbol_step(rect: egui::Rect, zoom: f64) -> u32 {
    let pixels_per_cell = (f64::from(rect.width()) / f64::from(GRID_WIDTH))
        .max(f64::from(rect.height()) / f64::from(GRID_HEIGHT)) * zoom.max(1.0);
    // These are nested density levels, not a placement lattice. The
    // generator keeps coarser points when adding new points at finer scales.
    let exponent = (SYMBOL_SPACING / pixels_per_cell.max(0.0001))
        .log2().round().clamp(0.0, 8.0) as u32;
    1 << exponent
}

#[cfg(test)]
fn cell_coords(x: u32, y: u32) -> (f64, f64) {
    (-180.0 + (f64::from(x) + 0.5) / CELLS_PER_DEGREE,
        90.0 - (f64::from(y) + 0.5) / CELLS_PER_DEGREE)
}

// This deterministic sub-pixel jitter is also used during offline point
// generation to enforce separation at the actual drawn positions. It does
// not move a symbol out of its classified source cell, even at maximal zoom.
fn mix32(mut v: u32) -> u32 {
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    v ^ (v >> 16)
}

fn symbol_cell_position(x: u32, y: u32) -> (f64, f64) {
    let seed = mix32(x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ 0xa511e9b3);
    let dx = 0.07 + 0.86 * f64::from(seed & 65535) / 65535.0;
    let dy = 0.07 + 0.86 * f64::from(seed >> 16) / 65535.0;
    (f64::from(x)+dx, f64::from(y)+dy)
}

fn symbol_coords(x: u32, y: u32) -> (f64, f64) {
    let (px,py)=symbol_cell_position(x,y);
    (-180.0 + px/CELLS_PER_DEGREE, 90.0-py/CELLS_PER_DEGREE)
}

fn visible_columns(step: u32, lon_half: f64, center_lon: f64, margin: f64) -> Vec<u32> {
    (0..GRID_WIDTH.div_ceil(step)).filter(|&x| {
        let start = x * step;
        let end = (start + step).min(GRID_WIDTH);
        let middle_lon = -180.0 + (f64::from(start) + f64::from(end)) / (2.0 * CELLS_PER_DEGREE);
        let half = f64::from(end - start) / (2.0 * CELLS_PER_DEGREE);
        crate::wrap_longitude(middle_lon - center_lon).abs() <= lon_half + half + margin
    }).collect()
}

impl MountainLayer {
    pub fn load(ctx: &egui::Context) -> Self {
        let rgba = image::load_from_memory(include_bytes!("../assets/mountain_relief.png"))
            .expect("Bundled mountain footprint is valid").into_rgba8();
        let texture = egui::ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
        let footprint = ctx.load_texture("offline_mountain_footprint", texture, TextureOptions::LINEAR);
        let atlas = decode_ink_atlas();
        let texture = egui::ColorImage::from_rgba_unmultiplied(
            [atlas.width() as usize, atlas.height() as usize], atlas.as_raw());
        let ink_atlas = ctx.load_texture("offline_mountain_ink_atlas", texture, TextureOptions::LINEAR);
        Self { footprint, ink_atlas, levels: decode_levels() }
    }

    pub fn draw_area(&self, painter: &egui::Painter, rect: egui::Rect, zoom: f64, center: [f64; 2]) {
        // Exactly the same geographic projection and dateline splitting as
        // the land texture; no screen-space width or invented range buffer.
        crate::draw_map_background(painter, &self.footprint, rect, zoom, center);
    }

    pub fn draw_symbols(&self, painter: &egui::Painter, rect: egui::Rect, zoom: f64, center: [f64; 2]) {
        let step = symbol_step(rect, zoom);
        let Some(level) = self.levels.iter().find(|level| level.step == step) else { return; };
        let lon_half = 180.0 / zoom.max(1.0);
        let lat_half = 90.0 / zoom.max(1.0);
        let margin_lon = 18.0 / f64::from(rect.width().max(1.0)) * lon_half * 2.0;
        let margin_lat = 18.0 / f64::from(rect.height().max(1.0)) * lat_half * 2.0;
        let row0 = (((90.0 - center[1] - lat_half - margin_lat) * CELLS_PER_DEGREE).floor()
            .max(0.0) as u32 / step).min(GRID_HEIGHT.div_ceil(step));
        let row1 = (((90.0 - center[1] + lat_half + margin_lat) * CELLS_PER_DEGREE).ceil()
            .clamp(0.0, f64::from(GRID_HEIGHT)) as u32).div_ceil(step).min(GRID_HEIGHT.div_ceil(step));
        let columns = visible_columns(step, lon_half, center[0], margin_lon);
        let world_width = rect.width() * zoom.max(1.0) as f32;
        // Row order north-to-south makes neighboring illustrated peaks layer
        // naturally; iterate only the visible subset of the chosen LOD.
        for row in row0..row1 {
            for &column in &columns {
                let [class, dx, dy] = level.anchors.get_pixel(column, row).0;
                let x = column * step + u32::from(dx);
                let y = row * step + u32::from(dy);
                if class == 0 || x >= GRID_WIDTH || y >= GRID_HEIGHT { continue; }
                let (lon, lat) = symbol_coords(x, y);
                let anchor = crate::project_map(lon, lat, rect, zoom, center);
                let base_scale = (0.67 + 0.13 * (zoom.max(1.0) as f32).log2()).min(1.0);
                // Deterministic size variation gives the illustration a less
                // mechanical look, without moving any geographic anchor.
                let seed = mix32(x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ 0x4af38b21);
                let scale = base_scale * (0.86 + (seed % 29) as f32 / 100.0);
                // The same mapped terrain cell always retains its artwork and
                // size. The atlas has six hand-designed variations per class,
                // all with transparent gutters and open, asymmetric profiles.
                let variant = (seed >> 8) % INK_VARIANTS;
                for shift in [-world_width, 0.0, world_width] {
                    let p = anchor + Vec2::new(shift, 0.0);
                    if rect.expand(17.0).contains(p) {
                        self.draw_ink_symbol(painter, p, class, variant, scale);
                    }
                }
            }
        }
    }

    fn draw_ink_symbol(&self, painter: &egui::Painter, p: egui::Pos2, class: u8,
        variant: u32, scale: f32) {
        let Some(uv) = ink_uv(class, variant) else { return; };
        let rect = egui::Rect::from_center_size(p, Vec2::splat(SYMBOL_SIZE * scale));
        painter.image(self.ink_atlas.id(), rect, uv, Color32::WHITE);
    }

    pub fn legend(&self, ui: &mut egui::Ui) {
        let (a, _) = ui.allocate_exact_size(Vec2::new(17.0,16.0), egui::Sense::hover());
        self.draw_ink_symbol(ui.painter(), a.center(), 1, 0, 0.85);
        let (b, _) = ui.allocate_exact_size(Vec2::new(21.0,16.0), egui::Sense::hover());
        self.draw_ink_symbol(ui.painter(), b.center()+Vec2::new(0.0,2.0), 4, 0, 0.76);
        ui.label(egui::RichText::new("Hills / mountains").size(10.0).color(RIDGE_COLOR))
            .on_hover_text("Sparse, terrain-derived hill and peak symbols. Stable irregular placement adds detail as the map is zoomed.");
    }
}

fn decode_ink_atlas() -> image::RgbaImage {
    let image = image::load_from_memory(include_bytes!("../assets/mountain_ink_atlas.png"))
        .expect("Bundled ink mountain atlas is valid").into_rgba8();
    assert_eq!(image.dimensions(), (ATLAS_CELL*INK_VARIANTS,ATLAS_CELL*INK_CLASSES));
    image
}

fn ink_uv(class: u8, variant: u32) -> Option<egui::Rect> {
    if class == 0 || u32::from(class) > INK_CLASSES { return None; }
    let column = (variant % INK_VARIANTS) as f32;
    let row = f32::from(class - 1);
    // Exact normalized atlas-cell bounds. Transparent artwork gutters
    // prevent sampling adjacent cells at high-DPI or fractional zoom.
    Some(egui::Rect::from_min_max(
        egui::pos2(column/INK_VARIANTS as f32,row/INK_CLASSES as f32),
        egui::pos2((column+1.0)/INK_VARIANTS as f32,(row+1.0)/INK_CLASSES as f32)))
}

// Geographic names are independent of the DEM footprint. No ridge lines are
// painted. Names remain on top of political borders, below collection markers.
pub fn draw_labels(painter: &egui::Painter, rect: egui::Rect, zoom: f64, center: [f64; 2]) {
    let mut labels: Vec<egui::Rect> = Vec::new();
    for range in RANGES {
        if zoom < range.min_label_zoom { continue; }
        let inner = rect.shrink(18.0);
        let world_width = rect.width() * zoom.max(1.0) as f32;
        // The name remains visible when a segment traverses the viewport,
        // even at zoom levels where neither stored label vertex is visible.
        let mut anchors = Vec::new();
        for pair in range.axis.windows(2) {
            let a = crate::project_map(pair[0][0], pair[0][1], rect, zoom, center);
            let mut b = crate::project_map(pair[1][0], pair[1][1], rect, zoom, center);
            if b.x-a.x>world_width*0.5 { b.x-=world_width; }
            if a.x-b.x>world_width*0.5 { b.x+=world_width; }
            for shift in [-world_width,0.0,world_width] {
                let a=a+Vec2::new(shift,0.0);
                let b=b+Vec2::new(shift,0.0);
                let delta=b-a;
                let t=((rect.center()-a).dot(delta)/delta.length_sq().max(0.001)).clamp(0.0,1.0);
                let pos=a+delta*t;
                if inner.contains(pos) { anchors.push(pos); }
            }
        }
        let anchor=anchors.into_iter()
            .min_by(|a,b| a.distance(rect.center()).total_cmp(&b.distance(rect.center())));
        if let Some(anchor) = anchor {
            let galley = painter.layout_no_wrap(range.name.to_owned(), FontId::proportional(10.0), RIDGE_COLOR);
            let pos = anchor + Vec2::new(7.0,-galley.size().y-8.0);
            let bounds = egui::Rect::from_min_size(pos, galley.size()).expand(2.0);
            if rect.contains(bounds.min) && rect.contains(bounds.max) && !labels.iter().any(|r| r.intersects(bounds)) {
                painter.rect_filled(bounds, 2.0, Color32::from_rgba_unmultiplied(18,23,31,205));
                painter.galley(pos, galley, RIDGE_COLOR);
                labels.push(bounds);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ink_atlas_has_four_increasing_height_classes_and_clear_gutters() {
        let atlas=decode_ink_atlas();
        let mut maximum_heights=[0u32; INK_CLASSES as usize];
        let mut minimum_heights=[ATLAS_CELL; INK_CLASSES as usize];
        for row in 0..INK_CLASSES {
            for col in 0..INK_VARIANTS {
                let mut top=ATLAS_CELL;
                let mut bottom=0;
                for y in 0..ATLAS_CELL {
                    for x in 0..ATLAS_CELL {
                        if atlas.get_pixel(col*ATLAS_CELL+x,row*ATLAS_CELL+y).0[3]>0 {
                            assert!(x>=2 && y>=2 && x<ATLAS_CELL-2 && y<ATLAS_CELL-2);
                            top=top.min(y);
                            bottom=bottom.max(y);
                        }
                    }
                }
                assert!(top<bottom,"each variant should contain visible ink");
                let height=bottom-top+1;
                maximum_heights[row as usize]=maximum_heights[row as usize].max(height);
                minimum_heights[row as usize]=minimum_heights[row as usize].min(height);
                let uv=ink_uv((row+1) as u8,col).unwrap();
                assert!(uv.min.x>=0.0 && uv.min.y>=0.0 && uv.max.x<=1.0 && uv.max.y<=1.0);
            }
        }
        for row in 1..INK_CLASSES as usize {
            assert!(minimum_heights[row]>maximum_heights[row-1],
                "every higher class must have taller illustrated relief");
        }
        assert!(ink_uv(0,0).is_none());
        assert!(ink_uv(5,0).is_none());
    }
    #[test]
    fn all_symbol_anchors_are_real_terrain_cells() {
        let classes = decode_classes();
        for level in decode_levels() {
            for (x,y,pixel) in level.anchors.enumerate_pixels() {
                let [class,dx,dy] = pixel.0;
                if class==0 { continue; }
                let cx=x*level.step+u32::from(dx);
                let cy=y*level.step+u32::from(dy);
                assert!(cx<GRID_WIDTH && cy<GRID_HEIGHT && class<=4);
                assert_eq!(classes.get_pixel(cx,cy).0[0],class);
            }
        }
    }
    #[test]
    fn sparse_point_levels_are_nested_and_not_a_filled_grid() {
        let levels=decode_levels();
        let terrain=decode_classes();
        let terrain_count=terrain.pixels().filter(|p| p.0[0]>0).count();
        let finest=&levels[0];
        assert_eq!(finest.step,1);
        let point_count=finest.anchors.pixels().filter(|p| p.0[0]>0).count();
        assert!(point_count<terrain_count/3,"finest zoom must not fill the elevation grid");
        assert!(point_count>terrain_count/10,"retain enough detail at high zoom");
        for pair in levels.windows(2) {
            let (fine,coarse)=(&pair[0],&pair[1]);
            assert_eq!(coarse.step,fine.step*2);
            for (bx,by,pixel) in coarse.anchors.enumerate_pixels() {
                let [class,dx,dy]=pixel.0;
                if class==0 { continue; }
                let (x,y)=(bx*coarse.step+u32::from(dx),by*coarse.step+u32::from(dy));
                let [c,fx,fy]=fine.anchors.get_pixel(x/fine.step,y/fine.step).0;
                assert_eq!((class,x,y),(c,x/fine.step*fine.step+u32::from(fx),
                    y/fine.step*fine.step+u32::from(fy)));
            }
        }
        let (x,y)=symbol_cell_position(200,100);
        assert!(x>200.0 && x<201.0 && y>100.0 && y<101.0);
        let (x2,y2)=symbol_cell_position(201,100);
        assert_ne!(y,y2);
        assert_ne!(x.fract(),x2.fract());
        assert_eq!((x,y),symbol_cell_position(200,100));
    }

    #[test]
    fn sampled_anchor_separation_including_antimeridian() {
        // Check a few representative scales. The full data generation also
        // checks distances using this exact position hash.
        for level in decode_levels().iter().filter(|l| matches!(l.step,8|64|256)) {
            let (w,h)=level.anchors.dimensions();
            for (bx,by,pixel) in level.anchors.enumerate_pixels() {
                let [class,dx,dy]=pixel.0;
                if class==0 { continue; }
                let (x,y)=symbol_cell_position(bx*level.step+u32::from(dx),by*level.step+u32::from(dy));
                for ny in by.saturating_sub(2)..=(by+2).min(h-1) {
                    for d in -3i64..=3 {
                        let nx=(i64::from(bx)+d).rem_euclid(i64::from(w)) as u32;
                        if nx==bx && ny==by { continue; }
                        let [nc,ndx,ndy]=level.anchors.get_pixel(nx,ny).0;
                        if nc==0 { continue; }
                        let (qx,qy)=symbol_cell_position(nx*level.step+u32::from(ndx),ny*level.step+u32::from(ndy));
                        let dx=(x-qx).abs().min(f64::from(GRID_WIDTH)-(x-qx).abs());
                        let distance2=dx*dx+(y-qy)*(y-qy);
                        assert!(distance2+1e-8 >= (1.58*f64::from(level.step)).powi(2));
                    }
                }
            }
        }
    }

    #[test]
    fn visible_columns_wrap_and_zoom_reveals_more_symbols() {
        let rect=egui::Rect::from_min_size(egui::Pos2::ZERO,Vec2::new(1000.0,580.0));
        assert!(symbol_step(rect,1.0)>symbol_step(rect,8.0));
        assert_eq!(symbol_step(rect,256.0),1);
        let columns=visible_columns(8,3.0,179.5,0.0);
        assert!(columns.contains(&0));
        assert!(columns.contains(&(GRID_WIDTH.div_ceil(8)-1)));
        assert!(columns.len()<30);
        assert_eq!(visible_columns(64,180.0,0.0,0.0).len(),GRID_WIDTH.div_ceil(64) as usize);
    }
    #[test]
    fn egui_layer_draws_in_world_regional_and_wrapped_views() {
        let ctx=egui::Context::default();
        let size=Vec2::new(950.0,550.0);
        let mut input=egui::RawInput::default();
        input.screen_rect=Some(egui::Rect::from_min_size(egui::Pos2::ZERO,size));
        input.max_texture_side=Some(4096);
        let output=ctx.run(input,|ctx| {
            let layer=MountainLayer::load(ctx);
            egui::CentralPanel::default().show(ctx,|ui| {
                let rect=ui.available_rect_before_wrap();
                let painter=ui.painter_at(rect);
                for (zoom,center) in [(1.0,[0.0,0.0]),(8.0,[12.0,46.0]),
                    (12.0,[179.0,60.0]),(256.0,[86.9,28.0]),(256.0,[0.0,85.0])] {
                    layer.draw_area(&painter,rect,zoom,center);
                    layer.draw_symbols(&painter,rect,zoom,center);
                    draw_labels(&painter,rect,zoom,center);
                }
            });
        });
        assert!(!output.shapes.is_empty());
    }
    #[test]
    fn grid_registration_and_terrain_classes() {
        let image=decode_classes();
        let (lon,lat)=cell_coords(0,0);
        assert!((lon+179.958333).abs()<0.00001 && (lat-89.958333).abs()<0.00001);
        let class_at=|lon:f64,lat:f64| image.get_pixel(
            ((lon+180.0)*CELLS_PER_DEGREE) as u32,
            ((90.0-lat)*CELLS_PER_DEGREE) as u32).0[0];
        assert_eq!(class_at(-30.,0.),0); // Atlantic Ocean
        assert_eq!(class_at(5.3,52.1),0); // flat Netherlands
        assert!(class_at(86.9,28.0)>=3); // Himalayas
        assert!(class_at(10.5,46.6)>=2); // Alps
    }
}
