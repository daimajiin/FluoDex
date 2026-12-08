use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct CountryShape {
    pub name: String,
    pub rings: Vec<Vec<[f64; 2]>>,
}

pub fn load_world() -> Vec<CountryShape> {
    let raw = include_str!("../assets/world_countries_lowres.geojson");
    let Ok(value) = serde_json::from_str::<Value>(raw) else { return Vec::new(); };
    let mut result = Vec::new();
    let Some(features) = value.get("features").and_then(Value::as_array) else { return result; };
    for feature in features {
        let name = feature.pointer("/properties/name").and_then(Value::as_str).unwrap_or("Unknown").to_string();
        let Some(geometry) = feature.get("geometry") else { continue; };
        let kind = geometry.get("type").and_then(Value::as_str).unwrap_or("");
        let Some(coords) = geometry.get("coordinates") else { continue; };
        let mut rings = Vec::new();
        match kind {
            "Polygon" => parse_polygon(coords, &mut rings),
            "MultiPolygon" => if let Some(polygons) = coords.as_array() { for polygon in polygons { parse_polygon(polygon, &mut rings); } },
            _ => {}
        }
        result.push(CountryShape { name, rings });
    }
    result
}

fn parse_polygon(value: &Value, out: &mut Vec<Vec<[f64; 2]>>) {
    if let Some(rings) = value.as_array() {
        for ring in rings {
            if let Some(points) = ring.as_array() {
                let mut parsed = Vec::new();
                for point in points {
                    if let Some(pair) = point.as_array() {
                        if pair.len() >= 2 {
                            if let (Some(lon), Some(lat)) = (pair[0].as_f64(), pair[1].as_f64()) {
                                parsed.push([lon, lat]);
                            }
                        }
                    }
                }
                if parsed.len() >= 3 { out.push(parsed); }
            }
        }
    }
}

pub fn country_at(countries: &[CountryShape], lon: f64, lat: f64) -> Option<String> {
    countries.iter().find(|country| country.rings.first().map(|ring| point_in_ring(lon, lat, ring)).unwrap_or(false)).map(|c| c.name.clone())
}

/// Normalizes common alternate country names to the names used in the map data.
pub fn canonical_country_key(country_name: &str) -> String {
    let normalized = normalize_country_name(country_name);
    let aliases: &[(&str, &str)] = &[
        ("usa", "unitedstatesofamerica"),
        ("us", "unitedstatesofamerica"),
        ("unitedstates", "unitedstatesofamerica"),
        ("uk", "unitedkingdom"),
        ("greatbritain", "unitedkingdom"),
        ("britain", "unitedkingdom"),
        ("russianfederation", "russia"),
        ("czechrepublic", "czechia"),
        ("ivorycoast", "ctedivoire"),
        ("drc", "demrepcongo"),
        ("drcongo", "demrepcongo"),
        ("democraticrepublicofthecongo", "demrepcongo"),
        ("republicofthecongo", "congo"),
    ];
    aliases.iter()
        .find(|(alias, _)| *alias == normalized.as_str())
        .map(|(_, canonical)| (*canonical).to_string())
        .unwrap_or(normalized)
}

/// Returns an approximate center point for a country polygon. The largest
/// outer ring is used so archipelagos and overseas territories do not pull the
/// marker far away from the country's main landmass.
pub fn country_center(countries: &[CountryShape], country_name: &str) -> Option<(f64, f64)> {
    let lookup = canonical_country_key(country_name);
    let country = countries.iter().find(|country| normalize_country_name(&country.name) == lookup)?;
    let mut best: Option<(f64, f64, f64)> = None;
    for ring in &country.rings {
        if let Some((lon, lat, area)) = ring_centroid(ring) {
            if best.as_ref().map(|(best_area, _, _)| area > *best_area).unwrap_or(true) {
                best = Some((area, lon, lat));
            }
        }
    }
    best.map(|(_, lon, lat)| (lat, lon))
}

fn normalize_country_name(value: &str) -> String {
    value.chars().filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase).collect()
}

