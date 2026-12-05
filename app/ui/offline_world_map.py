import json
import math
from pathlib import Path

from PySide6.QtCore import Qt, QPointF, QRectF, Signal
from PySide6.QtGui import QBrush, QColor, QFont, QPainter, QPainterPath, QPen, QPolygonF
from PySide6.QtWidgets import (
    QDialog,
    QDialogButtonBox,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QVBoxLayout,
    QWidget,
)


WORLD_DATA_PATH = (
    Path(__file__).resolve().parents[1]
    / "assets"
    / "world_countries_lowres.geojson"
)


def _normalise_country(value):
    text = "".join(
        char for char in str(value or "").casefold()
        if char.isalnum()
    )
    aliases = {
        "usa": "unitedstatesofamerica",
        "us": "unitedstatesofamerica",
        "unitedstates": "unitedstatesofamerica",
        "uk": "unitedkingdom",
        "greatbritain": "unitedkingdom",
        "england": "unitedkingdom",
        "scotland": "unitedkingdom",
        "wales": "unitedkingdom",
        "russia": "russianfederation",
        "southkorea": "republicofkorea",
        "northkorea": "democraticpeoplesrepublicofkorea",
        "iran": "islamicrepublicofiran",
        "syria": "syrianarabrepublic",
        "tanzania": "unitedrepublicoftanzania",
        "bolivia": "plurinationalstateofbolivia",
        "moldova": "republicofmoldova",
        "laos": "laopeoplesdemocraticrepublic",
        "brunei": "bruneidarussalam",
        "ivorycoast": "cotedivoire",
        "czechrepublic": "czechia",
        "democraticrepublicofthecongo": "democraticrepublicofthecongo",
        "congodemocraticrepublic": "democraticrepublicofthecongo",
    }
    return aliases.get(text, text)


def _point_in_ring(longitude, latitude, ring):
    """Ray-casting point-in-polygon test in longitude/latitude space."""
    inside = False
    if len(ring) < 3:
        return False

    x = longitude
    y = latitude
    previous = ring[-1]
    for current in ring:
        x1, y1 = float(previous[0]), float(previous[1])
        x2, y2 = float(current[0]), float(current[1])
        if (y1 > y) != (y2 > y):
            denominator = y2 - y1
            if abs(denominator) < 1e-12:
                denominator = 1e-12
            crossing_x = (x2 - x1) * (y - y1) / denominator + x1
            if x < crossing_x:
                inside = not inside
        previous = current
    return inside


