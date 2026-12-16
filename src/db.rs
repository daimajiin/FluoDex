use crate::model::{ColorTag, Fluorescence, Locality, NewPhoto, Photo, PhotoMeta, Specimen, SpecimenDraft};
use anyhow::{anyhow, bail, Context, Result};
use image::{imageops::FilterType, ExtendedColorType, ImageEncoder};
use rusqlite::{params, Connection, DatabaseName, OpenFlags, OptionalExtension, Transaction};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::BufWriter;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

pub struct Database {
    pub conn: Connection,
    pub data_dir: PathBuf,
    pub specimens_dir: PathBuf,
    pub database_path: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionMode { Existing, New }

impl Database {
    pub fn default_data_dir() -> Result<PathBuf> {
        let documents = dirs::document_dir()
            .or_else(dirs::home_dir)
            .ok_or_else(|| anyhow!("Cannot locate the user's Documents folder"))?;
        Ok(documents.join("FluoDex"))
    }

    pub fn open_default() -> Result<Self> {
        let root = Self::default_data_dir()?;
        let mode = if root.join("database/collection.sqlite").is_file() {
            CollectionMode::Existing
        } else {
            CollectionMode::New
        };
        Self::open_collection(&root, mode)
    }

    // A selected collection is an independent root, not a destination for
    // another collection's data. Existing mode never creates a database.
    pub fn open_collection(root: &Path, mode: CollectionMode) -> Result<Self> {
        if !root.is_absolute() {
            bail!("Choose an absolute collection folder path.");
        }
        let data_dir = root.to_path_buf();
        let database_dir = data_dir.join("database");
        let specimens_dir = data_dir.join("specimens");
        let database_path = database_dir.join("collection.sqlite");
        if mode == CollectionMode::Existing {
            if !database_path.is_file() {
                bail!("No collection database found at {}. Choose the folder containing database/collection.sqlite.", database_path.display());
            }
            if fs::metadata(&database_path)?.permissions().readonly() {
                bail!("Database is read-only: {}", database_path.display());
            }
        } else {
            // Refuse to create inside any nonempty folder, including an
            // existing collection or a folder with only photographs.
            if data_dir.exists() {
                if !data_dir.is_dir() {
                    bail!("Not a folder: {}", data_dir.display());
                }
                if fs::read_dir(&data_dir)?.next().transpose()?.is_some() {
                    bail!("New collections require an empty folder: {}", data_dir.display());
                }
            }
            fs::create_dir_all(&database_dir)
                .with_context(|| format!("Creating {}", database_dir.display()))?;
            check_directory_writable(&database_dir)?;
            // Exclusive creation protects any file that appeared after the
            // empty-folder check. Never truncate or overwrite a database.
            OpenOptions::new().write(true).create_new(true).open(&database_path)
                .with_context(|| format!("Creating a new database {}", database_path.display()))?;
        }

        // Intentionally omit SQLITE_OPEN_CREATE: opening a missing collection
        // must never silently produce an empty database.
        let conn = Connection::open_with_flags(&database_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .with_context(|| format!("Opening database {}", database_path.display()))?;
        if conn.is_readonly(DatabaseName::Main)? {
            bail!("Database is read-only: {}", database_path.display());
        }
        if mode == CollectionMode::Existing {
            // Check the defining fields before touching an unrelated SQLite file.
            conn.prepare("SELECT id, specimen_code, mineral_name FROM specimens LIMIT 0")
                .with_context(|| format!("Not a recognized FluoDex collection: {}", database_path.display()))?;
        }

        for dir in [&database_dir, &specimens_dir, &data_dir.join("backups"), &data_dir.join("logs")] {
            fs::create_dir_all(dir).with_context(|| format!("Creating {}", dir.display()))?;
            check_directory_writable(dir)?;
        }
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .with_context(|| format!("Enabling SQLite WAL at {}", database_path.display()))?;
        conn.execute_batch("BEGIN IMMEDIATE; ROLLBACK;")
            .with_context(|| format!("Database is not writable: {}", database_path.display()))?;
        let mut db = Self { conn, data_dir, specimens_dir, database_path };
        db.initialize_schema().with_context(|| format!("Initializing collection {}", db.database_path.display()))?;
        Ok(db)
    }

    fn initialize_schema(&mut self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS localities (
                id INTEGER PRIMARY KEY,
                name VARCHAR(255) NOT NULL,
                country VARCHAR(100),
                region VARCHAR(150),
                latitude FLOAT,
                longitude FLOAT,
                description TEXT,
                location_level VARCHAR(30) NOT NULL DEFAULT 'unknown',
                coordinate_accuracy_m FLOAT,
                coordinate_source VARCHAR(255)
            );
            CREATE TABLE IF NOT EXISTS specimens (
                id INTEGER PRIMARY KEY,
                specimen_code VARCHAR(30) NOT NULL UNIQUE,
                mineral_name VARCHAR(255) NOT NULL,
                color_tag INTEGER NOT NULL DEFAULT 0 CHECK(color_tag BETWEEN 0 AND 7),
                variety VARCHAR(255),
                chemical_formula VARCHAR(255),
                radioactivity_level INTEGER NOT NULL DEFAULT 0,
                toxicity_level INTEGER NOT NULL DEFAULT 0,
                hygroscopic BOOLEAN NOT NULL DEFAULT 0,
                locality_id INTEGER REFERENCES localities(id),
                acquisition_date DATETIME,
                acquisition_source VARCHAR(255),
                purchase_price NUMERIC(14, 2),
                purchase_currency VARCHAR(3),
                weight_grams FLOAT,
                length_mm FLOAT,
                width_mm FLOAT,
                height_mm FLOAT,
                description TEXT,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );
            CREATE INDEX IF NOT EXISTS ix_specimens_specimen_code ON specimens(specimen_code);
            CREATE INDEX IF NOT EXISTS ix_specimens_mineral_name ON specimens(mineral_name);
            CREATE TABLE IF NOT EXISTS fluorescence (
                id INTEGER PRIMARY KEY,
                specimen_id INTEGER NOT NULL REFERENCES specimens(id) ON DELETE CASCADE,
                wavelength_nm FLOAT NOT NULL,
                uv_type VARCHAR(20) NOT NULL,
                emission_color VARCHAR(100),
                intensity VARCHAR(50),
                phosphorescence BOOLEAN DEFAULT 0,
                phosphorescence_duration VARCHAR(100),
                notes TEXT
            );
            CREATE TABLE IF NOT EXISTS photos (
                id INTEGER PRIMARY KEY,
                specimen_id INTEGER NOT NULL REFERENCES specimens(id) ON DELETE CASCADE,
                relative_path TEXT NOT NULL,
                photo_type VARCHAR(30) NOT NULL,
                wavelength_nm FLOAT,
                description TEXT,
                is_primary BOOLEAN DEFAULT 0,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS secondary_minerals (
                id INTEGER PRIMARY KEY,
                specimen_id INTEGER NOT NULL REFERENCES specimens(id) ON DELETE CASCADE,
                name VARCHAR(255) NOT NULL
            );
            CREATE INDEX IF NOT EXISTS ix_secondary_minerals_specimen_id ON secondary_minerals(specimen_id);
            CREATE TABLE IF NOT EXISTS additional_names (
                id INTEGER PRIMARY KEY,
                specimen_id INTEGER NOT NULL REFERENCES specimens(id) ON DELETE CASCADE,
                name VARCHAR(255) NOT NULL
            );
            CREATE INDEX IF NOT EXISTS ix_additional_names_specimen_id ON additional_names(specimen_id);"
        )?;

        // Add columns to databases created by earlier FluoDex/FluoroVault releases.
        let had_location_level = self.column_exists("localities", "location_level")?;
        for (table, column, definition) in [
            ("specimens", "color_tag", "INTEGER NOT NULL DEFAULT 0 CHECK(color_tag BETWEEN 0 AND 7)"),
            ("specimens", "radioactivity_level", "INTEGER NOT NULL DEFAULT 0"),
            ("specimens", "toxicity_level", "INTEGER NOT NULL DEFAULT 0"),
            ("specimens", "hygroscopic", "BOOLEAN NOT NULL DEFAULT 0"),
            ("specimens", "purchase_price", "NUMERIC(14, 2)"),
            ("specimens", "purchase_currency", "VARCHAR(3)"),
            ("localities", "location_level", "VARCHAR(30) NOT NULL DEFAULT 'unknown'"),
            ("localities", "coordinate_accuracy_m", "FLOAT"),
            ("localities", "coordinate_source", "VARCHAR(255)"),
        ] {
            if !self.column_exists(table, column)? {
                self.conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition};"))?;
            }
        }

        if self.column_exists("specimens", "russian_name")? {
            self.conn.execute_batch(
                "INSERT INTO additional_names (specimen_id, name)
                 SELECT s.id, TRIM(s.russian_name)
                 FROM specimens AS s
                 WHERE s.russian_name IS NOT NULL AND TRIM(s.russian_name) <> ''
                   AND NOT EXISTS (
                     SELECT 1 FROM additional_names AS a
                     WHERE a.specimen_id = s.id
                       AND LOWER(TRIM(a.name)) = LOWER(TRIM(s.russian_name))
                   );"
            )?;
        }

        // Infer origin precision only when adding this column to an older database.
        if !had_location_level {
            self.conn.execute_batch(
                "UPDATE localities SET location_level = CASE
                    WHEN name IS NOT NULL AND TRIM(name) <> '' AND country IS NOT NULL
                         AND TRIM(country) <> '' AND LOWER(TRIM(name)) <> LOWER(TRIM(country)) THEN 'locality'
                    WHEN region IS NOT NULL AND TRIM(region) <> '' THEN 'region'
                    WHEN country IS NOT NULL AND TRIM(country) <> '' THEN 'country'
                    WHEN name IS NOT NULL AND TRIM(name) <> '' THEN 'locality'
                    ELSE 'unknown' END;"
            )?;
        }

        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS app_migrations (
                name TEXT PRIMARY KEY,
                applied_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );"
        )?;
        let migrated: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM app_migrations WHERE name = ?1)",
            ["photo_type_normal_vs_not_specified_v1"],
            |r| r.get(0),
        )?;
        if !migrated {
            self.conn.execute_batch(
                "UPDATE photos SET photo_type = 'uv'
                    WHERE wavelength_nm IS NOT NULL AND LOWER(COALESCE(photo_type, '')) = 'normal';
                 UPDATE photos SET photo_type = 'not_specified'
                    WHERE wavelength_nm IS NULL AND LOWER(COALESCE(photo_type, '')) IN ('normal', '');
                 INSERT INTO app_migrations (name) VALUES ('photo_type_normal_vs_not_specified_v1');"
            )?;
        }
        Ok(())
    }

    fn column_exists(&self, table: &str, column: &str) -> Result<bool> {
        let mut stmt = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
        for row in rows {
            if row?.eq_ignore_ascii_case(column) { return Ok(true); }
        }
        Ok(false)
    }

    pub fn load_specimens(&self) -> Result<Vec<Specimen>> {
        let mut specimens = {
            let mut stmt = self.conn.prepare(
                "SELECT s.id, s.specimen_code, s.mineral_name, s.variety, s.chemical_formula,
                        COALESCE(s.radioactivity_level,0), COALESCE(s.toxicity_level,0), COALESCE(s.hygroscopic,0),
                        s.acquisition_date, s.acquisition_source, s.purchase_price, s.purchase_currency,
                        s.weight_grams, s.length_mm, s.width_mm, s.height_mm, s.description,
                        COALESCE(s.created_at,''), COALESCE(s.updated_at,''),
                        l.id, l.name, l.country, l.region, l.latitude, l.longitude,
                        COALESCE(l.location_level,'unknown'), COALESCE(s.color_tag,0)
                 FROM specimens s LEFT JOIN localities l ON l.id = s.locality_id
                 ORDER BY s.id DESC"
            )?;
            let rows = stmt.query_map([], |r| {
                let locality_id: Option<i64> = r.get(19)?;
                let locality = locality_id.map(|id| Locality {
                    id,
                    name: r.get::<_, Option<String>>(20).unwrap_or(None).unwrap_or_default(),
                    country: r.get(21).unwrap_or(None),
                    region: r.get(22).unwrap_or(None),
                    latitude: r.get(23).unwrap_or(None),
                    longitude: r.get(24).unwrap_or(None),
                    location_level: r.get::<_, Option<String>>(25).unwrap_or(None).unwrap_or_else(|| "unknown".to_string()),
                });
                Ok(Specimen {
                    id: r.get(0)?, specimen_code: r.get(1)?, mineral_name: r.get(2)?,
                    variety: r.get(3)?, chemical_formula: r.get(4)?,
                    color_tag: ColorTag::from_code(r.get(26)?),
                    radioactivity_level: r.get(5)?, toxicity_level: r.get(6)?, hygroscopic: r.get::<_, i64>(7)? != 0,
                    acquisition_date: r.get(8)?, acquisition_source: r.get(9)?,
                    purchase_price: r.get(10)?, purchase_currency: r.get(11)?,
                    weight_grams: r.get(12)?, length_mm: r.get(13)?, width_mm: r.get(14)?, height_mm: r.get(15)?,
                    description: r.get(16)?, created_at: r.get(17)?, updated_at: r.get(18)?,
                    locality, photos: Vec::new(), fluorescence: Vec::new(), secondary_minerals: Vec::new(), additional_names: Vec::new(),
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };

        for specimen in &mut specimens {
            let mut photos_stmt = self.conn.prepare(
                "SELECT id, relative_path, photo_type, wavelength_nm, description, is_primary
                 FROM photos WHERE specimen_id = ?1 ORDER BY is_primary DESC, id ASC"
            )?;
            let photos = photos_stmt.query_map([specimen.id], |r| {
                let relative_path: String = r.get(1)?;
                let Some(path) = resolve_relative(&self.data_dir, &relative_path).ok() else { return Ok(None); };
                let thumbnail_path = thumbnail_path_for(&path);
                Ok(Some(Photo {
                    id: r.get(0)?, relative_path, path, thumbnail_path,
                    photo_type: r.get::<_, Option<String>>(2)?.unwrap_or_else(|| "not_specified".into()),
                    wavelength_nm: r.get(3)?, description: r.get(4)?, is_primary: r.get::<_, i64>(5)? != 0,
                }))
            })?;
            specimen.photos = photos.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().flatten().filter(|p| p.path.is_file()).collect();

            let mut reaction_stmt = self.conn.prepare(
                "SELECT id, wavelength_nm, uv_type, emission_color, intensity, phosphorescence,
                        phosphorescence_duration, notes
                 FROM fluorescence WHERE specimen_id = ?1 ORDER BY wavelength_nm"
            )?;
            let reactions = reaction_stmt.query_map([specimen.id], |r| Ok(Fluorescence {
                id: r.get(0)?, wavelength_nm: r.get(1)?, uv_type: r.get(2)?,
                emission_color: r.get(3)?, intensity: r.get(4)?, phosphorescence: r.get::<_, i64>(5)? != 0,
                phosphorescence_duration: r.get(6)?, notes: r.get(7)?,
            }))?;
            specimen.fluorescence = reactions.collect::<rusqlite::Result<Vec<_>>>()?;

            specimen.secondary_minerals = load_names(&self.conn, "secondary_minerals", specimen.id)?;
            specimen.additional_names = load_names(&self.conn, "additional_names", specimen.id)?;
        }
        Ok(specimens)
    }

    pub fn create_specimen(&mut self, draft: &SpecimenDraft) -> Result<String> {
        validate_draft(draft)?;
        let mut created_folder: Option<PathBuf> = None;
        let result = (|| -> Result<String> {
            let tx = self.conn.transaction()?;
            let locality_id = insert_locality(&tx, draft)?;
            tx.execute(
                "INSERT INTO specimens (specimen_code, mineral_name, variety, chemical_formula,
                 radioactivity_level, toxicity_level, hygroscopic, locality_id, acquisition_date,
                 acquisition_source, purchase_price, purchase_currency, weight_grams, length_mm,
                 width_mm, height_mm, description, color_tag, created_at, updated_at)
                 VALUES ('PENDING', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
                params![draft.mineral_name.trim(), draft.variety, draft.chemical_formula,
                    draft.radioactivity_level, draft.toxicity_level, draft.hygroscopic as i32,
                    locality_id, draft.acquisition_date, draft.acquisition_source,
                    draft.purchase_price, draft.purchase_currency, draft.weight_grams,
                    draft.length_mm, draft.width_mm, draft.height_mm, draft.description, draft.color_tag as i32],
            )?;
            let id = tx.last_insert_rowid();
            let code = format!("FL-{id:06}");
            tx.execute("UPDATE specimens SET specimen_code = ?1 WHERE id = ?2", params![code, id])?;

            let folder = self.specimens_dir.join(&code);
            // Do not reuse a leftover directory if a specimen code is ever recycled.
            fs::create_dir(&folder)?;
            created_folder = Some(folder.clone());
            fs::create_dir(folder.join("photos"))?;
            fs::create_dir(folder.join("documents"))?;

            insert_names(&tx, "secondary_minerals", id, &draft.secondary_minerals)?;
            insert_names(&tx, "additional_names", id, &draft.additional_names)?;
            insert_reactions(&tx, id, &draft.fluorescence)?;

            for (index, photo) in draft.new_photos.iter().enumerate() {
                let relative = copy_photo_to(&self.data_dir, &self.specimens_dir, &code, photo)?;
                let primary = index == draft.primary_new_photo.unwrap_or(0);
                tx.execute(
                    "INSERT INTO photos (specimen_id, relative_path, photo_type, wavelength_nm, is_primary, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)",
                    params![id, relative, normalized_photo_type(&photo.photo_type), photo.wavelength_nm, primary as i32],
                )?;
            }
            // Exactly one main photograph: first selected unless another index is selected by the UI.
            tx.commit()?;
            Ok(code)
        })();
        if result.is_err() {
            if let Some(folder) = created_folder { let _ = fs::remove_dir_all(folder); }
        }
        result
    }

    pub fn update_specimen(
        &mut self,
        specimen_id: i64,
        draft: &SpecimenDraft,
        existing_meta: &HashMap<i64, PhotoMeta>,
        deleted_photo_ids: &HashSet<i64>,
        primary_photo_key: Option<String>,
    ) -> Result<String> {
        validate_draft(draft)?;
        let mut created_paths: Vec<PathBuf> = Vec::new();
        let mut deleted_paths: Vec<PathBuf> = Vec::new();
        let result = (|| -> Result<String> {
            let tx = self.conn.transaction()?;
            let row: Option<(String, Option<i64>)> = tx.query_row(
                "SELECT specimen_code, locality_id FROM specimens WHERE id = ?1",
                [specimen_id], |r| Ok((r.get(0)?, r.get(1)?))
            ).optional()?;
            let (code, old_locality_id) = row.ok_or_else(|| anyhow!("Specimen not found"))?;
            let locality_id = update_locality(&tx, draft, old_locality_id)?;
            tx.execute(
                "UPDATE specimens SET mineral_name=?1, variety=?2, chemical_formula=?3,
                 radioactivity_level=?4, toxicity_level=?5, hygroscopic=?6, locality_id=?7,
                 acquisition_date=?8, acquisition_source=?9, purchase_price=?10, purchase_currency=?11,
                 weight_grams=?12, length_mm=?13, width_mm=?14, height_mm=?15, description=?16,
                 color_tag=?17, updated_at=CURRENT_TIMESTAMP WHERE id=?18",
                params![draft.mineral_name.trim(), draft.variety, draft.chemical_formula,
                    draft.radioactivity_level, draft.toxicity_level, draft.hygroscopic as i32,
                    locality_id, draft.acquisition_date, draft.acquisition_source,
                    draft.purchase_price, draft.purchase_currency, draft.weight_grams,
                    draft.length_mm, draft.width_mm, draft.height_mm, draft.description, draft.color_tag as i32, specimen_id],
            )?;

            tx.execute("DELETE FROM secondary_minerals WHERE specimen_id=?1", [specimen_id])?;
            tx.execute("DELETE FROM additional_names WHERE specimen_id=?1", [specimen_id])?;
            tx.execute("DELETE FROM fluorescence WHERE specimen_id=?1", [specimen_id])?;
            insert_names(&tx, "secondary_minerals", specimen_id, &draft.secondary_minerals)?;
            insert_names(&tx, "additional_names", specimen_id, &draft.additional_names)?;
            insert_reactions(&tx, specimen_id, &draft.fluorescence)?;

            let existing: Vec<(i64, String, bool)> = {
                let mut stmt = tx.prepare("SELECT id, relative_path, is_primary FROM photos WHERE specimen_id=?1 ORDER BY id")?;
                let rows = stmt.query_map([specimen_id], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)))?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            for (photo_id, relative, _) in &existing {
                if deleted_photo_ids.contains(photo_id) {
                    if let Ok(candidate) = resolve_relative(&self.data_dir, relative) {
                        let expected_dir = self.specimens_dir.join(&code).join("photos").canonicalize().unwrap_or_else(|_| self.specimens_dir.join(&code).join("photos"));
                        let parent = candidate.parent().unwrap_or(Path::new(""));
                        if parent == expected_dir || parent == self.specimens_dir.join(&code).join("photos") {
                            deleted_paths.push(candidate);
                        }
                    }
                    tx.execute("DELETE FROM photos WHERE id=?1 AND specimen_id=?2", params![photo_id, specimen_id])?;
                } else if let Some(meta) = existing_meta.get(photo_id) {
                    let kind = normalized_photo_type(&meta.photo_type);
                    if kind == "uv" && meta.wavelength_nm.is_none() {
                        bail!("A UV photograph must have a wavelength.");
                    }
                    let wavelength = if kind == "uv" { meta.wavelength_nm } else { None };
                    tx.execute("UPDATE photos SET photo_type=?1, wavelength_nm=?2 WHERE id=?3 AND specimen_id=?4",
                        params![kind, wavelength, photo_id, specimen_id])?;
                }
            }

            let photo_dir = self.specimens_dir.join(&code).join("photos");
            fs::create_dir_all(&photo_dir)?;
            let mut new_ids = Vec::new();
            for photo in &draft.new_photos {
                let relative = copy_photo_to(&self.data_dir, &self.specimens_dir, &code, photo)?;
                let absolute = self.data_dir.join(&relative);
                let thumb = thumbnail_path_for(&absolute);
                created_paths.push(absolute);
                created_paths.push(thumb);
                tx.execute(
                    "INSERT INTO photos (specimen_id, relative_path, photo_type, wavelength_nm, is_primary, created_at)
                     VALUES (?1, ?2, ?3, ?4, 0, CURRENT_TIMESTAMP)",
                    params![specimen_id, relative, normalized_photo_type(&photo.photo_type), photo.wavelength_nm],
                )?;
                new_ids.push(tx.last_insert_rowid());
            }

            // Keep the requested primary photo when possible, otherwise retain the old primary,
            // then fall back to the first remaining photograph.
            let mut primary_id: Option<i64> = None;
            if let Some(key) = primary_photo_key.as_deref() {
                if let Some(raw) = key.strip_prefix("existing:") {
                    if let Ok(id) = raw.parse::<i64>() {
                        if existing.iter().any(|(photo_id, _, _)| *photo_id == id && !deleted_photo_ids.contains(photo_id)) {
                            primary_id = Some(id);
                        }
                    }
                } else if let Some(raw) = key.strip_prefix("new:") {
                    if let Ok(index) = raw.parse::<usize>() { primary_id = new_ids.get(index).copied(); }
                }
            }
            if primary_id.is_none() {
                primary_id = existing.iter().find(|(id, _, was_primary)| *was_primary && !deleted_photo_ids.contains(id)).map(|(id,_,_)| *id);
            }
            if primary_id.is_none() {
                primary_id = existing.iter().find(|(id,_,_)| !deleted_photo_ids.contains(id)).map(|(id,_,_)| *id)
                    .or_else(|| new_ids.first().copied());
            }
            tx.execute("UPDATE photos SET is_primary=0 WHERE specimen_id=?1", [specimen_id])?;
            if let Some(id) = primary_id {
                tx.execute("UPDATE photos SET is_primary=1 WHERE id=?1 AND specimen_id=?2", params![id, specimen_id])?;
            }
            tx.commit()?;
            Ok(code)
        })();

        if result.is_err() {
            for path in &created_paths { let _ = fs::remove_file(path); }
        } else {
            for path in &deleted_paths {
                let _ = fs::remove_file(path);
                remove_thumbnail(path);
            }
        }
        result
    }

    /// Update just the personal tag without rewriting specimen details or photos.
    pub fn set_color_tag(&self, specimen_id: i64, tag: ColorTag) -> Result<()> {
        let count = self.conn.execute(
            "UPDATE specimens SET color_tag=?1, updated_at=CURRENT_TIMESTAMP WHERE id=?2",
            params![tag as i32, specimen_id],
        )?;
        if count == 0 { bail!("Specimen not found"); }
        Ok(())
    }

    pub fn delete_specimen(&mut self, specimen_id: i64) -> Result<(String, bool)> {
        let tx = self.conn.transaction()?;
        let row: Option<(String, Option<i64>)> = tx.query_row(
            "SELECT specimen_code, locality_id FROM specimens WHERE id=?1", [specimen_id],
            |r| Ok((r.get(0)?, r.get(1)?))
        ).optional()?;
        let (code, locality_id) = row.ok_or_else(|| anyhow!("Specimen not found"))?;
        tx.execute("DELETE FROM specimens WHERE id=?1", [specimen_id])?;
        if let Some(locality_id) = locality_id {
            let count: i64 = tx.query_row("SELECT COUNT(*) FROM specimens WHERE locality_id=?1", [locality_id], |r| r.get(0))?;
            if count == 0 { tx.execute("DELETE FROM localities WHERE id=?1", [locality_id])?; }
        }
        tx.commit()?;
        let folder = self.specimens_dir.join(&code);
        let mut files_removed = true;
        if folder.parent() == Some(self.specimens_dir.as_path()) && folder.exists() {
            if fs::remove_dir_all(&folder).is_err() { files_removed = false; }
        }
        Ok((code, files_removed))
    }


    pub fn ensure_thumbnails(&self) -> Result<(usize, usize)> {
        let paths: Vec<String> = {
            let mut stmt = self.conn.prepare("SELECT relative_path FROM photos")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let mut created = 0;
        let mut failed = 0;
        for relative in paths {
            match resolve_relative(&self.data_dir, &relative) {
                Ok(original) if original.is_file() => {
                    let thumb = thumbnail_path_for(&original);
                    let valid = thumb.is_file() && image::ImageReader::open(&thumb)
                        .and_then(|r| r.with_guessed_format())
                        .map(|r| r.decode().is_ok()).unwrap_or(false);
                    if !valid {
                        match create_thumbnail(&original) { Ok(_) => created += 1, Err(_) => failed += 1 }
                    }
                }
                _ => failed += 1,
            }
        }
        Ok((created, failed))
    }

    pub fn counts(&self) -> Result<(i64, i64, i64)> {
        let specimens = self.conn.query_row("SELECT COUNT(*) FROM specimens", [], |r| r.get(0))?;
        let photos = self.conn.query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0))?;
        let reactions = self.conn.query_row("SELECT COUNT(*) FROM fluorescence", [], |r| r.get(0))?;
        Ok((specimens, photos, reactions))
    }

    pub fn photo_stats(&self) -> Result<Vec<(String, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT photo_type, wavelength_nm, COUNT(*) FROM photos GROUP BY photo_type, wavelength_nm"
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get::<_, Option<f64>>(1)?, r.get::<_, i64>(2)?)))?;
        let mut result = Vec::new();
        for row in rows {
            let (kind, wave, count) = row?;
            let label = if let Some(w) = wave { format!("{} nm", format_number(w)) }
                else if kind.eq_ignore_ascii_case("normal") { "Normal".to_string() }
                else { "Not specified".to_string() };
            result.push((label, count));
        }
        result.sort_by(|a,b| {
            let ka = wavelength_sort_key(&a.0);
            let kb = wavelength_sort_key(&b.0);
            ka.0.cmp(&kb.0).then_with(|| ka.1.partial_cmp(&kb.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        Ok(result)
    }
}

fn check_directory_writable(dir: &Path) -> Result<()> {
    let probe = dir.join(format!(".fluodex-write-test-{}", Uuid::new_v4()));
    let file = OpenOptions::new().write(true).create_new(true).open(&probe)
        .with_context(|| format!("No write access to folder {}", dir.display()))?;
    drop(file);
    fs::remove_file(&probe)
        .with_context(|| format!("Cannot remove files in folder {}", dir.display()))?;
    Ok(())
}

fn copy_photo_to(data_dir: &Path, specimens_dir: &Path, code: &str, photo: &NewPhoto) -> Result<String> {
    validate_photo(photo)?;
    let extension = photo.source.extension().and_then(|v| v.to_str()).unwrap_or("jpg").to_ascii_lowercase();
    let filename = format!("{}.{}", Uuid::new_v4().simple(), extension);
    let destination = specimens_dir.join(code).join("photos").join(filename);
    fs::copy(&photo.source, &destination)
        .with_context(|| format!("Copying photograph {}", photo.source.display()))?;
    if let Err(error) = create_thumbnail(&destination) {
        let _ = fs::remove_file(&destination);
        return Err(error);
    }
    let relative = destination.strip_prefix(data_dir)?.to_string_lossy().replace('\\', "/");
    Ok(relative)
}

fn load_names(conn: &Connection, table: &str, specimen_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(&format!("SELECT name FROM {table} WHERE specimen_id=?1 ORDER BY id"))?;
    let rows = stmt.query_map([specimen_id], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn insert_names(tx: &Transaction<'_>, table: &str, specimen_id: i64, values: &[String]) -> Result<()> {
    let mut seen = HashSet::new();
    for value in values {
        let name = value.trim();
        if !name.is_empty() && seen.insert(name.to_lowercase()) {
            tx.execute(&format!("INSERT INTO {table} (specimen_id, name) VALUES (?1, ?2)"), params![specimen_id, name])?;
        }
    }
    Ok(())
}

fn insert_reactions(tx: &Transaction<'_>, specimen_id: i64, reactions: &[Fluorescence]) -> Result<()> {
    for item in reactions {
        if !item.wavelength_nm.is_finite() || item.wavelength_nm <= 0.0 { bail!("Wavelength must be a positive number."); }
        tx.execute(
            "INSERT INTO fluorescence (specimen_id, wavelength_nm, uv_type, emission_color, intensity,
             phosphorescence, phosphorescence_duration, notes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![specimen_id, item.wavelength_nm, item.uv_type, item.emission_color, item.intensity,
                item.phosphorescence as i32, item.phosphorescence_duration, item.notes],
        )?;
    }
    Ok(())
}

fn insert_locality(tx: &Transaction<'_>, draft: &SpecimenDraft) -> Result<Option<i64>> {
    let has_origin = draft.locality_name.as_deref().map(str::trim).unwrap_or("") != ""
        || draft.country.as_deref().map(str::trim).unwrap_or("") != ""
        || draft.region.as_deref().map(str::trim).unwrap_or("") != ""
        || draft.latitude.is_some() || draft.longitude.is_some();
    if !has_origin { return Ok(None); }
    let level = origin_level(draft);
    let name = draft.locality_name.as_deref().filter(|s| !s.trim().is_empty())
        .or(draft.region.as_deref()).or(draft.country.as_deref()).unwrap_or("Coordinates provided");
    tx.execute(
        "INSERT INTO localities (name, country, region, latitude, longitude, location_level)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![name, clean_option(&draft.country), clean_option(&draft.region), draft.latitude, draft.longitude, level],
    )?;
    Ok(Some(tx.last_insert_rowid()))
}

fn update_locality(tx: &Transaction<'_>, draft: &SpecimenDraft, old_id: Option<i64>) -> Result<Option<i64>> {
    let has_origin = draft.locality_name.as_deref().map(str::trim).unwrap_or("") != ""
        || draft.country.as_deref().map(str::trim).unwrap_or("") != ""
        || draft.region.as_deref().map(str::trim).unwrap_or("") != ""
        || draft.latitude.is_some() || draft.longitude.is_some();
    if !has_origin { return Ok(None); }
    let level = origin_level(draft);
    let name = draft.locality_name.as_deref().filter(|s| !s.trim().is_empty())
        .or(draft.region.as_deref()).or(draft.country.as_deref()).unwrap_or("Coordinates provided");
    if let Some(id) = old_id {
        tx.execute(
            "UPDATE localities SET name=?1, country=?2, region=?3, latitude=?4, longitude=?5,
             location_level=?6 WHERE id=?7",
            params![name, clean_option(&draft.country), clean_option(&draft.region), draft.latitude,
                draft.longitude, level, id],
        )?;
        Ok(Some(id))
    } else { insert_locality(tx, draft) }
}

fn origin_level(draft: &SpecimenDraft) -> &'static str {
    if draft.locality_name.as_deref().map(str::trim).unwrap_or("") != "" { "locality" }
    else if draft.latitude.is_some() && draft.longitude.is_some() { "coordinates" }
    else if draft.region.as_deref().map(str::trim).unwrap_or("") != "" { "region" }
    else if draft.country.as_deref().map(str::trim).unwrap_or("") != "" { "country" }
    else { "unknown" }
}

fn clean_option(value: &Option<String>) -> Option<String> {
    value.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn validate_draft(draft: &SpecimenDraft) -> Result<()> {
    if draft.mineral_name.trim().is_empty() { bail!("Please enter the mineral name."); }
    if !(0..=3).contains(&draft.radioactivity_level) { bail!("Radioactivity level must be between 0 and 3."); }
    if !(0..=3).contains(&draft.toxicity_level) { bail!("Toxicity level must be between 0 and 3."); }
    if draft.latitude.is_some() != draft.longitude.is_some() { bail!("Enter both latitude and longitude, or leave both empty."); }
    if let Some(lat) = draft.latitude { if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) { bail!("Latitude must be between -90 and 90."); } }
    if let Some(lon) = draft.longitude { if !lon.is_finite() || !(-180.0..=180.0).contains(&lon) { bail!("Longitude must be between -180 and 180."); } }
    for (label, value) in [
        ("Weight", draft.weight_grams),
        ("Length", draft.length_mm),
        ("Width", draft.width_mm),
        ("Height", draft.height_mm),
    ] {
        if let Some(number) = value {
            if !number.is_finite() || number < 0.0 { bail!("{label} must be a non-negative number."); }
        }
    }
    if draft.weight_grams.is_some_and(|v| v > 100_000.0) { bail!("Weight must not exceed 100000 g."); }
    for (label, value) in [("Length", draft.length_mm), ("Width", draft.width_mm), ("Height", draft.height_mm)] {
        if value.is_some_and(|v| v > 10_000.0) { bail!("{label} must not exceed 10000 mm."); }
    }
    if let Some(date) = draft.acquisition_date.as_deref() {
        let date_part = date.get(0..10).unwrap_or(date);
        if chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d").is_err() {
            bail!("Acquisition date must use YYYY-MM-DD format.");
        }
    }
    if let Some(price) = draft.purchase_price {
        if !price.is_finite() || price < 0.0 || price > 999_999_999_999.99 { bail!("Purchase price must be between 0 and 999999999999.99."); }
        if (price * 100.0 - (price * 100.0).round()).abs() > 0.00001 { bail!("Purchase price can have no more than 2 decimal places."); }
        let currency = draft.purchase_currency.as_deref().unwrap_or("").trim();
        if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic()) { bail!("Please select a three-letter currency code for the purchase price."); }
    }
    for photo in &draft.new_photos { validate_photo(photo)?; }
    Ok(())
}

fn validate_photo(photo: &NewPhoto) -> Result<()> {
    if !photo.source.is_file() { bail!("Photograph not found: {}", photo.source.display()); }
    let ext = photo.source.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
    if !["jpg", "jpeg", "png", "tif", "tiff", "webp"].contains(&ext.as_str()) { bail!("Unsupported image format: {}", photo.source.display()); }
    let kind = normalized_photo_type(&photo.photo_type);
    if kind == "uv" {
        let wave = photo.wavelength_nm.ok_or_else(|| anyhow!("A UV photograph must have a wavelength."))?;
        if !wave.is_finite() || wave <= 0.0 { bail!("Wavelength must be a positive number."); }
    }
    Ok(())
}

fn normalized_photo_type(kind: &str) -> &'static str {
    match kind.to_ascii_lowercase().as_str() { "normal" => "normal", "uv" => "uv", _ => "not_specified" }
}

