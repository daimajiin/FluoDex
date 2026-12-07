use std::collections::BTreeMap;
use crate::model::Specimen;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CollectionCosts {
    pub by_currency: BTreeMap<String, i128>,
    pub unpriced: usize,
    pub invalid: usize,
}

/// Sum recorded purchase prices, in hundredths of their original currency.
/// Round each stored value once to avoid accumulating floating-point errors.
/// The bound matches the existing purchase-price validation in db.rs.
pub fn collection_costs(specimens: &[Specimen]) -> CollectionCosts {
    let mut result = CollectionCosts::default();
    for specimen in specimens {
        let Some(price) = specimen.purchase_price else {
            result.unpriced += 1;
            continue;
        };
        let currency = specimen.purchase_currency.as_deref().unwrap_or("").trim();
        if !price.is_finite() || !(0.0..=999_999_999_999.99).contains(&price)
            || currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_alphabetic())
        {
            result.invalid += 1;
            continue;
        }
        let cents = (price * 100.0).round() as i128;
        *result.by_currency.entry(currency.to_ascii_uppercase()).or_default() += cents;
    }
    result
}

pub fn format_cost(cents: i128) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specimen(price: Option<f64>, currency: Option<&str>) -> Specimen {
        Specimen {
            purchase_price: price,
            purchase_currency: currency.map(str::to_owned),
            ..Default::default()
        }
    }

    #[test]
    fn sums_by_currency_without_conversion_or_float_drift() {
        let items = [
            specimen(Some(0.10), Some(" EUR ")),
            specimen(Some(0.20), Some("eur")),
            specimen(Some(125.45), Some("EUR")),
            specimen(Some(19.99), Some("USD")),
            specimen(Some(0.0), Some("GBP")),
            specimen(None, Some("EUR")),
        ];
        let costs = collection_costs(&items);
        assert_eq!(costs.by_currency.get("EUR"), Some(&12575));
        assert_eq!(costs.by_currency.get("USD"), Some(&1999));
        assert_eq!(costs.by_currency.get("GBP"), Some(&0));
        assert_eq!(costs.unpriced, 1);
        assert_eq!(costs.invalid, 0);
        assert_eq!(format_cost(12575), "125.75");
        assert_eq!(format_cost(5), "0.05");
        assert_eq!(format_cost(0), "0.00");
    }

    #[test]
    fn empty_and_invalid_prices_do_not_invent_totals() {
        assert_eq!(collection_costs(&[]), CollectionCosts::default());
        let items = [
            specimen(Some(10.0), None),
            specimen(Some(10.0), Some("EU")),
            specimen(Some(f64::NAN), Some("EUR")),
            specimen(Some(-10.0), Some("EUR")),
            specimen(None, None),
        ];
        let costs = collection_costs(&items);
        assert!(costs.by_currency.is_empty());
        assert_eq!(costs.invalid, 4);
        assert_eq!(costs.unpriced, 1);
    }

    #[test]
    fn supports_maximum_stored_price() {
        let costs = collection_costs(&[
            specimen(Some(999_999_999_999.99), Some("EUR")),
            specimen(Some(999_999_999_999.99), Some("EUR")),
        ]);
        assert_eq!(format_cost(costs.by_currency["EUR"]), "1999999999999.98");
    }
}
