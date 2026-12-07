//! Geographic ordering of origins relative to the collection map center.

use std::cmp::Ordering;

/// Great-circle distance in kilometers. The map stores its center as [lon, lat].
/// The longitude difference is wrapped to handle the international date line.
pub fn distance_km(center: [f64; 2], lat: f64, lon: f64) -> f64 {
    let center_lat = center[1].to_radians();
    let lat = lat.to_radians();
    let delta_lat = lat - center_lat;
    let delta_lon = ((lon - center[0] + 180.0).rem_euclid(360.0) - 180.0).to_radians();
    let a = (delta_lat / 2.0).sin().powi(2)
        + center_lat.cos() * lat.cos() * (delta_lon / 2.0).sin().powi(2);
    2.0 * 6371.0088 * a.clamp(0.0, 1.0).sqrt().asin()
}

/// Unknown positions are always last; IDs give equal-distance rows a stable order.
pub fn compare_origins(a: Option<f64>, a_id: i64, b: Option<f64>, b_id: i64) -> Ordering {
    let order = match (a, b) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    order.then_with(|| a_id.cmp(&b_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_and_known_distance() {
        assert_eq!(distance_km([24.0, 57.0], 57.0, 24.0), 0.0);
        assert!((distance_km([0.0, 0.0], 0.0, 1.0) - 111.195).abs() < 0.01);
    }

    #[test]
    fn across_date_line() {
        let across = distance_km([179.0, 0.0], 0.0, -179.0);
        assert!((across - 222.39).abs() < 0.01);
        assert!(across < distance_km([179.0, 0.0], 0.0, 170.0));
    }

    #[test]
    fn accounts_for_latitude_and_antipodes() {
        assert!(distance_km([0.0, 80.0], 80.0, 10.0)
            < distance_km([0.0, 80.0], 75.0, 0.0));
        assert!(distance_km([0.0, 0.0], 0.0, 180.0).is_finite());
    }

    #[test]
    fn sorting_changes_with_map_center_and_unknowns_stay_last() {
        let locations = [(1, Some((0.0, 0.0))), (2, Some((0.0, 40.0))), (3, None)];
        for (center, expected) in [([0.0, 0.0], [1, 2, 3]), ([40.0, 0.0], [2, 1, 3])] {
            let mut rows: Vec<_> = locations.iter().map(|(id, coords)| {
                (*id, coords.map(|(lat, lon)| distance_km(center, lat, lon)))
            }).collect();
            rows.sort_by(|a, b| compare_origins(a.1, a.0, b.1, b.0));
            assert_eq!(rows.iter().map(|row| row.0).collect::<Vec<_>>(), expected.to_vec());
        }
        assert_eq!(compare_origins(Some(5.0), 2, Some(5.0), 1), Ordering::Greater);
    }
}
