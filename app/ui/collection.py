
from PySide6.QtWidgets import (
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLineEdit,
    QLabel,
    QScrollArea,
    QGridLayout,
    QComboBox,
)
from PySide6.QtCore import Signal, Qt, QEvent

from app.services.photo_repository import get_collection_data
from app.ui.specimen_card import SpecimenCard


NORMAL_FILTER = "__photo_type_normal__"
UNSPECIFIED_FILTER = "__photo_type_not_specified__"


def format_wavelength(value):
    number = float(value)
    return str(int(number)) if number.is_integer() else f"{number:g}"


class CollectionPage(QWidget):
    specimen_selected = Signal(int)

    def __init__(self):
        super().__init__()
        self.setObjectName("CollectionPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)

        self.specimens = []
        self.cards = []
        self.empty_label = None
        self._grid_columns = 0
        self.selected_wavelength = None

        root = QVBoxLayout(self)
        root.setContentsMargins(30, 25, 30, 25)
        root.setSpacing(18)

        header = QHBoxLayout()

        title = QLabel("Collection")
        title.setObjectName("PageTitle")

        self.search = QLineEdit()
        self.search.setPlaceholderText(
            "Search minerals, IDs, localities..."
        )
        self.search.setMaximumWidth(340)
        self.search.textChanged.connect(self.render_cards)

        self.wavelength_filter = QComboBox()
        self.wavelength_filter.setMinimumWidth(150)
        self.wavelength_filter.currentIndexChanged.connect(
            self.on_wavelength_changed
        )

        header.addWidget(title)
        header.addStretch()
        header.addWidget(QLabel("Photo type / wavelength:"))
        header.addWidget(self.wavelength_filter)
        header.addWidget(self.search)

        root.addLayout(header)

        self.subtitle = QLabel("Your mineral collection")
        self.subtitle.setObjectName("Subtitle")
        root.addWidget(self.subtitle)

        self.scroll = QScrollArea()
        self.scroll.setWidgetResizable(True)
        self.scroll.setObjectName("GalleryScroll")
        self.scroll.viewport().setObjectName("GalleryViewport")
        self.scroll.viewport().installEventFilter(self)

        self.container = QWidget()
        self.container.setObjectName("GalleryContainer")
        self.grid = QGridLayout(self.container)
        self.grid.setContentsMargins(5, 5, 5, 5)
        self.grid.setHorizontalSpacing(12)
        self.grid.setVerticalSpacing(14)
        self.grid.setAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop
        )

        self.scroll.setWidget(self.container)
        root.addWidget(self.scroll, 1)

        self.refresh()

    def refresh(self):
        self.specimens = get_collection_data()

        previous = self.selected_wavelength
        photos = [
            photo
            for specimen in self.specimens
            for photo in specimen.get("photos", [])
        ]
        wavelengths = sorted({
            photo.get("wavelength")
            for photo in photos
            if photo.get("wavelength") is not None
        })

        self.wavelength_filter.blockSignals(True)
        self.wavelength_filter.clear()
        self.wavelength_filter.addItem("All photos", None)

        if any(photo.get("type") == "normal" for photo in photos):
            self.wavelength_filter.addItem("Normal", NORMAL_FILTER)

        if any(
            photo.get("wavelength") is None
            and photo.get("type") != "normal"
            for photo in photos
        ):
            self.wavelength_filter.addItem(
                "Not specified", UNSPECIFIED_FILTER
            )

        for wavelength in wavelengths:
            self.wavelength_filter.addItem(
                f"{format_wavelength(wavelength)} nm", wavelength
            )

        selected_index = self.wavelength_filter.findData(previous)
        self.wavelength_filter.setCurrentIndex(
            selected_index if selected_index >= 0 else 0
        )
        self.selected_wavelength = self.wavelength_filter.currentData()
        self.wavelength_filter.blockSignals(False)
        self.render_cards()

    def on_wavelength_changed(self, index):
        self.selected_wavelength = self.wavelength_filter.currentData()
        self.render_cards()

    def eventFilter(self, watched, event):
        if watched is self.scroll.viewport() and event.type() == QEvent.Type.Resize:
            self.reflow_cards()
        return super().eventFilter(watched, event)

    def reflow_cards(self):
        """Arrange cards into as many columns as fit in the gallery viewport."""
        if not hasattr(self, "grid") or not self.cards:
            return

        # Use the actual fixed card width, not its sizeHint: labels and layouts
        # can make sizeHint wider than the visible card and waste a whole column.
        card_width = self.cards[0].minimumWidth() or 245
        horizontal_gap = self.grid.horizontalSpacing()
        margins = self.grid.contentsMargins()
        available_width = max(
            1,
            self.scroll.viewport().width() - margins.left() - margins.right(),
        )
        columns = max(
            1,
            (available_width + horizontal_gap) // (card_width + horizontal_gap),
        )

        while self.grid.count():
            self.grid.takeAt(0)

        for index, card in enumerate(self.cards):
            row = index // columns
            column = index % columns
            self.grid.addWidget(
                card,
                row,
                column,
                Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignTop,
            )

        # Do not stretch columns to fill the viewport: keep cards grouped
        # with a consistent, compact gap and leave any spare space at the end.
        for column in range(max(self._grid_columns, columns)):
            self.grid.setColumnStretch(column, 0)
        self._grid_columns = columns

    def render_cards(self):
        while self.grid.count():
            item = self.grid.takeAt(0)
            widget = item.widget()
            if widget:
                widget.deleteLater()

        self.cards = []
        self.empty_label = None

        query = self.search.text().strip().lower()

        filtered = [
            specimen
            for specimen in self.specimens
            if (
                self.selected_wavelength is None
                or any(
                    (
                        photo.get("type") == "normal"
                        if self.selected_wavelength == NORMAL_FILTER
                        else (
                            photo.get("wavelength") is None
                            and photo.get("type") != "normal"
                            if self.selected_wavelength == UNSPECIFIED_FILTER
                            else photo.get("wavelength") == self.selected_wavelength
                        )
                    )
                    for photo in specimen.get("photos", [])
                )
            )
            and (
                not query or any(
                    query in str(value or "").lower()
                    for value in [
                        specimen["name"],
                        specimen["code"],
                        specimen["formula"],
                        " ".join(specimen.get("secondary_minerals", [])),
                        " ".join(specimen.get("additional_names", [])),
                        specimen["locality"],
                        specimen["country"],
                        specimen["region"],
                    ]
                )
            )
        ]

        for specimen in filtered:
            card = SpecimenCard(
                specimen, wavelength_filter=self.selected_wavelength
            )
            card.clicked.connect(self.specimen_selected.emit)
            self.cards.append(card)

        if self.selected_wavelength is None:
            subtitle = f"{len(filtered)} specimens in collection"
        elif self.selected_wavelength == NORMAL_FILTER:
            subtitle = f"{len(filtered)} specimens with Normal photos"
        elif self.selected_wavelength == UNSPECIFIED_FILTER:
            subtitle = f"{len(filtered)} specimens with Not specified photos"
        else:
            subtitle = (
                f"{len(filtered)} specimens with "
                f"{format_wavelength(self.selected_wavelength)} nm photos"
            )
        self.subtitle.setText(subtitle)

        if self.cards:
            self.reflow_cards()
        else:
            self.empty_label = QLabel(
                "No specimens found.\n"
                "Try another search or add a new specimen."
            )
            self.empty_label.setObjectName("Subtitle")
            self.empty_label.setMinimumHeight(180)
            self.empty_label.setAlignment(Qt.AlignmentFlag.AlignCenter)
            self.grid.addWidget(self.empty_label, 0, 0)