fn ring_centroid(ring: &[[f64; 2]]) -> Option<(f64, f64, f64)> {
    if ring.len() < 3 { return None; }
    let mut points = Vec::with_capacity(ring.len());
    let mut previous_lon: Option<f64> = None;
    for point in ring {
        let mut lon = point[0];
        if let Some(previous) = previous_lon {
            while lon - previous > 180.0 { lon -= 360.0; }
            while lon - previous < -180.0 { lon += 360.0; }
        }
        previous_lon = Some(lon);
        points.push([lon, point[1]]);
    }

    let mut area_twice = 0.0;
    let mut centroid_lon_sum = 0.0;
    let mut centroid_lat_sum = 0.0;
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        let cross = points[index][0] * points[next][1] - points[next][0] * points[index][1];
        area_twice += cross;
        centroid_lon_sum += (points[index][0] + points[next][0]) * cross;
        centroid_lat_sum += (points[index][1] + points[next][1]) * cross;
    }

    if area_twice.abs() < 1e-10 {
        let lon = points.iter().map(|point| point[0]).sum::<f64>() / points.len() as f64;
        let lat = points.iter().map(|point| point[1]).sum::<f64>() / points.len() as f64;
        return Some(((lon + 180.0).rem_euclid(360.0) - 180.0, lat, 0.0));
    }

    let lon = centroid_lon_sum / (3.0 * area_twice);
    let lat = centroid_lat_sum / (3.0 * area_twice);
    Some(((lon + 180.0).rem_euclid(360.0) - 180.0, lat, area_twice.abs() * 0.5))
}

fn point_in_ring(x: f64, y: f64, ring: &[[f64; 2]]) -> bool {
    let mut inside = false;
    if ring.len() < 3 { return false; }
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let xi = ring[i][0]; let yi = ring[i][1];
        let xj = ring[j][0]; let yj = ring[j][1];
        let intersects = ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi);
        if intersects { inside = !inside; }
        j = i;
    }
    inside
}

#[derive(Clone, Debug, Default)]
pub struct MapLine {
    pub points: Vec<[f32; 2]>,
    pub bounds: [f32; 4], // min lon, min lat, max lon, max lat
}

/// Linework at a single level of detail. The country lookup data is separate.
#[derive(Clone, Debug, Default)]
pub struct MapLinework {
    pub coastlines: Vec<MapLine>,
    pub country_borders: Vec<MapLine>,
    pub state_borders: Vec<MapLine>,
}

// Maximum geographic simplification error, from coarsest to finest. Keep in
// sync with scripts/generate-map-lod.py. The last fallback is the original data.
const LOD_TOLERANCES: [f64; 4] = [0.4, 0.16, 0.064, 0.0256];
const MAX_LOD_ERROR_POINTS: f64 = 1.2;

#[derive(Clone, Debug, Default)]
pub struct MapDetail {
    simplified: [MapLinework; 4],
    full: MapLinework,
}

fn map_lod_index(zoom: f64, width: f32, height: f32) -> Option<usize> {
    // Use the larger of the two axes so the geographic error stays bounded
    // in logical screen points, including after resizing the map window.
    let points_per_degree = zoom.max(1.0)
        * (f64::from(width) / 360.0).max(f64::from(height) / 180.0);
    LOD_TOLERANCES.iter().position(|tolerance| {
        *tolerance * points_per_degree <= MAX_LOD_ERROR_POINTS
    })
}

impl MapDetail {
    pub fn for_view(&self, zoom: f64, width: f32, height: f32) -> &MapLinework {
        match map_lod_index(zoom, width, height) {
            Some(index) => &self.simplified[index],
            None => &self.full,
        }
    }
}

fn load_linework(coastlines: &[u8], country_borders: &[u8], state_borders: &[u8]) -> MapLinework {
    MapLinework {
        coastlines: parse_line_asset(coastlines),
        country_borders: parse_line_asset(country_borders),
        state_borders: parse_line_asset(state_borders),
    }
}

