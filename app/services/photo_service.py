import shutil
import uuid

from pathlib import Path

from app.core.paths import SPECIMENS_DIR
from app.services.thumbnail_service import (
    create_thumbnail,
    remove_thumbnail,
)


ALLOWED_EXTENSIONS = {
    ".jpg",
    ".jpeg",
    ".png",
    ".tif",
    ".tiff",
    ".webp",
}


def import_photo(
    specimen_code: str,
    source_path: str,
    photo_type: str,
    wavelength_nm: int | None = None,
    description: str | None = None,
):
    source = Path(source_path)

    if not source.is_file():
        raise FileNotFoundError(source)

    if source.suffix.lower() not in ALLOWED_EXTENSIONS:
        raise ValueError("Unsupported image format")

    destination_dir = (
        SPECIMENS_DIR
        / specimen_code
        / "photos"
    )

    destination_dir.mkdir(
        parents=True,
        exist_ok=True,
    )

    filename = f"{uuid.uuid4().hex}{source.suffix.lower()}"
    destination = destination_dir / filename

    try:
        shutil.copy2(source, destination)
        create_thumbnail(destination)
    except Exception:
        remove_thumbnail(destination)
        destination.unlink(missing_ok=True)
        raise

    relative_path = destination.relative_to(
        SPECIMENS_DIR.parent
    )

    return {
        "relative_path": str(relative_path),
        "photo_type": photo_type,
        "wavelength_nm": wavelength_nm,
        "description": description,
    }