class OfflineWorldMap(QWidget):
    """A self-contained, low-resolution world map drawn with Qt only."""

    locationSelected = Signal(float, float, str, float)
    zoomChanged = Signal(float)
    viewChanged = Signal(float, float, float)

    MIN_ZOOM = 1.0
    MAX_ZOOM = 10.0
    ZOOM_FACTOR = 1.25

    def __init__(self, parent=None, *, selectable=False):
        super().__init__(parent)
        self.setObjectName("OfflineWorldMap")
        # Let the parent layout size the map freely; a large minimum height
        # makes the widget overflow and get clipped in shorter windows.
        self.setMinimumSize(0, 0)
        self.setMouseTracking(True)

        self.selectable = bool(selectable)
        self._features = self._load_world_data()
        self._country_centers = self._build_country_centers(self._features)
        self._map_rect = QRectF()
        self._point_groups = []
        self._country_groups = {}
        self._selected = None
        self._highlighted_location = None
        self._dragging = False
        self._pan_active = False
        self._pan_last_pos = None
        self._zoom = 1.0
        self._center_longitude = 0.0
        self._center_latitude = 0.0

        self.setCursor(
            Qt.CursorShape.CrossCursor if self.selectable
            else Qt.CursorShape.OpenHandCursor
        )

    @staticmethod
    def _load_world_data():
        try:
            with WORLD_DATA_PATH.open("r", encoding="utf-8") as source:
                data = json.load(source)
            return data.get("features", [])
        except (OSError, ValueError, TypeError):
            return []

    def set_map_data(self, points=None, countries=None):
        self._point_groups = list(points or [])
        self._country_groups = {
            _normalise_country(item.get("country")): item
            for item in (countries or [])
        }
        self.update()

    def set_selected_location(
        self, latitude=None, longitude=None, country="", accuracy_m=0.0
    ):
        if latitude is None or longitude is None:
            self._selected = None
        else:
            self._selected = (
                max(-90.0, min(90.0, float(latitude))),
                max(-180.0, min(180.0, float(longitude))),
                str(country or ""),
                float(accuracy_m or 0.0),
            )
        self.update()

    @property
    def selected_location(self):
        return self._selected

    @property
    def zoom_level(self):
        return self._zoom

    @property
    def longitude_span(self):
        return 360.0 / self._zoom

    @property
    def latitude_span(self):
        return 180.0 / self._zoom

    @property
    def view_center(self):
        """Current geographic map centre as (latitude, longitude)."""
        return self._center_latitude, self._center_longitude

    def country_center(self, country):
        """Approximate geographic centre of a country from offline geometry."""
        return self._country_centers.get(_normalise_country(country))

    @staticmethod
    def _ring_centroid(ring):
        if not ring or len(ring) < 3:
            return None

        # Unwrap longitudes so polygons crossing the antimeridian do not
        # produce centroids around longitude 0 by averaging +179 and -179.
        points = []
        previous_lon = None
        for coordinate in ring:
            try:
                longitude = float(coordinate[0])
                latitude = float(coordinate[1])
            except (TypeError, ValueError, IndexError):
                continue

            if previous_lon is not None:
                while longitude - previous_lon > 180.0:
                    longitude -= 360.0
                while longitude - previous_lon < -180.0:
                    longitude += 360.0
            points.append((longitude, latitude))
            previous_lon = longitude

        if len(points) < 3:
            return None

        first_lon, first_lat = points[0]
        while first_lon - points[-1][0] > 180.0:
            first_lon -= 360.0
        while first_lon - points[-1][0] < -180.0:
            first_lon += 360.0
        if (
            abs(points[-1][0] - first_lon) > 1e-9
            or abs(points[-1][1] - first_lat) > 1e-9
        ):
            points.append((first_lon, first_lat))

        cross_sum = 0.0
        centroid_x_sum = 0.0
        centroid_y_sum = 0.0
        for index in range(len(points) - 1):
            x1, y1 = points[index]
            x2, y2 = points[index + 1]
            cross = x1 * y2 - x2 * y1
            cross_sum += cross
            centroid_x_sum += (x1 + x2) * cross
            centroid_y_sum += (y1 + y2) * cross

        if abs(cross_sum) < 1e-12:
            return None

        longitude = centroid_x_sum / (3.0 * cross_sum)
        latitude = centroid_y_sum / (3.0 * cross_sum)
        area = abs(cross_sum) / 2.0
        return longitude, latitude, area

    @classmethod
    def _build_country_centers(cls, features):
        centers = {}
        for feature in features:
            properties = feature.get("properties") or {}
            country_name = properties.get("name") or ""
            geometry = feature.get("geometry") or {}
            geometry_type = geometry.get("type")
            coordinates = geometry.get("coordinates") or []

            polygons = (
                [coordinates] if geometry_type == "Polygon"
                else coordinates if geometry_type == "MultiPolygon"
                else []
            )

            parts = []
            fallback_points = []
            for polygon in polygons:
                if not polygon:
                    continue
                outer_ring = polygon[0]
                centroid = cls._ring_centroid(outer_ring)
                if centroid:
                    parts.append(centroid)
                for coordinate in outer_ring:
                    try:
                        fallback_points.append(
                            (float(coordinate[0]), float(coordinate[1]))
                        )
                    except (TypeError, ValueError, IndexError):
                        continue

            if parts:
                reference_lon = parts[0][0]
                weighted_lon = 0.0
                weighted_lat = 0.0
                total_area = 0.0
                for longitude, latitude, area in parts:
                    while longitude - reference_lon > 180.0:
                        longitude -= 360.0
                    while longitude - reference_lon < -180.0:
                        longitude += 360.0
                    weighted_lon += longitude * area
                    weighted_lat += latitude * area
                    total_area += area

                if total_area > 0:
                    longitude = weighted_lon / total_area
                    latitude = weighted_lat / total_area
                else:
                    longitude, latitude = reference_lon, parts[0][1]
            elif fallback_points:
                longitude = sum(point[0] for point in fallback_points) / len(fallback_points)
                latitude = sum(point[1] for point in fallback_points) / len(fallback_points)
            else:
                continue

            longitude = ((longitude + 180.0) % 360.0) - 180.0
            centers[_normalise_country(country_name)] = (latitude, longitude)

        return centers

    def _emit_view_changed(self):
        self.viewChanged.emit(
            self._center_latitude,
            self._center_longitude,
            self._zoom,
        )

    def _clamp_view_center(self):
        half_lon = self.longitude_span / 2.0
        half_lat = self.latitude_span / 2.0
        self._center_longitude = max(
            -180.0 + half_lon,
            min(180.0 - half_lon, self._center_longitude),
        )
        self._center_latitude = max(
            -90.0 + half_lat,
            min(90.0 - half_lat, self._center_latitude),
        )

    def set_zoom(self, zoom, anchor=None):
        zoom = max(self.MIN_ZOOM, min(self.MAX_ZOOM, float(zoom)))
        if abs(zoom - self._zoom) < 1e-6:
            return

        # Keep the geographic point under the cursor stationary while zooming.
        anchor_point = anchor if anchor is not None else self._map_rect.center()
        if self._map_rect.contains(anchor_point) and not self._map_rect.isEmpty():
            anchor_latitude, anchor_longitude = self._unproject(anchor_point)
            x_fraction = (
                anchor_point.x() - self._map_rect.left()
            ) / self._map_rect.width()
            y_fraction = (
                anchor_point.y() - self._map_rect.top()
            ) / self._map_rect.height()
            self._zoom = zoom
            self._center_longitude = (
                anchor_longitude + (0.5 - x_fraction) * self.longitude_span
            )
            self._center_latitude = (
                anchor_latitude - (0.5 - y_fraction) * self.latitude_span
            )
        else:
            self._zoom = zoom

        self._clamp_view_center()
        self.zoomChanged.emit(self._zoom)
        self._emit_view_changed()
        self.update()

    def zoom_in(self, anchor=None):
        self.set_zoom(min(self.MAX_ZOOM, self._zoom * self.ZOOM_FACTOR), anchor)

    def zoom_out(self, anchor=None):
        self.set_zoom(max(self.MIN_ZOOM, self._zoom / self.ZOOM_FACTOR), anchor)

    def reset_view(self):
        self._zoom = self.MIN_ZOOM
        self._center_longitude = 0.0
        self._center_latitude = 0.0
        self._highlighted_location = None
        self.zoomChanged.emit(self._zoom)
        self._emit_view_changed()
        self.update()

    def focus_location(
        self, latitude, longitude, zoom=4.5, accuracy_m=0.0
    ):
        """Centre the map on a specimen origin and mark it in yellow."""
        latitude = max(-90.0, min(90.0, float(latitude)))
        longitude = max(-180.0, min(180.0, float(longitude)))
        self._zoom = max(
            self.MIN_ZOOM, min(self.MAX_ZOOM, float(zoom))
        )
        self._center_latitude = latitude
        self._center_longitude = longitude
        self._clamp_view_center()
        self._highlighted_location = (
            latitude,
            longitude,
            max(0.0, float(accuracy_m or 0.0)),
        )
        self.zoomChanged.emit(self._zoom)
        self._emit_view_changed()
        self.update()

    def _calculate_map_rect(self):
        # Keep the chosen 1.7:1 world-map shape and fit it completely inside
        # the widget. The map is centred and never cropped on resize.
        available = QRectF(self.rect())
        if available.width() <= 0 or available.height() <= 0:
            return QRectF()

        map_aspect = 1.7
        available_aspect = available.width() / available.height()

        if available_aspect >= map_aspect:
            height = available.height()
            width = height * map_aspect
        else:
            width = available.width()
            height = width / map_aspect

        return QRectF(
            available.center().x() - width / 2.0,
            available.center().y() - height / 2.0,
            width,
            height,
        )

    def _project(self, longitude, latitude):
        left = self._center_longitude - self.longitude_span / 2.0
        top = self._center_latitude + self.latitude_span / 2.0
        return QPointF(
            self._map_rect.left()
            + (float(longitude) - left) / self.longitude_span
            * self._map_rect.width(),
            self._map_rect.top()
            + (top - float(latitude)) / self.latitude_span
            * self._map_rect.height(),
        )

    def _unproject(self, point):
        left = self._center_longitude - self.longitude_span / 2.0
        top = self._center_latitude + self.latitude_span / 2.0
        longitude = (
            left
            + (point.x() - self._map_rect.left())
            / self._map_rect.width() * self.longitude_span
        )
        latitude = (
            top
            - (point.y() - self._map_rect.top())
            / self._map_rect.height() * self.latitude_span
        )
        return (
            max(-90.0, min(90.0, latitude)),
            max(-180.0, min(180.0, longitude)),
        )

    def _country_at(self, longitude, latitude):
        for feature in self._features:
            properties = feature.get("properties") or {}
            name = properties.get("name") or ""
            geometry = feature.get("geometry") or {}
            geometry_type = geometry.get("type")
            coordinates = geometry.get("coordinates") or []

            polygons = (
                [coordinates] if geometry_type == "Polygon"
                else coordinates if geometry_type == "MultiPolygon"
                else []
            )

            for polygon in polygons:
                if not polygon:
                    continue
                outer = polygon[0]
                if not _point_in_ring(longitude, latitude, outer):
                    continue
                if any(
                    _point_in_ring(longitude, latitude, hole)
                    for hole in polygon[1:]
                ):
                    continue
                return name
        return ""

    def _click_accuracy_m(self, latitude):
        if self._map_rect.width() <= 0 or self._map_rect.height() <= 0:
            return 30000.0

        latitude_step = self.latitude_span / self._map_rect.height()
        longitude_step = self.longitude_span / self._map_rect.width()
        latitude_metres = 111320.0 * latitude_step
        longitude_metres = (
            111320.0
            * abs(math.cos(math.radians(latitude)))
            * longitude_step
        )
        radius = math.hypot(latitude_metres, longitude_metres) / 2.0
        return float(max(1000, round(radius / 1000.0) * 1000))

    def _select_at(self, point):
        if not self._map_rect.contains(point):
            return
        latitude, longitude = self._unproject(point)
        country = self._country_at(longitude, latitude)
        accuracy = self._click_accuracy_m(latitude)
        self._selected = (latitude, longitude, country, accuracy)
        self.update()
        self.locationSelected.emit(
            latitude, longitude, country, accuracy
        )

    def mousePressEvent(self, event):
        position = event.position()
        button = event.button()

        # In the main map, left-drag pans. In the location picker, use
        # right/middle-drag to pan so left-drag can still place the marker.
        pan_button = (
            button in {Qt.MouseButton.MiddleButton, Qt.MouseButton.RightButton}
            or (not self.selectable and button == Qt.MouseButton.LeftButton)
        )
        if pan_button and self._map_rect.contains(position):
            self._pan_active = True
            self._pan_last_pos = position
            self.setCursor(Qt.CursorShape.ClosedHandCursor)
            event.accept()
            return

        if (
            self.selectable
            and button == Qt.MouseButton.LeftButton
            and self._map_rect.contains(position)
        ):
            self._dragging = True
            self._select_at(position)
            event.accept()
            return
        super().mousePressEvent(event)

    def mouseMoveEvent(self, event):
        position = event.position()
        if self._pan_active and self._pan_last_pos is not None:
            delta = position - self._pan_last_pos
            self._center_longitude -= (
                delta.x() / max(1.0, self._map_rect.width())
                * self.longitude_span
            )
            self._center_latitude += (
                delta.y() / max(1.0, self._map_rect.height())
                * self.latitude_span
            )
            self._clamp_view_center()
            self._pan_last_pos = position
            self._emit_view_changed()
            self.update()
            event.accept()
            return

        if self.selectable and self._dragging:
            self._select_at(position)
            event.accept()
            return
        super().mouseMoveEvent(event)

    def mouseReleaseEvent(self, event):
        if event.button() in {
            Qt.MouseButton.LeftButton,
            Qt.MouseButton.MiddleButton,
            Qt.MouseButton.RightButton,
        }:
            self._dragging = False
            self._pan_active = False
            self._pan_last_pos = None
            self.setCursor(
                Qt.CursorShape.CrossCursor if self.selectable
                else Qt.CursorShape.OpenHandCursor
            )
        super().mouseReleaseEvent(event)

    def wheelEvent(self, event):
        # Plain mouse-wheel zoom is enabled on both the collection map and
        # the location picker. Use angleDelta for conventional mouse wheels
        # and pixelDelta for high-resolution wheels / trackpads.
        delta = event.angleDelta().y()
        if not delta:
            delta = event.pixelDelta().y()

        if not delta:
            event.ignore()
            return

        # One conventional wheel notch (120 units) changes zoom by 25%.
        # Fractional steps make high-resolution trackpad scrolling smoother.
        steps = float(delta) / 120.0
        target_zoom = self._zoom * (self.ZOOM_FACTOR ** steps)
        self.set_zoom(target_zoom, event.position())
        event.accept()

    def paintEvent(self, event):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        painter.fillRect(self.rect(), QColor("#111318"))

        self._map_rect = self._calculate_map_rect()
        if self._map_rect.isEmpty():
            return
        if not self._features:
            painter.setPen(QColor("#AEB6C4"))
            painter.drawText(
                self.rect(),
                Qt.AlignmentFlag.AlignCenter,
                "Offline world geometry is missing",
            )
            return

        painter.save()
        painter.setClipRect(self._map_rect)

        self._draw_graticule(painter)
        self._draw_countries(painter)
        self._draw_continent_labels(painter)
        self._draw_points(painter)
        self._draw_selected(painter)
        self._draw_highlighted_location(painter)

        painter.restore()

        painter.setPen(QColor("#7F8999"))
        painter.setFont(QFont("Sans Serif", 8))
        painter.drawText(
            self._map_rect.adjusted(9, 5, -9, -5),
            Qt.AlignmentFlag.AlignBottom | Qt.AlignmentFlag.AlignLeft,
            "OFFLINE WORLD MAP",
        )

    def _draw_graticule(self, painter):
        pen = QPen(QColor("#252D39"), 1, Qt.PenStyle.DotLine)
        painter.setPen(pen)
        painter.setBrush(Qt.BrushStyle.NoBrush)

        lon_step = max(5, 30 / self._zoom)
        lat_step = max(5, 30 / self._zoom)
        lon_left = self._center_longitude - self.longitude_span / 2.0
        lon_right = self._center_longitude + self.longitude_span / 2.0
        lat_bottom = self._center_latitude - self.latitude_span / 2.0
        lat_top = self._center_latitude + self.latitude_span / 2.0

        longitude = math.ceil(lon_left / lon_step) * lon_step
        while longitude <= lon_right:
            painter.drawLine(
                self._project(longitude, lat_top),
                self._project(longitude, lat_bottom),
            )
            longitude += lon_step

        latitude = math.ceil(lat_bottom / lat_step) * lat_step
        while latitude <= lat_top:
            painter.drawLine(
                self._project(lon_left, latitude),
                self._project(lon_right, latitude),
            )
            latitude += lat_step

    def _feature_path(self, feature):
        geometry = feature.get("geometry") or {}
        geometry_type = geometry.get("type")
        coordinates = geometry.get("coordinates") or []
        polygons = (
            [coordinates] if geometry_type == "Polygon"
            else coordinates if geometry_type == "MultiPolygon"
            else []
        )

        path = QPainterPath()
        path.setFillRule(Qt.FillRule.OddEvenFill)

        for polygon in polygons:
            for ring in polygon:
                if len(ring) < 3:
                    continue
                # Natural Earth represents Antarctica as a ring spanning the
                # full longitude range; draw it as a simple polar land band.
                if (
                    (feature.get("properties") or {}).get("name") == "Antarctica"
                    and any(
                        abs(float(ring[i][0]) - float(ring[i - 1][0])) > 180
                        for i in range(1, len(ring))
                    )
                ):
                    top_left = self._project(-180, -63)
                    top_right = self._project(180, -63)
                    bottom_right = self._project(180, -90)
                    bottom_left = self._project(-180, -90)
                    path.addPolygon(QPolygonF([
                        top_left, top_right, bottom_right, bottom_left
                    ]))
                    continue

                points = QPolygonF([
                    self._project(coordinate[0], coordinate[1])
                    for coordinate in ring
                ])
                path.addPolygon(points)
                path.closeSubpath()
        return path

    def _draw_countries(self, painter):
        painter.setPen(QPen(QColor("#3A4554"), 0.65))
        for feature in self._features:
            name = (feature.get("properties") or {}).get("name") or ""
            group = self._country_groups.get(_normalise_country(name))
            if group:
                fill = QColor(137, 121, 245, 105)
            else:
                fill = QColor("#222A35")
            painter.setBrush(QBrush(fill))
            painter.drawPath(self._feature_path(feature))

    def _draw_continent_labels(self, painter):
        labels = [
            ("NORTH AMERICA", -105, 43),
            ("SOUTH AMERICA", -62, -18),
            ("EUROPE", 18, 53),
            ("AFRICA", 20, 3),
            ("ASIA", 95, 43),
            ("OCEANIA", 142, -24),
        ]
        painter.setPen(QColor("#7A8596"))
        painter.setFont(QFont("Sans Serif", 8, QFont.Weight.DemiBold))
        for label, longitude, latitude in labels:
            point = self._project(longitude, latitude)
            painter.drawText(
                QRectF(point.x() - 55, point.y() - 9, 110, 18),
                Qt.AlignmentFlag.AlignCenter,
                label,
            )

    def _draw_points(self, painter):
        for group in self._point_groups:
            try:
                latitude = float(group["latitude"])
                longitude = float(group["longitude"])
            except (KeyError, TypeError, ValueError):
                continue

            point = self._project(longitude, latitude)
            accuracy = group.get("accuracy_m")
            if accuracy:
                self._draw_accuracy_circle(
                    painter, point, latitude, float(accuracy),
                    QColor(169, 154, 255, 65),
                )

            painter.setPen(QPen(QColor("#E2DCFF"), 1.5))
            painter.setBrush(QBrush(QColor("#8979F5")))
            painter.drawEllipse(point, 5.5, 5.5)

            count = len(group.get("specimens") or [])
            if count > 1:
                painter.setPen(QColor("#FFFFFF"))
                painter.setFont(QFont("Sans Serif", 8, QFont.Weight.Bold))
                painter.drawText(
                    QRectF(point.x() + 8, point.y() - 9, 28, 18),
                    Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignLeft,
                    str(count),
                )

    def _draw_accuracy_circle(self, painter, point, latitude, accuracy, color):
        cos_latitude = max(
            0.05, abs(math.cos(math.radians(latitude)))
        )
        radius_x = (
            accuracy / (111320.0 * cos_latitude)
            * self._map_rect.width() / 360.0
        )
        radius_y = (
            accuracy / 111320.0
            * self._map_rect.height() / 180.0
        )
        painter.setPen(QPen(QColor(169, 154, 255, 115), 1))
        painter.setBrush(QBrush(color))
        painter.drawEllipse(point, max(2.0, radius_x), max(2.0, radius_y))

    def _draw_highlighted_location(self, painter):
        """Draw the specimen selected from its detail page in yellow."""
        if not self._highlighted_location:
            return

        latitude, longitude, accuracy = self._highlighted_location
        point = self._project(longitude, latitude)

        if accuracy:
            self._draw_accuracy_circle(
                painter,
                point,
                latitude,
                accuracy,
                QColor(255, 216, 77, 55),
            )

        # A bright filled centre and two rings keep the selected specimen
        # visible above the regular purple collection markers.
        painter.setPen(QPen(QColor("#FFF4C2"), 2))
        painter.setBrush(QBrush(QColor("#FFD84D")))
        painter.drawEllipse(point, 8, 8)

        painter.setPen(QPen(QColor("#FFD84D"), 2))
        painter.setBrush(Qt.BrushStyle.NoBrush)
        painter.drawEllipse(point, 14, 14)

        painter.setPen(QPen(QColor(255, 216, 77, 125), 1))
        painter.drawEllipse(point, 19, 19)

    def _draw_selected(self, painter):
        if not self._selected:
            return
        latitude, longitude, _country, accuracy = self._selected
        point = self._project(longitude, latitude)
        if accuracy:
            self._draw_accuracy_circle(
                painter, point, latitude, accuracy,
                QColor(137, 121, 245, 35),
            )
        painter.setPen(QPen(QColor("#FFFFFF"), 2))
        painter.setBrush(QBrush(QColor("#8979F5")))
        painter.drawEllipse(point, 7, 7)
        painter.setPen(QPen(QColor("#8979F5"), 1, Qt.PenStyle.DashLine))
        painter.setBrush(Qt.BrushStyle.NoBrush)
        painter.drawEllipse(point, 13, 13)


