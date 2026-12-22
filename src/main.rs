#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

// Windows x64 distributions must not depend on a separately installed
// MSVC runtime. Cargo's target-scoped config enables this feature; fail
// early if an external RUSTFLAGS override accidentally removes it.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc",
    not(debug_assertions), not(target_feature = "crt-static")))]
compile_error!("Windows x64 release builds require -C target-feature=+crt-static (see .cargo/config.toml).");

mod app_settings;
mod catalog;
mod db;
mod map_data;
mod mountain_ranges;
mod color_tags;
mod map_cluster;
mod map_distance;
mod model;
mod locality_choices;
mod collection_cost;
mod collection_weight;
mod risk_icons;
mod mineral_network;

use anyhow::{anyhow, Context, Result};
use app_settings::{same_location, AppSettings};
use catalog::{color_hex, load_catalog, MineralEntry};
use db::{format_number, CollectionMode, Database};
use eframe::egui::{self, Color32, FontId, RichText, Stroke, TextureHandle, TextureOptions, Vec2};
use map_data::{country_at, load_map_detail, load_world, CountryShape, MapDetail, MapLine};
use map_cluster::{cluster_markers, ScreenCluster};
use map_distance::{compare_origins, distance_km};
use model::{ColorTag, Fluorescence, NewPhoto, Photo, PhotoMeta, Specimen, SpecimenDraft};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAP_FOCUS: Color32 = Color32::from_rgb(195, 255, 65);
const COLLECTION_MAX_ZOOM: f64 = 256.0;
const PICKER_MAX_ZOOM: f64 = 24.0;
const ACCENT: Color32 = Color32::from_rgb(137, 121, 245);
const BG: Color32 = Color32::from_rgb(17, 19, 24);
const CARD: Color32 = Color32::from_rgb(27, 32, 41);

fn main() -> eframe::Result<()> {
    let settings_path = match app_settings::settings_path() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error:#}");
            rfd::MessageDialog::new().set_title("FluoDex")
                .set_description(format!("{error:#}")).set_level(rfd::MessageLevel::Error).show();
            return Ok(());
        }
    };
    let icon = image::load_from_memory(include_bytes!("../assets/app.png"))
        .expect("Invalid embedded FluoDex icon")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    let icon = egui::IconData { rgba: icon.into_raw(), width, height };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([950.0, 650.0]),
        // Preferences and native window geometry are independent of collections.
        persist_window: true,
        persistence_path: Some(settings_path.with_file_name("window_state.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "FluoDex",
        options,
        Box::new(move |cc| Ok(Box::new(DesktopApp::start(&cc.egui_ctx, settings_path)))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Dashboard, Gallery, List, Map, Minerals, Form, Catalog, Settings, Details }

#[derive(Clone, Debug, Default)]
struct ReactionEdit {
    wavelength: String,
    uv_type: String,
    color: String,
    intensity: String,
    phosphorescence: bool,
    duration: String,
    notes: String,
}

#[derive(Clone, Debug)]
struct ExistingPhotoEdit {
    id: i64,
    filename: String,
    photo_type: String,
    wavelength: String,
    primary: bool,
}

#[derive(Clone, Debug, Default)]
struct FormState {
    name: String,
    color_tag: ColorTag,
    variety: String,
    formula: String,
    radioactivity: i32,
    toxicity: i32,
    hygroscopic: bool,
    additional_names: String,
    secondary_minerals: String,
    locality: String,
    region: String,
    country: String,
    latitude: String,
    longitude: String,
    acquisition_date: String,
    acquisition_source: String,
    purchase_price: String,
    purchase_currency: String,
    weight: String,
    length: String,
    width: String,
    height: String,
    description: String,
    reactions: Vec<ReactionEdit>,
    new_photos: Vec<NewPhoto>,
    existing_photos: Vec<ExistingPhotoEdit>,
    deleted_photo_ids: HashSet<i64>,
    primary_photo_key: Option<String>,
    new_photo_type: String,
    new_photo_wavelength: String,
}

impl FormState {
    fn blank() -> Self {
        let mut state = Self::default();
        state.reactions.push(ReactionEdit {
            wavelength: "365".into(), uv_type: "UVA / LW".into(),
            intensity: "Not specified".into(), ..Default::default()
        });
        state.new_photo_type = "not_specified".into();
        state.new_photo_wavelength = "365".into();
        state
    }

    fn from_specimen(specimen: &Specimen) -> Self {
        let mut state = Self::blank();
        state.name = specimen.mineral_name.clone();
        state.color_tag = specimen.color_tag;
        state.variety = specimen.variety.clone().unwrap_or_default();
        state.formula = specimen.chemical_formula.clone().unwrap_or_default();
        state.radioactivity = specimen.radioactivity_level;
        state.toxicity = specimen.toxicity_level;
        state.hygroscopic = specimen.hygroscopic;
        state.additional_names = specimen.additional_names.join("\n");
        state.secondary_minerals = specimen.secondary_minerals.join("\n");
        if let Some(loc) = &specimen.locality {
            state.locality = if loc.name.eq_ignore_ascii_case("coordinates provided") { String::new() } else { loc.name.clone() };
            state.region = loc.region.clone().unwrap_or_default();
            state.country = loc.country.clone().unwrap_or_default();
            state.latitude = loc.latitude.map(format_number).unwrap_or_default();
            state.longitude = loc.longitude.map(format_number).unwrap_or_default();
        }
        state.acquisition_date = specimen.acquisition_date.clone().unwrap_or_default().chars().take(10).collect();
        state.acquisition_source = specimen.acquisition_source.clone().unwrap_or_default();
        state.purchase_price = specimen.purchase_price.map(|v| format!("{v:.2}")).unwrap_or_default();
        state.purchase_currency = specimen.purchase_currency.clone().unwrap_or_default();
        state.weight = specimen.weight_grams.map(format_number).unwrap_or_default();
        state.length = specimen.length_mm.map(format_number).unwrap_or_default();
        state.width = specimen.width_mm.map(format_number).unwrap_or_default();
        state.height = specimen.height_mm.map(format_number).unwrap_or_default();
        state.description = specimen.description.clone().unwrap_or_default();
        state.reactions = specimen.fluorescence.iter().map(|r| ReactionEdit {
            wavelength: format_number(r.wavelength_nm), uv_type: r.uv_type.clone(),
            color: r.emission_color.clone().unwrap_or_default(),
            intensity: r.intensity.clone().unwrap_or_else(|| "Not specified".into()),
            phosphorescence: r.phosphorescence,
            duration: r.phosphorescence_duration.clone().unwrap_or_default(),
            notes: r.notes.clone().unwrap_or_default(),
        }).collect();
        if state.reactions.is_empty() { state.reactions.push(ReactionEdit::default()); }
        state.existing_photos = specimen.photos.iter().map(|p| ExistingPhotoEdit {
            id: p.id,
            filename: p.path.file_name().and_then(|v| v.to_str()).unwrap_or("photo").to_string(),
            photo_type: if p.wavelength_nm.is_some() { "uv".into() } else { p.photo_type.clone() },
            wavelength: p.wavelength_nm.map(format_number).unwrap_or_default(),
            primary: p.is_primary,
        }).collect();
        state.primary_photo_key = specimen.photos.iter().find(|p| p.is_primary).or_else(|| specimen.photos.first()).map(|p| format!("existing:{}", p.id));
        state
    }

    fn to_draft(&self) -> Result<SpecimenDraft> {
        let latitude = parse_optional_number(&self.latitude, "Latitude")?;
        let longitude = parse_optional_number(&self.longitude, "Longitude")?;
        if latitude.is_some() != longitude.is_some() {
            return Err(anyhow!("Enter both latitude and longitude, or leave both empty."));
        }
        let price = parse_optional_number(&self.purchase_price, "Purchase price")?;
        if price.is_some() && self.purchase_currency.trim().is_empty() {
            return Err(anyhow!("Please select a currency for the purchase price."));
        }
        let mut fluorescence = Vec::new();
        for row in &self.reactions {
            let color = clean(&row.color);
            let notes = clean(&row.notes);
            let intensity = if row.intensity == "Not specified" { None } else { clean(&row.intensity) };
            if color.is_none() && notes.is_none() && intensity.is_none() && !row.phosphorescence { continue; }
            let wavelength = parse_number(&row.wavelength, "Fluorescence wavelength")?;
            if wavelength <= 0.0 { return Err(anyhow!("Wavelength must be a positive number.")); }
            fluorescence.push(Fluorescence {
                wavelength_nm: wavelength,
                uv_type: if row.uv_type.trim().is_empty() { "Other".into() } else { row.uv_type.clone() },
                emission_color: color,
                intensity,
                phosphorescence: row.phosphorescence,
                phosphorescence_duration: clean(&row.duration),
                notes,
                ..Default::default()
            });
        }
        let mut new_photos = self.new_photos.clone();
        for photo in &mut new_photos {
            if photo.photo_type == "uv" {
                let wave = photo.wavelength_nm.ok_or_else(|| anyhow!("A UV photograph must have a wavelength."))?;
                if wave <= 0.0 || !wave.is_finite() { return Err(anyhow!("Wavelength must be a positive number.")); }
            } else { photo.wavelength_nm = None; }
        }
        Ok(SpecimenDraft {
            mineral_name: self.name.trim().to_string(),
            color_tag: self.color_tag,
            variety: clean(&self.variety), chemical_formula: clean(&self.formula),
            radioactivity_level: self.radioactivity, toxicity_level: self.toxicity, hygroscopic: self.hygroscopic,
            additional_names: split_lines(&self.additional_names), secondary_minerals: split_lines(&self.secondary_minerals),
            locality_name: clean(&self.locality), country: clean(&self.country), region: clean(&self.region),
            latitude, longitude,
            acquisition_date: clean(&self.acquisition_date).map(|s| if s.len() == 10 { format!("{s} 00:00:00") } else { s }),
            acquisition_source: clean(&self.acquisition_source), purchase_price: price,
            purchase_currency: if price.is_some() { clean(&self.purchase_currency).map(|s| s.to_uppercase()) } else { None },
            weight_grams: parse_optional_number(&self.weight, "Weight")?,
            length_mm: parse_optional_number(&self.length, "Length")?,
            width_mm: parse_optional_number(&self.width, "Width")?,
            height_mm: parse_optional_number(&self.height, "Height")?,
            description: clean(&self.description), fluorescence, new_photos,
            primary_new_photo: self.primary_photo_key.as_deref().and_then(|key| key.strip_prefix("new:")).and_then(|v| v.parse::<usize>().ok()),
        })
    }
}

struct MapMarker {
    lat: f64,
    lon: f64,
    specimen_ids: Vec<i64>,
    approximate: bool,
}
struct MapDrawResult { clicked_geo: Option<(f64, f64)>, clicked_marker: Option<Vec<i64>>, drag: Vec2, wheel: f32, map_rect: egui::Rect }

// Opening a candidate is transactional at the application level: neither the
// live connection nor the saved active path changes until it opens and loads.
fn prepare_collection(root: &Path, mode: CollectionMode, settings: &AppSettings,
    settings_path: &Path) -> Result<(Database, Vec<Specimen>, AppSettings)> {
    // Keep independently managed collection roots separate. In particular,
    // a new database must not end up inside another collection's specimen
    // folder, which can later be removed when its specimen is deleted.
    let candidate = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    for known in settings.active_collection.iter().chain(settings.recent_collections.iter()) {
        if same_location(known, root) { continue; }
        let existing = known.canonicalize().unwrap_or_else(|_| known.clone());
        if candidate.starts_with(&existing) || existing.starts_with(&candidate) {
            return Err(anyhow!("Choose a separate collection folder, not a parent or child of {}", known.display()));
        }
    }
    let db = Database::open_collection(root, mode)?;
    let specimens = db.load_specimens().context("Reading the selected collection")?;
    let mut next = settings.clone();
    next.select_collection(&db.data_dir);
    next.save(settings_path)?;
    Ok((db, specimens, next))
}

fn choose_collection_folder(mode: CollectionMode, start: Option<&Path>) -> Option<PathBuf> {
    let title = match mode {
        CollectionMode::Existing => "Choose a FluoDex collection folder",
        CollectionMode::New => "Choose an empty folder for a new collection",
    };
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(dir) = start.filter(|dir| dir.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    let chosen = dialog.pick_folder()?;
    // Accept the database subfolder too, but always use its collection root
    // so relative specimen photograph paths resolve correctly.
    if mode == CollectionMode::Existing
        && chosen.file_name().and_then(|v| v.to_str()) == Some("database")
        && chosen.join("collection.sqlite").is_file()
    {
        return chosen.parent().map(Path::to_path_buf);
    }
    Some(chosen)
}

fn default_collection_choice() -> Result<(PathBuf, CollectionMode)> {
    let root = Database::default_data_dir()?;
    let mode = if root.join("database/collection.sqlite").is_file() {
        CollectionMode::Existing
    } else {
        CollectionMode::New
    };
    Ok((root, mode))
}

// Use an in-app confirmation instead of a native message dialog (on Linux
// rfd's message backend may require the optional zenity executable).
fn collection_confirmation(ui: &mut egui::Ui, pending: &mut Option<(PathBuf, CollectionMode)>,
    has_current: bool) -> Option<(PathBuf, CollectionMode)> {
    let (root, mode) = pending.as_ref()?;
    let mut confirmed = false;
    let mut cancelled = false;
    egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
        ui.label(RichText::new(if *mode == CollectionMode::New {
            "Create a new, empty collection?"
        } else { "Open this collection?" }).strong());
        ui.label(root.display().to_string());
        ui.label("No existing collection or photographs will be moved, copied or replaced.");
        if has_current { ui.label("Unsaved form edits will be discarded."); }
        ui.horizontal(|ui| {
            if ui.button(if *mode == CollectionMode::New { "Create collection" } else { "Open collection" }).clicked() {
                confirmed = true;
            }
            if ui.button("Cancel").clicked() { cancelled = true; }
        });
    });
    if cancelled { *pending = None; }
    if confirmed { pending.take() } else { None }
}

fn apply_visuals(ctx: &egui::Context) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = CARD;
        visuals.widgets.noninteractive.bg_fill = CARD;
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(37, 43, 54);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 43, 75);
        visuals.widgets.active.bg_fill = Color32::from_rgb(64, 56, 100);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        ctx.set_visuals(visuals);
}

// If a stored collection is unavailable (for example a disconnected disk),
// show a recovery screen instead of silently creating another database.
enum DesktopApp {
    Running(Box<FluoDexApp>),
    Recovery { settings: AppSettings, settings_path: PathBuf, error: String, pending: Option<(PathBuf, CollectionMode)> },
}

impl DesktopApp {
    fn start(ctx: &egui::Context, settings_path: PathBuf) -> Self {
        apply_visuals(ctx);
        let settings = match AppSettings::load(&settings_path) {
            Ok(settings) => settings,
            Err(error) => return Self::Recovery {
                settings: AppSettings::default(), settings_path,
                error: format!("{error:#}"), pending: None,
            },
        };
        let initial = match &settings.active_collection {
            Some(root) => Database::open_collection(root, CollectionMode::Existing),
            None => Database::open_default(),
        }.and_then(|db| {
            let specimens = db.load_specimens().context("Reading the selected collection")?;
            Ok((db, specimens))
        });
        match initial {
            Ok((db, specimens)) => {
                let mut next = settings.clone();
                next.select_collection(&db.data_dir);
                let warning = if next != settings {
                    next.save(&settings_path).err().map(|e| (format!("Could not save preferences: {e:#}"), true))
                } else { None };
                Self::Running(Box::new(FluoDexApp::new(ctx, db, specimens, next, settings_path, warning)))
            }
            Err(error) => Self::Recovery { settings, settings_path, error: format!("{error:#}"), pending: None },
        }
    }
}

impl eframe::App for DesktopApp {
    fn persist_egui_memory(&self) -> bool { false }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Self::Running(app) = self {
            eframe::App::update(app.as_mut(), ctx, frame);
            return;
        }
        let Self::Recovery { settings, settings_path, error, pending } = self else { return; };
        let mut choice = None;
        let mut confirmed = None;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(30.0))).show(ctx, |ui| {
            ui.heading("Open a FluoDex collection");
            ui.add_space(12.0);
            ui.label(RichText::new("The last collection could not be opened. No new database has been substituted.").color(Color32::from_rgb(255,145,145)));
            if let Some(root) = &settings.active_collection { ui.label(root.display().to_string()); }
            ui.label(RichText::new(error.as_str()).color(Color32::GRAY));
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open existing collection…").clicked() {
                    choice = choose_collection_folder(CollectionMode::Existing, None).map(|p| (p, CollectionMode::Existing));
                }
                if ui.button("Create new collection…").clicked() {
                    choice = choose_collection_folder(CollectionMode::New, None).map(|p| (p, CollectionMode::New));
                }
                if ui.button("Use default folder").clicked() {
                    match default_collection_choice() {
                        Ok(value) => choice = Some(value),
                        Err(e) => *error = format!("{e:#}"),
                    }
                }
            });
            if let Some(root) = &settings.active_collection {
                if ui.button("Retry last collection").clicked() {
                    choice = Some((root.clone(), CollectionMode::Existing));
                }
            }
            ui.add_space(8.0);
            ui.label("An existing collection folder contains database/collection.sqlite and specimens/. A new collection needs an empty folder.");
            if let Some(value) = choice.take() { *pending = Some(value); }
            ui.add_space(12.0);
            confirmed = collection_confirmation(ui, pending, false);
        });
        if let Some((root, mode)) = confirmed {
            match prepare_collection(&root, mode, settings, settings_path) {
                Ok((db, specimens, next)) => {
                    let path = settings_path.clone();
                    *self = Self::Running(Box::new(FluoDexApp::new(ctx, db, specimens, next, path, None)));
                }
                Err(e) => *error = format!("{e:#}"),
            }
        }
    }
}

