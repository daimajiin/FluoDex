//! Reusable origin choices derived from the current collection, without changing SQLite.
use crate::model::{Locality, Specimen};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalityChoice {
    pub name: String,
    pub region: String,
    pub country: String,
    pub latitude: String,
    pub longitude: String,
}

impl LocalityChoice {
    fn from_locality(loc: &Locality) -> Option<Self> {
        let name = loc.name.trim();
        let region = loc.region.as_deref().unwrap_or("").trim();
        let country = loc.country.as_deref().unwrap_or("").trim();
        // Ignore synthetic names used for records with only country/region/coordinates.
        if name.is_empty() || name.eq_ignore_ascii_case("Coordinates provided")
            || matches!(loc.location_level.as_str(), "country" | "region" | "coordinates")
            || name.to_lowercase() == country.to_lowercase()
            || name.to_lowercase() == region.to_lowercase()
        {
            return None;
        }
        // Copy a valid coordinate pair only; never introduce a half-filled location.
        let (latitude, longitude) = match (loc.latitude, loc.longitude) {
            (Some(lat), Some(lon)) if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) => {
                // Display full precision, normalizing signed zero for deduplication.
                let format = |v: f64| if v == 0.0 { "0".into() } else { v.to_string() };
                (format(lat), format(lon))
            }
            _ => (String::new(), String::new()),
        };
        Some(Self { name: name.into(), region: region.into(), country: country.into(), latitude, longitude })
    }

    fn key(&self) -> (String, String, String, &str, &str) {
        (self.name.to_lowercase(), self.country.to_lowercase(), self.region.to_lowercase(), &self.latitude, &self.longitude)
    }

    pub fn label(&self) -> String {
        let mut parts = vec![self.name.clone()];
        for part in [&self.region, &self.country] {
            if !part.is_empty() { parts.push(part.clone()); }
        }
        if !self.latitude.is_empty() {
            parts.push(format!("{}, {}", self.latitude, self.longitude));
        } else {
            parts.push("No coordinates".into());
        }
        parts.join(" · ")
    }
}

pub fn saved_localities(specimens: &[Specimen]) -> Vec<LocalityChoice> {
    let mut choices: Vec<_> = specimens.iter()
        .filter_map(|s| s.locality.as_ref())
        .filter_map(LocalityChoice::from_locality)
        .collect();
    choices.sort_by(|a, b| a.key().cmp(&b.key()));
    choices.dedup_by(|a, b| a.key() == b.key());
    choices
}

/// Filter saved choices by the editable mine/locality field, preserving their order.
/// Each whitespace-separated word must occur in the locality name; case is ignored.
pub fn matching_localities(specimens: &[Specimen], query: &str) -> Vec<LocalityChoice> {
    let mut choices = saved_localities(specimens);
    let query = query.to_lowercase();
    let words: Vec<_> = query.split_whitespace().collect();
    if !words.is_empty() {
        choices.retain(|choice| {
            let name = choice.name.to_lowercase();
            words.iter().all(|word| name.contains(*word))
        });
    }
    choices
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specimen(name: &str, country: &str, lat: Option<f64>, lon: Option<f64>, level: &str) -> Specimen {
        Specimen {
            locality: Some(Locality { name: name.into(), country: Some(country.into()), latitude: lat, longitude: lon,
                location_level: level.into(), ..Default::default() }),
            ..Default::default()
        }
    }

    #[test]
    fn alphabetic_and_duplicate_free() {
        let records = vec![
            specimen("Zinc Mine", "Spain", Some(1.0), Some(2.0), "locality"),
            specimen("Alpha Mine", "Mexico", None, None, "locality"),
            specimen(" alpha mine ", " MEXICO ", None, None, "locality"),
            specimen("Spain", "Spain", None, None, "country"),
            specimen("Coordinates provided", "", Some(1.0), Some(2.0), "coordinates"),
            Specimen::default(),
        ];
        let choices = saved_localities(&records);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].name, "Alpha Mine");
        assert_eq!(choices[1].name, "Zinc Mine");
        assert_eq!(choices[1].latitude, "1");
    }

    #[test]
    fn filtering_is_case_insensitive_and_matches_partial_words() {
        let records = vec![
            specimen("Mount Kukisvumchorr", "Russia", None, None, "locality"),
            specimen("Ojuela Mine", "Mexico", None, None, "locality"),
            specimen("Rogerley Mine", "England", None, None, "locality"),
            specimen("Рудник Северный", "Russia", None, None, "locality"),
        ];
        let names = |query: &str| matching_localities(&records, query)
            .into_iter().map(|choice| choice.name).collect::<Vec<_>>();
        assert_eq!(names("kUKI"), vec!["Mount Kukisvumchorr".to_string()]);
        assert_eq!(names("  MINE   roger  "), vec!["Rogerley Mine".to_string()]);
        assert_eq!(names("СЕВЕР"), vec!["Рудник Северный".to_string()]);
        assert_eq!(names("mine"), vec!["Ojuela Mine".to_string(), "Rogerley Mine".to_string()]);
        assert_eq!(names("   ").len(), 4);
        assert!(names("missing").is_empty());
        assert!(names("Mexico").is_empty()); // Match names, not country metadata.
        assert_eq!(names(""), names("   "));
    }

    #[test]
    fn same_name_different_origins_are_distinct() {
        let records = vec![
            specimen("Old Mine", "Spain", Some(1.0), Some(2.0), "locality"),
            specimen("Old Mine", "Spain", Some(3.0), Some(4.0), "locality"),
            specimen("Old Mine", "Mexico", None, None, "locality"),
        ];
        let choices = saved_localities(&records);
        assert_eq!(choices.len(), 3);
        assert_ne!(choices[1].label(), choices[2].label());
    }

    #[test]
    fn incomplete_or_invalid_coordinates_are_not_copied() {
        for record in [
            specimen("Mine", "Spain", Some(3.0), None, "locality"),
            specimen("Mine", "Spain", Some(91.0), Some(2.0), "locality"),
        ] {
            let choice = saved_localities(&[record]).pop().unwrap();
            assert!(choice.latitude.is_empty() && choice.longitude.is_empty());
        }
    }
}
