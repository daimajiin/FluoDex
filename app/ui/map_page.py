from PySide6.QtCore import Qt
from PySide6.QtWidgets import (
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QLabel,
    QFrame,
    QPushButton,
    QScrollArea,
    QSizePolicy,
    QGridLayout,
)

from app.services.specimen_service import get_map_locations
from app.ui.offline_world_map import OfflineWorldMap


LEVEL_LABELS = {
    "unknown": "Origin level unknown",
    "country": "Country-level",
    "coordinates": "Coordinates only",
    "region": "Region-level",
    "locality": "Locality / deposit",
    "mine": "Mine / quarry",
}


class MapPage(QWidget):
    """Offline world map of specimen origins."""

    def __init__(self, on_open_specimen):
        super().__init__()
        self.setObjectName("MapPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)
        self.on_open_specimen = on_open_specimen

        root = QVBoxLayout(self)
        root.setContentsMargins(30, 25, 30, 25)
        root.setSpacing(14)

        header = QHBoxLayout()
        title = QLabel("Map")
        title.setObjectName("PageTitle")
        header.addWidget(title)
        header.addStretch()

        self.origins_toggle = QPushButton("Collection origins")
        self.origins_toggle.setObjectName("FormSecondaryButton")
        self.origins_toggle.clicked.connect(self.toggle_origins_panel)
        header.addWidget(self.origins_toggle)

        self.summary = QLabel("Loading collection locations…")
        self.summary.setObjectName("Subtitle")
        header.addWidget(self.summary)
        root.addLayout(header)

        # The map always occupies the full canvas. The origins list is a
        # floating panel layered above it, without shrinking the map viewport.
        map_container = QWidget()
        map_grid = QGridLayout(map_container)
        map_grid.setContentsMargins(0, 0, 0, 0)
        map_grid.setSpacing(0)

        map_frame = QFrame()
        map_frame.setObjectName("MapCanvasCard")
        map_frame.setMinimumHeight(0)
        map_frame.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Expanding,
        )
        map_layout = QVBoxLayout(map_frame)
        map_layout.setContentsMargins(0, 0, 0, 0)
        map_layout.setSpacing(0)

        zoom_bar = QHBoxLayout()
        zoom_bar.addStretch()
        zoom_out_button = QPushButton("−")
        zoom_out_button.setObjectName("FormSecondaryButton")
        zoom_out_button.setFixedWidth(38)
        zoom_in_button = QPushButton("+")
        zoom_in_button.setObjectName("FormSecondaryButton")
        zoom_in_button.setFixedWidth(38)
        reset_zoom_button = QPushButton("World")
        reset_zoom_button.setObjectName("FormSecondaryButton")
        self.zoom_label = QLabel("100%")
        self.zoom_label.setObjectName("MapLocationMeta")
        zoom_bar.addWidget(QLabel("Zoom"))
        zoom_bar.addWidget(zoom_out_button)
        zoom_bar.addWidget(self.zoom_label)
        zoom_bar.addWidget(zoom_in_button)
        zoom_bar.addWidget(reset_zoom_button)
        map_layout.addLayout(zoom_bar)

        self.map_view = OfflineWorldMap(selectable=False)
        self.map_view.setToolTip(
            "Scroll to zoom. Drag to pan. "
            "Use the + / − buttons or World to reset."
        )
        self.map_view.setMinimumHeight(0)
        self.map_view.setSizePolicy(
            QSizePolicy.Policy.Expanding,
            QSizePolicy.Policy.Expanding,
        )
        zoom_out_button.clicked.connect(
            lambda checked=False: self.map_view.zoom_out()
        )
        zoom_in_button.clicked.connect(
            lambda checked=False: self.map_view.zoom_in()
        )
        reset_zoom_button.clicked.connect(lambda checked=False: self.show_world())
        self.map_view.zoomChanged.connect(
            lambda zoom: self.zoom_label.setText(f"{zoom * 100:.0f}%")
        )
        self._origin_entries = []
        self._last_origin_order = None
        self._specimen_locations = {}
        self.map_view.viewChanged.connect(self._sort_and_render_origins)
        map_layout.addWidget(self.map_view, 1)
        map_grid.addWidget(map_frame, 0, 0)

        side = QFrame()
        self.locations_panel = side
        side.setObjectName("MapSidePanel")
        side.setFixedWidth(320)
        side.setMinimumHeight(0)
        side.setSizePolicy(
            QSizePolicy.Policy.Fixed,
            QSizePolicy.Policy.Expanding,
        )
        side_layout = QVBoxLayout(side)
        side_layout.setContentsMargins(15, 15, 15, 15)
        side_layout.setSpacing(10)

        side_title = QLabel("COLLECTION ORIGINS")
        side_title.setObjectName("MapPanelTitle")
        side_layout.addWidget(side_title)

        legend = QLabel(
            "● Recorded coordinates     ■ Country context\n"
            "Yellow marker: specimen selected from its record. "
            "Scroll to zoom; drag to move."
        )
        legend.setObjectName("MapLegend")
        legend.setWordWrap(True)
        side_layout.addWidget(legend)

        self.locations_scroll = QScrollArea()
        self.locations_scroll.setObjectName("MapLocationsScroll")
        self.locations_scroll.setWidgetResizable(True)
        self.locations_scroll.setFrameShape(QFrame.Shape.NoFrame)
        self.locations_scroll.setHorizontalScrollBarPolicy(
            Qt.ScrollBarPolicy.ScrollBarAlwaysOff
        )

        self.locations_content = QWidget()
        self.locations_content.setObjectName("MapLocationsContent")
        self.locations_layout = QVBoxLayout(self.locations_content)
        self.locations_layout.setContentsMargins(0, 4, 4, 4)
        self.locations_layout.setSpacing(9)

        self.locations_scroll.setWidget(self.locations_content)
        side_layout.addWidget(self.locations_scroll, 1)

        map_grid.addWidget(
            side, 0, 0,
            alignment=Qt.AlignmentFlag.AlignRight,
        )
        self._origins_visible = False
        side.hide()
        root.addWidget(map_container, 1)

    def toggle_origins_panel(self):
        self._origins_visible = not self._origins_visible
        self.locations_panel.setVisible(self._origins_visible)
        if self._origins_visible:
            # Explicitly raise the drawer above the map canvas after showing it.
            self.locations_panel.raise_()
        self.origins_toggle.setText(
            "Hide origins" if self._origins_visible else "Collection origins"
        )

    def show_world(self):
        """Fit the complete offline world map into the current viewport."""
        self.map_view.reset_view()

    def refresh(self):
        data = get_map_locations()
        self.summary.setText(
            f"{data['mapped_specimen_count']} mapped · "
            f"{len(data['unmapped'])} not mapped · "
            f"{len(data['points'])} coordinate groups · "
            f"{len(data['countries'])} country groups"
        )

        self._origin_entries = []
        self._last_origin_order = None

        self.map_view.set_map_data(
            points=data["points"],
            countries=data["countries"],
        )
        self.show_world()

        # Keep a direct lookup so a specimen opened from its detail page can
        # be focused on the map without relying on display names or grouping.
        self._specimen_locations = {}
        for item in data["points"]:
            location = {
                "latitude": float(item["latitude"]),
                "longitude": float(item["longitude"]),
                "accuracy_m": float(item.get("accuracy_m") or 0.0),
                "approximate": False,
            }
            for specimen in item.get("specimens", []):
                self._specimen_locations[specimen["id"]] = location

        for item in data["countries"]:
            center = self.map_view.country_center(item["country"])
            if center is None:
                continue
            location = {
                "latitude": float(center[0]),
                "longitude": float(center[1]),
                "accuracy_m": 0.0,
                "approximate": True,
            }
            for specimen in item.get("specimens", []):
                self._specimen_locations.setdefault(
                    specimen["id"], location
                )

        if not data["points"] and not data["countries"]:
            self._origin_entries.append({
                "key": ("empty",),
                "priority": 0,
                "title": "",
                "details": (
                    "No geographic origins have been added yet. "
                    "Edit a specimen and choose a country or select a point "
                    "on the offline map."
                ),
                "specimens": [],
                "muted": False,
                "empty": True,
            })

        for item in data["points"]:
            level = LEVEL_LABELS.get(
                item.get("location_level"), "Location"
            )
            coords = (
                f"{item['latitude']:.5f}, {item['longitude']:.5f}"
            )
            details = f"{level} · {coords}"
            if item.get("accuracy_m"):
                details += f" · ±{item['accuracy_m'] / 1000:.1f} km"
            if item.get("coordinate_source"):
                details += f"\\nSource: {item['coordinate_source']}"

            latitude = float(item["latitude"])
            longitude = float(item["longitude"])
            self._origin_entries.append({
                "key": (
                    "point",
                    round(latitude, 5),
                    round(longitude, 5),
                    tuple(specimen["id"] for specimen in item["specimens"]),
                ),
                "priority": 1,
                "latitude": latitude,
                "longitude": longitude,
                "title": (
                    item.get("name") or item.get("country")
                    or "Mapped location"
                ),
                "details": details,
                "specimens": item["specimens"],
                "muted": False,
            })

        for item in data["countries"]:
            specific_levels = [
                level for level in item.get("location_levels", [])
                if level in {"coordinates", "region", "locality", "mine"}
            ]
            if specific_levels:
                details = (
                    "Country context only · a more specific origin is known, "
                    "but coordinates are not recorded"
                )
            else:
                details = "Country-level · no point coordinates"
            if item["localities"]:
                details += "\\nKnown places / regions: " + ", ".join(
                    item["localities"][:4]
                )
                if len(item["localities"]) > 4:
                    details += f" and {len(item['localities']) - 4} more"

            country_center = self.map_view.country_center(item["country"])
            latitude = country_center[0] if country_center else None
            longitude = country_center[1] if country_center else None
            self._origin_entries.append({
                "key": (
                    "country",
                    item["country"].casefold(),
                    tuple(specimen["id"] for specimen in item["specimens"]),
                ),
                "priority": 1,
                "latitude": latitude,
                "longitude": longitude,
                "title": item["country"],
                "details": details,
                "specimens": item["specimens"],
                "muted": False,
            })

        if data["unmapped"]:
            self._origin_entries.append({
                "key": (
                    "unmapped",
                    tuple(specimen["id"] for specimen in data["unmapped"]),
                ),
                "priority": 2,
                "title": "Not mapped",
                "details": "No country or coordinates recorded",
                "specimens": data["unmapped"],
                "muted": True,
            })

        self._sort_and_render_origins(force=True)

    def focus_specimen(self, specimen_id):
        """Centre the offline map on a specimen and highlight its origin."""
        location = self._specimen_locations.get(specimen_id)
        if location is None:
            return False

        zoom = 2.8 if location.get("approximate") else 4.5
        self.map_view.focus_location(
            location["latitude"],
            location["longitude"],
            zoom=zoom,
            accuracy_m=location.get("accuracy_m", 0.0),
        )
        self._sort_and_render_origins(force=True)
        return True

    @staticmethod
    def _distance_km(latitude_a, longitude_a, latitude_b, longitude_b):
        """Great-circle distance between two geographic coordinates."""
        import math

        earth_radius_km = 6371.0088
        lat_a = math.radians(latitude_a)
        lat_b = math.radians(latitude_b)
        delta_lat = lat_b - lat_a
        delta_lon = math.radians(longitude_b - longitude_a)

        haversine = (
            math.sin(delta_lat / 2.0) ** 2
            + math.cos(lat_a) * math.cos(lat_b)
            * math.sin(delta_lon / 2.0) ** 2
        )
        haversine = max(0.0, min(1.0, haversine))
        return earth_radius_km * 2.0 * math.atan2(
            math.sqrt(haversine),
            math.sqrt(1.0 - haversine),
        )

    def _sort_and_render_origins(
        self, latitude=None, longitude=None, zoom=None, *, force=False
    ):
        if not self._origin_entries:
            return

        if latitude is None or longitude is None:
            latitude, longitude = self.map_view.view_center

        def sort_key(entry):
            entry_latitude = entry.get("latitude")
            entry_longitude = entry.get("longitude")
            if entry_latitude is None or entry_longitude is None:
                distance = float("inf")
            else:
                distance = self._distance_km(
                    latitude,
                    longitude,
                    entry_latitude,
                    entry_longitude,
                )
            return (
                entry.get("priority", 1),
                distance,
                entry.get("title", "").casefold(),
            )

        ordered = sorted(self._origin_entries, key=sort_key)
        order_signature = tuple(entry["key"] for entry in ordered)
        if not force and order_signature == self._last_origin_order:
            return

        scroll_bar = self.locations_scroll.verticalScrollBar()
        previous_scroll = scroll_bar.value()

        self._clear_layout(self.locations_layout)
        for entry in ordered:
            if entry.get("empty"):
                empty = QLabel(entry["details"])
                empty.setObjectName("MapEmpty")
                empty.setWordWrap(True)
                self.locations_layout.addWidget(empty)
            else:
                self._add_location_card(
                    entry["title"],
                    entry["details"],
                    entry["specimens"],
                    muted=entry.get("muted", False),
                )

        self.locations_layout.addStretch()
        self._last_origin_order = order_signature
        scroll_bar.setValue(previous_scroll)

    def _add_location_card(self, title, subtitle, specimens, muted=False):
        card = QFrame()
        card.setObjectName(
            "MapLocationCardMuted" if muted else "MapLocationCard"
        )
        layout = QVBoxLayout(card)
        layout.setContentsMargins(11, 10, 11, 10)
        layout.setSpacing(5)

        heading = QLabel(title)
        heading.setObjectName("MapLocationName")
        heading.setWordWrap(True)
        layout.addWidget(heading)

        detail = QLabel(f"{subtitle}\n{len(specimens)} specimen(s)")
        detail.setObjectName("MapLocationMeta")
        detail.setWordWrap(True)
        layout.addWidget(detail)

        for specimen in specimens:
            button = QPushButton(
                f"{specimen['code']}  ·  {specimen['name']}"
            )
            button.setObjectName("MapSpecimenButton")
            button.setToolTip("Open specimen record")
            specimen_id = specimen["id"]
            button.clicked.connect(
                lambda checked=False, item_id=specimen_id:
                    self.on_open_specimen(item_id)
            )
            layout.addWidget(button)

        self.locations_layout.addWidget(card)

    @staticmethod
    def _clear_layout(layout):
        while layout.count():
            item = layout.takeAt(0)
            widget = item.widget()
            if widget:
                widget.deleteLater()
