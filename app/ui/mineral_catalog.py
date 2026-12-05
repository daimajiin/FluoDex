from PySide6.QtWidgets import (
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QGridLayout,
    QLabel,
    QLineEdit,
    QFrame,
    QScrollArea,
    QPushButton,
)
from PySide6.QtCore import Qt, QUrl
from PySide6.QtGui import QDesktopServices

from app.services.mineral_catalog import load_mineral_catalog


FLUOMIN_LIST_URL = "https://www.fluomin.org/uk/poche.php"

# Approximate sRGB colors based on Fluomin's published color chart.
FLUOMIN_COLOR_HEX = {
    "red": "#FF0000",
    "pink": "#FFBFBF",
    "pinkish white": "#FFEFEF",
    "white": "#FFFFFF",
    "bluish white": "#DEE8FF",
    "yellowish white": "#FFFFEF",
    "cream": "#FFFFEF",
    "yellow": "#FFFF00",
    "pale yellow": "#FFFFA4",
    "yellowish": "#F0E68C",
    "orangy yellow": "#FFB000",
    "orange": "#FF8000",
    "orange red": "#FF4500",
    "tawn": "#B8860B",
    "violet red": "#FF0080",
    "violet pink": "#FFBDDF",
    "salmon pink": "#FA8072",
    "purple pink": "#DDA0DD",
    "blue": "#0000FF",
    "bluish": "#41487A",
    "bluish green": "#00A86B",
    "green": "#00FF00",
    "greenish": "#608060",
    "greenish white": "#EFFFEF",
    "greenish yellow": "#ADFF2F",
    "yellowish green": "#9ACD32",
    "greenish blue": "#20B2AA",
    "blue-green": "#00FF80",
    "green-blue": "#0080FF",
    "sky-blue": "#87CEEB",
    "violet": "#9F40FF",
    "violet blue": "#6633FF",
    "dark orange /tawn": "#B56A00",
}


