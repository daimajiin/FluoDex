from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QGridLayout,
    QLabel, QFrame, QPushButton, QScrollArea, QSizePolicy,
)
from PySide6.QtCore import Qt

from app.services.specimen_service import (
    get_specimen_count,
    get_recent_specimens,
    get_photo_count,
    get_photo_wavelength_stats,
)


def format_wavelength(value):
    number = float(value)
    return str(int(number)) if number.is_integer() else f"{number:g}"


class StatCard(QFrame):
    def __init__(self, title, value, description):
        super().__init__()

        self.setObjectName("Card")

        self.setMinimumWidth(150)
        self.setMinimumHeight(88)
        self.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Fixed,
        )

        layout = QVBoxLayout(self)
        layout.setContentsMargins(16, 13, 16, 13)
        layout.setSpacing(6)

        title_label = QLabel(title)
        title_label.setObjectName("CardTitle")

        value_label = QLabel(str(value))
        value_label.setObjectName("CardValue")

        layout.addWidget(title_label)
        layout.addWidget(value_label)
        if description:
            description_label = QLabel(description)
            description_label.setObjectName("Subtitle")
            layout.addWidget(description_label)


class Dashboard(QWidget):
    def __init__(self, on_add=None, on_open_specimen=None):
        super().__init__()

        self.setObjectName("DashboardPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)

        self.on_add = on_add
        self.on_open_specimen = on_open_specimen
        self.wavelength_cards = []
        self.wavelength_empty_label = None

        outer_layout = QVBoxLayout(self)
        outer_layout.setContentsMargins(0, 0, 0, 0)
        outer_layout.setSpacing(0)

        self.scroll = QScrollArea()
        self.scroll.setObjectName("DashboardScroll")
        self.scroll.setWidgetResizable(True)
        self.scroll.setFrameShape(QFrame.Shape.NoFrame)
        self.scroll.setHorizontalScrollBarPolicy(
            Qt.ScrollBarPolicy.ScrollBarAlwaysOff
        )
        self.scroll.viewport().setObjectName("DashboardViewport")

        self.content_widget = QWidget()
        self.content_widget.setObjectName("DashboardContent")
        self.layout = QVBoxLayout(self.content_widget)
        self.layout.setContentsMargins(34, 28, 34, 28)
        self.layout.setSpacing(18)

        self.scroll.setWidget(self.content_widget)
        outer_layout.addWidget(self.scroll)

        self.build_ui()

    def build_ui(self):
        header = QHBoxLayout()

        add_button = QPushButton("+  Add specimen")
        add_button.setObjectName("PrimaryButton")

        if self.on_add:
            add_button.clicked.connect(self.on_add)

        header.addStretch()
        header.addWidget(add_button)
        self.layout.addLayout(header)

        # Collection overview
        stats = QHBoxLayout()
        stats.setSpacing(15)
        stats.addWidget(StatCard(
            "TOTAL SPECIMENS", get_specimen_count(), None,
        ))
        stats.addWidget(StatCard(
            "PHOTOGRAPHS", get_photo_count(), None,
        ))
        stats.addStretch(1)
        self.layout.addLayout(stats)

        # Replace the welcome panel with a live breakdown of photo wavelengths.
        wavelength_panel = QFrame()
        wavelength_panel.setObjectName("Card")
        panel_layout = QVBoxLayout(wavelength_panel)
        panel_layout.setContentsMargins(18, 15, 18, 17)
        panel_layout.setSpacing(12)

        wavelength_title = QLabel("Photographs by wavelength")
        wavelength_title.setStyleSheet("font-size: 17px; font-weight: 600;")
        panel_layout.addWidget(wavelength_title)

        self.wavelength_panel = wavelength_panel
        self.wavelength_panel_layout = panel_layout

        wavelength_grid = QGridLayout()
        wavelength_grid.setHorizontalSpacing(12)
        wavelength_grid.setVerticalSpacing(10)
        wavelength_grid.setContentsMargins(0, 0, 0, 0)
        self.wavelength_grid = wavelength_grid

        wavelength_stats = get_photo_wavelength_stats()

        if not wavelength_stats:
            self.wavelength_empty_label = QLabel(
                "No photographs have been added to the collection yet."
            )
            self.wavelength_empty_label.setObjectName("Subtitle")
            wavelength_grid.addWidget(
                self.wavelength_empty_label, 0, 0, 1, 1
            )
        else:
            for label, count in wavelength_stats:
                card = StatCard(label, count, None)
                self.wavelength_cards.append(card)

        panel_layout.addLayout(wavelength_grid)
        self.layout.addWidget(wavelength_panel)
        self.reflow_wavelength_cards()

        section = QLabel("Recently added")
        section.setStyleSheet("font-size: 18px; font-weight: 600;")
        self.layout.addWidget(section)

        recent = get_recent_specimens()

        if not recent:
            empty = QLabel(
                "Your collection is empty.\n"
                "Add your first mineral specimen to get started."
            )
            empty.setObjectName("Subtitle")
            empty.setAlignment(Qt.AlignmentFlag.AlignCenter)
            self.layout.addWidget(empty)
        else:
            for specimen in recent:
                row = QFrame()
                row.setObjectName("ActivityRow")

                row_layout = QHBoxLayout(row)
                row_layout.setContentsMargins(15, 9, 15, 9)
                row_layout.setSpacing(12)

                name = QLabel(specimen.mineral_name or "Unnamed specimen")
                name.setMinimumWidth(0)

                code = QLabel(specimen.specimen_code or "")
                code.setObjectName("Subtitle")

                locality_name = (
                    specimen.locality.name
                    if specimen.locality else "Unknown locality"
                )
                locality = QLabel(locality_name)
                locality.setObjectName("Subtitle")

                row_layout.addWidget(name, 2)
                row_layout.addWidget(locality, 2)
                row_layout.addWidget(code, 1)
                row_layout.addStretch(1)

                open_button = QPushButton("Open specimen →")
                open_button.setObjectName("CardOpenButton")
                open_button.clicked.connect(
                    lambda checked=False, specimen_id=specimen.id:
                        self.open_specimen(specimen_id)
                )
                row_layout.addWidget(open_button)

                self.layout.addWidget(row)

        self.layout.addStretch()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self.reflow_wavelength_cards()

    def reflow_wavelength_cards(self):
        if not hasattr(self, "wavelength_grid") or not self.wavelength_cards:
            return

        grid = self.wavelength_grid
        while grid.count():
            grid.takeAt(0)

        margins = self.wavelength_panel_layout.contentsMargins()
        available_width = max(
            1,
            self.wavelength_panel.width() - margins.left() - margins.right(),
        )
        gap = grid.horizontalSpacing()
        min_card_width = 170
        columns = max(
            1,
            min(4, (available_width + gap) // (min_card_width + gap)),
        )

        for index, card in enumerate(self.wavelength_cards):
            grid.addWidget(card, index // columns, index % columns)

        for column in range(4):
            grid.setColumnStretch(column, 1 if column < columns else 0)

    def open_specimen(self, specimen_id):
        if self.on_open_specimen:
            self.on_open_specimen(specimen_id)