struct FluoDexApp {
    db: Database,
    specimens: Vec<Specimen>,
    countries: Vec<CountryShape>,
    map_detail: MapDetail,
    map_background: TextureHandle,
    map_mountains: mountain_ranges::MountainLayer,
    catalog: Vec<MineralEntry>,
    mineral_network: mineral_network::MineralNetwork,
    page: Page,
    details_return_page: Page,
    selected_specimen_id: Option<i64>,
    form: FormState,
    editing_specimen_id: Option<i64>,
    gallery_search: String,
    gallery_filter: String,
    list_search: String,
    list_sort: String,
    catalog_search: String,
    show_origin_panel: bool,
    settings: AppSettings,
    settings_path: PathBuf,
    pending_collection: Option<(PathBuf, CollectionMode)>,
    origin_group: Option<Vec<i64>>,
    map_zoom: f64,
    map_center: [f64; 2],
    map_focus_specimen_id: Option<i64>,
    picker_open: bool,
    picker_point: Option<(f64, f64, Option<String>)>,
    picker_zoom: f64,
    picker_center: [f64; 2],
    photo_index: usize,
    textures: HashMap<String, TextureHandle>,
    pending_delete: Option<i64>,
    status: Option<(String, bool)>,
}

impl FluoDexApp {
    fn new(ctx: &egui::Context, db: Database, specimens: Vec<Specimen>,
        settings: AppSettings, settings_path: PathBuf, status: Option<(String, bool)>) -> Self {
        let background_image = image::load_from_memory(include_bytes!("../assets/world_land_background.png"))
            .expect("Bundled offline map background is valid")
            .to_rgba8();
        let background_size = [background_image.width() as usize, background_image.height() as usize];
        let background_color = egui::ColorImage::from_rgba_unmultiplied(background_size, background_image.as_raw());
        let map_background = ctx.load_texture("offline_map_background", background_color, TextureOptions::LINEAR);
        let map_mountains = mountain_ranges::MountainLayer::load(ctx);
        let _ = db.ensure_thumbnails();
        Self {
            db, specimens, countries: load_world(), map_detail: load_map_detail(), map_background, map_mountains, catalog: load_catalog(),
            mineral_network: mineral_network::MineralNetwork::default(),
            page: Page::Dashboard, details_return_page: Page::Gallery,
            selected_specimen_id: None, form: FormState::blank(), editing_specimen_id: None,
            gallery_search: String::new(), gallery_filter: "All photos".into(),
            list_search: String::new(), list_sort: "ID · newest first".into(),
            catalog_search: String::new(), show_origin_panel: false, settings, settings_path, pending_collection: None, origin_group: None,
            map_zoom: 1.0, map_center: [0.0, 0.0], map_focus_specimen_id: None, picker_open: false,
            picker_point: None, picker_zoom: 1.0, picker_center: [0.0, 0.0], photo_index: 0,
            textures: HashMap::new(), pending_delete: None, status,
        }
    }

    fn refresh(&mut self) {
        match self.db.load_specimens() {
            Ok(items) => { self.specimens = items; self.textures.clear(); self.mineral_network.invalidate(); }
            Err(e) => self.set_status(format!("Database error: {e}"), true),
        }
    }

    fn set_status(&mut self, message: String, is_error: bool) { self.status = Some((message, is_error)); }

    fn mountains_checkbox(&mut self, ui: &mut egui::Ui) {
        let mut visible = self.settings.show_mountains;
        if ui.checkbox(&mut visible, "Mountains").on_hover_text("Show terrain-derived mountains and hills").changed() {
            let mut next = self.settings.clone();
            next.show_mountains = visible;
            match next.save(&self.settings_path) {
                Ok(()) => self.settings = next,
                Err(error) => self.set_status(format!("Could not save map preference: {error:#}"), true),
            }
        }
    }

    fn switch_collection(&mut self, root: PathBuf, mode: CollectionMode) {
        if mode == CollectionMode::Existing && same_location(&self.db.data_dir, &root) {
            self.set_status("This collection is already open.".into(), false);
            return;
        }
        match prepare_collection(&root, mode, &self.settings, &self.settings_path) {
            Ok((database, specimens, next)) => {
                // Invalidate every collection-local ID, draft, marker, photo
                // and cached texture. A previous ID can exist in the new DB.
                self.db = database;
                self.specimens = specimens;
                self.mineral_network = mineral_network::MineralNetwork::default();
                self.settings = next;
                self.textures.clear();
                self.selected_specimen_id = None;
                self.editing_specimen_id = None;
                self.form = FormState::blank();
                self.pending_delete = None;
                self.photo_index = 0;
                self.origin_group = None;
                self.map_focus_specimen_id = None;
                self.map_zoom = 1.0;
                self.map_center = [0.0, 0.0];
                self.show_origin_panel = false;
                self.picker_open = false;
                self.picker_point = None;
                self.picker_zoom = 1.0;
                self.picker_center = [0.0, 0.0];
                self.details_return_page = Page::Gallery;
                self.gallery_search.clear();
                self.gallery_filter = "All photos".into();
                self.list_search.clear();
                self.page = Page::Settings;
                let _ = self.db.ensure_thumbnails();
                self.set_status(format!("Collection opened · {} specimens", self.specimens.len()), false);
            }
            Err(e) => self.set_status(format!("Could not change collection: {e:#}. The current collection remains open."), true),
        }
    }

    fn change_color_tag(&mut self, id: i64, tag: ColorTag) {
        match self.db.set_color_tag(id, tag) {
            Ok(()) => {
                if let Some(specimen) = self.specimens.iter_mut().find(|s| s.id == id) {
                    specimen.color_tag = tag;
                }
                self.status = None;
            }
            Err(e) => self.set_status(format!("Could not save color tag: {e}"), true),
        }
    }

    fn open_specimen(&mut self, id: i64) {
        if self.page != Page::Details { self.details_return_page = self.page; }
        self.selected_specimen_id = Some(id);
        self.photo_index = 0;
        self.page = Page::Details;
    }

    fn start_new_form(&mut self) {
        self.form = FormState::blank();
        self.editing_specimen_id = None;
        self.page = Page::Form;
    }

    fn start_edit_form(&mut self, id: i64) {
        if let Some(specimen) = self.specimens.iter().find(|s| s.id == id) {
            self.form = FormState::from_specimen(specimen);
            self.editing_specimen_id = Some(id);
            self.page = Page::Form;
        }
    }

    fn save_form(&mut self) {
        let draft = match self.form.to_draft() {
            Ok(draft) => draft,
            Err(e) => { self.set_status(e.to_string(), true); return; }
        };
        let result = if let Some(id) = self.editing_specimen_id {
            let existing_meta: HashMap<i64, PhotoMeta> = self.form.existing_photos.iter().map(|p| {
                let wavelength = if p.photo_type == "uv" { parse_optional_number(&p.wavelength, "Photo wavelength").ok().flatten() } else { None };
                (p.id, PhotoMeta { photo_type: p.photo_type.clone(), wavelength_nm: wavelength })
            }).collect();
            self.db.update_specimen(id, &draft, &existing_meta, &self.form.deleted_photo_ids, self.form.primary_photo_key.clone())
        } else {
            self.db.create_specimen(&draft)
        };
        match result {
            Ok(_) => {
                self.status = None;
                self.refresh();
                self.editing_specimen_id = None;
                self.form = FormState::blank();
                self.page = Page::Gallery;
            }
            Err(e) => self.set_status(format!("Save error: {e}"), true),
        }
    }

    fn add_photos(&mut self) {
        let files = rfd::FileDialog::new()
            .set_title("Select specimen photographs")
            .add_filter("Images", &["jpg", "jpeg", "png", "tif", "tiff", "webp"])
            .pick_files();
        let Some(files) = files else { return; };
        let kind = self.form.new_photo_type.clone();
        let wave = if kind == "uv" {
            match parse_number(&self.form.new_photo_wavelength, "Photo wavelength") {
                Ok(v) if v > 0.0 => Some(v),
                _ => { self.set_status("Enter a positive UV wavelength first.".into(), true); return; }
            }
        } else { None };
        for file in files {
            let index = self.form.new_photos.len();
            self.form.new_photos.push(NewPhoto { source: file, photo_type: kind.clone(), wavelength_nm: wave });
            if self.form.primary_photo_key.is_none() && self.form.existing_photos.is_empty() {
                self.form.primary_photo_key = Some(format!("new:{index}"));
            }
        }
    }