fn resolve_relative(base: &Path, relative: &str) -> Result<PathBuf> {
    // Databases created on Windows may contain backslash separators.
    let normalized = relative.replace('\\', "/");
    let rel = Path::new(&normalized);
    if rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        bail!("Invalid photo path");
    }
    let base_canon = base.canonicalize().unwrap_or_else(|_| base.to_path_buf());
    let candidate = base.join(rel);
    let canonical = candidate.canonicalize().unwrap_or(candidate);
    if !canonical.starts_with(&base_canon) { bail!("Invalid photo path"); }
    Ok(canonical)
}

pub fn thumbnail_path_for(original: &Path) -> PathBuf {
    original.parent().unwrap_or(Path::new(".")).join(".thumbnails").join(format!("{}.jpg", original.file_stem().and_then(|s| s.to_str()).unwrap_or("photo")))
}

pub fn create_thumbnail(original: &Path) -> Result<PathBuf> {
    if !original.is_file() { bail!("Photograph not found: {}", original.display()); }
    let thumbnail = thumbnail_path_for(original);
    if thumbnail.is_file() && image::ImageReader::open(&thumbnail).and_then(|r| r.with_guessed_format()).map(|r| r.decode().is_ok()).unwrap_or(false) {
        return Ok(thumbnail);
    }
    let decoded = image::open(original).with_context(|| format!("Reading image {}", original.display()))?;
    let resized = decoded.resize(512, 512, FilterType::Lanczos3).to_rgba8();
    let (width, height) = resized.dimensions();
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for pixel in resized.pixels() {
        let alpha = pixel[3] as f32 / 255.0;
        rgb.push((pixel[0] as f32 * alpha + 255.0 * (1.0 - alpha)).round() as u8);
        rgb.push((pixel[1] as f32 * alpha + 255.0 * (1.0 - alpha)).round() as u8);
        rgb.push((pixel[2] as f32 * alpha + 255.0 * (1.0 - alpha)).round() as u8);
    }
    fs::create_dir_all(thumbnail.parent().unwrap_or(Path::new(".")))?;
    let file = File::create(&thumbnail)?;
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(BufWriter::new(file), 82);
    encoder.write_image(&rgb, width, height, ExtendedColorType::Rgb8)?;
    Ok(thumbnail)
}

