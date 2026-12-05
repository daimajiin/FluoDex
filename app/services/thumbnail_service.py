"""Small, offline thumbnails for specimen photographs.

Thumbnails are stored beside the original photo in a hidden `.thumbnails`
folder. Original image files are never modified.
"""

from pathlib import Path
import threading

from PySide6.QtCore import QObject, QSize, Qt, Signal
from PySide6.QtGui import QImage, QImageReader, QPainter, QColor

from sqlalchemy import select

from app.core.paths import SPECIMENS_DIR
from app.database.connection import SessionLocal
from app.database.models import Photo


MAX_THUMBNAIL_SIZE = 512
THUMBNAIL_QUALITY = 82
_thumbnail_migration_complete = False


def thumbnail_migration_complete():
    """Whether the background check for legacy previews has finished."""
    return _thumbnail_migration_complete


def thumbnail_path_for(original_path):
    """Return the deterministic thumbnail path for an original photo."""
    original = Path(original_path)
    return (
        original.parent
        / ".thumbnails"
        / f"{original.stem}.jpg"
    )


def create_thumbnail(original_path, force=False):
    """Create a small JPEG preview using Qt's scaled image reader."""
    original = Path(original_path)
    if not original.is_file():
        raise FileNotFoundError(original)

    thumbnail = thumbnail_path_for(original)
    if thumbnail.is_file() and not force:
        existing_reader = QImageReader(str(thumbnail))
        if existing_reader.canRead():
            return thumbnail

    reader = QImageReader(str(original))
    reader.setAutoTransform(True)

    source_size = reader.size()
    if source_size.isValid():
        scale = min(
            1.0,
            MAX_THUMBNAIL_SIZE / max(1, source_size.width()),
            MAX_THUMBNAIL_SIZE / max(1, source_size.height()),
        )
        target_size = QSize(
            max(1, round(source_size.width() * scale)),
            max(1, round(source_size.height() * scale)),
        )
        reader.setScaledSize(target_size)

    image = reader.read()
    if image.isNull():
        raise RuntimeError(
            f"Cannot create preview for {original.name}: "
            f"{reader.errorString()}"
        )

    # Some image plugins may ignore scaledSize. Enforce the limit afterwards.
    if (
        image.width() > MAX_THUMBNAIL_SIZE
        or image.height() > MAX_THUMBNAIL_SIZE
    ):
        image = image.scaled(
            QSize(MAX_THUMBNAIL_SIZE, MAX_THUMBNAIL_SIZE),
            Qt.AspectRatioMode.KeepAspectRatio,
            Qt.TransformationMode.SmoothTransformation,
        )

    # JPEG does not support alpha. Flatten transparent pixels onto white.
    if image.hasAlphaChannel():
        flattened = QImage(
            image.size(),
            QImage.Format.Format_RGB32,
        )
        flattened.fill(QColor("white"))
        painter = QPainter(flattened)
        painter.drawImage(0, 0, image)
        painter.end()
        image = flattened
    else:
        image = image.convertToFormat(QImage.Format.Format_RGB32)

    thumbnail.parent.mkdir(parents=True, exist_ok=True)
    if not image.save(str(thumbnail), "JPEG", THUMBNAIL_QUALITY):
        raise RuntimeError(
            f"Cannot save preview for {original.name}"
        )

    return thumbnail


def remove_thumbnail(original_path):
    """Remove a photo's thumbnail if it exists."""
    thumbnail = thumbnail_path_for(original_path)
    try:
        thumbnail.unlink(missing_ok=True)
        parent = thumbnail.parent
        if parent.exists() and not any(parent.iterdir()):
            parent.rmdir()
    except OSError:
        pass


def generate_missing_thumbnails():
    """Generate previews for all existing photos; return (created, failed)."""
    with SessionLocal() as session:
        relative_paths = session.scalars(
            select(Photo.relative_path)
        ).all()

    base = SPECIMENS_DIR.parent.resolve()
    created = 0
    failed = 0

    for relative_path in relative_paths:
        try:
            original = (base / relative_path).resolve()
            if not original.is_relative_to(base) or not original.is_file():
                failed += 1
                continue

            thumbnail = thumbnail_path_for(original)
            if thumbnail.is_file():
                preview_reader = QImageReader(str(thumbnail))
                if preview_reader.canRead():
                    continue

            create_thumbnail(original, force=True)
            created += 1
        except Exception:
            failed += 1

    return created, failed


class ThumbnailMigrationWorker(QObject):
    """Run the one-time thumbnail migration without blocking the UI."""

    completed = Signal(int, int)

    def __init__(self, parent=None):
        super().__init__(parent)
        self._thread = None

    def start(self):
        if self._thread is not None and self._thread.is_alive():
            return

        self._thread = threading.Thread(
            target=self._run,
            name="FluoDexThumbnailMigration",
            daemon=True,
        )
        self._thread.start()

    def _run(self):
        global _thumbnail_migration_complete
        try:
            created, failed = generate_missing_thumbnails()
        except Exception:
            created, failed = 0, 1
        finally:
            _thumbnail_migration_complete = True
        self.completed.emit(created, failed)
