use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Locality {
    pub id: i64,
    pub name: String,
    pub country: Option<String>,
    pub region: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub location_level: String,
}

#[derive(Clone, Debug, Default)]
pub struct Photo {
    pub id: i64,
    pub relative_path: String,
    pub path: PathBuf,
    pub thumbnail_path: PathBuf,
    pub photo_type: String,
    pub wavelength_nm: Option<f64>,
    pub description: Option<String>,
    pub is_primary: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Fluorescence {
    pub id: i64,
    pub wavelength_nm: f64,
    pub uv_type: String,
    pub emission_color: Option<String>,
    pub intensity: Option<String>,
    pub phosphorescence: bool,
    pub phosphorescence_duration: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Specimen {
    pub id: i64,
    pub specimen_code: String,
    pub mineral_name: String,
    pub variety: Option<String>,
    pub chemical_formula: Option<String>,
    pub radioactivity_level: i32,
    pub toxicity_level: i32,
    pub hygroscopic: bool,
    pub locality: Option<Locality>,
    pub acquisition_date: Option<String>,
    pub acquisition_source: Option<String>,
    pub purchase_price: Option<f64>,
    pub purchase_currency: Option<String>,
    pub weight_grams: Option<f64>,
    pub length_mm: Option<f64>,
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub photos: Vec<Photo>,
    pub fluorescence: Vec<Fluorescence>,
    pub secondary_minerals: Vec<String>,
    pub additional_names: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct NewPhoto {
    pub source: PathBuf,
    pub photo_type: String,
    pub wavelength_nm: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct PhotoMeta {
    pub photo_type: String,
    pub wavelength_nm: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct SpecimenDraft {
    pub mineral_name: String,
    pub variety: Option<String>,
    pub chemical_formula: Option<String>,
    pub radioactivity_level: i32,
    pub toxicity_level: i32,
    pub hygroscopic: bool,
    pub additional_names: Vec<String>,
    pub secondary_minerals: Vec<String>,
    pub locality_name: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub acquisition_date: Option<String>,
    pub acquisition_source: Option<String>,
    pub purchase_price: Option<f64>,
    pub purchase_currency: Option<String>,
    pub weight_grams: Option<f64>,
    pub length_mm: Option<f64>,
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub description: Option<String>,
    pub fluorescence: Vec<Fluorescence>,
    pub new_photos: Vec<NewPhoto>,
    pub primary_new_photo: Option<usize>,
}
