from sqlalchemy.orm import selectinload
from sqlalchemy import select, func
from datetime import datetime
from pathlib import Path
import shutil
import uuid
import math
from decimal import Decimal, InvalidOperation

from app.database.connection import SessionLocal
from app.database.models import (
    Specimen, Locality, Fluorescence, Photo,
    SecondaryMineral, AdditionalName
)
from app.core.paths import SPECIMENS_DIR
from app.services.thumbnail_service import (
    create_thumbnail,
    remove_thumbnail,
)

ALLOWED_EXTENSIONS = {
    ".jpg", ".jpeg", ".png",
    ".tif", ".tiff", ".webp"
}


def normalise_risk_level(value, label):
    """Validate a specimen risk scale value (0–3)."""
    try:
        number = float(0 if value is None else value)
    except (TypeError, ValueError):
        raise ValueError(f"{label} level must be between 0 and 3.")

    if not math.isfinite(number) or not number.is_integer() or not 0 <= number <= 3:
        raise ValueError(f"{label} level must be a whole number between 0 and 3.")

    return int(number)


def normalise_purchase_data(data):
    """Validate an optional purchase price and its ISO-style currency code."""
    raw_price = data.get("purchase_price")
    if raw_price is None or str(raw_price).strip() == "":
        return None, None

    try:
        amount = Decimal(str(raw_price).strip().replace(",", "."))
        if not amount.is_finite():
            raise InvalidOperation
        rounded = amount.quantize(Decimal("0.01"))
    except (InvalidOperation, ValueError):
        raise ValueError("Purchase price must be a valid amount with up to 2 decimals.")

    if amount < 0 or amount > Decimal("999999999999.99"):
        raise ValueError("Purchase price must be between 0 and 999999999999.99.")
    if amount != rounded:
        raise ValueError("Purchase price can have no more than 2 decimal places.")

    currency = str(data.get("purchase_currency") or "").strip().upper()
    if len(currency) != 3 or not currency.isalpha():
        raise ValueError("Please select a currency for the purchase price.")

    return rounded, currency


def unpack_photo_item(photo_item):
    """Return (source, photo_type, wavelength) for a selected photo."""
    if isinstance(photo_item, dict):
        source = photo_item.get("path") or photo_item.get("source")
        photo_type = photo_item.get("photo_type", "not_specified")
        wavelength_nm = photo_item.get("wavelength_nm")
    elif isinstance(photo_item, (tuple, list)):
        if len(photo_item) >= 3:
            source, photo_type, wavelength_nm = photo_item[:3]
        elif len(photo_item) == 2:
            source, wavelength_nm = photo_item
            photo_type = "uv" if wavelength_nm is not None else "not_specified"
        else:
            raise ValueError("Invalid photograph selection.")
    else:
        source = photo_item
        photo_type = "not_specified"
        wavelength_nm = None

    photo_type = str(photo_type or "not_specified").casefold()
    if photo_type not in {"normal", "uv", "not_specified"}:
        photo_type = "not_specified"

    if photo_type == "uv":
        if wavelength_nm is None:
            raise ValueError("A UV photograph must have a wavelength.")
    else:
        wavelength_nm = None

    return source, photo_type, wavelength_nm


