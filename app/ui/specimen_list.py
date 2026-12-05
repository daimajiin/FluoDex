from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QLabel, QLineEdit,
    QScrollArea, QFrame, QPushButton, QComboBox
)
from PySide6.QtCore import Signal, Qt

from app.services.photo_repository import get_collection_data
from app.ui.specimen_indicators import (
    specimen_name_html,
    specimen_indicators_tooltip,
)


class SpecimenListPage(QWidget):
    specimen_selected = Signal(int)
    delete_requested = Signal(int)

    def __init__(self):
        super().__init__()
        self.setObjectName("SpecimenListPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)
        self.specimens = []

        root = QVBoxLayout(self)
        root.setContentsMargins(30, 25, 30, 25)
        root.setSpacing(16)

        header = QHBoxLayout()
        title = QLabel("Specimen list")
        title.setObjectName("PageTitle")
        self.search = QLineEdit()
        self.search.setPlaceholderText("Search minerals, names, IDs...")
        self.search.setMaximumWidth(340)
        self.search.textChanged.connect(self.render_rows)

        self.sort_combo = QComboBox()
        self.sort_combo.setObjectName("ListSortCombo")
        self.sort_combo.setMinimumWidth(190)
        self.sort_combo.addItem("ID · newest first", "id_desc")
        self.sort_combo.addItem("ID · oldest first", "id_asc")
        self.sort_combo.addItem("Name · A–Z", "name_asc")
        self.sort_combo.addItem("Name · Z–A", "name_desc")
        self.sort_combo.addItem("Locality · A–Z", "locality_asc")
        self.sort_combo.addItem("Locality · Z–A", "locality_desc")
        self.sort_combo.addItem("Country · A–Z", "country_asc")
        self.sort_combo.addItem("Region · A–Z", "region_asc")
        self.sort_combo.addItem("Specimen code · A–Z", "code_asc")
        self.sort_combo.addItem("Formula · A–Z", "formula_asc")
        self.sort_combo.addItem("Acquired · newest first", "date_desc")
        self.sort_combo.addItem("Acquired · oldest first", "date_asc")
        self.sort_combo.addItem("Weight · heaviest first", "weight_desc")
        self.sort_combo.addItem("Weight · lightest first", "weight_asc")
        self.sort_combo.currentIndexChanged.connect(self.render_rows)

        header.addWidget(title)
        header.addStretch()
        header.addWidget(self.sort_combo)
        header.addWidget(self.search)
        root.addLayout(header)

        self.subtitle = QLabel("All specimens")
        self.subtitle.setObjectName("Subtitle")
        root.addWidget(self.subtitle)

        scroll = QScrollArea()
        scroll.setObjectName("ListScroll")
        scroll.setWidgetResizable(True)
        scroll.viewport().setObjectName("ListViewport")
        self.scroll = scroll
        self.container = QWidget()
        self.container.setObjectName("ListContainer")
        self.rows_layout = QVBoxLayout(self.container)
        self.rows_layout.setSpacing(4)
        self.rows_layout.addStretch()
        scroll.setWidget(self.container)
        root.addWidget(scroll, 1)

        self.refresh()

    def refresh(self):
        self.specimens = get_collection_data()
        self.render_rows()

    def render_rows(self):
        while self.rows_layout.count():
            item = self.rows_layout.takeAt(0)
            widget = item.widget()
            if widget:
                widget.deleteLater()

        query = self.search.text().strip().casefold()
        filtered = []
        for specimen in self.specimens:
            searchable = " ".join(str(value or "") for value in [
                specimen.get("name"),
                specimen.get("code"),
                specimen.get("formula"),
                specimen.get("origin_display"),
                specimen.get("locality"),
                specimen.get("region"),
                specimen.get("country"),
                *specimen.get("additional_names", []),
                *specimen.get("secondary_minerals", []),
            ]).casefold()
            if not query or query in searchable:
                filtered.append(specimen)

        sort_key = self.sort_combo.currentData()
        sort_fields = {
            "id_desc": ("id", True),
            "id_asc": ("id", False),
            "name_asc": ("name", False),
            "name_desc": ("name", True),
            "locality_asc": ("origin_display", False),
            "locality_desc": ("origin_display", True),
            "country_asc": ("country", False),
            "region_asc": ("region", False),
            "code_asc": ("code", False),
            "formula_asc": ("formula", False),
            "date_desc": ("acquisition_date", True),
            "date_asc": ("acquisition_date", False),
            "weight_desc": ("weight", True),
            "weight_asc": ("weight", False),
        }
        field, reverse = sort_fields.get(sort_key, ("id", True))

        def sort_value(specimen):
            value = specimen.get(field)
            if field == "acquisition_date":
                return value.isoformat() if value else ""
            if field in ("id", "weight"):
                return value if value is not None else 0
            return str(value or "").casefold()

        # Keep records with missing values at the end in either direction.
        with_value = [item for item in filtered if item.get(field) is not None]
        without_value = [item for item in filtered if item.get(field) is None]
        with_value.sort(key=sort_value, reverse=reverse)
        filtered = with_value + without_value
        self.subtitle.setText(f"{len(filtered)} specimens")

        for specimen in filtered:
            row = QFrame()
            row.setObjectName("Card")
            line = QHBoxLayout(row)
            line.setContentsMargins(10, 4, 10, 4)
            line.setSpacing(8)

            info = QVBoxLayout()
            info.setSpacing(2)
            name = QLabel()
            name.setObjectName("SpecimenListName")
            name.setTextFormat(Qt.TextFormat.RichText)
            name.setText(specimen_name_html(specimen))
            tooltip = specimen_indicators_tooltip(specimen)
            name.setToolTip(
                specimen["name"] + (f"\\n{tooltip}" if tooltip else "")
            )
            meta_parts = [specimen["code"]]
            origin_display = specimen.get("origin_display")
            if origin_display:
                meta_parts.append(f"⌖  {origin_display}")

            code = QLabel("  ·  ".join(meta_parts))
            code.setObjectName("SpecimenListMeta")
            code.setWordWrap(True)
            info.addWidget(name)
            info.addWidget(code)

            secondary = specimen.get("secondary_minerals", [])
            aliases = specimen.get("additional_names", [])
            summary_parts = []
            if secondary:
                summary_parts.append("Minerals: " + ", ".join(secondary))
            if aliases:
                summary_parts.append("Other names: " + ", ".join(aliases))
            if summary_parts:
                summary = QLabel("  |  ".join(summary_parts))
                summary.setObjectName("SpecimenListSummary")
                summary.setWordWrap(True)
                info.addWidget(summary)

            line.addLayout(info, 1)
            open_button = QPushButton("View →")
            open_button.setObjectName("SpecimenListOpenButton")
            open_button.clicked.connect(
                lambda checked=False, specimen_id=specimen["id"]:
                    self.specimen_selected.emit(specimen_id)
            )
            line.addWidget(open_button)

            delete_button = QPushButton("Delete")
            delete_button.setObjectName("SpecimenListDeleteButton")
            delete_button.setToolTip(
                f'Delete {specimen["code"]} from the collection'
            )
            delete_button.clicked.connect(
                lambda checked=False, specimen_id=specimen["id"]:
                    self.delete_requested.emit(specimen_id)
            )
            line.addWidget(delete_button)
            self.rows_layout.addWidget(row)

        self.rows_layout.addStretch()