    fn texture_for(&mut self, ctx: &egui::Context, path: &Path, max_edge: u32) -> Option<TextureHandle> {
        let key = format!("{}:{}", path.to_string_lossy(), max_edge);
        if let Some(texture) = self.textures.get(&key) { return Some(texture.clone()); }
        let image = image::open(path).ok()?;
        let image = image.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3).to_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
        let texture = ctx.load_texture(key.clone(), color, TextureOptions::LINEAR);
        self.textures.insert(key, texture.clone());
        Some(texture)
    }

    fn current_specimen(&self) -> Option<Specimen> {
        self.selected_specimen_id.and_then(|id| self.specimens.iter().find(|s| s.id == id).cloned())
    }

    fn draw_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar").exact_width(235.0).resizable(false).frame(
            egui::Frame::none().fill(Color32::from_rgb(20, 22, 29)).inner_margin(egui::Margin::same(18.0))
        ).show(ctx, |ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("LIBRARY").size(10.0).strong().color(Color32::from_rgb(133, 140, 155)));
            ui.add_space(8.0);
            let nav = [
                ("⌂   Dashboard", Page::Dashboard), ("◇   Gallery", Page::Gallery),
                ("◇   List", Page::List), ("◎   Map", Page::Map),
                ("◇   Minerals", Page::Minerals), ("+   Add specimen", Page::Form), ("◇   Catalog", Page::Catalog),
            ];
            for (label, page) in nav {
                let selected = match page { Page::Form => self.page == Page::Form && self.editing_specimen_id.is_none(), _ => self.page == page };
                if sidebar_button(ui, label, selected).clicked() {
                    if page == Page::Form { self.start_new_form(); }
                    else { self.page = page; if page == Page::Map { self.map_zoom = 1.0; self.map_center = [0.0,0.0]; self.map_focus_specimen_id = None; self.origin_group = None; } }
                }
                ui.add_space(3.0);
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if sidebar_button(ui, "⚙   Settings", self.page == Page::Settings).clicked() {
                    self.page = Page::Settings;
                }
                ui.add_space(8.0);
                ui.label(RichText::new(format!("FLUODEX  ·  {APP_VERSION}")).size(10.0).color(Color32::from_rgb(133,140,155)));
            });
        });
    }

    fn draw_header(&self, ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.heading(RichText::new(title).size(25.0).strong().color(Color32::from_rgb(241,243,247)));
        if !subtitle.is_empty() { ui.label(RichText::new(subtitle).size(12.0).color(Color32::from_rgb(133,140,155))); }
        ui.add_space(10.0);
    }

    fn draw_dashboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let counts = self.db.counts().unwrap_or((self.specimens.len() as i64, 0, 0));
        ui.columns(3, |cols| {
            stat_card(&mut cols[0], "TOTAL SPECIMENS", &counts.0.to_string(), "In your collection");
            stat_card(&mut cols[1], "PHOTOGRAPHS", &counts.1.to_string(), "Original images stored locally");
            stat_card(&mut cols[2], "UV OBSERVATIONS", &counts.2.to_string(), "Fluorescence records");
        });
        ui.add_space(15.0);
        egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
            ui.label(RichText::new("Photographs by wavelength").size(17.0).strong());
            ui.add_space(8.0);
            let stats = self.db.photo_stats().unwrap_or_default();
            if stats.is_empty() { ui.label("No photographs have been added to the collection yet."); }
            else {
                ui.horizontal_wrapped(|ui| {
                    for (label, count) in stats {
                        dashboard_chip(ui, &label, &count.to_string());
                    }
                });
            }
        });
        ui.add_space(12.0);
        let costs = collection_cost::collection_costs(&self.specimens);
        egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
            ui.label(RichText::new("Collection cost").size(17.0).strong());
            ui.add_space(6.0);
            if costs.by_currency.is_empty() {
                ui.label("No purchase prices recorded with a valid currency.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (currency, cents) in &costs.by_currency {
                        dashboard_chip(ui, currency, &collection_cost::format_cost(*cents));
                    }
                });
            }
            ui.add_space(4.0);
            let mut note = "Recorded purchase prices · no currency conversion".to_owned();
            if costs.unpriced > 0 {
                note.push_str(&format!(" · {} unpriced", costs.unpriced));
            }
            if costs.invalid > 0 {
                note.push_str(&format!(" · {} invalid price/currency", costs.invalid));
            }
            ui.label(RichText::new(note).size(10.0).color(Color32::GRAY));
        });
        ui.add_space(12.0);
        let weight = collection_weight::collection_weight(&self.specimens);
        egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
            ui.label(RichText::new("Collection weight").size(17.0).strong());
            ui.add_space(6.0);
            if weight.weighed == 0 && !self.specimens.is_empty() {
                ui.label("No valid specimen weights recorded.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    dashboard_chip(ui, "Total weight", &collection_weight::format_weight(weight.total_grams));
                });
            }
            ui.add_space(4.0);
            let mut note = format!("{} of {} specimens with recorded weight", weight.weighed, self.specimens.len());
            if weight.unweighed > 0 {
                note.push_str(&format!(" · {} without weight", weight.unweighed));
            }
            if weight.invalid > 0 {
                note.push_str(&format!(" · {} invalid weight", weight.invalid));
            }
            ui.label(RichText::new(note).size(10.0).color(Color32::GRAY));
        });
        ui.add_space(15.0);
        ui.heading(RichText::new("Recently added").size(18.0).strong());
        let recent: Vec<Specimen> = self.specimens.iter().take(5).cloned().collect();
        if recent.is_empty() {
            ui.add_space(10.0);
            ui.vertical_centered(|ui| { ui.label(RichText::new("Your collection is empty.").size(16.0)); ui.label("Add your first mineral specimen to get started."); });
        } else {
            for specimen in recent {
                ui.add_space(5.0);
                egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&specimen.mineral_name).strong());
                            ui.label(RichText::new(format!("{}  ·  {}", specimen.specimen_code, origin_display(&specimen))).size(11.0).color(Color32::GRAY));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Open specimen →").clicked() { self.open_specimen(specimen.id); }
                        });
                    });
                });
            }
        }
        let _ = ctx;
    }

    fn draw_gallery(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.add_sized([300.0, 30.0], egui::TextEdit::singleline(&mut self.gallery_search).hint_text("Search minerals, names, IDs..."));
            egui::ComboBox::from_id_salt("gallery_filter").selected_text(&self.gallery_filter).show_ui(ui, |ui| {
                let mut options = vec!["All photos".to_string(), "Normal".to_string(), "Not specified".to_string()];
                for (label, _) in self.db.photo_stats().unwrap_or_default() { if label.ends_with(" nm") { options.push(label); } }
                for option in options { ui.selectable_value(&mut self.gallery_filter, option.clone(), option); }
            });
        });
        let query = self.gallery_search.trim().to_lowercase();
        let filter = self.gallery_filter.clone();
        let filtered: Vec<Specimen> = self.specimens.iter().filter(|s| {
            let searchable = format!("{} {} {} {} {} {} {}", s.mineral_name, s.specimen_code,
                s.chemical_formula.as_deref().unwrap_or(""), s.secondary_minerals.join(" "),
                s.additional_names.join(" "), s.locality.as_ref().map(|l| l.name.as_str()).unwrap_or(""),
                s.locality.as_ref().and_then(|l| l.country.as_deref()).unwrap_or("")).to_lowercase();
            let matches_query = query.is_empty() || searchable.contains(&query);
            let matches_filter = match filter.as_str() {
                "All photos" => true,
                "Normal" => s.photos.iter().any(|p| p.photo_type == "normal"),
                "Not specified" => s.photos.iter().any(|p| p.wavelength_nm.is_none() && p.photo_type != "normal"),
                wave if wave.ends_with(" nm") => wave.trim_end_matches(" nm").parse::<f64>().ok().map(|w| s.photos.iter().any(|p| p.wavelength_nm == Some(w))).unwrap_or(false),
                _ => true,
            };
            matches_query && matches_filter
        }).cloned().collect();
        ui.label(RichText::new(format!("{} specimens", filtered.len())).size(11.0).color(Color32::GRAY));
        ui.add_space(7.0);
        if filtered.is_empty() {
            ui.vertical_centered(|ui| { ui.add_space(70.0); ui.label(RichText::new("No specimens found").size(18.0)); ui.label("Try another search or add a new specimen."); });
            return;
        }

        // Cards keep a fixed width. The number of columns is calculated from the
        // actual viewport width, so every card that fits is shown without a 3/4-column cap.
        const CARD_WIDTH: f32 = 250.0;
        const GRID_GAP: f32 = 14.0;
        const CARD_HEIGHT: f32 = 300.0;
        const PHOTO_HEIGHT: f32 = 148.0;
        let mut open_specimen_id = None;
        let mut changed_tag = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let available_width = ui.available_width().max(CARD_WIDTH);
                let columns = (((available_width + GRID_GAP) / (CARD_WIDTH + GRID_GAP))
                    .floor() as usize)
                    .max(1);

                for row in filtered.chunks(columns) {
                    ui.horizontal(|row_ui| {
                        row_ui.spacing_mut().item_spacing.x = GRID_GAP;

                        // Measure the associated minerals at the actual card width.
                        // Every card in the row reserves the same extra height, so
                        // long names can wrap without overlapping the next row.
                        let secondary_color = Color32::from_rgb(181, 169, 255);
                        let secondary_labels: Vec<_> = row.iter().map(|specimen| {
                            gallery_secondary_label(&specimen.secondary_minerals).map(|text| {
                                row_ui.painter().layout(
                                    text, FontId::proportional(11.0), secondary_color,
                                    CARD_WIDTH - 20.0,
                                )
                            })
                        }).collect();
                        let extra_height = secondary_labels.iter().filter_map(|label| {
                            label.as_ref().map(|galley| galley.size().y + row_ui.spacing().item_spacing.y)
                        }).fold(0.0_f32, f32::max);
                        // Keep the grid aligned when a specimen has risk badges.
                        let risk_height = if row.iter().any(|s| risk_icons::has_risk(s.radioactivity_level, s.toxicity_level, s.hygroscopic)) {
                            risk_icons::BADGE_HEIGHT + row_ui.spacing().item_spacing.y
                        } else { 0.0 };
                        let card_height = CARD_HEIGHT + extra_height + risk_height;

                        for (specimen, secondary_label) in row.iter().zip(secondary_labels) {
                            let allocation = row_ui.allocate_ui_with_layout(
                                Vec2::new(CARD_WIDTH, card_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |card_ui| {
                                    let frame = egui::Frame::group(card_ui.style())
                                        .fill(CARD)
                                        .inner_margin(egui::Margin::same(10.0))
                                        .show(card_ui, |content| {
                                            content.set_min_width(CARD_WIDTH - 20.0);
                                            content.set_max_width(CARD_WIDTH - 20.0);
                                            content.set_min_height(card_height - 20.0);
                                            content.with_layout(
                                                egui::Layout::top_down(egui::Align::Min),
                                                |content| {
                                                    let photos = visible_photos(specimen, &filter);
                                                    let image_size = Vec2::new(CARD_WIDTH - 20.0, PHOTO_HEIGHT);

                                                    // Reserve a consistent preview area, then draw the
                                                    // thumbnail centered at its natural aspect ratio.
                                                    // This contains the whole image instead of stretching it.
                                                    if let Some(photo) = photos.first() {
                                                        if let Some(texture) = self.texture_for(ctx, &photo.thumbnail_path, 512) {
                                                            let image_rect = content
                                                                .allocate_exact_size(image_size, egui::Sense::hover())
                                                                .0;
                                                            // Do not paint a letterbox: unused space
                                                            // stays the same color as the card.
                                                            let texture_size = texture.size_vec2();
                                                            if texture_size.x > 0.0 && texture_size.y > 0.0 {
                                                                let scale = (image_size.x / texture_size.x)
                                                                    .min(image_size.y / texture_size.y);
                                                                let fitted_size = texture_size * scale;
                                                                let fitted_rect = egui::Rect::from_center_size(
                                                                    image_rect.center(),
                                                                    fitted_size,
                                                                );
                                                                content.painter().image(
                                                                    texture.id(),
                                                                    fitted_rect,
                                                                    egui::Rect::from_min_max(
                                                                        egui::pos2(0.0, 0.0),
                                                                        egui::pos2(1.0, 1.0),
                                                                    ),
                                                                    Color32::WHITE,
                                                                );
                                                            }
                                                        } else {
                                                            image_placeholder(content, "Preview unavailable", image_size);
                                                        }
                                                    } else {
                                                        image_placeholder(content, "✦  No photograph", image_size);
                                                    }

                                                    content.add_space(7.0);
                                                    content.add(egui::Label::new(
                                                        RichText::new(&specimen.mineral_name)
                                                            .strong()
                                                            .size(15.0),
                                                    ).wrap());
                                                    if let Some(galley) = secondary_label {
                                                        let (rect, _) = content.allocate_exact_size(
                                                            Vec2::new(CARD_WIDTH - 20.0, galley.size().y),
                                                            egui::Sense::hover(),
                                                        );
                                                        content.painter().galley(rect.min, galley, secondary_color);
                                                    }
                                                    if risk_icons::has_risk(specimen.radioactivity_level, specimen.toxicity_level, specimen.hygroscopic) {
                                                        content.horizontal(|ui| {
                                                            risk_icons::draw_risks(ui, specimen.radioactivity_level, specimen.toxicity_level, specimen.hygroscopic);
                                                        });
                                                    }
                                                    content.label(
                                                        RichText::new(&specimen.specimen_code)
                                                            .size(10.0)
                                                            .color(Color32::from_rgb(133, 140, 155)),
                                                    );

                                                    let origin = origin_display(specimen);
                                                    let origin_text = if origin.is_empty() {
                                                        "⌖  Locality not specified".to_string()
                                                    } else {
                                                        format!("⌖  {origin}")
                                                    };
                                                    content.add(egui::Label::new(
                                                        RichText::new(origin_text)
                                                            .size(10.0)
                                                            .color(Color32::GRAY),
                                                    ).wrap());
                                                    content.label(
                                                        RichText::new(format!("{} photos", photos.len()))
                                                            .size(10.0)
                                                            .color(Color32::GRAY),
                                                    );
                                                    let waves = photo_labels(&photos);
                                                    content.add(egui::Label::new(
                                                        RichText::new(if waves.is_empty() {
                                                            "No photo details".to_string()
                                                        } else {
                                                            waves
                                                        })
                                                        .size(10.0)
                                                        .color(Color32::from_rgb(160, 166, 180)),
                                                    ).wrap());
                                                },
                                            );
                                        });
                                    if let Some(color) = color_tags::color(specimen.color_tag) {
                                        card_ui.painter().rect_stroke(frame.response.rect.shrink(1.0),
                                            egui::Rounding::same(6.0), Stroke::new(2.0, color));
                                        let dot = egui::pos2(frame.response.rect.right() - 12.0, frame.response.rect.top() + 12.0);
                                        card_ui.painter().circle_filled(dot, 7.0, CARD);
                                        card_ui.painter().circle_filled(dot, 4.5, color);
                                    }
                                },
                            );

                            // The whole card is clickable; no separate "View specimen" button.
                            let rect = allocation.response.rect;
                            let response = row_ui.interact(
                                rect,
                                row_ui.id().with(("gallery_specimen_card", specimen.id)),
                                egui::Sense::click(),
                            );
                            if response.hovered() {
                                row_ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                row_ui.painter().rect_stroke(
                                    rect,
                                    egui::Rounding::same(6.0),
                                    Stroke::new(1.2_f32, color_tags::color(specimen.color_tag).unwrap_or(ACCENT)),
                                );
                            }
                            response.context_menu(|ui| {
                                let mut tag = specimen.color_tag;
                                if color_tags::picker(ui, &mut tag) {
                                    changed_tag = Some((specimen.id, tag));
                                    ui.close_menu();
                                }
                            });
                            if response.clicked() {
                                open_specimen_id = Some(specimen.id);
                            }
                        }
                    });
                    ui.add_space(GRID_GAP);
                }
            });

        if let Some((id, tag)) = changed_tag { self.change_color_tag(id, tag); }
        if let Some(id) = open_specimen_id {
            self.open_specimen(id);
        }
    }

    fn draw_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("list_sort").selected_text(&self.list_sort).show_ui(ui, |ui| {
                for value in ["ID · newest first", "ID · oldest first", "Name · A–Z", "Name · Z–A", "Locality · A–Z", "Locality · Z–A", "Country · A–Z", "Region · A–Z", "Specimen code · A–Z", "Formula · A–Z", "Acquired · newest first", "Acquired · oldest first", "Weight · heaviest first", "Weight · lightest first"] {
                    ui.selectable_value(&mut self.list_sort, value.to_string(), value);
                }
            });
            ui.add_sized([300.0, 30.0], egui::TextEdit::singleline(&mut self.list_search).hint_text("Search minerals, names, IDs..."));
        });
        let query = self.list_search.trim().to_lowercase();
        let mut rows: Vec<Specimen> = self.specimens.iter().filter(|s| {
            let searchable = format!("{} {} {} {} {} {} {} {}", s.mineral_name, s.specimen_code,
                s.chemical_formula.as_deref().unwrap_or(""), origin_display(s),
                s.additional_names.join(" "), s.secondary_minerals.join(" "),
                s.locality.as_ref().and_then(|l| l.region.as_deref()).unwrap_or(""),
                s.locality.as_ref().and_then(|l| l.country.as_deref()).unwrap_or("")).to_lowercase();
            query.is_empty() || searchable.contains(&query)
        }).cloned().collect();
        rows.sort_by(|a,b| compare_specimens(a,b,&self.list_sort));
        ui.label(RichText::new(format!("{} specimens", rows.len())).size(11.0).color(Color32::GRAY));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for specimen in rows {
                let mut frame = egui::Frame::group(ui.style()).fill(CARD);
                if let Some(color) = color_tags::color(specimen.color_tag) {
                    frame = frame.stroke(Stroke::new(1.0, color));
                }
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                color_tags::dot(ui, specimen.color_tag);
                                ui.label(RichText::new(&specimen.mineral_name).strong().size(14.0));
                                risk_icons::draw_risks(ui, specimen.radioactivity_level, specimen.toxicity_level, specimen.hygroscopic);
                            });
                            ui.label(RichText::new(format!("{}{}", specimen.specimen_code, if origin_display(&specimen).is_empty() { String::new() } else { format!("  ·  ⌖ {}", origin_display(&specimen)) })).size(10.0).color(Color32::GRAY));
                            if !specimen.secondary_minerals.is_empty() || !specimen.additional_names.is_empty() {
                                let mut bits = Vec::new();
                                if !specimen.secondary_minerals.is_empty() { bits.push(format!("Minerals: {}", specimen.secondary_minerals.join(", "))); }
                                if !specimen.additional_names.is_empty() { bits.push(format!("Other names: {}", specimen.additional_names.join(", "))); }
                                ui.label(RichText::new(bits.join("  |  ")).size(10.0).color(Color32::from_rgb(133,140,155)));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Delete").clicked() { self.pending_delete = Some(specimen.id); }
                            if ui.button("View →").clicked() { self.open_specimen(specimen.id); }
                        });
                    });
                });
                ui.add_space(3.0);
            }
        });
    }

    fn draw_details(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(specimen) = self.current_specimen() else {
            ui.label("Specimen not found.");
            if back_button(ui).clicked() { self.page = self.details_return_page; }
            return;
        };
        // Preallocate the header height before adding any widget, so the
        // Back button, title and action buttons share one vertical center.
        let header_size = Vec2::new(ui.available_width(), 36.0);
        ui.allocate_ui_with_layout(header_size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if back_button(ui).clicked() { self.page = self.details_return_page; }
            let action_font = egui::TextStyle::Button.resolve(ui.style());
            let action_width: f32 = ["Open photo folder", "Show on map", "Edit specimen", "Delete specimen"]
                .iter()
                .map(|text| ui.painter().layout_no_wrap((*text).to_owned(), action_font.clone(), Color32::WHITE).size().x
                    + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x + 2.0)
                .sum();
            let title_width = (ui.available_width() - action_width - ui.spacing().item_spacing.x).max(1.0);
            ui.add_sized(Vec2::new(title_width, 32.0),
                egui::Label::new(RichText::new(&specimen.mineral_name).size(24.0).strong()).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new("Delete specimen").min_size(Vec2::new(0.0, 26.0))).clicked() { self.pending_delete = Some(specimen.id); }
                if ui.add(egui::Button::new("Edit specimen").min_size(Vec2::new(0.0, 26.0))).clicked() { self.start_edit_form(specimen.id); }
                if ui.add(egui::Button::new("Show on map").min_size(Vec2::new(0.0, 26.0))).clicked() {
                    let position = specimen.locality.as_ref().and_then(|loc| {
                        exact_coordinates(loc).or_else(|| {
                            let country = loc.country.as_deref()?.trim();
                            if country.is_empty() { return None; }
                            map_data::country_center(&self.countries, country)
                        })
                    });
                    self.origin_group = None;
                    if let Some((lat, lon)) = position {
                        self.map_center = [wrap_longitude(lon), lat.clamp(-85.0, 85.0)];
                        self.map_zoom = 3.0;
                        self.map_focus_specimen_id = Some(specimen.id);
                    } else {
                        self.map_center = [0.0, 0.0];
                        self.map_zoom = 1.0;
                        self.map_focus_specimen_id = None;
                    }
                    self.page = Page::Map;
                }
                if ui.add(egui::Button::new("Open photo folder").min_size(Vec2::new(0.0, 26.0))).clicked() {
                    let folder = specimen.photos.first().and_then(|p| p.path.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.db.specimens_dir.join(&specimen.specimen_code).join("photos"));
                    if let Err(e) = open::that(folder) { self.set_status(format!("Could not open folder: {e}"), true); }
                }
            });
        });
        ui.add_space(8.0);
        let details_available = ui.available_size();
        let viewport_height = details_available.y.max(420.0);
        egui::ScrollArea::vertical().id_salt("specimen_details_scroll").auto_shrink([false, false]).show(ui, |ui| {
            let photo_height_limit = (viewport_height * 0.62).clamp(300.0, 760.0);
            // Allocate independent columns. Resizing a shared horizontal Ui was
            // moving its cursor backwards and placing the info card on the photo.
            // The info column only edits a local tag. Persist it after both
            // column closures have finished borrowing their state.
            let mut tag = specimen.color_tag;
            detail_columns(ui, viewport_height, |ui| {
                    let photo_width = ui.available_width();
                    let photos = &specimen.photos;
                    if photos.is_empty() {
                        image_placeholder(ui, "No photograph", Vec2::new(photo_width, photo_height_limit.min(360.0)));
                    } else {
                        let index = self.photo_index.min(photos.len() - 1);
                        let photo = &photos[index];
                        let texture = self.texture_for(ctx, &photo.path, 2200);
                        let size = if let Some(texture) = &texture {
                            let original = texture.size_vec2();
                            let scale = (photo_width / original.x).min(photo_height_limit / original.y).min(3.0);
                            original * scale
                        } else {
                            Vec2::new(photo_width, photo_height_limit.min(360.0))
                        };
                        // Reserve only the image height. Overlay controls never affect layout.
                        let (slot, _) = ui.allocate_exact_size(Vec2::new(photo_width, size.y), egui::Sense::hover());
                        let photo_rect = egui::Rect::from_center_size(slot.center(), size);
                        let painter = ui.painter_at(photo_rect);
                        if let Some(texture) = &texture {
                            painter.image(texture.id(), photo_rect,
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                        } else {
                            painter.rect_filled(photo_rect, egui::Rounding::same(5.0), CARD);
                            painter.text(photo_rect.center(), egui::Align2::CENTER_CENTER,
                                "Image unavailable", FontId::proportional(14.0), Color32::GRAY);
                        }
                        let label = if photos.len() > 1 {
                            format!("{}  ·  {} / {}", photo_label(photo), index + 1, photos.len())
                        } else {
                            photo_label(photo)
                        };
                        // All controls use the actual fitted photograph, not its column.
                        let step = photo_navigation_overlay(ui, photo_rect, &label, photos.len() > 1);
                        if step < 0 {
                            self.photo_index = (index + photos.len() - 1) % photos.len();
                        } else if step > 0 {
                            self.photo_index = (index + 1) % photos.len();
                        }
                        if step != 0 { ctx.request_repaint(); }
                    }
            }, |ui| {
                    egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("SPECIMEN INFORMATION").size(10.0).strong().color(Color32::from_rgb(181,169,255)));
                        ui.horizontal_wrapped(|ui| {
                            ui.heading(RichText::new(&specimen.mineral_name).size(19.0));
                            risk_icons::draw_risks(ui, specimen.radioactivity_level, specimen.toxicity_level, specimen.hygroscopic);
                        });
                        color_tags::picker(ui, &mut tag);
                        if !specimen.additional_names.is_empty() { detail_line(ui, "Additional names", &specimen.additional_names.join(" · ")); }
                        if !specimen.secondary_minerals.is_empty() { detail_line(ui, "Secondary minerals", &specimen.secondary_minerals.join(" · ")); }
                        detail_line(ui, "Specimen ID", &specimen.specimen_code);
                        detail_line(ui, "Variety", opt_text(&specimen.variety));
                        detail_line(ui, "Formula", opt_text(&specimen.chemical_formula));
                        detail_line(ui, "Locality", specimen.locality.as_ref().map(|l| l.name.as_str()).unwrap_or(""));
                        if let Some(loc) = &specimen.locality {
                            detail_line(ui, "Region", opt_text(&loc.region));
                            detail_line(ui, "Country", opt_text(&loc.country));
                            if let (Some(lat), Some(lon)) = (loc.latitude, loc.longitude) { detail_line(ui, "Coordinates", &format!("{lat:.6}, {lon:.6}")); }
                        }
                        detail_line(ui, "Weight", &specimen.weight_grams.map(|v| format!("{} g", format_number(v))).unwrap_or_default());
                        let dims = [specimen.length_mm, specimen.width_mm, specimen.height_mm];
                        if dims.iter().any(Option::is_some) {
                            let dims_text = dims.iter().map(|v| v.map(format_number).unwrap_or_else(|| "—".into())).collect::<Vec<_>>().join(" × ");
                            detail_line(ui, "Dimensions", &format!("{dims_text} mm"));
                        }
                        detail_line(ui, "Acquisition date", opt_text(&specimen.acquisition_date));
                        detail_line(ui, "Acquired from", opt_text(&specimen.acquisition_source));
                        if let Some(price) = specimen.purchase_price { detail_line(ui, "Purchase price", &format!("{:.2} {}", price, specimen.purchase_currency.as_deref().unwrap_or(""))); }
                    });
            });
            if tag != specimen.color_tag {
                self.change_color_tag(specimen.id, tag);
            }
            ui.add_space(12.0);
            egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                ui.heading(RichText::new("Fluorescence observations").size(16.0).strong());
                if specimen.fluorescence.is_empty() { ui.label("No fluorescence observations recorded."); }
                for reaction in &specimen.fluorescence {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{} nm", format_number(reaction.wavelength_nm))).strong().color(ACCENT));
                        ui.label(&reaction.uv_type);
                        if let Some(color) = &reaction.emission_color { ui.label(format!("· {color}")); }
                        if let Some(intensity) = &reaction.intensity { ui.label(format!("· {intensity}")); }
                        if reaction.phosphorescence { ui.label("· Phosphorescence"); }
                        if let Some(duration) = &reaction.phosphorescence_duration { ui.label(format!("({duration})")); }
                    });
                    if let Some(notes) = &reaction.notes { ui.label(RichText::new(notes).size(11.0).color(Color32::GRAY)); }
                    ui.separator();
                }
            });
            egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                ui.heading(RichText::new("Description").size(16.0).strong());
                ui.label(specimen.description.as_deref().unwrap_or("No description."));
            });
        });
    }

    fn draw_form(&mut self, ui: &mut egui::Ui) {
        let title = if let Some(id) = self.editing_specimen_id {
            self.specimens.iter().find(|s| s.id == id).map(|s| format!("Edit specimen · {}", s.specimen_code)).unwrap_or_else(|| "Edit specimen".into())
        } else { "Add specimen".into() };
        ui.heading(RichText::new(title).size(25.0).strong());
        ui.label(RichText::new(if self.editing_specimen_id.is_some() { "Update the specimen record and its photographs." } else { "Register a new specimen in your collection." }).size(12.0).color(Color32::GRAY));
        ui.add_space(8.0);
        // The scroll area and fixed footer have independent rectangles.
        // Never let the form content consume the footer's vertical space.
        let available = ui.available_size();
        let (form_rect, _) = ui.allocate_exact_size(
            Vec2::new(available.x.max(1.0), available.y.max(1.0)),
            egui::Sense::hover(),
        );
        let footer_height = 48.0_f32.min(form_rect.height());
        let footer_rect = egui::Rect::from_min_max(
            egui::pos2(form_rect.left(), form_rect.bottom() - footer_height),
            form_rect.max,
        );
        let body_rect = egui::Rect::from_min_max(
            form_rect.min,
            egui::pos2(form_rect.right(), (footer_rect.top() - 6.0).max(form_rect.top())),
        );
        let mut body_ui = ui.new_child(egui::UiBuilder::new()
            .id_salt("specimen_form_body")
            .max_rect(body_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)));
        body_ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        body_ui.set_width(body_rect.width());
        egui::ScrollArea::vertical()
            .id_salt("specimen_form_scroll")
            .max_height(body_rect.height())
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| {
            section_heading(ui, "01  ·  Mineral information");
            color_tags::picker(ui, &mut self.form.color_tag);
            ui.columns(2, |cols| {
                input_line(&mut cols[0], "Mineral name *", &mut self.form.name, "Start typing a mineral name...");
                input_line(&mut cols[1], "Variety", &mut self.form.variety, "Purple Fluorite");
            });
            let mineral_query = self.form.name.trim().to_lowercase();
            if !mineral_query.is_empty() {
                let suggestions: Vec<String> = self.catalog.iter().filter(|e| e.name.to_lowercase().contains(&mineral_query)).take(6).map(|e| e.name.clone()).collect();
                if !suggestions.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Catalog suggestions:").size(10.0).color(Color32::GRAY));
                        for suggestion in suggestions {
                            if ui.small_button(&suggestion).clicked() { self.form.name = suggestion; }
                        }
                    });
                }
            }
            input_line(ui, "Chemical formula", &mut self.form.formula, "CaF₂");

            section_heading(ui, "02  ·  Specimen properties");
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label("Radioactivity level");
                    egui::ComboBox::from_id_salt("radioactivity").selected_text(risk_label(self.form.radioactivity)).show_ui(ui, |ui| {
                        for n in 0..=3 { ui.selectable_value(&mut self.form.radioactivity, n, risk_label(n)); }
                    });
                });
                ui.vertical(|ui| {
                    ui.label("Toxicity level");
                    egui::ComboBox::from_id_salt("toxicity").selected_text(risk_label(self.form.toxicity)).show_ui(ui, |ui| {
                        for n in 0..=3 { ui.selectable_value(&mut self.form.toxicity, n, risk_label(n)); }
                    });
                });
                ui.add_space(18.0);
                ui.checkbox(&mut self.form.hygroscopic, "Hygroscopic");
            });
            ui.label(RichText::new("Collection scale: 0 = none, 1 = low, 2 = medium, 3 = high.").size(10.0).color(Color32::GRAY));

            section_heading(ui, "03  ·  Additional names");
            ui.label(RichText::new("Alternative or translated names; one name per line.").size(10.0).color(Color32::GRAY));
            ui.add(egui::TextEdit::multiline(&mut self.form.additional_names).desired_rows(2).hint_text("e.g. Flussspat"));

            section_heading(ui, "04  ·  Additional minerals");
            ui.label(RichText::new("Associated or secondary minerals; one name per line.").size(10.0).color(Color32::GRAY));
            ui.add(egui::TextEdit::multiline(&mut self.form.secondary_minerals).desired_rows(2).hint_text("e.g. Calcite"));

            section_heading(ui, "05  ·  Origin");
            input_line(ui, "Mine / locality", &mut self.form.locality, "Rogerley Mine, quarry, deposit...");
            let locality_choices = locality_choices::matching_localities(&self.specimens, &self.form.locality);
            let mut selected_locality = None;
            egui::ComboBox::from_id_salt("saved_mine_locality")
                .selected_text("Choose saved locality…")
                .show_ui(ui, |ui| {
                    if locality_choices.is_empty() {
                        ui.label("No matching saved localities.");
                    }
                    for (index, choice) in locality_choices.iter().enumerate() {
                        if ui.selectable_label(false, choice.label()).clicked() {
                            selected_locality = Some(index);
                        }
                    }
                });
            if let Some(index) = selected_locality {
                let choice = &locality_choices[index];
                // Replace the entire origin so coordinates from another mine cannot remain.
                self.form.locality = choice.name.clone();
                self.form.region = choice.region.clone();
                self.form.country = choice.country.clone();
                self.form.latitude = choice.latitude.clone();
                self.form.longitude = choice.longitude.clone();
            }
            ui.columns(2, |cols| {
                input_line(&mut cols[0], "Region", &mut self.form.region, "County Durham");
                input_line(&mut cols[1], "Country", &mut self.form.country, "England");
            });
            ui.columns(2, |cols| {
                input_line(&mut cols[0], "Latitude", &mut self.form.latitude, "e.g. 54.7201");
                input_line(&mut cols[1], "Longitude", &mut self.form.longitude, "e.g. -2.1302");
            });
            ui.horizontal(|ui| {
                if ui.button("Choose on offline map…").clicked() {
                    self.picker_open = true;
                    self.picker_point = None;
                    self.picker_zoom = 1.0;
                    self.picker_center = [0.0, 0.0];
                }
                ui.label(RichText::new("Country is filled automatically when a map click falls inside a country.").size(10.0).color(Color32::GRAY));
            });
            ui.label(RichText::new("All origin details are optional. Enter coordinates as a pair. Country-only origins use approximate country-center markers.").size(10.0).color(Color32::GRAY));

            section_heading(ui, "06  ·  Physical dimensions");
            ui.columns(4, |cols| {
                input_line(&mut cols[0], "Weight (g)", &mut self.form.weight, "g");
                input_line(&mut cols[1], "Length (mm)", &mut self.form.length, "mm");
                input_line(&mut cols[2], "Width (mm)", &mut self.form.width, "mm");
                input_line(&mut cols[3], "Height (mm)", &mut self.form.height, "mm");
            });

            section_heading(ui, "07  ·  Acquisition");
            ui.columns(2, |cols| {
                input_line(&mut cols[0], "Acquisition date (YYYY-MM-DD)", &mut self.form.acquisition_date, "2025-01-31");
                input_line(&mut cols[1], "Acquired from", &mut self.form.acquisition_source, "Dealer, locality, exchange...");
            });
            ui.columns(2, |cols| {
                input_line(&mut cols[0], "Purchase price", &mut self.form.purchase_price, "Optional amount");
                input_line(&mut cols[1], "Currency (ISO code)", &mut self.form.purchase_currency, "EUR, USD, GBP...");
            });

            section_heading(ui, "08  ·  Fluorescence properties");
            let mut remove_reaction = None;
            for (index, row) in self.form.reactions.iter_mut().enumerate() {
                egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Observation {}", index+1)).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() { remove_reaction = Some(index); }
                        });
                    });
                    ui.columns(2, |cols| {
                        input_line(&mut cols[0], "Wavelength (nm)", &mut row.wavelength, "365");
                        cols[1].vertical(|ui| {
                            ui.label("UV type");
                            egui::ComboBox::from_id_salt(format!("uv_type_{index}"))
                                .selected_text(if row.uv_type.is_empty() { "UVA / LW" } else { &row.uv_type })
                                .show_ui(ui, |ui| { for v in ["UVA / LW", "UVB / MW", "UVC / SW", "Other"] { ui.selectable_value(&mut row.uv_type, v.to_string(), v); } });
                        });
                    });
                    ui.columns(2, |cols| {
                        input_line(&mut cols[0], "Emission color", &mut row.color, "Electric blue");
                        cols[1].vertical(|ui| {
                            ui.label("Intensity");
                            egui::ComboBox::from_id_salt(format!("intensity_{index}"))
                                .selected_text(if row.intensity.is_empty() { "Not specified" } else { &row.intensity })
                                .show_ui(ui, |ui| { for v in ["Not specified", "Weak", "Moderate", "Strong", "Very strong"] { ui.selectable_value(&mut row.intensity, v.to_string(), v); } });
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut row.phosphorescence, "Phosphorescence");
                        ui.add_sized([170.0, 25.0], egui::TextEdit::singleline(&mut row.duration).hint_text("e.g. 5 seconds"));
                    });
                    input_line(ui, "Notes", &mut row.notes, "Additional observations");
                });
                ui.add_space(4.0);
            }
            if let Some(index) = remove_reaction { if self.form.reactions.len() > 1 { self.form.reactions.remove(index); } }
            if ui.button("＋ Add UV reaction").clicked() {
                self.form.reactions.push(ReactionEdit { wavelength: "365".into(), uv_type: "UVA / LW".into(), intensity: "Not specified".into(), ..Default::default() });
            }

            section_heading(ui, "09  ·  Photographs");
            ui.horizontal(|ui| {
                ui.label("New photo type");
                egui::ComboBox::from_id_salt("new_photo_type").selected_text(photo_type_label(&self.form.new_photo_type)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.form.new_photo_type, "normal".into(), "Normal");
                    ui.selectable_value(&mut self.form.new_photo_type, "uv".into(), "UV / wavelength");
                    ui.selectable_value(&mut self.form.new_photo_type, "not_specified".into(), "Not specified");
                });
                if self.form.new_photo_type == "uv" {
                    ui.label("Wavelength");
                    ui.add_sized([80.0, 25.0], egui::TextEdit::singleline(&mut self.form.new_photo_wavelength));
                    ui.label("nm");
                }
                if ui.button("＋ Select photographs").clicked() { self.add_photos(); }
            });
            ui.label(RichText::new(format!("{} existing · {} new photograph(s). The main photo is shown first in the gallery.", self.form.existing_photos.len(), self.form.new_photos.len())).size(10.0).color(Color32::GRAY));
            let mut delete_existing = None;
            for photo in &mut self.form.existing_photos {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&photo.filename).size(11.0));
                    egui::ComboBox::from_id_salt(format!("existing_photo_type_{}", photo.id)).selected_text(photo_type_label(&photo.photo_type)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut photo.photo_type, "normal".into(), "Normal");
                        ui.selectable_value(&mut photo.photo_type, "uv".into(), "UV / wavelength");
                        ui.selectable_value(&mut photo.photo_type, "not_specified".into(), "Not specified");
                    });
                    if photo.photo_type == "uv" {
                        ui.add_sized([70.0, 24.0], egui::TextEdit::singleline(&mut photo.wavelength).hint_text("nm"));
                    }
                    let key = format!("existing:{}", photo.id);
                    if ui.selectable_label(self.form.primary_photo_key.as_deref() == Some(key.as_str()), "★ Main").clicked() { self.form.primary_photo_key = Some(key); }
                    if ui.small_button("Delete").clicked() { delete_existing = Some(photo.id); }
                });
            }
            if let Some(id) = delete_existing {
                self.form.deleted_photo_ids.insert(id);
                self.form.existing_photos.retain(|p| p.id != id);
                let deleted_key = format!("existing:{id}");
                if self.form.primary_photo_key.as_deref() == Some(deleted_key.as_str()) { self.form.primary_photo_key = None; }
            }
            let mut remove_new = None;
            for (index, photo) in self.form.new_photos.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(photo.source.file_name().and_then(|v| v.to_str()).unwrap_or("photo")).size(11.0));
                    ui.label(RichText::new(if photo.photo_type == "uv" { format!("{} nm", photo.wavelength_nm.map(format_number).unwrap_or_default()) } else { photo_type_label(&photo.photo_type).to_string() }).size(10.0).color(Color32::GRAY));
                    let key = format!("new:{index}");
                    if ui.selectable_label(self.form.primary_photo_key.as_deref() == Some(key.as_str()), "★ Main").clicked() { self.form.primary_photo_key = Some(key); }
                    if ui.small_button("Remove").clicked() { remove_new = Some(index); }
                });
            }
            if let Some(index) = remove_new {
                self.form.new_photos.remove(index);
                self.form.primary_photo_key = self.form.existing_photos.first().map(|p| format!("existing:{}",p.id))
                    .or_else(|| if self.form.new_photos.is_empty() { None } else { Some("new:0".into()) });
            }

            section_heading(ui, "10  ·  Description");
            ui.add(egui::TextEdit::multiline(&mut self.form.description)
                .desired_width(f32::INFINITY)
                .desired_rows(9)
                .hint_text("Describe the specimen, crystal habit, condition, observations..."));
            ui.add_space(10.0);
        });

        let mut footer_ui = ui.new_child(egui::UiBuilder::new()
            .id_salt("specimen_form_footer")
            .max_rect(footer_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)));
        footer_ui.set_clip_rect(ui.clip_rect().intersect(footer_rect));
        footer_ui.set_width(footer_rect.width());
        footer_ui.separator();
        let button_row_size = Vec2::new(footer_ui.available_width(), footer_ui.available_height().max(0.0));
        footer_ui.allocate_ui_with_layout(button_row_size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new("Clear form").min_size(Vec2::new(0.0, 28.0))).clicked() {
                self.form = FormState::blank();
                self.editing_specimen_id = None;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.editing_specimen_id.is_some() { "Save changes" } else { "Save specimen" };
                if ui.add(egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
                    .min_size(Vec2::new(0.0, 28.0))).clicked() { self.save_form(); }
            });
        });
    }

    fn draw_map_page(&mut self, ui: &mut egui::Ui) {
        map_toolbar(ui, |ui| {
            if ui.button("World").clicked() {
                self.map_zoom = 1.0;
                self.map_center = [0.0, 0.0];
                self.map_focus_specimen_id = None;
            }
            if zoom_button(ui, true).clicked() { self.map_zoom = (self.map_zoom * 1.25).min(COLLECTION_MAX_ZOOM); }
            if zoom_button(ui, false).clicked() { self.map_zoom = (self.map_zoom / 1.25).max(1.0); }
            self.mountains_checkbox(ui);
            if ui.selectable_label(self.show_origin_panel, "Collection origins").clicked() {
                self.show_origin_panel = !self.show_origin_panel;
                self.origin_group = None;
            }
        });
        ui.label(RichText::new("Detailed offline map · nearby markers group automatically · zoom in to separate · click to view specimens").size(11.0).color(Color32::GRAY));
        ui.horizontal_wrapped(|ui| {
            let (exact_dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
            ui.painter().circle_filled(exact_dot.center(), 5.0, Color32::from_rgb(155, 132, 255));
            ui.label(RichText::new("Exact coordinates").size(10.0).color(Color32::GRAY));
            let (approx_dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
            ui.painter().circle_filled(approx_dot.center(), 5.0, Color32::from_rgb(224, 157, 65));
            ui.label(RichText::new("Approximate country center").size(10.0).color(Color32::GRAY));
            let (mixed_dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
            ui.painter().circle_filled(mixed_dot.center(), 5.0, Color32::from_rgb(89, 190, 188));
            ui.label(RichText::new("Mixed group").size(10.0).color(Color32::GRAY));
            ui.label(RichText::new("Number = specimen count").size(10.0).color(Color32::GRAY));
            if self.settings.show_mountains {
                self.map_mountains.legend(ui);
            }
            if self.map_focus_specimen_id.is_some() {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().circle_stroke(dot.center(), 4.5, Stroke::new(2.0_f32, MAP_FOCUS));
                ui.label(RichText::new("Selected specimen").size(10.0).color(MAP_FOCUS));
            }
        });
        ui.add_space(6.0);

        // Exact coordinates are grouped into one marker per physical location.
        // Records without coordinates are grouped by country and placed at an
        // approximate geographic center, using a distinct marker color.
        let mut markers: Vec<MapMarker> = Vec::new();
        let mut exact_marker_index: HashMap<(i64, i64), usize> = HashMap::new();
        let mut country_marker_index: HashMap<String, usize> = HashMap::new();
        let mut exact_count = 0;
        let mut country_only_count = 0;
        let mut unmapped_count = 0;
        // (specimen, distance to map center, whether the location is approximate)
        let mut origin_rows: Vec<(&Specimen, Option<f64>, bool)> = Vec::new();

        for specimen in &self.specimens {
            let Some(loc) = &specimen.locality else {
                unmapped_count += 1;
                origin_rows.push((specimen, None, false));
                continue;
            };

            let country = loc.country.as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            let coordinates = exact_coordinates(loc);

            if let Some((lat, lon)) = coordinates {
                exact_count += 1;
                origin_rows.push((specimen, Some(distance_km(self.map_center, lat, lon)), false));
                // Four decimal places merge records entered for the same site
                // while keeping nearby localities visually distinct.
                let key = ((lat * 10_000.0).round() as i64, (lon * 10_000.0).round() as i64);
                if let Some(index) = exact_marker_index.get(&key).copied() {
                    markers[index].specimen_ids.push(specimen.id);
                } else {
                    let index = markers.len();
                    markers.push(MapMarker {
                        lat, lon, specimen_ids: vec![specimen.id], approximate: false,
                    });
                    exact_marker_index.insert(key, index);
                }
            } else if let Some(country_name) = country {
                let key = map_data::canonical_country_key(&country_name);
                let position = if let Some(index) = country_marker_index.get(&key).copied() {
                    markers[index].specimen_ids.push(specimen.id);
                    Some((markers[index].lat, markers[index].lon))
                } else if let Some((lat, lon)) = map_data::country_center(&self.countries, &country_name) {
                    let index = markers.len();
                    markers.push(MapMarker {
                        lat, lon, specimen_ids: vec![specimen.id], approximate: true,
                    });
                    country_marker_index.insert(key, index);
                    Some((lat, lon))
                } else { None };
                if let Some((lat, lon)) = position {
                    country_only_count += 1;
                    origin_rows.push((specimen, Some(distance_km(self.map_center, lat, lon)), true));
                } else {
                    unmapped_count += 1;
                    origin_rows.push((specimen, None, false));
                }
            } else {
                unmapped_count += 1;
                origin_rows.push((specimen, None, false));
            }
        }

        // The map always owns the full content rectangle. Origins is an independent
        // foreground Area; toggling it never changes the map projection or camera.
        let map_area = allocate_collection_map_area(ui);
        let overlay_rect = origin_overlay_rect(map_area);
        let pointer_over_overlay = self.show_origin_panel && ui.input(|i| {
            i.pointer.hover_pos().or_else(|| i.pointer.interact_pos())
                .map_or(false, |pos| overlay_rect.contains(pos))
        });
        let mut chosen_specimen = None;

        let mut map_ui = ui.new_child(egui::UiBuilder::new()
            .id_salt("collection_map_canvas")
            .max_rect(map_area)
            .layout(egui::Layout::top_down(egui::Align::Min)));
        map_ui.set_clip_rect(ui.clip_rect().intersect(map_area));
        let map_height = map_area.height().max(1.0);
        let result = draw_map_canvas(
            &mut map_ui, &self.map_detail, &self.map_background,
            &markers, self.map_zoom, self.map_center, map_height, true, self.map_focus_specimen_id, self.settings.show_mountains.then_some(&self.map_mountains),
        );
        if !pointer_over_overlay && result.wheel.abs() > 0.01 {
            self.map_zoom = (self.map_zoom * (1.0 + result.wheel as f64 * 0.0015)).clamp(1.0, COLLECTION_MAX_ZOOM);
            ui.ctx().request_repaint();
        }
        if !pointer_over_overlay && result.drag.length_sq() > 0.0 {
            // Use the fitted map, not the outer panel, for drag conversion.
            let fitted = fit_map_rect(map_area.shrink(5.0), 1.7);
            self.map_center[0] -= result.drag.x as f64 * 360.0 / (fitted.width() as f64 * self.map_zoom).max(1.0);
            self.map_center[1] += result.drag.y as f64 * 180.0 / (fitted.height() as f64 * self.map_zoom).max(1.0);
            self.map_center[0] = wrap_longitude(self.map_center[0]);
            self.map_center[1] = self.map_center[1].clamp(-85.0, 85.0);
            ui.ctx().request_repaint();
        }
        if let Some(specimen_ids) = result.clicked_marker.filter(|_| !pointer_over_overlay) {
            if specimen_ids.len() == 1 {
                chosen_specimen = specimen_ids.first().copied();
            } else {
                self.show_origin_panel = true;
                self.origin_group = Some(specimen_ids);
                ui.ctx().request_repaint();
            }
        }
        if self.show_origin_panel {
            show_origins_overlay(ui, overlay_rect, |panel_ui| {
                panel_ui.horizontal(|ui| {
                    if ui.small_button("×").on_hover_text("Close origins").clicked() {
                        self.show_origin_panel = false;
                        self.origin_group = None;
                    }
                    ui.add(egui::Label::new(RichText::new("Collection origins").size(15.0).strong()).wrap());
                });
                let active_group = self.origin_group.clone();
                if let Some(ids) = &active_group {
                    panel_ui.label(RichText::new(format!("{} specimens in selected marker", ids.len())).size(11.0));
                    if panel_ui.button("Show all origins").clicked() {
                        self.origin_group = None;
                    }
                } else {
                    panel_ui.add(egui::Label::new(RichText::new(format!(
                        "{} exact · {} country-only · {} not mapped",
                        exact_count, country_only_count, unmapped_count
                    )).size(10.0).color(Color32::GRAY)).wrap());
                }
                panel_ui.add(egui::Label::new(RichText::new("Nearest to map center first")
                    .size(10.0).color(Color32::GRAY)).wrap());
                panel_ui.separator();
                origin_rows.sort_by(|a, b| compare_origins(a.1, a.0.id, b.1, b.0.id));
                let list_height = panel_ui.available_height().max(1.0);
                let list_width = panel_ui.available_width().max(1.0);
                egui::ScrollArea::vertical()
                    .id_salt(("collection_origins_scroll", active_group.as_ref()))
                    .max_height(list_height)
                    .max_width(list_width)
                    .auto_shrink([false, false])
                    .show(panel_ui, |list_ui| {
                        // The scroll content itself must be vertical and wrapping.
                        list_ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            let mut visible = origin_rows.iter()
                                .filter(|(s, _, _)| active_group.as_ref().map_or(true, |ids| ids.contains(&s.id)))
                                .peekable();
                            if visible.peek().is_none() {
                                ui.label(RichText::new("No specimens").size(11.0).color(Color32::GRAY));
                            }
                            let mut unknown_header = false;
                            for &(specimen, distance, approximate) in visible {
                                if distance.is_none() && !unknown_header {
                                    ui.add_space(8.0);
                                    ui.add(egui::Label::new(RichText::new("NOT MAPPED")
                                        .size(10.0).strong().color(ACCENT)).wrap());
                                    unknown_header = true;
                                }
                                let name = format!("{} · {}", specimen.mineral_name, specimen.specimen_code);
                                let place = origin_display(specimen);
                                let coordinates = if approximate {
                                    Some("Approximate country center".to_owned())
                                } else if distance.is_some() {
                                    specimen.locality.as_ref().and_then(|loc| {
                                        Some(format!("{:.4}, {:.4}", loc.latitude?, loc.longitude?))
                                    })
                                } else { None };
                                // Use the specimen ID so a row keeps its identity when its rank changes.
                                ui.push_id(specimen.id, |ui| {
                                    let row = origin_list_row(ui, name, &place, coordinates.as_deref());
                                    if row.clicked() { chosen_specimen = Some(specimen.id); }
                                });
                            }
                        });
                    });
            });
        }
        if let Some(id) = chosen_specimen { self.open_specimen(id); }
        ui.add_space(4.0);
        ui.label(RichText::new(format!(
            "Exact-coordinate records: {} · Country-only: {} · Not mapped: {} · Total: {}",
            exact_count, country_only_count, unmapped_count, self.specimens.len()
        )).size(10.0).color(Color32::GRAY));
    }

    fn draw_catalog(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Mineral catalog").size(26.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Fluomin.org ↗").clicked() { let _ = open::that("https://fluomin.org/uk/list.php?liste=1"); }
            });
        });
        ui.label(RichText::new("Complete offline Fluomin name list and previously recorded UV colors (365, 320 and 254 nm).").size(11.0).color(Color32::GRAY));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_sized([300.0, 28.0], egui::TextEdit::singleline(&mut self.catalog_search).hint_text("Search mineral names..."));
            let query = self.catalog_search.trim().to_lowercase();
            let count = self.catalog.iter().filter(|e| query.is_empty() || e.name.to_lowercase().contains(&query)).count();
            ui.label(RichText::new(format!("{count} names")).size(11.0).color(Color32::GRAY));
        });
        let query = self.catalog_search.trim().to_lowercase();
        let entries: Vec<&MineralEntry> = self.catalog.iter().filter(|e| query.is_empty() || e.name.to_lowercase().contains(&query)).collect();
        let rows = entries.len().div_ceil(2);
        // Only lay out the rows near the viewport, not all 1,153 cards.
        egui::ScrollArea::vertical().id_salt(("mineral_catalog", &query)).show_rows(ui, 65.0, rows, |ui, row_range| {
            for row in row_range {
                ui.allocate_ui(Vec2::new(ui.available_width(), 65.0), |ui| {
                    ui.set_min_height(65.0);
                    ui.columns(2, |cols| {
                        for (col, column) in cols.iter_mut().enumerate() {
                            let Some(entry) = entries.get(row*2+col) else { continue; };
                            let column_style = column.style().clone();
                            egui::Frame::group(&column_style).fill(CARD).show(column, |ui| {
                                ui.set_min_height(51.0);
                                ui.label(RichText::new(&entry.name).strong());
                                ui.horizontal_wrapped(|ui| {
                                    for wavelength in [365,320,254] {
                                        if let Some((_, colors)) = entry.fluorescence.iter().find(|(w,_)| *w == wavelength) {
                                            color_chip(ui, wavelength, colors);
                                        }
                                    }
                                    ui.label(RichText::new(&entry.classification).size(9.0).color(if entry.classification == "IMA" { Color32::from_rgb(181,169,255) } else { Color32::from_rgb(140,148,162) }));
                                    if entry.fluorescence.is_empty() {
                                        ui.label(RichText::new("UV colors not recorded").size(9.0).color(Color32::GRAY));
                                    }
                                });
                            });
                        }
                    });
                });
            }
        });
        ui.label(RichText::new("IMA / VARIETY follow Fluomin's list convention; VARIETY includes synonyms and other non-IMA names. Missing UV colors are not evidence of non-fluorescence.").size(10.0).color(Color32::GRAY));
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Settings").size(26.0).strong());
        ui.add_space(12.0);
        let mut choice = None;
        let mut confirmed = None;
        egui::ScrollArea::vertical().id_salt("settings_scroll").auto_shrink([false,false]).show(ui, |ui| {
            egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                ui.label(RichText::new("DATA STORAGE").size(10.0).strong().color(ACCENT));
                ui.label("Active collection");
                ui.label(RichText::new(self.db.data_dir.display().to_string()).strong());
                ui.label(RichText::new(format!("Database: {}", self.db.database_path.display())).size(11.0).color(Color32::GRAY));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Open existing collection…").clicked() {
                        choice = choose_collection_folder(CollectionMode::Existing, self.db.data_dir.parent()).map(|p| (p, CollectionMode::Existing));
                    }
                    if ui.button("Create new collection…").clicked() {
                        choice = choose_collection_folder(CollectionMode::New, self.db.data_dir.parent()).map(|p| (p, CollectionMode::New));
                    }
                    if ui.button("Use default folder").clicked() {
                        match default_collection_choice() {
                            Ok(value) => choice = Some(value),
                            Err(e) => self.set_status(format!("{e:#}"), true),
                        }
                    }
                    if ui.button("Open FluoDex data folder").clicked() {
                        if let Err(e) = open::that(&self.db.data_dir) { self.set_status(format!("Could not open folder: {e}"), true); }
                    }
                });
                ui.label(RichText::new("Choose a collection folder containing database/collection.sqlite, or an empty folder for a new collection. Nothing is copied or moved.").size(11.0).color(Color32::GRAY));
                let recent = self.settings.recent_collections.clone();
                if recent.iter().any(|root| !same_location(root, &self.db.data_dir)) {
                    ui.add_space(10.0);
                    ui.label(RichText::new("Recent collections").strong());
                    for root in recent {
                        if same_location(&root, &self.db.data_dir) { continue; }
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("Open").clicked() { choice = Some((root.clone(), CollectionMode::Existing)); }
                            ui.label(root.display().to_string());
                        });
                    }
                }
            });
            if let Some(value) = choice.take() { self.pending_collection = Some(value); }
            if self.pending_collection.is_some() {
                ui.add_space(10.0);
                confirmed = collection_confirmation(ui, &mut self.pending_collection, true);
            }
            ui.add_space(12.0);
            egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                ui.label(RichText::new("MAP").size(10.0).strong().color(ACCENT));
                self.mountains_checkbox(ui);
            });
            ui.add_space(12.0);
            egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
                ui.label(RichText::new("ABOUT").size(10.0).strong().color(ACCENT));
                ui.heading("FluoDex");
                ui.label(format!("Version {APP_VERSION} · Rust desktop edition"));
                ui.label("Offline mineral and fluorescence specimen collection.");
                ui.label("The bundled offline map includes detailed coastlines, national borders, regional boundaries. Numbered markers show specimen counts; country-only origins use approximate country-center markers.");
            });
        });
        if let Some((root, mode)) = confirmed { self.switch_collection(root, mode); }
    }

    fn draw_location_picker(&mut self, ctx: &egui::Context) {
        if !self.picker_open { return; }
        let mut open = true;
        // The map owns pointer drags; the picker window must not move with them.
        egui::Window::new("Choose origin on offline map").open(&mut open).default_size([980.0, 700.0]).movable(false).resizable(true).show(ctx, |ui| {
            ui.label(RichText::new("Drag to move the map, scroll to zoom, and click to select coordinates. The country name is detected automatically.").size(11.0).color(Color32::GRAY));
            ui.horizontal(|ui| {
                if zoom_button(ui, false).clicked() { self.picker_zoom = (self.picker_zoom / 1.25).max(1.0); }
                if zoom_button(ui, true).clicked() { self.picker_zoom = (self.picker_zoom * 1.25).min(PICKER_MAX_ZOOM); }
                if ui.button("World").clicked() {
                    self.picker_zoom = 1.0;
                    self.picker_center = [0.0, 0.0];
                }
                self.mountains_checkbox(ui);
                self.picker_center = clamp_picker_center(self.picker_center, self.picker_zoom);
                if let Some((lat,lon,country)) = &self.picker_point {
                    ui.label(format!("Selected: {lat:.6}, {lon:.6} · {}", country.as_deref().unwrap_or("Country not detected")));
                }
            });
            let picker_width = ui.available_width().max(320.0);
            let height = (ui.available_height() - 90.0).clamp(250.0, 650.0).min(picker_width / 1.7).max(250.0);
            let result = draw_map_canvas(ui, &self.map_detail, &self.map_background, &[], self.picker_zoom, self.picker_center, height, true, None, self.settings.show_mountains.then_some(&self.map_mountains));
            if result.drag.length_sq() > 0.0 {
                self.picker_center = pan_picker_center(self.picker_center, self.picker_zoom, result.map_rect, result.drag);
                ctx.request_repaint();
            }
            if result.wheel.abs() > 0.01 {
                self.picker_zoom = (self.picker_zoom * (1.0 + result.wheel as f64 * 0.0015)).clamp(1.0, PICKER_MAX_ZOOM);
                self.picker_center = clamp_picker_center(self.picker_center, self.picker_zoom);
                ctx.request_repaint();
            }
            if let Some((lat,lon)) = result.clicked_geo {
                let country = country_at(&self.countries, lon, lat);
                self.picker_point = Some((lat,lon,country));
            }
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() { self.picker_open = false; }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(self.picker_point.is_some(), egui::Button::new("Use selected point")).clicked() {
                        if let Some((lat,lon,country)) = self.picker_point.clone() {
                            self.form.latitude = format!("{lat:.6}");
                            self.form.longitude = format!("{lon:.6}");
                            if let Some(country) = country { self.form.country = country; }
                            self.picker_open = false;
                        }
                    }
                });
            });
        });
        if !open { self.picker_open = false; }
    }

    fn draw_delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_delete else { return; };
        let specimen = self.specimens.iter().find(|s| s.id == id).cloned();
        let name = specimen.as_ref().map(|s| s.mineral_name.as_str()).unwrap_or("this specimen").to_string();
        let code = specimen.as_ref().map(|s| s.specimen_code.as_str()).unwrap_or("").to_string();
        let mut open = true;
        egui::Window::new("Delete specimen?").collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            ui.label(format!("Permanently delete ‘{name}’ ({code})?"));
            ui.label(RichText::new("This also deletes its photographs, UV observations and associated names. This action cannot be undone.").size(11.0).color(Color32::GRAY));
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() { self.pending_delete = None; }
                if ui.button(RichText::new("Delete permanently").color(Color32::from_rgb(255,130,130))).clicked() {
                    match self.db.delete_specimen(id) {
                        Ok((code, files_removed)) => {
                            self.refresh(); self.pending_delete = None;
                            if self.page == Page::Details { self.page = self.details_return_page; }
                            self.set_status(if files_removed { format!("Specimen {code} deleted.") } else { format!("Specimen {code} was deleted from the database, but its files need manual cleanup.") }, !files_removed);
                        }
                        Err(e) => { self.set_status(format!("Delete error: {e}"), true); self.pending_delete = None; }
                    }
                }
            });
        });
        if !open { self.pending_delete = None; }
    }
}