def create_specimen(
    data, fluorescence_data, photo_files, primary_photo_index=None
):
    specimen_folder = None
    radioactivity_level = normalise_risk_level(
        data.get("radioactivity_level", 0), "Radioactivity"
    )
    toxicity_level = normalise_risk_level(
        data.get("toxicity_level", 0), "Toxicity"
    )
    hygroscopic = bool(data.get("hygroscopic", False))
    purchase_price, purchase_currency = normalise_purchase_data(data)

    with SessionLocal() as session:
        try:
            with session.begin():
                locality_id = None

                locality_name = (data.get("locality_name") or "").strip()
                country = (data.get("country") or "").strip() or None
                region = (data.get("region") or "").strip() or None
                latitude = data.get("latitude")
                longitude = data.get("longitude")
                has_origin_data = any([
                    locality_name, country, region,
                    latitude is not None, longitude is not None,
                ])

                if has_origin_data:
                    if locality_name:
                        location_level = "locality"
                    elif latitude is not None and longitude is not None:
                        location_level = "coordinates"
                    elif region:
                        location_level = "region"
                    elif country:
                        location_level = "country"
                    else:
                        location_level = "unknown"

                    locality = Locality(
                        name=locality_name or region or country or "Coordinates provided",
                        country=country,
                        region=region,
                        latitude=latitude,
                        longitude=longitude,
                        location_level=location_level,
                        coordinate_accuracy_m=data.get("coordinate_accuracy_m"),
                        coordinate_source=data.get("coordinate_source"),
                    )
                    session.add(locality)
                    session.flush()
                    locality_id = locality.id

                specimen = Specimen(
                    specimen_code="PENDING",
                    mineral_name=data["mineral_name"],
                    variety=data.get("variety"),
                    chemical_formula=data.get("chemical_formula"),
                    radioactivity_level=radioactivity_level,
                    toxicity_level=toxicity_level,
                    hygroscopic=hygroscopic,
                    locality_id=locality_id,
                    acquisition_date=data.get("acquisition_date"),
                    acquisition_source=data.get("acquisition_source"),
                    purchase_price=purchase_price,
                    purchase_currency=purchase_currency,
                    weight_grams=data.get("weight_grams"),
                    length_mm=data.get("length_mm"),
                    width_mm=data.get("width_mm"),
                    height_mm=data.get("height_mm"),
                    description=data.get("description"),
                )

                session.add(specimen)
                session.flush()

                # Store additional mineral names linked to this specimen.
                # Empty names and duplicates (case-insensitive) are ignored.
                seen_minerals = set()
                for mineral_name in data.get("secondary_minerals", []):
                    mineral_name = str(mineral_name).strip()
                    normalized_name = mineral_name.casefold()
                    if mineral_name and normalized_name not in seen_minerals:
                        session.add(SecondaryMineral(
                            specimen_id=specimen.id,
                            name=mineral_name,
                        ))
                        seen_minerals.add(normalized_name)

                seen_names = set()
                for additional_name in data.get("additional_names", []):
                    additional_name = str(additional_name).strip()
                    normalized_name = additional_name.casefold()
                    if additional_name and normalized_name not in seen_names:
                        session.add(AdditionalName(
                            specimen_id=specimen.id,
                            name=additional_name,
                        ))
                        seen_names.add(normalized_name)

                specimen.specimen_code = (
                    f"FL-{specimen.id:06d}"
                )

                specimen_folder = (
                    SPECIMENS_DIR / specimen.specimen_code
                )

                photo_dir = specimen_folder / "photos"
                photo_dir.mkdir(parents=True, exist_ok=False)
                (specimen_folder / "documents").mkdir()

                for item in fluorescence_data:
                    session.add(Fluorescence(
                        specimen_id=specimen.id,
                        wavelength_nm=item["wavelength_nm"],
                        uv_type=item["uv_type"],
                        emission_color=item.get("emission_color"),
                        intensity=item.get("intensity"),
                        phosphorescence=item.get("phosphorescence", False),
                        phosphorescence_duration=item.get(
                            "phosphorescence_duration"
                        ),
                        notes=item.get("notes"),
                    ))

                for index, photo_item in enumerate(photo_files):
                    source, photo_type, wavelength_nm = unpack_photo_item(
                        photo_item
                    )
                    source = Path(source)

                    if not source.is_file():
                        raise FileNotFoundError(source)

                    if source.suffix.lower() not in ALLOWED_EXTENSIONS:
                        raise ValueError(
                            f"Unsupported image: {source.name}"
                        )

                    filename = (
                        f"{uuid.uuid4().hex}{source.suffix.lower()}"
                    )

                    destination = photo_dir / filename
                    shutil.copy2(source, destination)
                    create_thumbnail(destination)

                    relative_path = str(
                        destination.relative_to(SPECIMENS_DIR.parent)
                    )

                    session.add(Photo(
                        specimen_id=specimen.id,
                        relative_path=relative_path,
                        photo_type=photo_type,
                        wavelength_nm=wavelength_nm,
                        is_primary=(
                            index == (
                                0 if primary_photo_index is None
                                else primary_photo_index
                            )
                        ),
                    ))

                code = specimen.specimen_code

            return code

        except Exception:
            if specimen_folder and specimen_folder.exists():
                shutil.rmtree(specimen_folder)

            raise