pub fn load_map_detail() -> MapDetail {
    // The simplified paths are generated offline and parsed once at startup,
    // not recalculated when panning, zooming or drawing a frame.
    MapDetail {
        simplified: [
            load_linework(
                include_bytes!("../assets/map_coastlines_lod0.bin"),
                include_bytes!("../assets/map_country_borders_lod0.bin"),
                include_bytes!("../assets/map_state_borders_lod0.bin"),
            ),
            load_linework(
                include_bytes!("../assets/map_coastlines_lod1.bin"),
                include_bytes!("../assets/map_country_borders_lod1.bin"),
                include_bytes!("../assets/map_state_borders_lod1.bin"),
            ),
            load_linework(
                include_bytes!("../assets/map_coastlines_lod2.bin"),
                include_bytes!("../assets/map_country_borders_lod2.bin"),
                include_bytes!("../assets/map_state_borders_lod2.bin"),
            ),
            load_linework(
                include_bytes!("../assets/map_coastlines_lod3.bin"),
                include_bytes!("../assets/map_country_borders_lod3.bin"),
                include_bytes!("../assets/map_state_borders_lod3.bin"),
            ),
        ],
        full: load_linework(
            include_bytes!("../assets/map_coastlines.bin"),
            include_bytes!("../assets/map_country_borders.bin"),
            include_bytes!("../assets/map_state_borders.bin"),
        ),
    }
}

fn parse_line_asset(bytes: &[u8]) -> Vec<MapLine> {
    if bytes.len() < 8 || &bytes[..4] != b"FDM1" {
        return Vec::new();
    }
    let mut cursor = 4usize;
    let Some(line_count) = read_u32(bytes, &mut cursor) else { return Vec::new(); };
    let mut lines = Vec::with_capacity(line_count.min(100_000) as usize);
    for _ in 0..line_count {
        let Some(point_count) = read_u32(bytes, &mut cursor) else { break; };
        if point_count < 2 || point_count > 100_000 || cursor.saturating_add(point_count as usize * 8) > bytes.len() {
            break;
        }
        let mut points = Vec::with_capacity(point_count as usize);
        for _ in 0..point_count {
            let lon = f32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
            let lat = f32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap());
            cursor += 8;
            if lon.is_finite() && lat.is_finite() {
                points.push([lon, lat]);
            }
        }
        if points.len() >= 2 {
            let mut min_lon = f32::INFINITY;
            let mut min_lat = f32::INFINITY;
            let mut max_lon = f32::NEG_INFINITY;
            let mut max_lat = f32::NEG_INFINITY;
            for point in &points {
                min_lon = min_lon.min(point[0]);
                min_lat = min_lat.min(point[1]);
                max_lon = max_lon.max(point[0]);
                max_lat = max_lat.max(point[1]);
            }
            lines.push(MapLine { points, bounds: [min_lon, min_lat, max_lon, max_lat] });
        }
    }
    lines
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Option<u32> {
    let end = (*cursor).checked_add(4)?;
    let value = u32::from_le_bytes(bytes.get(*cursor..end)?.try_into().ok()?);
    *cursor = end;
    Some(value)
}

#[cfg(test)]
mod lod_tests {
    use super::*;

    #[test]
    fn zoom_and_window_size_choose_finer_linework() {
        assert_eq!(map_lod_index(1.0, 900.0, 500.0), Some(0));
        assert_eq!(map_lod_index(2.0, 900.0, 500.0), Some(1));
        assert_eq!(map_lod_index(4.0, 900.0, 500.0), Some(2));
        assert_eq!(map_lod_index(8.0, 900.0, 500.0), Some(3));
        assert_eq!(map_lod_index(24.0, 900.0, 500.0), None);
        assert_eq!(map_lod_index(1.0, 1800.0, 1000.0), Some(1));
        assert_eq!(map_lod_index(1.0, 900.0, 500.0), Some(0));
    }

    fn point_count(level: &MapLinework) -> usize {
        level.coastlines.iter().chain(&level.country_borders)
            .chain(&level.state_borders).map(|line| line.points.len()).sum()
    }

    #[test]
    fn bundled_lod_assets_reduce_points_and_restore_original_detail() {
        let map = load_map_detail();
        let counts: Vec<usize> = map.simplified.iter().map(point_count).collect();
        assert!(counts[0] > 0);
        assert!(counts.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(counts[3] < point_count(&map.full));
        assert!(counts[0] * 20 < point_count(&map.full));
        assert!(std::ptr::eq(map.for_view(256.0, 900.0, 500.0), &map.full));
        for level in map.simplified.iter().chain(std::iter::once(&map.full)) {
            for layer in [&level.coastlines, &level.country_borders, &level.state_borders] {
                assert!(!layer.is_empty());
                for line in layer {
                    assert!(line.points.len() >= 2);
                    assert!(line.points.windows(2).all(|p| (p[1][0] - p[0][0]).abs() <= 180.0));
                }
            }
        }
    }
}
