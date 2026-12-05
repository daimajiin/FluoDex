from pathlib import Path

from sqlalchemy import select
from sqlalchemy.orm import selectinload

from app.database.connection import SessionLocal
from app.database.models import (
    Specimen, Photo, Fluorescence,
    SecondaryMineral, AdditionalName
)
from app.core.paths import SPECIMENS_DIR
from app.services.thumbnail_service import thumbnail_path_for




def format_origin_display(locality):
    """Build the compact card location from locality, region and country."""
    if locality is None:
        return None

    country = (locality.country or "").strip()
    region = (locality.region or "").strip()
    locality_name = (locality.name or "").strip()

    parts = []
    seen = set()

    for value in (locality_name, region, country):
        if not value:
            continue

        normalized = value.casefold()
        if normalized in {"coordinates provided", "unknown"} or normalized in seen:
            continue

        parts.append(value)
        seen.add(normalized)

    return " · ".join(parts) or None


def resolve_photo_path(relative_path):
    """Resolve a database photo path safely."""

    base = SPECIMENS_DIR.parent.resolve()
    path = (base / relative_path).resolve()

    if not path.is_relative_to(base):
        raise ValueError("Invalid photo path")

    return path


def get_collection_data():
    """Return collection records as detached dictionaries."""

    with SessionLocal() as session:
        specimens = session.scalars(
            select(Specimen)
            .options(selectinload(Specimen.locality))
            .order_by(Specimen.id.desc())
        ).all()

        result = []

        for specimen in specimens:
            photos = session.scalars(
                select(Photo)
                .where(Photo.specimen_id == specimen.id)
                .order_by(Photo.is_primary.desc(), Photo.id.asc())
            ).all()

            secondary_minerals = session.scalars(
                select(SecondaryMineral)
                .where(SecondaryMineral.specimen_id == specimen.id)
                .order_by(SecondaryMineral.id)
            ).all()

            additional_names = session.scalars(
                select(AdditionalName)
                .where(AdditionalName.specimen_id == specimen.id)
                .order_by(AdditionalName.id)
            ).all()

            reactions = session.scalars(
                select(Fluorescence)
                .where(
                    Fluorescence.specimen_id == specimen.id
                )
                .order_by(Fluorescence.wavelength_nm)
            ).all()

            locality = specimen.locality
            origin_display = format_origin_display(locality)

            photo_data = []

            for photo in photos:
                try:
                    path = resolve_photo_path(
                        photo.relative_path
                    )

                    if path.is_file():
                        thumbnail_path = thumbnail_path_for(path)
                        photo_data.append({
                            "id": photo.id,
                            "path": str(path),
                            "thumbnail_path": str(thumbnail_path),
                            "type": photo.photo_type,
                            "wavelength": photo.wavelength_nm,
                            "description": photo.description,
                            "is_primary": photo.is_primary,
                        })
                except (ValueError, OSError):
                    continue

            result.append({
                "id": specimen.id,
                "code": specimen.specimen_code,
                "name": specimen.mineral_name,
                "variety": specimen.variety,
                "formula": specimen.chemical_formula,
                "radioactivity_level": specimen.radioactivity_level or 0,
                "toxicity_level": specimen.toxicity_level or 0,
                "hygroscopic": bool(specimen.hygroscopic),
                "secondary_minerals": [
                    item.name for item in secondary_minerals
                ],
                "additional_names": [
                    item.name for item in additional_names
                ],
                "locality": (
                    locality.name
                    if locality and locality.name and locality.name.strip().casefold() not in {
                        (locality.country or "").strip().casefold(),
                        (locality.region or "").strip().casefold(),
                        "coordinates provided",
                        "unknown",
                    }
                    else None
                ),
                "origin_display": origin_display,
                "country": locality.country if locality else None,
                "region": locality.region if locality else None,
                "location_level": locality.location_level if locality else "unknown",
                "latitude": locality.latitude if locality else None,
                "longitude": locality.longitude if locality else None,
                "coordinate_accuracy_m": (
                    locality.coordinate_accuracy_m if locality else None
                ),
                "coordinate_source": (
                    locality.coordinate_source if locality else None
                ),
                "weight": specimen.weight_grams,
                "length": specimen.length_mm,
                "width": specimen.width_mm,
                "height": specimen.height_mm,
                "description": specimen.description,
                "acquisition_date": specimen.acquisition_date,
                "acquisition_source": specimen.acquisition_source,
                "purchase_price": specimen.purchase_price,
                "purchase_currency": specimen.purchase_currency,
                "photos": photo_data,
                "reactions": [
                    {
                        "wavelength": item.wavelength_nm,
                        "uv_type": item.uv_type,
                        "color": item.emission_color,
                        "intensity": item.intensity,
                        "phosphorescence": item.phosphorescence,
                        "duration": item.phosphorescence_duration,
                        "notes": item.notes,
                    }
                    for item in reactions
                ],
            })

        return result


def get_specimen_details(specimen_id):
    """Get one specimen by its database ID."""

    for specimen in get_collection_data():
        if specimen["id"] == specimen_id:
            return specimen

    return None