class MineralCatalogPage(QWidget):
    """Read-only, offline mineral-name reference shipped with FluoDex."""

    def __init__(self):
        super().__init__()
        self.setObjectName("MineralCatalogPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)

        self.entries = list(load_mineral_catalog())

        root = QVBoxLayout(self)
        root.setContentsMargins(30, 25, 30, 25)
        root.setSpacing(14)

        header = QHBoxLayout()
        title = QLabel("Mineral catalog")
        title.setObjectName("PageTitle")
        header.addWidget(title)
        header.addStretch()

        source_button = QPushButton("Fluomin.org ↗")
        source_button.setObjectName("FormSecondaryButton")
        source_button.setToolTip("Open the original Fluomin mineral list")
        source_button.clicked.connect(
            lambda: QDesktopServices.openUrl(QUrl(FLUOMIN_LIST_URL))
        )
        header.addWidget(source_button)
        root.addLayout(header)

        description = QLabel(
            "Offline reference of minerals and varieties. Colored tags show "
            "the representative UV fluorescence colors listed in Fluomin's "
            "Pocket Guide for 365, 320 and 254 nm; hover for details. "
            "Some existing detailed fiches retain multiple recorded colors."
        )
        description.setObjectName("Subtitle")
        description.setWordWrap(True)
        root.addWidget(description)

        controls = QHBoxLayout()
        self.search = QLineEdit()
        self.search.setPlaceholderText("Search mineral names...")
        self.search.textChanged.connect(self.render_entries)
        controls.addWidget(self.search, 1)

        self.count_label = QLabel("")
        self.count_label.setObjectName("Subtitle")
        controls.addWidget(self.count_label)
        root.addLayout(controls)

        self.scroll = QScrollArea()
        self.scroll.setObjectName("CatalogScroll")
        self.scroll.setWidgetResizable(True)
        self.scroll.setHorizontalScrollBarPolicy(
            Qt.ScrollBarPolicy.ScrollBarAlwaysOff
        )
        self.scroll.viewport().setObjectName("CatalogViewport")

        content = QWidget()
        content.setObjectName("CatalogContent")
        self.entries_grid = QGridLayout(content)
        self.entries_grid.setContentsMargins(2, 2, 8, 8)
        self.entries_grid.setHorizontalSpacing(10)
        self.entries_grid.setVerticalSpacing(7)
        self.scroll.setWidget(content)
        root.addWidget(self.scroll, 1)

        note = QLabel(
            "IMA marks IMA-recognized mineral names; VARIETY marks varieties "
            "and synonyms. Names are displayed in sentence case. A gray "
            "'none' tag means Fluomin explicitly lists that wavelength as "
            "not fluorescent. No tag means the Pocket Guide has no color "
            "entry for that wavelength; it does not prove the mineral is "
            "non-fluorescent."
        )
        note.setObjectName("SectionLabel")
        note.setWordWrap(True)
        root.addWidget(note)

        self.render_entries()

    def refresh(self):
        self.entries = list(load_mineral_catalog())
        self.render_entries()

    def render_entries(self):
        while self.entries_grid.count():
            item = self.entries_grid.takeAt(0)
            widget = item.widget()
            if widget is not None:
                widget.deleteLater()

        query = self.search.text().strip().casefold()
        filtered = [
            entry for entry in self.entries
            if not query or query in entry["name"].casefold()
        ]

        ima_count = sum(
            entry["classification"] == "IMA" for entry in filtered
        )
        variety_count = len(filtered) - ima_count
        self.count_label.setText(
            f"{len(filtered)} names · {ima_count} IMA · {variety_count} varieties"
        )

        if not filtered:
            empty = QLabel("No matching mineral names.")
            empty.setObjectName("Subtitle")
            self.entries_grid.addWidget(empty, 0, 0, 1, 2)
            return

        for index, entry in enumerate(filtered):
            row = QFrame()
            row.setObjectName("CatalogEntry")
            line = QHBoxLayout(row)
            line.setContentsMargins(11, 7, 11, 7)
            line.setSpacing(8)

            name = QLabel(entry["name"])
            name.setObjectName("CatalogName")
            line.addWidget(name, 1)

            fluorescence = entry.get("fluorescence", {})
            for wavelength in (365, 320, 254):
                colors = fluorescence.get(wavelength, ())
                if not colors:
                    continue
                chip = self.create_wavelength_chip(wavelength, colors)
                line.addWidget(chip)

            classification = QLabel(
                "IMA" if entry["classification"] == "IMA" else "VARIETY"
            )
            classification.setObjectName(
                "CatalogIMA" if entry["classification"] == "IMA"
                else "CatalogVariety"
            )
            line.addWidget(classification)

            self.entries_grid.addWidget(row, index // 2, index % 2)

        self.entries_grid.setRowStretch((len(filtered) + 1) // 2, 1)

    @staticmethod
    def create_wavelength_chip(wavelength, colors):
        """Create one wavelength tag, using a solid color or multi-color strip."""
        not_fluorescent = (
            len(colors) == 1
            and colors[0].casefold() == "not fluorescent"
        )
        hex_colors = (
            ["#555B66"] if not_fluorescent else [
                FLUOMIN_COLOR_HEX.get(color.casefold(), "#7D8492")
                for color in colors
            ]
        )
        if len(hex_colors) == 1:
            background = f"background-color: {hex_colors[0]};"
        else:
            stops = []
            for index, color in enumerate(hex_colors):
                position = index / max(1, len(hex_colors) - 1)
                stops.append(f"stop:{position:.3f} {color}")
            background = (
                "background: qlineargradient("
                "x1:0, y1:0, x2:1, y2:0, "
                + ", ".join(stops)
                + ");"
            )

        # Choose a readable label color using the average brightness of the
        # swatch. This keeps white text on dark blue/red and dark text on pale
        # yellow/white strips.
        rgb_values = []
        for color in hex_colors:
            value = color.lstrip("#")
            rgb_values.append(tuple(
                int(value[offset:offset + 2], 16)
                for offset in (0, 2, 4)
            ))
        average_brightness = sum(
            0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
            for rgb in rgb_values
        ) / max(1, len(rgb_values))
        text_color = "#17191F" if average_brightness >= 155 else "#FFFFFF"

        chip_text = (
            f"{wavelength} nm · none"
            if not_fluorescent else f"{wavelength} nm"
        )
        chip = QLabel(chip_text)
        chip.setObjectName("CatalogWavelengthChip")
        chip.setAlignment(Qt.AlignmentFlag.AlignCenter)
        chip.setMinimumWidth(96)
        chip.setMaximumWidth(116)
        chip.setMinimumHeight(23)
        chip.setToolTip(
            f"{wavelength} nm fluorescence: " + ", ".join(colors)
        )
        chip.setStyleSheet(
            "QLabel {"
            f"{background}"
            f"color: {text_color};"
            "border: 1px solid rgba(255,255,255,0.28);"
            "border-radius: 5px;"
            "padding: 3px 4px;"
            "font-size: 9px;"
            "font-weight: 700;"
            "}"
        )
        return chip