class OfflineLocationPickerDialog(QDialog):
    """Dialog for selecting approximate specimen coordinates on the offline map."""

    def __init__(
        self,
        latitude=None,
        longitude=None,
        country="",
        accuracy_m=0.0,
        parent=None,
    ):
        super().__init__(parent)
        self.setWindowTitle("Choose origin on offline map")
        self.setMinimumSize(900, 600)
        self.resize(1120, 690)
        self._selection = None

        root = QVBoxLayout(self)
        root.setContentsMargins(18, 16, 18, 16)
        root.setSpacing(10)

        title = QLabel("Choose specimen origin")
        title.setObjectName("PageTitle")
        root.addWidget(title)

        self.instruction = QLabel(
            "Click or drag to place the marker. Use the mouse wheel or + / − "
            "to zoom; right-drag to move the map."
        )
        self.instruction.setObjectName("Subtitle")
        self.instruction.setWordWrap(True)
        root.addWidget(self.instruction)

        zoom_bar = QHBoxLayout()
        zoom_bar.addStretch()
        zoom_out_button = QPushButton("−")
        zoom_out_button.setObjectName("FormSecondaryButton")
        zoom_out_button.setFixedWidth(38)
        zoom_in_button = QPushButton("+")
        zoom_in_button.setObjectName("FormSecondaryButton")
        zoom_in_button.setFixedWidth(38)
        reset_zoom_button = QPushButton("Reset")
        reset_zoom_button.setObjectName("FormSecondaryButton")
        self.zoom_label = QLabel("100%")
        self.zoom_label.setObjectName("MapLocationMeta")
        zoom_bar.addWidget(QLabel("Zoom"))
        zoom_bar.addWidget(zoom_out_button)
        zoom_bar.addWidget(self.zoom_label)
        zoom_bar.addWidget(zoom_in_button)
        zoom_bar.addWidget(reset_zoom_button)
        root.addLayout(zoom_bar)

        self.map_widget = OfflineWorldMap(selectable=True)
        zoom_out_button.clicked.connect(
            lambda checked=False: self.map_widget.zoom_out()
        )
        zoom_in_button.clicked.connect(
            lambda checked=False: self.map_widget.zoom_in()
        )
        reset_zoom_button.clicked.connect(lambda checked=False: self.map_widget.reset_view())
        self.map_widget.zoomChanged.connect(
            lambda zoom: self.zoom_label.setText(f"{zoom * 100:.0f}%")
        )
        root.addWidget(self.map_widget, 1)

        self.coordinate_label = QLabel("No location selected")
        self.coordinate_label.setObjectName("MapSelectionValue")
        root.addWidget(self.coordinate_label)

        buttons = QDialogButtonBox()
        self.cancel_button = buttons.addButton(
            "Cancel", QDialogButtonBox.ButtonRole.RejectRole
        )
        self.use_button = buttons.addButton(
            "Use this location", QDialogButtonBox.ButtonRole.AcceptRole
        )
        self.use_button.setObjectName("PrimaryButton")
        self.use_button.setEnabled(False)
        self.cancel_button.clicked.connect(self.reject)
        self.use_button.clicked.connect(self.accept)
        root.addWidget(buttons)

        self.map_widget.locationSelected.connect(self._on_location_selected)

        if latitude is not None and longitude is not None:
            self.map_widget.set_selected_location(
                latitude, longitude, country, accuracy_m
            )
            self._selection = {
                "latitude": float(latitude),
                "longitude": float(longitude),
                "country": str(country or ""),
                "accuracy_m": float(accuracy_m or 0.0),
            }
            self._show_selection(
                float(latitude), float(longitude), str(country or ""),
                float(accuracy_m or 0.0)
            )

    @property
    def selected_location(self):
        return dict(self._selection) if self._selection else None

    def _on_location_selected(self, latitude, longitude, country, accuracy_m):
        self._selection = {
            "latitude": latitude,
            "longitude": longitude,
            "country": country,
            "accuracy_m": accuracy_m,
        }
        self._show_selection(latitude, longitude, country, accuracy_m)

    def _show_selection(self, latitude, longitude, country, accuracy_m):
        country_text = country or "Ocean / country not identified"
        self.coordinate_label.setText(
            f"{latitude:.5f}°, {longitude:.5f}°  ·  {country_text}"
        )
        self.use_button.setEnabled(True)
