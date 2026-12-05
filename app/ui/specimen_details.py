from PySide6.QtWidgets import (
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QFrame,
    QScrollArea,
    QSizePolicy,
    QMessageBox,
)
from PySide6.QtGui import QPixmap, QDesktopServices, QImageReader
from PySide6.QtCore import Qt, Signal, QUrl, QSize
from pathlib import Path

from app.core.paths import SPECIMENS_DIR
from app.ui.specimen_indicators import (
    specimen_name_html,
    specimen_indicators_tooltip,
)


class PhotoCanvas(QWidget):
    previous_requested = Signal()
    next_requested = Signal()

    def __init__(self):
        super().__init__()
        self.setObjectName("PhotoCanvas")
        self.setMinimumSize(420, 440)
        self.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Expanding,
        )
        self.original_pixmap = QPixmap()

        self.image_label = QLabel("No photograph", self)
        self.image_label.setObjectName("DetailImage")
        self.image_label.setAlignment(Qt.AlignmentFlag.AlignCenter)

        self.wavelength_badge = QLabel("Not specified", self)
        self.wavelength_badge.setObjectName("PhotoOverlayBadge")
        self.wavelength_badge.setAlignment(Qt.AlignmentFlag.AlignCenter)

        self.position_badge = QLabel("0 / 0", self)
        self.position_badge.setObjectName("PhotoOverlayBadge")
        self.position_badge.setAlignment(Qt.AlignmentFlag.AlignCenter)

        self.previous_button = QPushButton("‹", self)
        self.previous_button.setObjectName("PhotoOverlayArrow")
        self.previous_button.setToolTip("Previous photograph")
        self.previous_button.clicked.connect(self.previous_requested.emit)

        self.next_button = QPushButton("›", self)
        self.next_button.setObjectName("PhotoOverlayArrow")
        self.next_button.setToolTip("Next photograph")
        self.next_button.clicked.connect(self.next_requested.emit)

    def set_photo(self, pixmap, wavelength, position, total):
        self.original_pixmap = pixmap
        self.image_label.setText(
            "" if not pixmap.isNull() else "Image unavailable"
        )
        self.wavelength_badge.setText(wavelength)
        self.position_badge.setText(f"{position} / {total}")
        # Navigation is cyclic; both directions stay available when there
        # is more than one photograph.
        self.previous_button.setEnabled(total > 1)
        self.next_button.setEnabled(total > 1)
        self._update_pixmap()
        self._layout_overlays()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self._layout_overlays()
        self._update_pixmap()

    def _layout_overlays(self):
        width, height = self.width(), self.height()
        self.image_label.setGeometry(0, 0, width, height)

        self.wavelength_badge.adjustSize()
        self.position_badge.adjustSize()

        wavelength_width = max(
            94, self.wavelength_badge.sizeHint().width() + 22
        )
        position_width = self.position_badge.sizeHint().width() + 22

        self.wavelength_badge.setGeometry(
            14, 14, wavelength_width, 32
        )
        self.position_badge.setGeometry(
            width - position_width - 14, 14, position_width, 32
        )

        arrow_y = max(0, (height - 48) // 2)
        self.previous_button.setGeometry(12, arrow_y, 44, 48)
        self.next_button.setGeometry(width - 56, arrow_y, 44, 48)

    def _update_pixmap(self):
        if self.original_pixmap.isNull():
            self.image_label.setPixmap(QPixmap())
            return

        self.image_label.setPixmap(
            self.original_pixmap.scaled(
                self.image_label.size(),
                Qt.AspectRatioMode.KeepAspectRatio,
                Qt.TransformationMode.SmoothTransformation,
            )
        )


def format_wavelength(value):
    number = float(value)
    return str(int(number)) if number.is_integer() else f"{number:g}"


class SpecimenDetails(QWidget):
    back_requested = Signal()
    edit_requested = Signal(int)
    delete_requested = Signal(int)
    map_requested = Signal(int)

    def __init__(self):
        super().__init__()
        self.setObjectName("SpecimenDetailsPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)

        self.specimen = None
        self.current_photos = []
        self.current_photo_index = -1
        self.photo_folder = None

        root = QVBoxLayout(self)
        root.setContentsMargins(24, 18, 24, 18)
        root.setSpacing(10)

        header = QHBoxLayout()
        header.setSpacing(12)

        back = QPushButton("← Back")
        back.setObjectName("FormSecondaryButton")
        back.clicked.connect(self.back_requested.emit)

        self.title = QLabel("Specimen")
        self.title.setObjectName("PageTitle")

        header.addWidget(back)
        header.addWidget(self.title)
        header.addStretch()

        self.open_folder_button = QPushButton("Open photo folder")
        self.open_folder_button.setObjectName("FormSecondaryButton")
        self.open_folder_button.setToolTip(
            "Open this specimen's photo folder in the operating system"
        )
        self.open_folder_button.clicked.connect(self.open_photo_folder)
        header.addWidget(self.open_folder_button)

        self.map_button = QPushButton("Show on map")
        self.map_button.setObjectName("FormSecondaryButton")
        self.map_button.setToolTip(
            "Open the offline map and highlight this specimen's origin"
        )
        self.map_button.clicked.connect(self.request_map)
        header.addWidget(self.map_button)

        self.edit_button = QPushButton("Edit specimen")
        self.edit_button.setObjectName("PrimaryButton")
        self.edit_button.clicked.connect(self.request_edit)
        header.addWidget(self.edit_button)

        self.delete_button = QPushButton("Delete specimen")
        self.delete_button.setObjectName("SpecimenDeleteButton")
        self.delete_button.clicked.connect(self.request_delete)
        header.addWidget(self.delete_button)

        root.addLayout(header)

        self.scroll = QScrollArea()
        self.scroll.setObjectName("DetailScroll")
        self.scroll.setWidgetResizable(True)
        self.scroll.setFrameShape(QFrame.Shape.NoFrame)
        self.scroll.setHorizontalScrollBarPolicy(
            Qt.ScrollBarPolicy.ScrollBarAlwaysOff
        )
        self.scroll.viewport().setObjectName("DetailViewport")

        content = QWidget()
        content.setObjectName("DetailContent")
        content.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)

        layout = QVBoxLayout(content)
        layout.setContentsMargins(2, 4, 10, 10)
        layout.setSpacing(10)

        # The photograph is the main focus of the specimen record.
        top = QHBoxLayout()
        top.setSpacing(12)

        self.image = PhotoCanvas()
        self.image.previous_requested.connect(self.show_previous_photo)
        self.image.next_requested.connect(self.show_next_photo)
        top.addWidget(self.image, 5)

        info = QFrame()
        info.setObjectName("Card")
        info.setMinimumWidth(220)
        info.setMaximumWidth(380)
        info.setSizePolicy(
            QSizePolicy.Policy.Preferred,
            QSizePolicy.Policy.Expanding,
        )

        self.info_layout = QVBoxLayout(info)
        self.info_layout.setContentsMargins(14, 14, 14, 14)
        self.info_layout.setSpacing(7)

        info_title = QLabel("SPECIMEN INFORMATION")
        info_title.setObjectName("DetailSectionTitle")
        self.info_layout.addWidget(info_title)

        top.addWidget(info, 2)
        layout.addLayout(top)

        # Fluorescence observations.
        reactions_card = self.create_section_card(
            "Fluorescence observations"
        )
        self.reactions_layout = QVBoxLayout()
        self.reactions_layout.setSpacing(5)
        reactions_card.layout().addLayout(self.reactions_layout)
        layout.addWidget(reactions_card)

        # Description.
        description_card = self.create_section_card("Description")
        self.description = QLabel()
        self.description.setObjectName("DetailDescription")
        self.description.setWordWrap(True)
        description_card.layout().addWidget(self.description)
        layout.addWidget(description_card)

        self.scroll.setWidget(content)
        root.addWidget(self.scroll, 1)

    @staticmethod
    def create_section_card(title):
        card = QFrame()
        card.setObjectName("DetailSectionCard")

        section_layout = QVBoxLayout(card)
        section_layout.setContentsMargins(13, 10, 13, 11)
        section_layout.setSpacing(6)

        heading = QLabel(title)
        heading.setObjectName("DetailSectionTitle")
        section_layout.addWidget(heading)

        return card

    def set_specimen(self, specimen):
        self.specimen = specimen
        self.title.setText(specimen["name"])

        has_coordinates = (
            specimen.get("latitude") is not None
            and specimen.get("longitude") is not None
        )
        has_country = bool((specimen.get("country") or "").strip())
        self.map_button.setEnabled(has_coordinates or has_country)
        if has_coordinates or has_country:
            self.map_button.setToolTip(
                "Open the offline map and highlight this specimen's origin"
            )
        else:
            self.map_button.setToolTip(
                "No country or coordinates are recorded for this specimen"
            )

        self.clear_layout(self.info_layout)
        info_title = QLabel("SPECIMEN INFORMATION")
        info_title.setObjectName("DetailSectionTitle")
        self.info_layout.addWidget(info_title)

        primary_mineral = QLabel()
        primary_mineral.setObjectName("DetailPrimaryMineral")
        primary_mineral.setTextFormat(Qt.TextFormat.RichText)
        primary_mineral.setText(specimen_name_html(specimen))
        primary_mineral.setWordWrap(True)
        indicators_tooltip = specimen_indicators_tooltip(specimen)
        primary_mineral.setToolTip(
            (specimen.get("name") or "Unnamed specimen")
            + (f"\\n{indicators_tooltip}" if indicators_tooltip else "")
        )
        self.info_layout.addWidget(primary_mineral)

        additional_names = specimen.get("additional_names", [])
        if additional_names:
            additional_heading = QLabel("ADDITIONAL NAMES")
            additional_heading.setObjectName("DetailHighlightLabel")
            self.info_layout.addWidget(additional_heading)

            additional_value = QLabel(" · ".join(additional_names))
            additional_value.setObjectName("DetailAdditionalNames")
            additional_value.setWordWrap(True)
            self.info_layout.addWidget(additional_value)

        secondary_minerals = specimen.get("secondary_minerals", [])
        if secondary_minerals:
            secondary_heading = QLabel("SECONDARY MINERALS")
            secondary_heading.setObjectName("DetailHighlightLabel")
            self.info_layout.addWidget(secondary_heading)

            secondary_value = QLabel(" · ".join(secondary_minerals))
            secondary_value.setObjectName("DetailSecondaryMinerals")
            secondary_value.setWordWrap(True)
            self.info_layout.addWidget(secondary_value)

        self.add_info("Specimen ID", specimen.get("code"))
        self.add_info("Variety", specimen.get("variety"))
        self.add_info("Formula", specimen.get("formula"))
        locality_value = specimen.get("locality")
        if locality_value and locality_value != "Unknown":
            self.add_info("Locality", locality_value)
        self.add_info("Country", specimen.get("country"))
        self.add_info("Region", specimen.get("region"))

        latitude = specimen.get("latitude")
        longitude = specimen.get("longitude")
        if latitude is not None and longitude is not None:
            self.add_info(
                "Coordinates",
                f"{latitude:.6f}, {longitude:.6f}",
            )
        if specimen.get("coordinate_accuracy_m"):
            self.add_info(
                "Coordinate accuracy",
                f"±{specimen['coordinate_accuracy_m']:g} m",
            )
        if specimen.get("coordinate_source"):
            self.add_info(
                "Coordinate source",
                specimen["coordinate_source"],
            )

        self.add_info(
            "Weight",
            self.format_value(specimen.get("weight"), "g")
            if specimen.get("weight") is not None else None
        )

        dimensions = [
            specimen.get("length"),
            specimen.get("width"),
            specimen.get("height"),
        ]
        if any(value is not None for value in dimensions):
            self.add_info(
                "Dimensions",
                " × ".join(
                    self.format_value(value, "mm")
                    for value in dimensions
                )
            )

        self.description.setText(
            specimen.get("description") or "No description."
        )

        self.current_photos = specimen.get("photos", [])
        self.current_photo_index = 0 if self.current_photos else -1
        self.show_photo(self.current_photo_index)

        # Photos are stored under specimens/<specimen-code>/photos.
        # Prefer the directory containing the actual stored image when
        # available, and fall back to the specimen's standard photo folder.
        if self.current_photos:
            self.photo_folder = Path(
                self.current_photos[0]["path"]
            ).resolve().parent
        else:
            self.photo_folder = (
                SPECIMENS_DIR / str(specimen.get("code") or "") / "photos"
            )
        folder_available = bool(
            self.photo_folder and self.photo_folder.is_dir()
        )
        self.open_folder_button.setEnabled(folder_available)
        self.open_folder_button.setToolTip(
            str(self.photo_folder)
            if folder_available
            else "The photo folder for this specimen does not exist"
        )

        self.clear_layout(self.reactions_layout)
        reactions = specimen.get("reactions", [])

        if not reactions:
            empty = QLabel("No UV observations registered.")
            empty.setObjectName("DetailEmpty")
            self.reactions_layout.addWidget(empty)
        else:
            for reaction in reactions:
                row = QFrame()
                row.setObjectName("ActivityRow")

                row_layout = QHBoxLayout(row)
                row_layout.setContentsMargins(12, 9, 12, 9)
                row_layout.setSpacing(14)

                wavelength = QLabel(
                    f"{format_wavelength(reaction['wavelength'])} nm"
                )
                wavelength.setObjectName("SpecimenCode")
                wavelength.setMinimumWidth(72)

                details = QLabel(
                    f"{reaction['uv_type']}  ·  "
                    f"{reaction['color'] or 'Color not specified'}  ·  "
                    f"{reaction['intensity'] or 'Intensity unknown'}"
                )
                details.setWordWrap(True)
                details.setObjectName("Subtitle")

                row_layout.addWidget(wavelength)
                row_layout.addWidget(details, 1)
                self.reactions_layout.addWidget(row)

    def request_edit(self):
        if self.specimen:
            self.edit_requested.emit(self.specimen["id"])

    def request_map(self):
        if self.specimen:
            self.map_requested.emit(self.specimen["id"])

    def request_delete(self):
        if self.specimen:
            self.delete_requested.emit(self.specimen["id"])

    def open_photo_folder(self):
        folder = self.photo_folder
        if folder is None or not folder.is_dir():
            QMessageBox.information(
                self,
                "Photo folder unavailable",
                "The photo folder for this specimen could not be found.",
            )
            return

        opened = QDesktopServices.openUrl(
            QUrl.fromLocalFile(str(folder.resolve()))
        )
        if not opened:
            QMessageBox.warning(
                self,
                "Could not open folder",
                "The operating system could not open this photo folder.",
            )

    def add_info(self, title, value):
        if value is None:
            return

        row = QFrame()
        row.setObjectName("DetailInfoRow")
        row_layout = QHBoxLayout(row)
        row_layout.setContentsMargins(0, 1, 0, 1)
        row_layout.setSpacing(7)

        label = QLabel(title.upper())
        label.setObjectName("DetailInfoLabel")
        label.setMinimumWidth(72)
        label.setMaximumWidth(92)
        label.setAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop
        )
        label.setWordWrap(True)

        text = QLabel(str(value))
        text.setObjectName("DetailInfoValue")
        text.setWordWrap(True)
        text.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Preferred,
        )

        row_layout.addWidget(label)
        row_layout.addWidget(text, 1)
        self.info_layout.addWidget(row)

    def show_photo(self, index):
        if (
            not self.current_photos
            or index < 0
            or index >= len(self.current_photos)
        ):
            self.current_photo_index = -1
            self.image.set_photo(QPixmap(), "Not specified", 0, 0)
            return

        self.current_photo_index = index
        photo = self.current_photos[index]

        # The detail viewer uses the original file, but decodes it at a
        # screen-sized resolution rather than allocating the full camera
        # image (which can be tens of megapixels).
        reader = QImageReader(photo["path"])
        reader.setAutoTransform(True)
        source_size = reader.size()
        if source_size.isValid():
            max_display_size = 2400
            scale = min(
                1.0,
                max_display_size / max(1, source_size.width()),
                max_display_size / max(1, source_size.height()),
            )
            if scale < 1.0:
                reader.setScaledSize(QSize(
                    max(1, round(source_size.width() * scale)),
                    max(1, round(source_size.height() * scale)),
                ))
        image = reader.read()
        pixmap = (
            QPixmap.fromImage(image)
            if not image.isNull()
            else QPixmap()
        )

        self.image.set_photo(
            pixmap,
            self.photo_display_label(photo),
            index + 1,
            len(self.current_photos),
        )

    @staticmethod
    def photo_display_label(photo):
        wavelength = photo.get("wavelength")
        if wavelength is not None:
            return f"{format_wavelength(wavelength)} nm"
        if photo.get("type") == "normal":
            return "Normal"
        return "Not specified"

    def show_previous_photo(self):
        if self.current_photos:
            self.show_photo(
                (self.current_photo_index - 1) % len(self.current_photos)
            )

    def show_next_photo(self):
        if self.current_photos:
            self.show_photo(
                (self.current_photo_index + 1) % len(self.current_photos)
            )

    @staticmethod
    def clear_layout(layout):
        while layout.count():
            item = layout.takeAt(0)
            widget = item.widget()
            if widget:
                widget.deleteLater()

    @staticmethod
    def format_value(value, unit):
        if value is None:
            return "—"
        return f"{value:g} {unit}"