pub fn remove_thumbnail(original: &Path) {
    let thumb = thumbnail_path_for(original);
    let _ = fs::remove_file(&thumb);
    if let Some(parent) = thumb.parent() {
        if fs::read_dir(parent).map(|mut i| i.next().is_none()).unwrap_or(false) { let _ = fs::remove_dir(parent); }
    }
}

pub fn format_number(value: f64) -> String {
    if value.fract().abs() < 0.0000001 { format!("{:.0}", value) } else { format!("{}", value) }
}

fn wavelength_sort_key(value: &str) -> (u8, f64) {
    if let Some(raw) = value.strip_suffix(" nm") { (0, raw.parse::<f64>().unwrap_or(0.0)) }
    else if value == "Normal" { (1, 0.0) } else { (2, 0.0) }
}

#[cfg(test)]
mod color_tag_tests {
    use super::*;

    struct TestDatabase {
        db: Database,
        root: PathBuf,
    }

    impl TestDatabase {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("fluodex-tags-{}", Uuid::new_v4()));
            let specimens_dir = root.join("specimens");
            fs::create_dir_all(&specimens_dir).unwrap();
            let database_path = root.join("collection.sqlite");
            let conn = Connection::open_in_memory().unwrap();
            conn.pragma_update(None, "foreign_keys", "ON").unwrap();
            let mut db = Database { conn, data_dir: root.clone(), specimens_dir, database_path };
            db.initialize_schema().unwrap();
            Self { db, root }
        }
    }

    impl Drop for TestDatabase {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); }
    }

    #[test]
    fn migration_preserves_existing_specimens_and_defaults_to_no_tag() {
        let mut fixture = TestDatabase::new();
        let db = &mut fixture.db;
        db.conn.execute_batch("ALTER TABLE specimens DROP COLUMN color_tag;
            INSERT INTO specimens (id, specimen_code, mineral_name, description)
            VALUES (1, 'FL-000001', 'Fluorite', 'Original notes');").unwrap();
        db.initialize_schema().unwrap();
        let specimens = db.load_specimens().unwrap();
        assert_eq!(specimens[0].color_tag, ColorTag::None);
        assert_eq!(specimens[0].description.as_deref(), Some("Original notes"));
        db.set_color_tag(1, ColorTag::Yellow).unwrap();
        db.initialize_schema().unwrap(); // Reopening never resets tags.
        assert_eq!(db.load_specimens().unwrap()[0].color_tag, ColorTag::Yellow);
    }

    #[test]
    fn tag_round_trip_through_create_edit_and_quick_clear() {
        let mut fixture = TestDatabase::new();
        let db = &mut fixture.db;
        let mut draft = SpecimenDraft {
            mineral_name: "Calcite".into(), color_tag: ColorTag::Red,
            description: Some("Keep these notes".into()), ..Default::default()
        };
        db.create_specimen(&draft).unwrap();
        let item = db.load_specimens().unwrap().remove(0);
        assert_eq!(item.color_tag, ColorTag::Red);
        draft.color_tag = ColorTag::Purple;
        db.update_specimen(item.id, &draft, &HashMap::new(), &HashSet::new(), None).unwrap();
        assert_eq!(db.load_specimens().unwrap()[0].color_tag, ColorTag::Purple);
        for tag in ColorTag::COLORS {
            db.set_color_tag(item.id, tag).unwrap();
            assert_eq!(db.load_specimens().unwrap()[0].color_tag, tag);
        }
        db.set_color_tag(item.id, ColorTag::None).unwrap();
        let item = db.load_specimens().unwrap().remove(0);
        assert_eq!(item.color_tag, ColorTag::None);
        assert_eq!(item.description.as_deref(), Some("Keep these notes"));
        assert!(db.set_color_tag(-1, ColorTag::Blue).is_err());
    }
}