impl eframe::App for FluoDexApp {
    // Persist only the native window geometry, not transient widget state.
    fn persist_egui_memory(&self) -> bool { false }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw_sidebar(ctx);
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(22.0))).show(ctx, |ui| {
            if let Some((message, is_error)) = self.status.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(message).color(if is_error { Color32::from_rgb(255,145,145) } else { Color32::from_rgb(139,220,174) }));
                    if ui.small_button("×").clicked() { self.status = None; }
                });
                ui.add_space(5.0);
            }
            match self.page {
                Page::Dashboard => {
                    egui::ScrollArea::vertical()
                        .id_salt("dashboard_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.draw_dashboard(ui, ctx));
                }
                Page::Gallery => self.draw_gallery(ui, ctx),
                Page::List => self.draw_list(ui),
                Page::Map => self.draw_map_page(ui),
                Page::Minerals => {
                    if let Some(id) = self.mineral_network.show(ui, &self.specimens) {
                        self.open_specimen(id);
                    }
                },
                Page::Form => self.draw_form(ui),
                Page::Catalog => self.draw_catalog(ui),
                Page::Settings => self.draw_settings(ui),
                Page::Details => self.draw_details(ui, ctx),
            }
        });
        self.draw_location_picker(ctx);
        self.draw_delete_dialog(ctx);
        ctx.request_repaint_after(Duration::from_secs(30));
    }
}