def delete_specimen(specimen_id):
    """Delete a specimen, its dependent records, and its own data folder.

    The database transaction commits before the specimen folder is removed,
    so a database failure can never leave a surviving record without files.
    Shared locality records are retained while another specimen references them.
    """
    specimen_folder = None
    specimen_code = None

    with SessionLocal() as session:
        with session.begin():
            specimen = session.scalar(
                select(Specimen)
                .options(
                    selectinload(Specimen.locality),
                    selectinload(Specimen.photos),
                    selectinload(Specimen.fluorescence),
                    selectinload(Specimen.secondary_minerals),
                    selectinload(Specimen.additional_names),
                )
                .where(Specimen.id == specimen_id)
            )

            if specimen is None:
                raise ValueError("Specimen not found")

            specimen_code = specimen.specimen_code
            locality_id = specimen.locality_id

            # Resolve and validate the folder before deleting the DB record.
            base_dir = SPECIMENS_DIR.resolve()
            candidate = (SPECIMENS_DIR / specimen_code).resolve()
            if candidate != base_dir and candidate.parent == base_dir:
                specimen_folder = candidate

            session.delete(specimen)
            session.flush()

            # Localities may be shared. Remove one only after its final
            # specimen reference has disappeared.
            if locality_id is not None:
                remaining = session.scalar(
                    select(func.count())
                    .select_from(Specimen)
                    .where(Specimen.locality_id == locality_id)
                ) or 0
                if remaining == 0:
                    locality = session.get(Locality, locality_id)
                    if locality is not None:
                        session.delete(locality)

    # A folder outside the specimen root is deliberately not touched; report
    # that cleanup was incomplete instead of claiming the files were removed.
    files_removed = specimen_folder is not None
    folder_path = str(specimen_folder) if specimen_folder else None
    if specimen_folder is not None and specimen_folder.exists():
        try:
            shutil.rmtree(specimen_folder)
        except OSError:
            files_removed = False

    return {
        "code": specimen_code,
        "files_removed": files_removed,
        "folder_path": folder_path,
    }


def get_specimen_count():
    with SessionLocal() as session:
        return session.scalar(
            select(func.count()).select_from(Specimen)
        ) or 0


def get_photo_count():
    with SessionLocal() as session:
        return session.scalar(
            select(func.count()).select_from(Photo)
        ) or 0


def get_photo_wavelength_stats():
    """Return photo counts grouped into UV wavelengths, Normal and unknown."""
    with SessionLocal() as session:
        rows = session.execute(
            select(
                Photo.photo_type,
                Photo.wavelength_nm,
                func.count(Photo.id),
            )
            .group_by(Photo.photo_type, Photo.wavelength_nm)
        ).all()

    counts = {}
    sort_keys = {}

    for photo_type, wavelength, count in rows:
        if wavelength is not None:
            number = float(wavelength)
            formatted = str(int(number)) if number.is_integer() else f"{number:g}"
            label = f"{formatted} nm"
            sort_keys[label] = (0, number)
        elif (photo_type or "").casefold() == "normal":
            label = "Normal"
            sort_keys[label] = (1, 0)
        else:
            label = "Not specified"
            sort_keys[label] = (2, 0)

        counts[label] = counts.get(label, 0) + count

    return [
        (label, counts[label])
        for label in sorted(counts, key=lambda item: sort_keys[item])
    ]


def get_fluorescence_count():
    with SessionLocal() as session:
        return session.scalar(
            select(func.count()).select_from(Fluorescence)
        ) or 0


