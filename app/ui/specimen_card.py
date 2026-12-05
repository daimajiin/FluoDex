from PySide6.QtWidgets import (
    QFrame,
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QSizePolicy,
    QLayout,
)
import os

from PySide6.QtGui import QPixmap
from PySide6.QtCore import Qt, Signal

from app.services.thumbnail_service import thumbnail_migration_complete
from app.ui.specimen_indicators import (
    specimen_name_html,
    specimen_indicators_tooltip,
)

NORMAL_FILTER = "__photo_type_normal__"
UNSPECIFIED_FILTER = "__photo_type_not_specified__"


def format_wavelength(value):
    number = float(value)
    return str(int(number)) if number.is_integer() else f"{number:g}"


def format_photo_labels(photos):
    """Return all distinct photo wavelength/type labels in display order."""
    labels = set()
    for item in photos:
        wavelength = item.get("wavelength")
        if wavelength is not None:
            labels.add(f"{format_wavelength(wavelength)} nm")
        elif item.get("type") == "normal":
            labels.add("Normal")
        else:
            labels.add("Not specified")

    return " · ".join(sorted(
        labels,
        key=lambda label: (
            (0, float(label.split()[0]))
            if label.endswith(" nm")
            else (1 if label == "Normal" else 2, 0)
        )
    ))


class SpecimenCard(QFrame):
    clicked = Signal(int)

    def __init__(self, specimen, wavelength_filter=None):
        super().__init__()

        self.specimen = specimen
        self.wavelength_filter = wavelength_filter
        self.setObjectName("SpecimenCard")
        self.setFixedWidth(245)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

        layout = QVBoxLayout(self)
        layout.setContentsMargins(10, 10, 10, 12)
        layout.setSpacing(7)
        layout.setAlignment(Qt.AlignmentFlag.AlignTop)
        layout.setSizeConstraint(QLayout.SizeConstraint.SetMinimumSize)

        # Keep the photograph and mineral title in one fixed-height block.
        # Metadata (especially multi-line locality text) is laid out only
        # after this block and cannot move the title up over the photograph.
        visual_header = QWidget()
        visual_header.setFixedSize(223, 211)
        visual_header.setSizePolicy(
            QSizePolicy.Policy.Fixed,
            QSizePolicy.Policy.Fixed,
        )
        visual_layout = QVBoxLayout(visual_header)
        visual_layout.setContentsMargins(0, 0, 0, 0)
        visual_layout.setSpacing(8)
        visual_layout.setAlignment(Qt.AlignmentFlag.AlignTop)

        self.image = QLabel()
        self.image.setFixedSize(223, 165)
        self.image.setSizePolicy(
            QSizePolicy.Policy.Fixed,
            QSizePolicy.Policy.Fixed,
        )
        self.image.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.image.setObjectName("SpecimenImage")
        self.image.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
        )
        self.load_image()
        visual_layout.addWidget(
            self.image,
            alignment=Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop,
        )

        name = QLabel()
        name.setObjectName("SpecimenName")
        name.setTextFormat(Qt.TextFormat.RichText)
        name.setText(specimen_name_html(specimen))
        name.setWordWrap(True)
        name.setFixedSize(223, 38)
        name.setSizePolicy(
            QSizePolicy.Policy.Fixed,
            QSizePolicy.Policy.Fixed,
        )
        name.setAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop
        )
        name.setContentsMargins(0, 0, 0, 0)
        tooltip = specimen_indicators_tooltip(specimen)
        name.setToolTip(
            (specimen.get("name") or "Unnamed specimen")
            + (f"\\n{tooltip}" if tooltip else "")
        )
        name.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
        )
        visual_layout.addWidget(
            name,
            alignment=Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop,
        )
        layout.addWidget(
            visual_header,
            alignment=Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop,
        )

        secondary = specimen.get("secondary_minerals", [])
        secondary_text = "Also: " + " · ".join(secondary) if secondary else ""
        if secondary_text:
            minerals_label = QLabel(secondary_text)
            minerals_label.setObjectName("Subtitle")
            minerals_label.setWordWrap(True)
            minerals_label.setSizePolicy(
                QSizePolicy.Policy.Expanding,
                QSizePolicy.Policy.Minimum,
            )
            minerals_label.setToolTip(secondary_text)
            minerals_label.setAttribute(
                Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
            )
            layout.addWidget(minerals_label)

        code = QLabel(specimen.get("code") or "")
        code.setObjectName("SpecimenCode")
        code.setFixedHeight(18)
        code.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
        )
        layout.addWidget(code)

        origin_display = specimen.get("origin_display")
        locality = QLabel(f"⌖  {origin_display}" if origin_display else "")
        locality.setObjectName("Subtitle")
        locality.setWordWrap(True)
        locality.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Minimum,
        )
        locality.setToolTip(origin_display or "")
        locality.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
        )
        if origin_display:
            layout.addWidget(locality)

        # Photo count has its own row. Wavelengths use a separate wrapping
        # label so a specimen with many UV bands never loses the last values.
        matching_photos = self.get_visible_photos()
        photos_row = QHBoxLayout()
        photos_row.setSpacing(6)

        photos = QLabel(f"▧  {len(matching_photos)} photos")
        photos.setObjectName("Subtitle")
        photos.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
        )
        photos_row.addWidget(photos)
        photos_row.addStretch()
        layout.addLayout(photos_row)

        wavelength_text = format_photo_labels(specimen.get("photos", []))
        wavelength_label = QLabel(wavelength_text or "No photographs")
        wavelength_label.setObjectName("Subtitle")
        wavelength_label.setWordWrap(True)
        wavelength_label.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Minimum,
        )
        wavelength_label.setAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop
        )
        wavelength_label.setToolTip(wavelength_text)
        wavelength_label.setAttribute(
            Qt.WidgetAttribute.WA_TransparentForMouseEvents, True
        )
        layout.addWidget(wavelength_label)

    def get_visible_photos(self):
        photos = self.specimen["photos"]
        if self.wavelength_filter is None:
            return sorted(
                photos,
                key=lambda photo: (
                    not bool(photo.get("is_primary")),
                    photo.get("id") or 0,
                ),
            )
        if self.wavelength_filter == NORMAL_FILTER:
            return [
                photo for photo in photos
                if photo.get("type") == "normal"
            ]
        if self.wavelength_filter == UNSPECIFIED_FILTER:
            return [
                photo for photo in photos
                if photo.get("wavelength") is None
                and photo.get("type") != "normal"
            ]
        return [
            photo for photo in photos
            if photo.get("wavelength") == self.wavelength_filter
        ]

    def load_image(self):
        photos = self.get_visible_photos()

        if not photos:
            self.image.setText("✦\\nNo photograph")
            return

        photo = photos[0]
        thumbnail_path = photo.get("thumbnail_path")
        if not thumbnail_path or not os.path.isfile(thumbnail_path):
            self.image.setText(
                "Preview unavailable"
                if thumbnail_migration_complete()
                else "Preparing previews…"
            )
            return

        # Gallery cards always load the small preview, never the original.
        pixmap = QPixmap(thumbnail_path)

        if pixmap.isNull():
            self.image.setText("Preview unavailable")
            return

        self.image.setPixmap(
            pixmap.scaled(
                self.image.size(),
                Qt.AspectRatioMode.KeepAspectRatioByExpanding,
                Qt.TransformationMode.SmoothTransformation,
            )
        )

    def open_details(self):
        self.clicked.emit(self.specimen["id"])

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self.open_details()

        super().mousePressEvent(event)