// Paint each line at a shared left edge. Unlike multiline Buttons, short
// names and wrapped localities never acquire a different horizontal indent.
fn origin_list_row(ui: &mut egui::Ui, name: String, place: &str, coordinates: Option<&str>) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let pad = 7.0_f32.min(width * 0.1);
    let wrap_width = (width - 2.0 * pad).max(1.0);
    let name_color = Color32::from_rgb(231, 234, 241);
    let meta_color = Color32::from_rgb(168, 175, 190);
    let painter = ui.painter();
    let mut lines = vec![(painter.layout(name, FontId::proportional(12.0), name_color, wrap_width), name_color)];
    if !place.is_empty() {
        lines.push((painter.layout(place.to_owned(), FontId::proportional(11.0), meta_color, wrap_width), meta_color));
    }
    if let Some(text) = coordinates {
        lines.push((painter.layout(text.to_owned(), FontId::proportional(10.0), meta_color, wrap_width), meta_color));
    }
    let line_gap = 2.0;
    let height = (2.0 * pad + lines.iter().map(|(galley, _)| galley.size().y).sum::<f32>()
        + line_gap * (lines.len().saturating_sub(1) as f32)).max(30.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let (fill, border) = if response.hovered() {
        (Color32::from_rgb(43, 45, 65), ACCENT)
    } else {
        (Color32::from_rgb(34, 39, 49), Color32::from_rgb(50, 59, 73))
    };
    painter.rect_filled(rect, egui::Rounding::same(4.0), fill);
    painter.rect_stroke(rect, egui::Rounding::same(4.0), Stroke::new(1.0_f32, border));
    let mut y = rect.top() + pad;
    for (galley, color) in lines {
        let h = galley.size().y;
        painter.galley(egui::pos2(rect.left() + pad, y), galley, color);
        y += h + line_gap;
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn exact_coordinates(loc: &model::Locality) -> Option<(f64, f64)> {
    match (loc.latitude, loc.longitude) {
        (Some(lat), Some(lon)) if lat.is_finite() && lon.is_finite()
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon) => Some((lat, lon)),
        _ => None,
    }
}

fn draw_map_canvas(
    ui: &mut egui::Ui,
    detail: &MapDetail,
    map_background: &TextureHandle,
    markers: &[MapMarker],
    zoom: f64,
    center: [f64; 2],
    height: f32,
    allow_drag: bool,
    focus_specimen_id: Option<i64>,
    mountains: Option<&mountain_ranges::MountainLayer>,
) -> MapDrawResult {
    let width = ui.available_width().max(1.0);
    let size = Vec2::new(width, height);
    let (rect, response) = ui.allocate_exact_size(size, if allow_drag { egui::Sense::click_and_drag() } else { egui::Sense::click() });
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::Rounding::same(7.0), Color32::from_rgb(12, 17, 25));
    painter.rect_stroke(rect, egui::Rounding::same(7.0), Stroke::new(1.0_f32, Color32::from_rgb(43, 55, 72)));
    let map_rect = fit_map_rect(rect.shrink(5.0), 1.7);
    painter.rect_filled(map_rect, egui::Rounding::same(4.0), Color32::from_rgb(13, 25, 38));
    let clip = painter.with_clip_rect(map_rect);
    draw_map_background(&clip, map_background, map_rect, zoom, center);
    // Shade the actual mountain terrain and paint geographically anchored
    // symbols below grid lines, political borders, and specimen markers.
    if let Some(layer) = mountains {
        layer.draw_area(&clip, map_rect, zoom, center);
        layer.draw_symbols(&clip, map_rect, zoom, center);
    }

    let lon_span = 360.0 / zoom.max(1.0);
    let lat_span = 180.0 / zoom.max(1.0);
    let lon_step = grid_step(lon_span);
    let lat_step = grid_step(lat_span);
    let grid = Stroke::new(0.55_f32, Color32::from_rgb(30, 48, 65));

    let first_lon = ((center[0] - lon_span / 2.0) / lon_step).floor() * lon_step;
    let lon_count = (lon_span / lon_step).ceil() as usize + 2;
    for index in 0..lon_count {
        let lon = first_lon + index as f64 * lon_step;
        let x = project_map(lon, 0.0, map_rect, zoom, center).x;
        clip.line_segment([egui::pos2(x, map_rect.top()), egui::pos2(x, map_rect.bottom())], grid);
        if x >= map_rect.left() + 2.0 && x <= map_rect.right() - 2.0 {
            painter.text(
                egui::pos2(x, map_rect.bottom() - 5.0), egui::Align2::CENTER_BOTTOM,
                longitude_label(lon, lon_step), FontId::proportional(9.0), Color32::from_rgb(104, 126, 148),
            );
        }
    }
    let first_lat = ((center[1] - lat_span / 2.0) / lat_step).floor() * lat_step;
    let lat_count = (lat_span / lat_step).ceil() as usize + 2;
    for index in 0..lat_count {
        let lat = first_lat + index as f64 * lat_step;
        if !(-90.0..=90.0).contains(&lat) { continue; }
        let y = project_map(0.0, lat, map_rect, zoom, center).y;
        clip.line_segment([egui::pos2(map_rect.left(), y), egui::pos2(map_rect.right(), y)], grid);
        if y >= map_rect.top() + 2.0 && y <= map_rect.bottom() - 2.0 {
            painter.text(
                egui::pos2(map_rect.left() + 5.0, y), egui::Align2::LEFT_CENTER,
                latitude_label(lat, lat_step), FontId::proportional(9.0), Color32::from_rgb(104, 126, 148),
            );
        }
    }

    // Select precomputed geometry using the actual map size and zoom. At
    // world scale, avoid drawing thousands of subpixel islands and borders.
    let linework = detail.for_view(zoom, map_rect.width(), map_rect.height());
    // Regional borders are unnecessary at world scale. Fade them in while
    // zooming, beneath national borders and shorelines.
    let regional_alpha = ((zoom - 2.0).clamp(0.0, 1.0) * 255.0).round() as u8;
    if regional_alpha > 0 {
        draw_map_lines(&clip, &linework.state_borders, map_rect, zoom, center,
            Stroke::new(0.55_f32, Color32::from_rgba_unmultiplied(59, 77, 97, regional_alpha)));
    }
    draw_map_lines(&clip, &linework.country_borders, map_rect, zoom, center,
        Stroke::new(0.8_f32, Color32::from_rgb(101, 119, 140)));
    draw_map_lines(&clip, &linework.coastlines, map_rect, zoom, center,
        Stroke::new(1.05_f32, Color32::from_rgb(151, 170, 190)));

    if mountains.is_some() {
        mountain_ranges::draw_labels(&clip, map_rect, zoom, center);
    }

    // Cluster in the current viewport, not by a fixed geographic distance.
    // Panning, zooming and window resizing all rebuild the visible groups.
    let visible_markers = markers.iter().filter_map(|marker| {
        let pos = project_map(marker.lon, marker.lat, map_rect, zoom, center);
        map_rect.contains(pos).then(|| ScreenCluster::new(
            pos.x, pos.y, marker.specimen_ids.clone(), marker.approximate,
        ))
    }).collect();
    let clusters = cluster_markers(visible_markers);
    for cluster in &clusters {
        let pos = egui::pos2(cluster.x, cluster.y);
        let (fill, halo, outline) = if cluster.exact_count > 0 && cluster.approximate_count > 0 {
            (Color32::from_rgb(89, 190, 188), Color32::from_rgba_unmultiplied(89, 190, 188, 48), Color32::from_rgb(188, 245, 240))
        } else if cluster.approximate_count > 0 {
            (Color32::from_rgb(224, 157, 65), Color32::from_rgba_unmultiplied(224, 157, 65, 48), Color32::from_rgb(255, 225, 175))
        } else {
            (Color32::from_rgb(155, 132, 255), Color32::from_rgba_unmultiplied(137, 121, 245, 48), Color32::from_rgb(240, 235, 255))
        };
        let count_text = cluster.specimen_ids.len().to_string();
        let radius = cluster.radius();
        let focused = cluster.contains_specimen(focus_specimen_id);
        clip.circle_filled(pos, cluster.halo_radius(), if focused {
            Color32::from_rgba_unmultiplied(195, 255, 65, 75)
        } else { halo });
        if focused {
            // Keep the focus ring inside the halo used for clustering and hit testing.
            // Preserve the inner category color and specimen count.
            clip.circle_stroke(pos, cluster.halo_radius() - 1.5,
                Stroke::new(2.8_f32, MAP_FOCUS));
        }
        clip.circle_filled(pos, radius, fill);
        clip.circle_stroke(pos, radius, Stroke::new(1.2_f32, outline));
        clip.text(
            pos,
            egui::Align2::CENTER_CENTER,
            count_text,
            FontId::proportional(if cluster.specimen_ids.len() > 99 { 9.0 } else { 11.0 }),
            Color32::from_rgb(18, 20, 27),
        );
    }

    let wheel = if response.hovered() { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
    let drag = if allow_drag && response.dragged() { response.drag_delta() } else { Vec2::ZERO };
    let mut clicked_geo = None;
    let mut clicked_marker = None;
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let mut nearest: Option<(f32, Vec<i64>)> = None;
            for cluster in &clusters {
                let distance = egui::pos2(cluster.x, cluster.y).distance(pos);
                if map_rect.contains(pos) && distance <= cluster.halo_radius()
                    && nearest.as_ref().map(|(best, _)| distance < *best).unwrap_or(true) {
                    nearest = Some((distance, cluster.specimen_ids.clone()));
                }
            }
            if let Some((_, specimen_ids)) = nearest {
                clicked_marker = Some(specimen_ids);
            } else if map_rect.contains(pos) {
                clicked_geo = Some(unproject_map(pos, map_rect, zoom, center));
            }
        }
    }
    MapDrawResult { clicked_geo, clicked_marker, drag, wheel, map_rect }
}