def get_recent_specimens(limit=5):
    with SessionLocal() as session:
        specimens = session.scalars(
            select(Specimen)
            .options(
                selectinload(Specimen.locality)
            )
            .order_by(Specimen.created_at.desc())
            .limit(limit)
        ).all()

        return specimens

def get_all_specimens():
    with SessionLocal() as session:
        specimens = session.scalars(
            select(Specimen)
            .options(
                selectinload(Specimen.locality)
            )
            .order_by(Specimen.id.desc())
        ).all()

        return specimens



def update_specimen(
    specimen_id, data, fluorescence_data, photo_files,
    existing_photo_wavelengths=None,
    deleted_photo_ids=None,
    primary_photo_key=None,
):
    """Update specimen data and safely reconcile its photo collection."""
    deleted_photo_paths = []
    created_photo_paths = []
    radioactivity_level = normalise_risk_level(
        data.get("radioactivity_level", 0), "Radioactivity"
    )
    toxicity_level = normalise_risk_level(
        data.get("toxicity_level", 0), "Toxicity"
    )
    hygroscopic = bool(data.get("hygroscopic", False))
    purchase_price, purchase_currency = normalise_purchase_data(data)

    with SessionLocal() as session:
        try:
            with session.begin():
                specimen = session.scalar(
                    select(Specimen)
                    .options(
                        selectinload(Specimen.locality),
                        selectinload(Specimen.photos),
                        selectinload(Specimen.fluorescence),
                        selectinload(Specimen.secondary_minerals),
                        selectinload(Specimen.additional_names),
                    )
                    .where(Specimen.id == specimen_id)
                )
                if specimen is None:
                    raise ValueError("Specimen not found")

                locality_name = (data.get("locality_name") or "").strip()
                country = (data.get("country") or "").strip() or None
                region = (data.get("region") or "").strip() or None
                latitude = data.get("latitude")
                longitude = data.get("longitude")
                has_origin_data = any([
                    locality_name, country, region,
                    latitude is not None, longitude is not None,
                ])

                if has_origin_data:
                    # Keep the internal map precision in sync automatically
                    # with the most specific origin data available.
                    if locality_name:
                        location_level = "locality"
                    elif latitude is not None and longitude is not None:
                        location_level = "coordinates"
                    elif region:
                        location_level = "region"
                    elif country:
                        location_level = "country"
                    else:
                        location_level = "unknown"

                    if specimen.locality is None:
                        specimen.locality = Locality(
                            name=locality_name or region or country or "Coordinates provided",
                            country=country,
                            region=region,
                            latitude=latitude,
                            longitude=longitude,
                            location_level=location_level,
                            coordinate_accuracy_m=data.get("coordinate_accuracy_m"),
                            coordinate_source=data.get("coordinate_source"),
                        )
                    else:
                        specimen.locality.name = (
                            locality_name or region or country or "Coordinates provided"
                        )
                        specimen.locality.country = country
                        specimen.locality.region = region
                        specimen.locality.latitude = latitude
                        specimen.locality.longitude = longitude
                        specimen.locality.location_level = location_level
                        specimen.locality.coordinate_accuracy_m = (
                            data.get("coordinate_accuracy_m")
                        )
                        specimen.locality.coordinate_source = (
                            data.get("coordinate_source")
                        )
                else:
                    specimen.locality = None

                specimen.mineral_name = data["mineral_name"]
                specimen.variety = data.get("variety")
                specimen.chemical_formula = data.get("chemical_formula")
                specimen.radioactivity_level = radioactivity_level
                specimen.toxicity_level = toxicity_level
                specimen.hygroscopic = hygroscopic
                specimen.acquisition_date = data.get("acquisition_date")
                specimen.acquisition_source = data.get("acquisition_source")
                specimen.purchase_price = purchase_price
                specimen.purchase_currency = purchase_currency
                specimen.weight_grams = data.get("weight_grams")
                specimen.length_mm = data.get("length_mm")
                specimen.width_mm = data.get("width_mm")
                specimen.height_mm = data.get("height_mm")
                specimen.description = data.get("description")

                specimen.secondary_minerals.clear()
                seen = set()
                for value in data.get("secondary_minerals", []):
                    name = str(value).strip()
                    if name and name.casefold() not in seen:
                        specimen.secondary_minerals.append(
                            SecondaryMineral(name=name)
                        )
                        seen.add(name.casefold())

                specimen.additional_names.clear()
                seen = set()
                for value in data.get("additional_names", []):
                    name = str(value).strip()
                    if name and name.casefold() not in seen:
                        specimen.additional_names.append(
                            AdditionalName(name=name)
                        )
                        seen.add(name.casefold())

                specimen.fluorescence.clear()
                for item in fluorescence_data:
                    specimen.fluorescence.append(Fluorescence(
                        wavelength_nm=item["wavelength_nm"],
                        uv_type=item["uv_type"],
                        emission_color=item.get("emission_color"),
                        intensity=item.get("intensity"),
                        phosphorescence=item.get("phosphorescence", False),
                        phosphorescence_duration=item.get("phosphorescence_duration"),
                        notes=item.get("notes"),
                    ))

                existing_photos = list(specimen.photos)
                existing_photo_wavelengths = (
                    existing_photo_wavelengths or {}
                )
                deleted_ids = {int(value) for value in (deleted_photo_ids or [])}
                photo_by_key = {}

                for photo in existing_photos:
                    if photo.id in deleted_ids:
                        # Only remove files located inside this specimen's own
                        # photo directory; never trust an arbitrary DB path.
                        specimen_photo_dir = (
                            SPECIMENS_DIR / specimen.specimen_code / "photos"
                        ).resolve()
                        candidate = (
                            SPECIMENS_DIR.parent / photo.relative_path
                        ).resolve()
                        if candidate.is_relative_to(specimen_photo_dir):
                            deleted_photo_paths.append(candidate)

                        specimen.photos.remove(photo)
                        continue

                    photo_data = existing_photo_wavelengths.get(photo.id)
                    if photo_data is not None:
                        if isinstance(photo_data, dict):
                            photo_type = photo_data.get(
                                "photo_type", photo.photo_type
                            )
                            wavelength_nm = photo_data.get(
                                "wavelength_nm", photo.wavelength_nm
                            )
                        elif isinstance(photo_data, (tuple, list)):
                            photo_type, wavelength_nm = photo_data[:2]
                        else:
                            # Compatibility with older callers that passed only
                            # a wavelength (or None) for each existing photo.
                            wavelength_nm = photo_data
                            photo_type = (
                                "uv" if wavelength_nm is not None
                                else "not_specified"
                            )

                        photo.photo_type = photo_type
                        photo.wavelength_nm = wavelength_nm

                    photo_by_key[f"existing:{photo.id}"] = photo

                for index, photo_item in enumerate(photo_files):
                    source, photo_type, wavelength_nm = unpack_photo_item(
                        photo_item
                    )
                    source = Path(source)
                    if not source.is_file():
                        raise FileNotFoundError(source)
                    if source.suffix.lower() not in ALLOWED_EXTENSIONS:
                        raise ValueError(f"Unsupported image: {source.name}")

                    photo_dir = SPECIMENS_DIR / specimen.specimen_code / "photos"
                    photo_dir.mkdir(parents=True, exist_ok=True)
                    filename = f"{uuid.uuid4().hex}{source.suffix.lower()}"
                    destination = photo_dir / filename
                    created_photo_paths.append(destination)
                    shutil.copy2(source, destination)
                    create_thumbnail(destination)
                    relative_path = str(destination.relative_to(SPECIMENS_DIR.parent))
                    new_photo = Photo(
                        relative_path=relative_path,
                        photo_type=photo_type,
                        wavelength_nm=wavelength_nm,
                        is_primary=False,
                    )
                    specimen.photos.append(new_photo)
                    photo_by_key[f"new:{index}"] = new_photo

                # Exactly one photo is primary whenever the specimen has
                # photographs. An explicit selection wins; otherwise retain
                # the previous main photo or fall back to the first remaining.
                if photo_by_key:
                    if primary_photo_key not in photo_by_key:
                        primary_photo_key = next(
                            (
                                key for key, photo in photo_by_key.items()
                                if photo.is_primary
                            ),
                            next(iter(photo_by_key)),
                        )
                    for key, photo in photo_by_key.items():
                        photo.is_primary = (key == primary_photo_key)

            # Remove files only after the database transaction has committed.
            # If unlinking fails, an orphan file is safer than a broken DB row.
            for deleted_path in deleted_photo_paths:
                remove_thumbnail(deleted_path)
                try:
                    deleted_path.unlink(missing_ok=True)
                except OSError:
                    pass

            return specimen.specimen_code
        except Exception:
            for created_path in created_photo_paths:
                remove_thumbnail(created_path)
                try:
                    created_path.unlink(missing_ok=True)
                except OSError:
                    pass
            raise


