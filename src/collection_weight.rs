use crate::model::Specimen;

#[derive(Debug, Default, PartialEq)]
pub struct CollectionWeight {
    pub total_grams: f64,
    pub weighed: usize,
    pub unweighed: usize,
    pub invalid: usize,
}

/// Sum the recorded weights only. Missing weights are not assumed to be zero.
/// The bounds match the weight validation in db.rs.
pub fn collection_weight(specimens: &[Specimen]) -> CollectionWeight {
    let mut result = CollectionWeight::default();
    // Compensated summation keeps small weights from being lost in large totals.
    let mut compensation = 0.0;
    for specimen in specimens {
        match specimen.weight_grams {
            Some(grams) if grams.is_finite() && (0.0..=100_000.0).contains(&grams) => {
                let adjusted = grams - compensation;
                let next = result.total_grams + adjusted;
                compensation = (next - result.total_grams) - adjusted;
                result.total_grams = next;
                result.weighed += 1;
            }
            Some(_) => result.invalid += 1,
            None => result.unweighed += 1,
        }
    }
    result
}

/// Display up to a milligram of precision, switching to kg for larger totals.
/// Round only the final total, not each specimen's weight.
pub fn format_weight(grams: f64) -> String {
    if grams > 0.0 && grams < 0.001 {
        return "< 0.001 g".into();
    }
    let rounded = (grams * 1000.0).round() / 1000.0;
    let (value, decimals, unit) = if rounded >= 1000.0 {
        (rounded / 1000.0, 6, "kg")
    } else {
        (rounded, 3, "g")
    };
    let formatted = format!("{:.*}", decimals, value);
    format!("{} {unit}", formatted.trim_end_matches('0').trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specimen(weight: Option<f64>) -> Specimen {
        Specimen { weight_grams: weight, ..Default::default() }
    }

    #[test]
    fn totals_all_recorded_weights_and_counts_missing_values() {
        let items = [specimen(Some(250.25)), specimen(Some(1000.5)), specimen(None), specimen(Some(0.0))];
        let total = collection_weight(&items);
        assert_eq!(total.total_grams, 1250.75);
        assert_eq!(total.weighed, 3);
        assert_eq!(total.unweighed, 1);
        assert_eq!(total.invalid, 0);
        assert_eq!(format_weight(total.total_grams), "1.25075 kg");
    }

    #[test]
    fn empty_missing_and_invalid_weights_are_distinguished_from_zero() {
        assert_eq!(collection_weight(&[]), CollectionWeight::default());
        let total = collection_weight(&[
            specimen(None), specimen(Some(f64::NAN)), specimen(Some(f64::INFINITY)),
            specimen(Some(-1.0)), specimen(Some(100_001.0)), specimen(Some(0.0)),
        ]);
        assert_eq!(total, CollectionWeight { total_grams: 0.0, weighed: 1, unweighed: 1, invalid: 4 });
        assert_eq!(format_weight(total.total_grams), "0 g");
    }

    #[test]
    fn formats_decimal_weights_without_floating_point_noise() {
        let total = collection_weight(&[specimen(Some(0.1)), specimen(Some(0.2))]);
        assert_eq!(format_weight(total.total_grams), "0.3 g");
        assert_eq!(format_weight(0.0001), "< 0.001 g");
        assert_eq!(format_weight(999.9999), "1 kg");
        assert_eq!(format_weight(1000.001), "1.000001 kg");
        assert_eq!(format_weight(200_000.0), "200 kg");
    }
}