fn draw_map_background(
    painter: &egui::Painter,
    texture: &TextureHandle,
    rect: egui::Rect,
    zoom: f64,
    center: [f64; 2],
) {
    let z = zoom.max(1.0);
    let lon_span = 360.0 / z;
    let lat_span = 180.0 / z;
    let left_lon = center[0] - lon_span / 2.0;
    let start_u = ((left_lon + 180.0).rem_euclid(360.0)) / 360.0;
    let width_u = (lon_span / 360.0).clamp(0.0, 1.0);
    let end_u = start_u + width_u;

    let top_lat = (center[1] + lat_span / 2.0).min(90.0);
    let bottom_lat = (center[1] - lat_span / 2.0).max(-90.0);
    let top_fraction = (0.5 - (top_lat - center[1]) / lat_span).clamp(0.0, 1.0);
    let bottom_fraction = (0.5 - (bottom_lat - center[1]) / lat_span).clamp(0.0, 1.0);
    let v_top = ((90.0 - top_lat) / 180.0).clamp(0.0, 1.0) as f32;
    let v_bottom = ((90.0 - bottom_lat) / 180.0).clamp(0.0, 1.0) as f32;
    let y_top = rect.top() + rect.height() * top_fraction as f32;
    let y_bottom = rect.top() + rect.height() * bottom_fraction as f32;
    if y_bottom <= y_top { return; }

    let draw_part = |x0: f32, x1: f32, u0: f32, u1: f32| {
        if x1 <= x0 || u1 <= u0 { return; }
        let destination = egui::Rect::from_min_max(egui::pos2(x0, y_top), egui::pos2(x1, y_bottom));
        let uv = egui::Rect::from_min_max(egui::pos2(u0, v_top), egui::pos2(u1, v_bottom));
        painter.image(texture.id(), destination, uv, Color32::WHITE);
    };

    if end_u <= 1.0 + f64::EPSILON {
        draw_part(rect.left(), rect.right(), start_u as f32, end_u.min(1.0) as f32);
    } else {
        let first_width = (1.0 - start_u) / width_u;
        let seam_x = rect.left() + rect.width() * first_width as f32;
        draw_part(rect.left(), seam_x, start_u as f32, 1.0);
        draw_part(seam_x, rect.right(), 0.0, (end_u - 1.0) as f32);
    }
}

fn draw_map_lines(
    painter: &egui::Painter,
    lines: &[MapLine],
    map_rect: egui::Rect,
    zoom: f64,
    center: [f64; 2],
    stroke: Stroke,
) {
    let lon_half = 180.0 / zoom.max(1.0);
    let lat_half = 90.0 / zoom.max(1.0);
    let left = center[0] - lon_half;
    let right = center[0] + lon_half;
    let bottom = center[1] - lat_half;
    let top = center[1] + lat_half;
    for line in lines {
        let [min_lon, min_lat, max_lon, max_lat] = line.bounds;
        if (max_lat as f64) < bottom || (min_lat as f64) > top { continue; }
        let min_lon = min_lon as f64;
        let max_lon = max_lon as f64;
        let overlaps_lon = (max_lon >= left && min_lon <= right)
            || (max_lon + 360.0 >= left && min_lon + 360.0 <= right)
            || (max_lon - 360.0 >= left && min_lon - 360.0 <= right);
        if !overlaps_lon { continue; }

        // A path may cross the map's moving left/right edge even when its source
        // longitudes are continuous. Wrapping every point independently would
        // connect opposite sides of the viewport and draw long horizontal bands.
        draw_projected_map_path(
            painter,
            line.points.iter().map(|point| [point[0] as f64, point[1] as f64]),
            map_rect,
            zoom,
            center,
            stroke,
        );
    }
}

fn draw_projected_map_path<I>(
    painter: &egui::Painter,
    points: I,
    map_rect: egui::Rect,
    zoom: f64,
    center: [f64; 2],
    stroke: Stroke,
)
where
    I: IntoIterator<Item = [f64; 2]>,
{
    let seam_threshold = map_rect.width() * zoom.max(1.0) as f32 * 0.5;
    let mut segment: Vec<egui::Pos2> = Vec::new();

    for point in points {
        let projected = project_map(point[0], point[1], map_rect, zoom, center);
        let crosses_view_seam = segment.last()
            .map(|previous| (projected.x - previous.x).abs() > seam_threshold)
            .unwrap_or(false);

        if crosses_view_seam {
            // Split the edge at the wrap seam rather than dropping it. LOD
            // segments are longer, so dropping a crossing can leave a gap.
            let previous = *segment.last().unwrap();
            let world_width = seam_threshold * 2.0;
            let direction = if projected.x < previous.x { 1.0 } else { -1.0 };
            let seam_x = map_rect.center().x + direction * seam_threshold;
            let continuous_x = projected.x + direction * world_width;
            let dx = continuous_x - previous.x;
            let t = if dx.abs() > f32::EPSILON {
                ((seam_x - previous.x) / dx).clamp(0.0, 1.0)
            } else { 0.0 };
            let seam_y = previous.y + (projected.y - previous.y) * t;
            segment.push(egui::pos2(seam_x, seam_y));
            painter.add(egui::Shape::line(std::mem::take(&mut segment), stroke));
            segment.push(egui::pos2(seam_x - direction * world_width, seam_y));
        }
        segment.push(projected);
    }

    if segment.len() >= 2 {
        painter.add(egui::Shape::line(segment, stroke));
    }
}

fn grid_step(span: f64) -> f64 {
    let target = (span / 7.0).max(0.05);
    [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 45.0, 60.0, 90.0]
        .into_iter().find(|step| *step >= target).unwrap_or(90.0)
}

fn longitude_label(lon: f64, step: f64) -> String {
    let value = wrap_longitude(lon);
    let digits = if step < 0.1 { 2 } else if step < 1.0 { 1 } else { 0 };
    if value.abs() < 1e-6 { "0°".into() }
    else if (value.abs() - 180.0).abs() < 1e-6 { "180°".into() }
    else { format!("{:.*}°{}", digits, value.abs(), if value < 0.0 { "W" } else { "E" }) }
}

fn latitude_label(lat: f64, step: f64) -> String {
    let digits = if step < 0.1 { 2 } else if step < 1.0 { 1 } else { 0 };
    if lat.abs() < 1e-6 { "0°".into() }
    else { format!("{:.*}°{}", digits, lat.abs(), if lat < 0.0 { "S" } else { "N" }) }
}

fn fit_map_rect(rect: egui::Rect, aspect: f32) -> egui::Rect {
    let mut size = rect.size();
    if size.x / size.y > aspect { size.x = size.y * aspect; } else { size.y = size.x / aspect; }
    egui::Rect::from_center_size(rect.center(), size)
}

fn project_map(lon: f64, lat: f64, rect: egui::Rect, zoom: f64, center: [f64; 2]) -> egui::Pos2 {
    let z = zoom.max(1.0);
    let lon_span = 360.0 / z;
    let lat_span = 180.0 / z;
    let lon_delta = wrap_longitude(lon - center[0]);
    let x = (lon_delta / lon_span + 0.5) as f32;
    let y = (0.5 - (lat - center[1]) / lat_span) as f32;
    egui::pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height())
}

fn unproject_map(pos: egui::Pos2, rect: egui::Rect, zoom: f64, center: [f64; 2]) -> (f64, f64) {
    let z = zoom.max(1.0);
    let lon_span = 360.0 / z;
    let lat_span = 180.0 / z;
    let x = ((pos.x - rect.left()) / rect.width()) as f64;
    let y = ((pos.y - rect.top()) / rect.height()) as f64;
    let lon = wrap_longitude(center[0] - lon_span / 2.0 + x * lon_span);
    let lat = (center[1] + lat_span / 2.0 - y * lat_span).clamp(-90.0, 90.0);
    (lat, lon)
}

fn wrap_longitude(lon: f64) -> f64 {
    (lon + 180.0).rem_euclid(360.0) - 180.0
}

// Keep the picker viewport within the poles, while longitude wraps seamlessly.
fn clamp_picker_center(center: [f64; 2], zoom: f64) -> [f64; 2] {
    let max_lat = 90.0 - 90.0 / zoom.max(1.0);
    [wrap_longitude(center[0]), center[1].clamp(-max_lat, max_lat)]
}