def get_map_locations():
    """Return grouped map points, country-only origins and unmapped specimens."""
    with SessionLocal() as session:
        specimens = session.scalars(
            select(Specimen)
            .options(selectinload(Specimen.locality))
            .order_by(Specimen.specimen_code)
        ).all()

        point_groups = {}
        country_groups = {}
        unmapped = []

        for specimen in specimens:
            locality = specimen.locality
            summary = {
                "id": specimen.id,
                "code": specimen.specimen_code,
                "name": specimen.mineral_name,
            }

            if locality is None:
                unmapped.append(summary)
                continue

            latitude = locality.latitude
            longitude = locality.longitude
            country = (locality.country or "").strip()
            region = (locality.region or "").strip()
            name = (locality.name or "").strip()
            if name.casefold() == "coordinates provided":
                name = ""
            level = locality.location_level or "unknown"

            valid_coordinates = False
            if latitude is not None and longitude is not None:
                try:
                    latitude = float(latitude)
                    longitude = float(longitude)
                    valid_coordinates = (
                        math.isfinite(latitude)
                        and math.isfinite(longitude)
                        and -90 <= latitude <= 90
                        and -180 <= longitude <= 180
                    )
                except (TypeError, ValueError):
                    valid_coordinates = False

            if valid_coordinates:
                key = (round(latitude, 5), round(longitude, 5))
                group = point_groups.setdefault(key, {
                    "latitude": latitude,
                    "longitude": longitude,
                    "accuracy_m": (
                        locality.coordinate_accuracy_m
                        if locality.coordinate_accuracy_m is not None
                        and locality.coordinate_accuracy_m > 0
                        else None
                    ),
                    "coordinate_source": locality.coordinate_source,
                    "name": name or region or country or "Mapped locality",
                    "country": country,
                    "region": region,
                    "location_level": level,
                    "specimens": [],
                })
                if not group["accuracy_m"] and locality.coordinate_accuracy_m:
                    group["accuracy_m"] = locality.coordinate_accuracy_m
                if not group["coordinate_source"] and locality.coordinate_source:
                    group["coordinate_source"] = locality.coordinate_source
                group["specimens"].append(summary)
            elif country:
                key = country.casefold()
                group = country_groups.setdefault(key, {
                    "country": country,
                    "localities": [],
                    "location_levels": [],
                    "specimens": [],
                })
                if level not in group["location_levels"]:
                    group["location_levels"].append(level)
                for known_name in (region, name):
                    if (
                        known_name
                        and known_name.casefold() != country.casefold()
                        and known_name not in group["localities"]
                    ):
                        group["localities"].append(known_name)
                group["specimens"].append(summary)
            else:
                unmapped.append(summary)

    points = sorted(
        point_groups.values(),
        key=lambda item: (item["country"].casefold(), item["name"].casefold()),
    )
    countries = sorted(
        country_groups.values(),
        key=lambda item: item["country"].casefold(),
    )
    mapped_count = (
        sum(len(item["specimens"]) for item in points)
        + sum(len(item["specimens"]) for item in countries)
    )
    return {
        "points": points,
        "countries": countries,
        "unmapped": unmapped,
        "mapped_specimen_count": mapped_count,
        "total_specimen_count": mapped_count + len(unmapped),
    }