fn pan_picker_center(center: [f64; 2], zoom: f64, rect: egui::Rect, drag: Vec2) -> [f64; 2] {
    let z = zoom.max(1.0);
    clamp_picker_center([
        center[0] - drag.x as f64 * 360.0 / (rect.width() as f64 * z).max(1.0),
        center[1] + drag.y as f64 * 180.0 / (rect.height() as f64 * z).max(1.0),
    ], z)
}

#[cfg(test)]
mod picker_pan_tests {
    use super::*;

    #[test]
    fn dragging_moves_map_with_pointer_at_current_zoom() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(720.0, 360.0));
        let center = [20.0, 30.0];
        let drag = Vec2::new(72.0, 36.0);
        let zoom = 4.0;
        let before = project_map(20.0, 30.0, rect, zoom, center);
        let next = pan_picker_center(center, zoom, rect, drag);
        assert_eq!(next, [11.0, 34.5]);
        let after = project_map(20.0, 30.0, rect, zoom, next);
        assert!((after - before - drag).length() < 0.001);
        let (lat, lon) = unproject_map(after, rect, zoom, next);
        assert!((lat - 30.0).abs() < 0.0001);
        assert!((lon - 20.0).abs() < 0.0001);
    }

    #[test]
    fn panning_wraps_longitude_and_keeps_view_inside_poles() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(360.0, 180.0));
        assert_eq!(pan_picker_center([179.0, 40.0], 2.0, rect, Vec2::new(-20.0, 100.0)), [-171.0, 45.0]);
        assert_eq!(clamp_picker_center([10.0, -80.0], 2.0), [10.0, -45.0]);
        assert_eq!(clamp_picker_center([10.0, 45.0], 1.0), [10.0, 0.0]);
    }
}

// Fixed-height counters: both text runs share the same vertical center,
// regardless of text length, font size or which widget starts a wrapped row.
fn dashboard_chip(ui: &mut egui::Ui, label: &str, value: &str) {
    const PAD: f32 = 8.0;
    const GAP: f32 = 9.0;
    const HEIGHT: f32 = 34.0;
    let label_color = Color32::from_rgb(181, 169, 255);
    let value_color = Color32::from_rgb(205, 210, 221);
    let label_galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(12.0), label_color);
    let value_galley = ui.painter().layout_no_wrap(value.to_owned(), FontId::proportional(17.0), value_color);
    let width = 2.0 * PAD + label_galley.size().x + GAP + value_galley.size().x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::Rounding::same(4.0), CARD);
    painter.rect_stroke(rect, egui::Rounding::same(4.0), Stroke::new(1.0_f32, Color32::from_rgb(56, 65, 77)));
    let label_pos = egui::pos2(rect.left() + PAD, rect.center().y - label_galley.size().y / 2.0);
    let value_pos = egui::pos2(rect.left() + PAD + label_galley.size().x + GAP,
        rect.center().y - value_galley.size().y / 2.0);
    painter.galley(label_pos, label_galley, label_color);
    painter.galley(value_pos, value_galley, value_color);
}

fn stat_card(ui: &mut egui::Ui, title: &str, value: &str, description: &str) {
    egui::Frame::group(ui.style()).fill(CARD).show(ui, |ui| {
        ui.set_min_height(85.0);
        ui.label(RichText::new(title).size(10.0).strong().color(Color32::from_rgb(133,140,155)));
        ui.heading(RichText::new(value).size(26.0).strong());
        ui.label(RichText::new(description).size(10.0).color(Color32::GRAY));
    });
}

// Shared navigation styling keeps Settings identical to the library items.
fn sidebar_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).size(14.0).color(if selected { Color32::WHITE } else { Color32::from_rgb(190,195,207) }))
        .fill(if selected { Color32::from_rgb(48,43,75) } else { Color32::TRANSPARENT })
        .stroke(if selected { Stroke::new(1.0_f32, Color32::from_rgb(88,78,138)) } else { Stroke::NONE })
        .min_size(Vec2::new(196.0, 38.0)))
}

// Allocate only a single row. An unbounded right_to_left layout in a
// vertical page consumes the remaining height when centered vertically.
fn map_toolbar<R>(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let size = Vec2::new(ui.available_width().max(1.0), 32.0);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), contents)
}

// Only the map reserves space in the page layout. The floating panel never
// participates in that layout, so the projection is identical in both states.
fn allocate_collection_map_area(ui: &mut egui::Ui) -> egui::Rect {
    let size = Vec2::new(
        ui.available_width().max(1.0),
        (ui.available_height() - 28.0).max(1.0),
    );
    ui.allocate_exact_size(size, egui::Sense::hover()).0
}

fn origin_overlay_rect(map_area: egui::Rect) -> egui::Rect {
    let inset = 10.0_f32.min(map_area.width() * 0.04).min(map_area.height() * 0.04);
    let available = map_area.shrink(inset);
    let width = 300.0_f32.min(available.width() * 0.60);
    egui::Rect::from_min_size(available.min, Vec2::new(width, available.height()))
}

fn show_origins_overlay<R>(ui: &egui::Ui, panel_rect: egui::Rect, contents: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let clip_rect = ui.clip_rect().intersect(panel_rect);
    egui::Area::new(egui::Id::new("collection_origins_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(panel_rect.min)
        .default_size(panel_rect.size())
        .constrain(false)
        .interactable(true)
        .fade_in(false)
        .show(ui.ctx(), |area_ui| {
            // Explicit reservation keeps the entire opaque panel interactive,
            // including the empty parts beneath a short list.
            area_ui.set_clip_rect(clip_rect);
            area_ui.allocate_exact_size(panel_rect.size(), egui::Sense::hover());
            area_ui.painter().rect_filled(panel_rect, egui::Rounding::same(7.0), CARD);
            area_ui.painter().rect_stroke(panel_rect, egui::Rounding::same(7.0),
                Stroke::new(1.0_f32, Color32::from_rgb(43, 55, 72)));
            let inner = panel_rect.shrink(10.0_f32.min(panel_rect.width() * 0.1).min(panel_rect.height() * 0.1));
            let mut panel_ui = area_ui.new_child(egui::UiBuilder::new()
                .id_salt("collection_origins_panel")
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)));
            panel_ui.set_clip_rect(clip_rect);
            panel_ui.set_width(inner.width());
            contents(&mut panel_ui)
        })
}

// Draw centered plus/minus signs with vectors to avoid missing font glyphs.
fn zoom_button(ui: &mut egui::Ui, zoom_in: bool) -> egui::Response {
    let response = ui.add(egui::Button::new("").min_size(Vec2::splat(24.0)));
    let center = response.rect.center();
    let color = ui.style().interact(&response).fg_stroke.color;
    let stroke = Stroke::new(1.7_f32, color);
    let horizontal = Vec2::new(5.0, 0.0);
    ui.painter().line_segment([center - horizontal, center + horizontal], stroke);
    if zoom_in {
        let vertical = Vec2::new(0.0, 5.0);
        ui.painter().line_segment([center - vertical, center + vertical], stroke);
    }
    response.on_hover_text(if zoom_in { "Zoom in" } else { "Zoom out" })
}

// Layout the two detail columns independently of one another. The information
// column always starts to the right of the photo, even when its text wraps.
fn detail_column_rects(origin: egui::Pos2, width: f32, height: f32) -> (egui::Rect, egui::Rect) {
    let width = width.max(1.0);
    let gap = 16.0_f32.min(width * 0.05);
    let usable = width - gap;
    let preferred_info_width = if width > 1180.0 { 320.0 }
        else if width > 900.0 { 300.0 }
        else { (width * 0.34).clamp(240.0, 300.0) };
    let info_width = preferred_info_width.min(usable * 0.44);
    let photo_width = usable - info_width;
    let photo_rect = egui::Rect::from_min_size(origin, Vec2::new(photo_width, height.max(1.0)));
    let info_rect = egui::Rect::from_min_size(
        egui::pos2(photo_rect.right() + gap, origin.y), Vec2::new(info_width, height.max(1.0)));
    (photo_rect, info_rect)
}

fn detail_columns(ui: &mut egui::Ui, height: f32,
    photo: impl FnOnce(&mut egui::Ui), info: impl FnOnce(&mut egui::Ui)) {
    let (photo_rect, info_rect) = detail_column_rects(ui.cursor().min, ui.available_width(), height);
    let parent_clip = ui.clip_rect();
    fn draw_column(ui: &mut egui::Ui, rect: egui::Rect, parent_clip: egui::Rect,
        salt: &'static str, contents: impl FnOnce(&mut egui::Ui)) -> f32 {
        let mut column = ui.new_child(egui::UiBuilder::new()
            .id_salt(salt)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)));
        column.set_width(rect.width());
        column.set_clip_rect(parent_clip.intersect(egui::Rect::from_min_max(
            egui::pos2(rect.left(), parent_clip.top()), egui::pos2(rect.right(), parent_clip.bottom()))));
        contents(&mut column);
        column.min_rect().bottom()
    }
    let photo_bottom = draw_column(ui, photo_rect, parent_clip, "specimen_photo_column", photo);
    let info_bottom = draw_column(ui, info_rect, parent_clip, "specimen_information_column", info);
    // Reserve the taller column's measured height so later blocks never overlap.
    ui.advance_cursor_after_rect(egui::Rect::from_min_max(photo_rect.min,
        egui::pos2(info_rect.right(), photo_bottom.max(info_bottom).max(photo_rect.top()))));
}

// Navigation is painted and hit-tested inside the fitted photograph.
// Side buttons are centered vertically; the status badge sits at the top center.
fn photo_navigation_rects(photo: egui::Rect) -> (egui::Rect, egui::Rect, egui::Rect) {
    let edge = photo.width().min(photo.height());
    let inset = 12.0_f32.min(edge * 0.06);
    let side = 40.0_f32.min(edge * 0.27);
    let badge_height = 30.0_f32.min(edge * 0.22);
    let left = egui::Rect::from_min_size(
        egui::pos2(photo.left() + inset, photo.center().y - side * 0.5), Vec2::splat(side));
    let right = egui::Rect::from_min_size(
        egui::pos2(photo.right() - inset - side, photo.center().y - side * 0.5), Vec2::splat(side));
    let badge = egui::Rect::from_center_size(
        egui::pos2(photo.center().x, photo.top() + inset + badge_height * 0.5),
        Vec2::new(photo.width() - 2.0 * inset, badge_height));
    (left, right, badge)
}

fn photo_navigation_overlay(ui: &mut egui::Ui, photo: egui::Rect, label: &str, can_cycle: bool) -> i32 {
    let (left, right, badge) = photo_navigation_rects(photo);
    let painter = ui.painter_at(photo);
    let mut font_size = 15.0_f32.min(badge.height() * 0.55);
    let mut galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(font_size), Color32::WHITE);
    let pad = 10.0_f32.min(badge.width() * 0.06);
    let scale = ((badge.width() - 2.0 * pad) / galley.size().x.max(1.0))
        .min(badge.height() / galley.size().y.max(1.0)).min(1.0);
    if scale < 1.0 {
        font_size *= scale;
        galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(font_size), Color32::WHITE);
    }
    let badge_rect = egui::Rect::from_center_size(badge.center(),
        Vec2::new((galley.size().x + 2.0 * pad).min(badge.width()), badge.height()));
    painter.rect_filled(badge_rect, egui::Rounding::same(6.0), Color32::from_black_alpha(175));
    painter.galley(badge.center() - galley.size() * 0.5, galley, Color32::WHITE);

    let mut step = 0;
    if can_cycle {
        for (rect, forward, salt) in [(left, false, "photo_previous_overlay"), (right, true, "photo_next_overlay")] {
            let response = ui.interact(rect, ui.id().with(salt), egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if response.is_pointer_button_down_on() { 230 } else if response.hovered() { 205 } else { 145 };
            painter.rect_filled(rect, egui::Rounding::same(7.0), Color32::from_black_alpha(fill));
            painter.rect_stroke(rect, egui::Rounding::same(7.0), Stroke::new(1.0_f32, Color32::from_white_alpha(65)));
            let center = rect.center();
            let unit = rect.width() * 0.16;
            let dir = if forward { 1.0 } else { -1.0 };
            let tip = center + Vec2::new(dir * unit * 0.7, 0.0);
            let back = center - Vec2::new(dir * unit * 0.7, 0.0);
            let stroke = Stroke::new(2.0_f32.min(unit * 0.45), Color32::WHITE);
            painter.line_segment([back - Vec2::new(0.0, unit), tip], stroke);
            painter.line_segment([tip, back + Vec2::new(0.0, unit)], stroke);
            if response.clicked() { step = if forward { 1 } else { -1 }; }
        }
    }
    step
}

// A native button with a small vector arrow, rather than a font glyph.
fn back_button(ui: &mut egui::Ui) -> egui::Response {
    let response = ui.add(egui::Button::new("Back").min_size(Vec2::new(84.0, 26.0)));
    let color = ui.style().interact(&response).fg_stroke.color;
    let tip = egui::pos2(response.rect.left() + 10.0, response.rect.center().y);
    let stroke = Stroke::new(1.5_f32, color);
    ui.painter().line_segment([tip, tip + Vec2::new(11.0, 0.0)], stroke);
    ui.painter().line_segment([tip, tip + Vec2::new(4.5, -4.5)], stroke);
    ui.painter().line_segment([tip, tip + Vec2::new(4.5, 4.5)], stroke);
    response
}

fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(title).size(15.0).strong().color(Color32::from_rgb(181,169,255)));
    ui.separator();
}

fn input_line(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(11.0).color(Color32::from_rgb(168,175,190)));
        ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
    });
}

fn image_placeholder(ui: &mut egui::Ui, text: &str, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, egui::Rounding::same(5.0), Color32::from_rgb(22,26,34));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(14.0), Color32::from_rgb(133,140,155));
}

fn detail_line(ui: &mut egui::Ui, label: &str, value: &str) {
    if value.trim().is_empty() { return; }
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{label}: "), 0.0, egui::TextFormat {
        font_id: FontId::proportional(11.0), color: Color32::from_rgb(133,140,155), ..Default::default()
    });
    job.append(value, 0.0, egui::TextFormat {
        font_id: FontId::proportional(11.0), color: Color32::from_rgb(232,234,240), ..Default::default()
    });
    ui.add(egui::Label::new(job).wrap());
}

fn parse_number(value: &str, label: &str) -> Result<f64> {
    let normalized = value.trim().replace(',', ".");
    if normalized.is_empty() { return Err(anyhow!("{label} is required.")); }
    let number = normalized.parse::<f64>().map_err(|_| anyhow!("{label} must be a decimal number."))?;
    if !number.is_finite() { return Err(anyhow!("{label} must be a finite number.")); }
    Ok(number)
}

fn parse_optional_number(value: &str, label: &str) -> Result<Option<f64>> {
    if value.trim().is_empty() { Ok(None) } else { Ok(Some(parse_number(value,label)?)) }
}

fn clean(value: &str) -> Option<String> { let value = value.trim(); if value.is_empty() { None } else { Some(value.to_string()) } }
fn split_lines(value: &str) -> Vec<String> { value.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect() }
fn opt_text(value: &Option<String>) -> &str { value.as_deref().unwrap_or("") }
fn risk_label(level: i32) -> &'static str { match level { 1 => "1 · Low", 2 => "2 · Medium", 3 => "3 · High", _ => "0 · None" } }
fn photo_type_label(value: &str) -> &'static str { match value { "normal" => "Normal", "uv" => "UV / wavelength", _ => "Not specified" } }

fn origin_display(specimen: &Specimen) -> String {
    let Some(loc) = &specimen.locality else { return String::new(); };
    let mut parts = Vec::new();
    for value in [Some(loc.name.as_str()), loc.region.as_deref(), loc.country.as_deref()].into_iter().flatten() {
        let value = value.trim();
        if value.is_empty() || value.eq_ignore_ascii_case("coordinates provided") || value.eq_ignore_ascii_case("unknown") { continue; }
        if !parts.iter().any(|v: &&str| v.eq_ignore_ascii_case(value)) { parts.push(value); }
    }
    parts.join(" · ")
}

// Only associated minerals, not alternative names of the main mineral.
fn gallery_secondary_label(names: &[String]) -> Option<String> {
    let names: Vec<_> = names.iter().map(|name| name.trim()).filter(|name| !name.is_empty()).collect();
    if names.is_empty() { None } else { Some(format!("+ {}", names.join(", "))) }
}

fn visible_photos(specimen: &Specimen, filter: &str) -> Vec<Photo> {
    let mut photos: Vec<Photo> = specimen.photos.iter().filter(|p| match filter {
        "All photos" => true,
        "Normal" => p.photo_type == "normal",
        "Not specified" => p.wavelength_nm.is_none() && p.photo_type != "normal",
        wave if wave.ends_with(" nm") => wave.trim_end_matches(" nm").parse::<f64>().ok().map(|w| p.wavelength_nm == Some(w)).unwrap_or(false),
        _ => true,
    }).cloned().collect();
    photos.sort_by_key(|p| (!p.is_primary, p.id));
    photos
}

fn photo_labels(photos: &[Photo]) -> String {
    let mut values: Vec<String> = photos.iter().map(|p| if let Some(w) = p.wavelength_nm { format!("{} nm",format_number(w)) } else if p.photo_type == "normal" { "Normal".into() } else { "Not specified".into() }).collect();
    values.sort(); values.dedup(); values.join(" · ")
}

fn photo_label(photo: &Photo) -> String {
    if let Some(w) = photo.wavelength_nm { format!("{} nm", format_number(w)) }
    else if photo.photo_type == "normal" { "Normal".into() } else { "Not specified".into() }
}

fn safety_marks(specimen: &Specimen) -> String {
    let mut marks = String::new();
    if specimen.radioactivity_level > 0 { marks.push_str(&"☢".repeat(specimen.radioactivity_level as usize)); }
    if specimen.toxicity_level > 0 { marks.push_str(&"☣".repeat(specimen.toxicity_level as usize)); }
    if specimen.hygroscopic { marks.push('⛆'); }
    if marks.is_empty() { String::new() } else { format!("  {marks}") }
}

fn color_chip(ui: &mut egui::Ui, wavelength: u32, colors: &[String]) {
    let none = colors.len() == 1 && colors[0].eq_ignore_ascii_case("not fluorescent");
    let width = if none { 86.0 } else { 58.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 21.0), egui::Sense::hover());
    if none {
        ui.painter().rect_filled(rect, egui::Rounding::same(4.0), Color32::from_rgb(85,91,102));
    } else {
        let count = colors.len().max(1) as f32;
        for (index, color) in colors.iter().enumerate() {
            let left = rect.left() + rect.width() * index as f32 / count;
            let right = rect.left() + rect.width() * (index + 1) as f32 / count;
            ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(left,rect.top()), egui::pos2(right,rect.bottom())), 0.0, Color32::from_rgb(color_hex(color)[0],color_hex(color)[1],color_hex(color)[2]));
        }
        ui.painter().rect_stroke(rect, egui::Rounding::same(4.0), Stroke::new(0.7_f32, Color32::from_white_alpha(90)));
    }
    let mut total = [0u32;3];
    for color in colors { let rgb = color_hex(color); for i in 0..3 { total[i] += rgb[i] as u32; } }
    let n = colors.len().max(1) as u32;
    let average = Color32::from_rgb((total[0]/n) as u8,(total[1]/n) as u8,(total[2]/n) as u8);
    let text_color = if none || luminance(average) < 155.0 { Color32::WHITE } else { Color32::from_rgb(23,25,31) };
    let label = if none { format!("{wavelength} nm · none") } else { format!("{wavelength} nm") };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, FontId::proportional(9.0), text_color);
    response.on_hover_text(format!("{wavelength} nm fluorescence: {}", colors.join(", ")));
}

fn luminance(color: Color32) -> f32 { 0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32 }

fn compare_specimens(a: &Specimen, b: &Specimen, sort: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let text = |value: &str| value.to_lowercase();
    match sort {
        "ID · oldest first" => a.id.cmp(&b.id),
        "Name · A–Z" => text(&a.mineral_name).cmp(&text(&b.mineral_name)),
        "Name · Z–A" => text(&b.mineral_name).cmp(&text(&a.mineral_name)),
        "Locality · A–Z" => text(&origin_display(a)).cmp(&text(&origin_display(b))),
        "Locality · Z–A" => text(&origin_display(b)).cmp(&text(&origin_display(a))),
        "Country · A–Z" => text(a.locality.as_ref().and_then(|l| l.country.as_deref()).unwrap_or("")).cmp(&text(b.locality.as_ref().and_then(|l| l.country.as_deref()).unwrap_or(""))),
        "Region · A–Z" => text(a.locality.as_ref().and_then(|l| l.region.as_deref()).unwrap_or("")).cmp(&text(b.locality.as_ref().and_then(|l| l.region.as_deref()).unwrap_or(""))),
        "Specimen code · A–Z" => a.specimen_code.cmp(&b.specimen_code),
        "Formula · A–Z" => text(a.chemical_formula.as_deref().unwrap_or("")).cmp(&text(b.chemical_formula.as_deref().unwrap_or(""))),
        "Acquired · newest first" => b.acquisition_date.cmp(&a.acquisition_date),
        "Acquired · oldest first" => a.acquisition_date.cmp(&b.acquisition_date),
        "Weight · heaviest first" => b.weight_grams.partial_cmp(&a.weight_grams).unwrap_or(Ordering::Equal),
        "Weight · lightest first" => a.weight_grams.partial_cmp(&b.weight_grams).unwrap_or(Ordering::Equal),
        _ => b.id.cmp(&a.id),
    }
}


#[cfg(test)]
mod map_toolbar_tests {
    use super::*;

    #[test]
    fn floating_origins_does_not_change_map_geometry() {
        for (width, height) in [(380.0, 360.0), (800.0, 600.0), (1440.0, 900.0)] {
            let ctx = egui::Context::default();
            let mut closed_map = None;
            // Include the overlay's initial sizing frame, a visible frame,
            // and the frame after closing it.
            for show in [false, true, true, false] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, height))),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        map_toolbar(ui, |ui| { ui.label("Controls"); });
                        ui.label("Map legend");
                        let map_rect = allocate_collection_map_area(ui);
                        let projected = fit_map_rect(map_rect.shrink(5.0), 1.7);
                        let marker = project_map(24.1, 56.9, projected, 2.0, [20.0, 45.0]);
                        let layout = (map_rect, projected, marker);
                        if let Some(expected) = closed_map {
                            assert_eq!(layout, expected);
                        } else {
                            closed_map = Some(layout);
                        }
                        let cursor = ui.cursor();
                        if show {
                            let overlay = origin_overlay_rect(map_rect);
                            assert!(map_rect.contains(overlay.min));
                            assert!(map_rect.contains(overlay.max));
                            assert!(overlay.width() <= 300.0);
                            assert!(overlay.right() < map_rect.right());
                            show_origins_overlay(ui, overlay, |panel_ui| {
                                assert_eq!(panel_ui.layer_id().order, egui::Order::Foreground);
                                panel_ui.label("Collection origins");
                                egui::ScrollArea::vertical()
                                    .max_height(panel_ui.available_height())
                                    .show(panel_ui, |ui| {
                                        for n in 0..50 { ui.label(format!("Specimen {n}")); }
                                    });
                            });
                        }
                        assert_eq!(ui.cursor(), cursor, "overlay must not reserve page space");
                    });
                });
            }
        }
    }

    #[test]
    fn toolbar_leaves_vertical_space_for_map() {
        for (width, height) in [(380.0, 360.0), (800.0, 600.0), (1440.0, 900.0)] {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, height))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let top = ui.cursor().top();
                    let available_before = ui.available_height();
                    let row = map_toolbar(ui, |ui| {
                        let world = ui.button("World");
                        let plus = zoom_button(ui, true);
                        let minus = zoom_button(ui, false);
                        let origins = ui.selectable_label(false, "Collection origins");
                        for rect in [world.rect, plus.rect, minus.rect, origins.rect] {
                            assert!(rect.top() >= top - 1.0);
                            assert!(rect.bottom() <= top + 36.0);
                        }
                    });
                    assert!(row.response.rect.height() <= 36.0);
                    assert!(ui.available_height() >= available_before - 45.0);
                    assert!(ui.available_height() > 200.0);
                });
            });
        }
    }
}

#[cfg(test)]
mod gallery_secondary_tests {
    use super::*;

    #[test]
    fn secondary_label_omits_empty_values_and_keeps_all_names() {
        assert_eq!(gallery_secondary_label(&[]), None);
        assert_eq!(gallery_secondary_label(&["  ".to_owned()]), None);
        assert_eq!(gallery_secondary_label(&[" Calcite ".to_owned(), "".to_owned(), "Quartz".to_owned()]),
            Some("+ Calcite, Quartz".to_owned()));
    }

    #[test]
    fn secondary_label_wraps_in_card_width() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let names: Vec<_> = (0..20).map(|n| format!("Associated mineral {n}")).collect();
                let text = gallery_secondary_label(&names).unwrap();
                let galley = ui.painter().layout(text, FontId::proportional(11.0), Color32::WHITE, 230.0);
                let single = ui.painter().layout_no_wrap("+ Calcite".to_owned(), FontId::proportional(11.0), Color32::WHITE);
                assert!(galley.size().x <= 230.0 + 1.0);
                assert!(galley.size().y > single.size().y);
            });
        });
    }
}

#[cfg(test)]
mod specimen_detail_layout_tests {
    use super::*;

    #[test]
    fn information_is_always_to_the_right_inside_the_viewport() {
        for width in [320.0, 650.0, 900.0, 1180.0, 1440.0, 2200.0] {
            let origin = egui::pos2(45.0, 73.0);
            let (photo, info) = detail_column_rects(origin, width, 700.0);
            assert_eq!(photo.min, origin);
            assert_eq!(photo.top(), info.top());
            assert!(photo.right() < info.left());
            assert!((info.right() - (origin.x + width)).abs() < 0.01);
            assert!(photo.width() > info.width());
        }
    }

    #[test]
    fn detail_columns_reserve_the_taller_column_in_egui() {
        for (width, height) in [(650.0, 420.0), (1000.0, 700.0), (1600.0, 1000.0)] {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, height))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut photo_box = egui::Rect::NOTHING;
                    let mut info_box = egui::Rect::NOTHING;
                    detail_columns(ui, height, |ui| {
                        photo_box = ui.allocate_exact_size(Vec2::new(ui.available_width(), 170.0), egui::Sense::hover()).0;
                    }, |ui| {
                        info_box = ui.allocate_exact_size(Vec2::new(ui.available_width(), 250.0), egui::Sense::hover()).0;
                    });
                    assert!(photo_box.right() < info_box.left());
                    assert!((photo_box.top() - info_box.top()).abs() < 0.1);
                    let below = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), egui::Sense::hover()).0;
                    assert!(below.top() >= info_box.bottom());
                });
            });
        }
    }
}

#[cfg(test)]
mod photo_overlay_tests {
    use super::*;

    #[test]
    fn navigation_stays_inside_fitted_photograph() {
        for width in [24.0, 80.0, 200.0, 700.0, 1500.0] {
            for height in [16.0, 60.0, 300.0, 760.0] {
                let photo = egui::Rect::from_min_size(egui::pos2(120.0, 90.0), Vec2::new(width, height));
                let (left, right, badge) = photo_navigation_rects(photo);
                for rect in [left, right, badge] {
                    assert!(photo.contains(rect.min) && photo.contains(rect.max));
                }
                assert!(left.right() < right.left());
                assert!(badge.bottom() < left.top());
                assert!((left.center().y - photo.center().y).abs() < 0.01);
                assert!((badge.center().x - photo.center().x).abs() < 0.01);
            }
        }
    }
}

#[cfg(test)]
mod collection_switch_tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("fluodex-collections-{}", Uuid::new_v4()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn switch_independent_collections_without_copying_database_or_photos() {
        let f = Fixture::new();
        let a = f.0.join("Collection A");
        let b = f.0.join("Collection B");
        let config = f.0.join("config/settings.json");
        let source = f.0.join("photo.png");
        image::RgbaImage::from_pixel(20, 20, image::Rgba([90, 110, 150, 255])).save(&source).unwrap();
        let initial = AppSettings { show_mountains: false, ..Default::default() };
        let (mut first, items, prefs_a) = prepare_collection(&a, CollectionMode::New, &initial, &config).unwrap();
        assert!(items.is_empty());
        first.create_specimen(&SpecimenDraft {
            mineral_name: "Fluorite".into(), color_tag: ColorTag::Yellow,
            new_photos: vec![NewPhoto { source: source.clone(), photo_type: "not_specified".into(), wavelength_nm: None }],
            ..Default::default()
        }).unwrap();
        let original = first.load_specimens().unwrap().remove(0);
        let original_photo = original.photos[0].path.clone();
        let original_bytes = fs::read(&original_photo).unwrap();
        let (mut second, items, prefs_b) = prepare_collection(&b, CollectionMode::New, &prefs_a, &config).unwrap();
        assert!(items.is_empty());
        assert_eq!(fs::read_dir(b.join("specimens")).unwrap().count(), 0);
        assert!(a.join("database/collection.sqlite").is_file());
        assert_eq!(fs::read(&original_photo).unwrap(), original_bytes);
        second.create_specimen(&SpecimenDraft {
            mineral_name: "Calcite".into(), color_tag: ColorTag::Red,
            new_photos: vec![NewPhoto { source: source.clone(), photo_type: "not_specified".into(), wavelength_nm: None }],
            ..Default::default()
        }).unwrap();
        let second_item = second.load_specimens().unwrap().remove(0);
        assert_eq!(second_item.id, original.id); // same local IDs must never share records
        assert!(second_item.photos[0].path.starts_with(b.canonicalize().unwrap()));
        assert_eq!(first.load_specimens().unwrap()[0].mineral_name, "Fluorite");
        assert_eq!(second.load_specimens().unwrap()[0].mineral_name, "Calcite");
        drop(first);
        drop(second);
        let reloaded = AppSettings::load(&config).unwrap();
        assert_eq!(reloaded, prefs_b);
        assert!(!reloaded.show_mountains);
        let (again, items, prefs_again) = prepare_collection(&a, CollectionMode::Existing, &reloaded, &config).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].mineral_name, "Fluorite");
        assert_eq!(items[0].color_tag, ColorTag::Yellow);
        assert_eq!(items[0].photos[0].path, original_photo);
        assert_eq!(fs::read(&items[0].photos[0].path).unwrap(), original_bytes);
        assert_eq!(prefs_again.recent_collections, vec![a.clone(), b.clone()]);
        assert!(!prefs_again.show_mountains);
        drop(again);
        let b_reopened = Database::open_collection(&b, CollectionMode::Existing).unwrap();
        assert_eq!(b_reopened.load_specimens().unwrap()[0].mineral_name, "Calcite");
    }

    #[test]
    fn switching_failure_does_not_change_active_preferences_or_create_missing_db() {
        let f = Fixture::new();
        let a = f.0.join("A");
        let config = f.0.join("config/settings.json");
        let (mut current, _, prefs) = prepare_collection(&a, CollectionMode::New, &AppSettings::default(), &config).unwrap();
        current.create_specimen(&SpecimenDraft { mineral_name: "Quartz".into(), ..Default::default() }).unwrap();
        let missing = f.0.join("missing");
        assert!(prepare_collection(&missing, CollectionMode::Existing, &prefs, &config).is_err());
        assert!(!missing.exists());
        let nonempty = f.0.join("nonempty");
        fs::create_dir(&nonempty).unwrap();
        fs::write(nonempty.join("precious.txt"), b"keep").unwrap();
        assert!(prepare_collection(&nonempty, CollectionMode::New, &prefs, &config).is_err());
        assert_eq!(fs::read(nonempty.join("precious.txt")).unwrap(), b"keep");
        assert!(!nonempty.join("database").exists());
        assert!(prepare_collection(&a, CollectionMode::New, &prefs, &config).is_err());
        let child = a.join("specimens/nested-collection");
        assert!(prepare_collection(&child, CollectionMode::New, &prefs, &config).is_err());
        assert!(!child.exists());
        assert_eq!(AppSettings::load(&config).unwrap(), prefs);
        assert_eq!(current.load_specimens().unwrap()[0].mineral_name, "Quartz");
        // Even if database creation succeeded, a preference write failure
        // does not activate that database or overwrite the saved selection.
        let blocked = f.0.join("blocked");
        fs::write(&blocked, b"file, not a directory").unwrap();
        let target = f.0.join("B");
        assert!(prepare_collection(&target, CollectionMode::New, &prefs, &blocked.join("settings.json")).is_err());
        assert_eq!(AppSettings::load(&config).unwrap(), prefs);
        assert_eq!(current.load_specimens().unwrap()[0].mineral_name, "Quartz");
    }

    #[test]
    fn unavailable_saved_collection_enters_recovery_without_fallback() {
        let f = Fixture::new();
        let config = f.0.join("settings.json");
        let missing = f.0.join("external drive");
        let mut prefs = AppSettings::default();
        prefs.select_collection(&missing);
        prefs.show_mountains = false;
        prefs.save(&config).unwrap();
        let app = DesktopApp::start(&egui::Context::default(), config.clone());
        assert!(matches!(app, DesktopApp::Recovery { .. }));
        assert!(!missing.exists());
        assert_eq!(AppSettings::load(&config).unwrap(), prefs);
    }

    #[test]
    fn startup_restores_active_collection_and_map_preference_and_draws_settings() {
        let f = Fixture::new();
        let config = f.0.join("config/settings.json");
        let a = f.0.join("A");
        let settings = AppSettings { show_mountains: false, ..Default::default() };
        let (mut db, _, _) = prepare_collection(&a, CollectionMode::New, &settings, &config).unwrap();
        db.create_specimen(&SpecimenDraft { mineral_name: "Willemite".into(), ..Default::default() }).unwrap();
        drop(db);
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput { max_texture_side: Some(4096), ..Default::default() }, |_| {});
        let DesktopApp::Running(mut app) = DesktopApp::start(&ctx, config.clone()) else { panic!("Expected saved collection to reopen"); };
        assert_eq!(app.db.data_dir, a);
        assert_eq!(app.specimens[0].mineral_name, "Willemite");
        assert!(!app.settings.show_mountains);
        let output = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(950.0,650.0))), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| { app.draw_settings(ui); });
        });
        assert!(!output.shapes.is_empty());
        assert_eq!(AppSettings::load(&config).unwrap().active_collection, Some(a));
        assert!(!AppSettings::load(&config).unwrap().show_mountains);
    }

    #[test]
    fn opening_readonly_or_unrelated_database_is_rejected() {
        let f = Fixture::new();
        let a = f.0.join("A");
        let db = Database::open_collection(&a, CollectionMode::New).unwrap();
        let path = db.database_path.clone();
        drop(db);
        let original = fs::metadata(&path).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();
        let result = Database::open_collection(&a, CollectionMode::Existing);
        fs::set_permissions(&path, original).unwrap();
        assert!(result.is_err());
        let other = f.0.join("unrelated");
        fs::create_dir_all(other.join("database")).unwrap();
        let unrelated_path = other.join("database/collection.sqlite");
        let conn = rusqlite::Connection::open(&unrelated_path).unwrap();
        conn.execute_batch("CREATE TABLE unrelated (value TEXT); INSERT INTO unrelated VALUES ('do not modify');").unwrap();
        drop(conn);
        let before = fs::read(&unrelated_path).unwrap();
        assert!(Database::open_collection(&other, CollectionMode::Existing).is_err());
        assert_eq!(fs::read(&unrelated_path).unwrap(), before);
        assert!(!other.join("specimens").exists());
    }
}
