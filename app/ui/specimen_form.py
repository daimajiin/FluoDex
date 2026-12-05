
from pathlib import Path
from datetime import datetime
from decimal import Decimal, InvalidOperation

from PySide6.QtCore import Qt, Signal, QDate
import math

from PySide6.QtWidgets import (
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QFormLayout,
    QLineEdit,
    QTextEdit,
    QDoubleSpinBox,
    QComboBox,
    QDateEdit,
    QPushButton,
    QLabel,
    QFrame,
    QFileDialog,
    QMessageBox,
    QCheckBox,
    QScrollArea,
    QGridLayout,
    QInputDialog,
    QDialog,
    QCompleter,
)

from app.services.specimen_service import create_specimen, update_specimen
from app.services.mineral_catalog import load_mineral_names
from app.ui.offline_world_map import OfflineLocationPickerDialog


POPULAR_CURRENCIES = [
    ("USD", "US Dollar", "$"),
    ("EUR", "Euro", "€"),
    ("RUB", "Russian Ruble", "₽"),
    ("JPY", "Japanese Yen", "¥"),
    ("CNY", "Chinese Yuan", "¥"),
]

OTHER_CURRENCIES = sorted([
    ("AED", "UAE Dirham", "د.إ"),
    ("AFN", "Afghan Afghani", "؋"),
    ("ALL", "Albanian Lek", "L"),
    ("AMD", "Armenian Dram", "֏"),
    ("ARS", "Argentine Peso", "$"),
    ("AUD", "Australian Dollar", "A$"),
    ("AZN", "Azerbaijani Manat", "₼"),
    ("BAM", "Bosnia-Herzegovina Convertible Mark", "KM"),
    ("BDT", "Bangladeshi Taka", "৳"),
    ("BGN", "Bulgarian Lev", "лв"),
    ("BHD", "Bahraini Dinar", "د.ب"),
    ("BRL", "Brazilian Real", "R$"),
    ("BYN", "Belarusian Ruble", "Br"),
    ("CAD", "Canadian Dollar", "C$"),
    ("CHF", "Swiss Franc", "Fr"),
    ("CLP", "Chilean Peso", "$"),
    ("COP", "Colombian Peso", "$"),
    ("CZK", "Czech Koruna", "Kč"),
    ("DKK", "Danish Krone", "kr"),
    ("DZD", "Algerian Dinar", "د.ج"),
    ("EGP", "Egyptian Pound", "E£"),
    ("GBP", "British Pound", "£"),
    ("GEL", "Georgian Lari", "₾"),
    ("HKD", "Hong Kong Dollar", "HK$"),
    ("HUF", "Hungarian Forint", "Ft"),
    ("IDR", "Indonesian Rupiah", "Rp"),
    ("ILS", "Israeli New Shekel", "₪"),
    ("INR", "Indian Rupee", "₹"),
    ("ISK", "Icelandic Króna", "kr"),
    ("KRW", "South Korean Won", "₩"),
    ("KWD", "Kuwaiti Dinar", "د.ك"),
    ("KZT", "Kazakhstani Tenge", "₸"),
    ("MAD", "Moroccan Dirham", "د.م."),
    ("MXN", "Mexican Peso", "$"),
    ("MYR", "Malaysian Ringgit", "RM"),
    ("NGN", "Nigerian Naira", "₦"),
    ("NOK", "Norwegian Krone", "kr"),
    ("NZD", "New Zealand Dollar", "NZ$"),
    ("OMR", "Omani Rial", "ر.ع."),
    ("PEN", "Peruvian Sol", "S/"),
    ("PHP", "Philippine Peso", "₱"),
    ("PKR", "Pakistani Rupee", "₨"),
    ("PLN", "Polish Złoty", "zł"),
    ("QAR", "Qatari Riyal", "ر.ق"),
    ("RON", "Romanian Leu", "lei"),
    ("RSD", "Serbian Dinar", "дин."),
    ("SAR", "Saudi Riyal", "ر.س"),
    ("SEK", "Swedish Krona", "kr"),
    ("SGD", "Singapore Dollar", "S$"),
    ("THB", "Thai Baht", "฿"),
    ("TRY", "Turkish Lira", "₺"),
    ("TWD", "New Taiwan Dollar", "NT$"),
    ("UAH", "Ukrainian Hryvnia", "₴"),
    ("UYU", "Uruguayan Peso", "$U"),
    ("VND", "Vietnamese Đồng", "₫"),
    ("ZAR", "South African Rand", "R"),
], key=lambda item: item[1].casefold())


class NoWheelComboBox(QComboBox):
    """Keep the mouse wheel available for scrolling the containing form."""

    def wheelEvent(self, event):
        event.ignore()


class NoWheelDoubleSpinBox(QDoubleSpinBox):
    """Do not modify numeric values when the pointer is over the field."""

    def wheelEvent(self, event):
        event.ignore()


class NoWheelDateEdit(QDateEdit):
    """Do not change dates as a side effect of scrolling the form."""

    def wheelEvent(self, event):
        event.ignore()



def attach_mineral_completer(line_edit):
    """Offer offline catalog matches while keeping custom names editable."""
    completer = QCompleter(list(load_mineral_names()), line_edit)
    completer.setCaseSensitivity(Qt.CaseSensitivity.CaseInsensitive)
    completer.setFilterMode(Qt.MatchFlag.MatchContains)
    completer.setCompletionMode(QCompleter.CompletionMode.PopupCompletion)
    line_edit.setCompleter(completer)
    return completer


def parse_wavelength(value, *, allow_empty=False):
    """Parse a positive wavelength without imposing an artificial range."""
    text = str(value or "").strip().replace(",", ".")
    if not text:
        if allow_empty:
            return None
        raise ValueError("Enter a wavelength in nm, or disable the wavelength field.")

    try:
        number = float(text)
    except ValueError as error:
        raise ValueError(f"Invalid wavelength: {value!r}. Enter a positive number.") from error

    if not math.isfinite(number) or number <= 0:
        raise ValueError("Wavelength must be a positive finite number.")

    return int(number) if number.is_integer() else number


def format_wavelength(value):
    if value is None:
        return ""
    number = float(value)
    return str(int(number)) if number.is_integer() else f"{number:g}"


class FluorescenceRow(QFrame):
    def __init__(self):
        super().__init__()

        self.setObjectName("ActivityRow")

        layout = QGridLayout(self)

        self.wavelength = QLineEdit("365")
        self.wavelength.setPlaceholderText("e.g. 254, 310, 365")

        self.uv_type = NoWheelComboBox()
        self.uv_type.addItems([
            "UVA / LW",
            "UVB / MW",
            "UVC / SW",
            "Other",
        ])

        self.color = QLineEdit()
        self.color.setPlaceholderText("e.g. Electric blue")

        self.intensity = NoWheelComboBox()
        self.intensity.addItems([
            "Not specified",
            "Weak",
            "Moderate",
            "Strong",
            "Very strong",
        ])

        self.phosphorescence = QCheckBox(
            "Phosphorescence"
        )

        self.duration = QLineEdit()
        self.duration.setPlaceholderText(
            "e.g. 5 seconds"
        )

        self.notes = QLineEdit()
        self.notes.setPlaceholderText(
            "Additional observations"
        )

        layout.addWidget(QLabel("Wavelength"), 0, 0)
        layout.addWidget(self.wavelength, 0, 1)

        layout.addWidget(QLabel("UV type"), 0, 2)
        layout.addWidget(self.uv_type, 0, 3)

        layout.addWidget(QLabel("Emission color"), 1, 0)
        layout.addWidget(self.color, 1, 1)

        layout.addWidget(QLabel("Intensity"), 1, 2)
        layout.addWidget(self.intensity, 1, 3)

        layout.addWidget(self.phosphorescence, 2, 0, 1, 2)
        layout.addWidget(self.duration, 2, 2, 1, 2)

        layout.addWidget(QLabel("Notes"), 3, 0)
        layout.addWidget(self.notes, 3, 1, 1, 3)

    def get_data(self):
        return {
            "wavelength_nm": parse_wavelength(self.wavelength.text()),
            "uv_type": self.uv_type.currentText(),
            "emission_color": self.color.text().strip() or None,
            "intensity": (
                self.intensity.currentText()
                if self.intensity.currentIndex() > 0
                else None
            ),
            "phosphorescence": self.phosphorescence.isChecked(),
            "phosphorescence_duration": (
                self.duration.text().strip() or None
            ),
            "notes": self.notes.text().strip() or None,
        }


class SecondaryMineralRow(QFrame):
    """Single additional mineral name input."""

    def __init__(self, remove_callback, placeholder="e.g. Calcite"):
        super().__init__()
        self.setObjectName("ActivityRow")

        layout = QHBoxLayout(self)
        layout.setContentsMargins(10, 6, 10, 6)

        self.name = QLineEdit()
        self.name.setPlaceholderText(placeholder)
        attach_mineral_completer(self.name)
        layout.addWidget(self.name, 1)

        remove_button = QPushButton("Remove")
        remove_button.setObjectName("FormSecondaryButton")
        remove_button.clicked.connect(remove_callback)
        layout.addWidget(remove_button)

    def get_name(self):
        return self.name.text().strip()


class ExistingPhotoRow(QFrame):
    """Edit an existing photo, mark it as primary, or request its deletion."""

    primary_requested = Signal(object)
    delete_requested = Signal(object)

    def __init__(self, photo, parent=None):
        super().__init__(parent)
        self.photo_id = photo["id"]
        self.photo_name = Path(photo["path"]).name
        self.is_primary = bool(photo.get("is_primary"))
        self.setObjectName("ActivityRow")

        layout = QHBoxLayout(self)
        layout.setContentsMargins(10, 5, 10, 5)
        layout.setSpacing(8)

        filename = QLabel(self.photo_name)
        filename.setToolTip(photo["path"])
        layout.addWidget(filename, 1)

        self.photo_type = NoWheelComboBox()
        self.photo_type.addItem("Normal", "normal")
        self.photo_type.addItem("UV / wavelength", "uv")
        self.photo_type.addItem("Not specified", "not_specified")

        wavelength = photo.get("wavelength")
        current_type = (
            "uv" if wavelength is not None
            else photo.get("type", "not_specified")
        )
        if current_type not in {"normal", "uv", "not_specified"}:
            current_type = "not_specified"

        index = self.photo_type.findData(current_type)
        self.photo_type.setCurrentIndex(max(0, index))
        layout.addWidget(self.photo_type)

        self.wavelength = QLineEdit(format_wavelength(wavelength))
        self.wavelength.setPlaceholderText("Wavelength in nm")
        self.wavelength.setEnabled(current_type == "uv")
        self.photo_type.currentIndexChanged.connect(
            self.update_wavelength_enabled
        )
        layout.addWidget(self.wavelength)

        self.primary_button = QPushButton()
        self.primary_button.setObjectName("PhotoPrimaryButton")
        self.primary_button.clicked.connect(
            lambda: self.primary_requested.emit(self)
        )
        layout.addWidget(self.primary_button)

        self.delete_button = QPushButton("Delete")
        self.delete_button.setObjectName("PhotoDeleteButton")
        self.delete_button.clicked.connect(
            lambda: self.delete_requested.emit(self)
        )
        layout.addWidget(self.delete_button)

        self.set_primary(self.is_primary)

    def set_primary(self, is_primary):
        self.is_primary = bool(is_primary)
        self.primary_button.setText(
            "★ Main photo" if self.is_primary else "Set as main"
        )
        self.primary_button.setEnabled(not self.is_primary)
        self.primary_button.setToolTip(
            "This photo is shown in the All Photos gallery"
            if self.is_primary else
            "Use this photo as the specimen's main gallery image"
        )

    def update_wavelength_enabled(self):
        self.wavelength.setEnabled(
            self.photo_type.currentData() == "uv"
        )

    def get_data(self):
        photo_type = self.photo_type.currentData()
        wavelength = (
            parse_wavelength(self.wavelength.text())
            if photo_type == "uv"
            else None
        )
        return self.photo_id, {
            "photo_type": photo_type,
            "wavelength_nm": wavelength,
        }


class NewPhotoRow(QFrame):
    """A newly selected photo that can be removed or made the main image."""

    primary_requested = Signal(object)
    delete_requested = Signal(object)

    def __init__(self, photo_item, is_primary=False, parent=None):
        super().__init__(parent)
        self.photo_item = photo_item
        self.photo_name = Path(photo_item[0]).name
        self.is_primary = bool(is_primary)
        self.setObjectName("ActivityRow")

        layout = QHBoxLayout(self)
        layout.setContentsMargins(10, 5, 10, 5)
        layout.setSpacing(8)

        filename = QLabel(self.photo_name)
        filename.setToolTip(str(photo_item[0]))
        layout.addWidget(filename, 1)

        photo_type, wavelength = photo_item[1], photo_item[2]
        if photo_type == "uv" and wavelength is not None:
            kind = f"{format_wavelength(wavelength)} nm"
        elif photo_type == "normal":
            kind = "Normal"
        else:
            kind = "Not specified"

        kind_label = QLabel(kind)
        kind_label.setObjectName("Subtitle")
        layout.addWidget(kind_label)

        self.primary_button = QPushButton()
        self.primary_button.setObjectName("PhotoPrimaryButton")
        self.primary_button.clicked.connect(
            lambda: self.primary_requested.emit(self)
        )
        layout.addWidget(self.primary_button)

        self.delete_button = QPushButton("Remove")
        self.delete_button.setObjectName("PhotoDeleteButton")
        self.delete_button.clicked.connect(
            lambda: self.delete_requested.emit(self)
        )
        layout.addWidget(self.delete_button)

        self.set_primary(self.is_primary)

    def set_primary(self, is_primary):
        self.is_primary = bool(is_primary)
        self.primary_button.setText(
            "★ Main photo" if self.is_primary else "Set as main"
        )
        self.primary_button.setEnabled(not self.is_primary)
        self.primary_button.setToolTip(
            "This photo is shown in the All Photos gallery"
            if self.is_primary else
            "Use this photo as the specimen's main gallery image"
        )

    def get_data(self):
        return self.photo_item


class SpecimenForm(QWidget):
    saved = Signal(str)

    def __init__(self):
        super().__init__()
        self.setObjectName("SpecimenFormPage")
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)

        self.photo_files = []
        self.existing_photo_rows = []
        self.new_photo_rows = []
        self.deleted_photo_ids = set()
        self.existing_photos_layout = None
        self.editing_specimen_id = None
        self.existing_photo_count = 0
        self._coordinate_accuracy_m = None
        self.form_title = None
        self.form_subtitle = None
        self.save_button = None
        self.fluorescence_rows = []
        self.secondary_mineral_rows = []
        self.additional_name_rows = []

        self.build_ui()

    def build_ui(self):
        root = QVBoxLayout(self)
        root.setContentsMargins(30, 25, 30, 25)

        header = QHBoxLayout()

        title = QLabel("Add specimen")
        title.setObjectName("PageTitle")
        self.form_title = title

        header.addWidget(title)
        header.addStretch()

        root.addLayout(header)

        subtitle = QLabel(
            "Register a new specimen in your collection."
        )
        subtitle.setObjectName("Subtitle")
        self.form_subtitle = subtitle
        root.addWidget(subtitle)

        scroll = QScrollArea()
        self.scroll = scroll
        scroll.setObjectName("SpecimenFormScroll")
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        scroll.setHorizontalScrollBarPolicy(
            Qt.ScrollBarPolicy.ScrollBarAlwaysOff
        )
        scroll.viewport().setObjectName("SpecimenFormViewport")

        content = QWidget()
        content.setObjectName("SpecimenFormContent")
        content.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)
        layout = QVBoxLayout(content)
        layout.setContentsMargins(4, 12, 14, 14)
        layout.setSpacing(22)

        # BASIC INFORMATION

        layout.addWidget(self.section_title(
            "01  ·  Mineral information"
        ))

        form = QFormLayout()
        form.setFieldGrowthPolicy(
            QFormLayout.FieldGrowthPolicy.AllNonFixedFieldsGrow
        )
        form.setLabelAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter
        )
        form.setFormAlignment(Qt.AlignmentFlag.AlignTop)
        form.setHorizontalSpacing(18)
        form.setVerticalSpacing(12)
        form.setSpacing(12)

        self.name = QLineEdit()
        self.name.setPlaceholderText("Start typing a mineral name...")
        self.name.setToolTip(
            "Suggestions come from the offline mineral catalog. "
            "You can still enter a custom name."
        )
        self.name_completer = attach_mineral_completer(self.name)

        self.variety = QLineEdit()
        self.variety.setPlaceholderText("Purple Fluorite")

        self.formula = QLineEdit()
        self.formula.setPlaceholderText("CaF₂")

        form.addRow("Mineral name *", self.name)
        form.addRow("Variety", self.variety)
        form.addRow("Chemical formula", self.formula)

        layout.addLayout(form)

        # SPECIMEN PROPERTIES

        layout.addWidget(self.section_title(
            "02  ·  Specimen properties"
        ))

        self.radioactivity_level = NoWheelComboBox()
        self.toxicity_level = NoWheelComboBox()
        for level, label in [
            (0, "0 · None"),
            (1, "1 · Low"),
            (2, "2 · Medium"),
            (3, "3 · High"),
        ]:
            self.radioactivity_level.addItem(label, level)
            self.toxicity_level.addItem(label, level)

        self.radioactivity_level.setToolTip(
            "Collection scale: 0 = none, 1 = low, 2 = medium, 3 = high."
        )
        self.toxicity_level.setToolTip(
            "Collection scale: 0 = none, 1 = low, 2 = medium, 3 = high."
        )

        self.hygroscopic = QCheckBox("Yes")
        self.hygroscopic.setToolTip(
            "Enable if the specimen absorbs moisture from the air."
        )

        properties_row = QWidget()
        properties_layout = QHBoxLayout(properties_row)
        properties_layout.setContentsMargins(0, 0, 0, 0)
        properties_layout.setSpacing(12)
        properties_layout.addWidget(
            self.compact_field(
                "Radioactivity level", self.radioactivity_level,
                min_width=145,
            ),
            1,
        )
        properties_layout.addWidget(
            self.compact_field(
                "Toxicity level", self.toxicity_level,
                min_width=145,
            ),
            1,
        )
        properties_layout.addWidget(
            self.compact_field(
                "Hygroscopic", self.hygroscopic,
                min_width=100,
            ),
            1,
        )
        layout.addWidget(properties_row)

        properties_note = QLabel(
            "Levels are a collection reference scale: 0 = none, "
            "1 = low, 2 = medium, 3 = high."
        )
        properties_note.setObjectName("Subtitle")
        properties_note.setWordWrap(True)
        layout.addWidget(properties_note)

        # ALTERNATE NAMES

        layout.addWidget(self.section_title(
            "03  ·  Additional names"
        ))

        self.additional_names_layout = QVBoxLayout()
        self.additional_names_layout.setSpacing(8)
        layout.addLayout(self.additional_names_layout)

        add_name = QPushButton("+ Add another name")
        add_name.setObjectName("FormSecondaryButton")
        add_name.clicked.connect(self.add_additional_name_row)
        layout.addWidget(add_name)

        # ADDITIONAL MINERALS

        layout.addWidget(self.section_title(
            "04  ·  Additional minerals"
        ))

        self.secondary_minerals_layout = QVBoxLayout()
        self.secondary_minerals_layout.setSpacing(8)
        layout.addLayout(self.secondary_minerals_layout)

        add_mineral = QPushButton("+ Add another mineral")
        add_mineral.setObjectName("FormSecondaryButton")
        add_mineral.clicked.connect(self.add_secondary_mineral_row)
        layout.addWidget(add_mineral)

        # LOCALITY

        layout.addWidget(self.section_title(
            "05  ·  Origin"
        ))

        origin = QFormLayout()
        origin.setFieldGrowthPolicy(
            QFormLayout.FieldGrowthPolicy.AllNonFixedFieldsGrow
        )
        origin.setLabelAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter
        )
        origin.setFormAlignment(Qt.AlignmentFlag.AlignTop)
        origin.setHorizontalSpacing(18)
        origin.setVerticalSpacing(12)

        self.locality = QLineEdit()
        self.locality.setPlaceholderText("Rogerley Mine, quarry, deposit...")

        self.country = QLineEdit()
        self.country.setPlaceholderText("England")

        self.region = QLineEdit()
        self.region.setPlaceholderText("County Durham")

        self.latitude = QLineEdit()
        self.latitude.setPlaceholderText("e.g. 54.7201")
        self.latitude.setToolTip("Latitude in decimal degrees")

        self.longitude = QLineEdit()
        self.longitude.setPlaceholderText("e.g. -2.1302")
        self.longitude.setToolTip("Longitude in decimal degrees")

        self.coordinate_source = QLineEdit()
        self.coordinate_source.setPlaceholderText(
            "GPS, geological map, museum label, estimated..."
        )

        self.pick_location_button = QPushButton("Choose on offline map…")
        self.pick_location_button.setObjectName("FormSecondaryButton")
        self.pick_location_button.clicked.connect(self.open_location_picker)

        origin.addRow("Mine / Locality", self.locality)
        origin.addRow("Region", self.region)
        origin.addRow("Country", self.country)
        coordinates_row = QWidget()
        coordinates_layout = QHBoxLayout(coordinates_row)
        coordinates_layout.setContentsMargins(0, 0, 0, 0)
        coordinates_layout.setSpacing(12)
        coordinates_layout.addWidget(
            self.compact_field("Latitude", self.latitude, min_width=100),
            1,
        )
        coordinates_layout.addWidget(
            self.compact_field("Longitude", self.longitude, min_width=100),
            1,
        )
        origin.addRow("Coordinates", coordinates_row)
        origin.addRow("Pick coordinates", self.pick_location_button)
        origin.addRow("Coordinate source", self.coordinate_source)

        layout.addLayout(origin)

        origin_note = QLabel(
            "All origin details are optional. Enter only what you know: "
            "country, region, locality, or coordinates. You can save a "
            "specimen without any location information."
        )
        origin_note.setObjectName("Subtitle")
        origin_note.setWordWrap(True)
        layout.addWidget(origin_note)

        # PHYSICAL DATA

        layout.addWidget(self.section_title(
            "06  ·  Physical characteristics"
        ))

        self.weight = self.double_field(0, 100000, 2)
        self.length = self.double_field(0, 10000, 1)
        self.width = self.double_field(0, 10000, 1)
        self.height = self.double_field(0, 10000, 1)

        physical_row = QWidget()
        physical_layout = QHBoxLayout(physical_row)
        physical_layout.setContentsMargins(0, 0, 0, 0)
        physical_layout.setSpacing(12)

        for label, field in [
            ("Weight (g)", self.weight),
            ("Length (mm)", self.length),
            ("Width (mm)", self.width),
            ("Height (mm)", self.height),
        ]:
            physical_layout.addWidget(
                self.compact_field(label, field, min_width=90),
                1,
            )

        layout.addWidget(physical_row)

        # ACQUISITION

        layout.addWidget(self.section_title(
            "07  ·  Acquisition"
        ))

        acquisition = QFormLayout()
        acquisition.setFieldGrowthPolicy(
            QFormLayout.FieldGrowthPolicy.AllNonFixedFieldsGrow
        )
        acquisition.setLabelAlignment(
            Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter
        )
        acquisition.setFormAlignment(Qt.AlignmentFlag.AlignTop)
        acquisition.setHorizontalSpacing(18)
        acquisition.setVerticalSpacing(12)

        self.acquisition_date = NoWheelDateEdit()
        self.acquisition_date.setCalendarPopup(True)
        self.acquisition_date.setDate(QDate.currentDate())
        self.acquisition_date.setSpecialValueText("Unknown")
        self.acquisition_date.setMinimumDate(
            QDate(1900, 1, 1)
        )

        self.acquisition_date.setDate(
            QDate.currentDate()
        )

        self.source = QLineEdit()
        self.source.setPlaceholderText(
            "Dealer, mineral show, private collection..."
        )

        self.purchase_price = QLineEdit()
        self.purchase_price.setPlaceholderText("e.g. 125.00")
        self.purchase_price.setMaxLength(20)
        self.purchase_price.setToolTip(
            "Enter the amount paid. Use a dot or comma for decimals."
        )

        self.purchase_currency = NoWheelComboBox()
        self.purchase_currency.addItem("— Select currency —", "")
        for code, name, symbol in POPULAR_CURRENCIES:
            self.purchase_currency.addItem(
                f"{code} — {name} ({symbol})", code
            )
        for code, name, symbol in OTHER_CURRENCIES:
            self.purchase_currency.addItem(
                f"{code} — {name} ({symbol})", code
            )

        purchase_fields = QWidget()
        purchase_layout = QHBoxLayout(purchase_fields)
        purchase_layout.setContentsMargins(0, 0, 0, 0)
        purchase_layout.setSpacing(10)
        purchase_layout.addWidget(
            self.compact_field("Amount", self.purchase_price, min_width=120),
            2,
        )
        purchase_layout.addWidget(
            self.compact_field("Currency", self.purchase_currency, min_width=210),
            3,
        )

        acquisition.addRow(
            "Acquisition date",
            self.acquisition_date
        )
        acquisition.addRow("Acquired from", self.source)
        acquisition.addRow("Purchase price", purchase_fields)

        layout.addLayout(acquisition)

        # FLUORESCENCE

        layout.addWidget(self.section_title(
            "08  ·  Fluorescence properties"
        ))

        self.fluorescence_layout = QVBoxLayout()
        self.fluorescence_layout.setSpacing(10)

        layout.addLayout(self.fluorescence_layout)

        add_reaction = QPushButton("+ Add UV reaction")
        add_reaction.setObjectName("FormSecondaryButton")
        add_reaction.clicked.connect(
            self.add_fluorescence_row
        )

        layout.addWidget(add_reaction)

        self.add_fluorescence_row()

        # PHOTOGRAPHS

        layout.addWidget(self.section_title(
            "09  ·  Photographs"
        ))

        self.photo_label = QLabel(
            "No photographs selected"
        )
        self.photo_label.setObjectName("Subtitle")

        add_photos = QPushButton("+ Select photographs")
        add_photos.setObjectName("FormSecondaryButton")
        add_photos.clicked.connect(self.select_photos)

        layout.addWidget(add_photos)
        layout.addWidget(self.photo_label)

        self.existing_photos_layout = QVBoxLayout()
        self.existing_photos_layout.setSpacing(6)
        layout.addLayout(self.existing_photos_layout)

        # DESCRIPTION

        layout.addWidget(self.section_title(
            "10  ·  Description"
        ))

        self.description = QTextEdit()
        self.description.setObjectName("FormDescription")
        self.description.setPlaceholderText(
            "Describe the specimen, crystal habit, "
            "condition, observations..."
        )
        self.description.setMaximumHeight(120)

        layout.addWidget(self.description)

        scroll.setWidget(content)
        root.addWidget(scroll, 1)

        # ACTIONS

        actions = QHBoxLayout()

        cancel = QPushButton("Clear form")
        cancel.setObjectName("FormSecondaryButton")
        cancel.clicked.connect(self.clear_form)

        save = QPushButton("Save specimen")
        save.setObjectName("PrimaryButton")
        save.clicked.connect(self.save_specimen)
        self.save_button = save

        actions.addWidget(cancel)
        actions.addStretch()
        actions.addWidget(save)

        root.addLayout(actions)

    def section_title(self, text):
        label = QLabel(text)
        label.setObjectName("FormSectionTitle")
        return label

    def compact_field(self, label_text, field, min_width=0):
        """Create a compact field with its label directly above the input."""
        container = QWidget()
        field_layout = QVBoxLayout(container)
        field_layout.setContentsMargins(0, 0, 0, 0)
        field_layout.setSpacing(4)

        label = QLabel(label_text)
        label.setObjectName("Subtitle")
        field_layout.addWidget(label)

        if min_width:
            field.setMinimumWidth(min_width)
        field_layout.addWidget(field)

        return container

    def double_field(self, minimum, maximum, decimals):
        field = NoWheelDoubleSpinBox()
        field.setRange(minimum, maximum)
        field.setDecimals(decimals)
        field.setSpecialValueText("Not specified")
        return field

    def add_fluorescence_row(self):
        row = FluorescenceRow()
        self.fluorescence_rows.append(row)

        self.fluorescence_layout.addWidget(row)

    def add_additional_name_row(self):
        row = SecondaryMineralRow(
            lambda: self.remove_additional_name_row(row),
            placeholder="e.g. Flussspat",
        )
        self.additional_name_rows.append(row)
        self.additional_names_layout.addWidget(row)

    def remove_additional_name_row(self, row):
        if row in self.additional_name_rows:
            self.additional_name_rows.remove(row)
            self.additional_names_layout.removeWidget(row)
            row.deleteLater()

    def add_secondary_mineral_row(self):
        row = SecondaryMineralRow(
            lambda: self.remove_secondary_mineral_row(row),
            placeholder="e.g. Calcite",
        )
        self.secondary_mineral_rows.append(row)
        self.secondary_minerals_layout.addWidget(row)

    def remove_secondary_mineral_row(self, row):
        if row in self.secondary_mineral_rows:
            self.secondary_mineral_rows.remove(row)
            self.secondary_minerals_layout.removeWidget(row)
            row.deleteLater()

    def select_photos(self):
        files, _ = QFileDialog.getOpenFileNames(
            self,
            "Select specimen photographs",
            "",
            "Images (*.jpg *.jpeg *.png *.tif *.tiff *.webp)",
        )

        if not files:
            return

        photo_kind, accepted = QInputDialog.getItem(
            self,
            "Photograph type",
            "How were these photographs taken?",
            ["Normal", "UV / wavelength", "Not specified"],
            0,
            False,
        )

        if not accepted:
            return

        if photo_kind == "UV / wavelength":
            wavelength_text, accepted = QInputDialog.getText(
                self,
                "Photograph wavelength",
                "Enter wavelength in nm (for example 254, 295, 310 or 365). "
                "Any positive value, including decimals, is accepted:",
            )
            if not accepted:
                return

            try:
                wavelength = parse_wavelength(wavelength_text)
            except ValueError as error:
                QMessageBox.warning(self, "Invalid wavelength", str(error))
                return

            photo_type = "uv"
            assigned = f"{format_wavelength(wavelength)} nm"
        elif photo_kind == "Normal":
            photo_type = "normal"
            wavelength = None
            assigned = "Normal"
        else:
            photo_type = "not_specified"
            wavelength = None
            assigned = "Not specified"

        for file_path in files:
            photo_item = (file_path, photo_type, wavelength)
            self.photo_files.append(photo_item)
            row = NewPhotoRow(
                photo_item,
                is_primary=not self.all_photo_rows(),
            )
            row.primary_requested.connect(self.set_primary_photo)
            row.delete_requested.connect(self.remove_new_photo_row)
            self.new_photo_rows.append(row)
            self.existing_photos_layout.addWidget(row)

        self.ensure_primary_photo()
        self.update_photo_label()

    def all_photo_rows(self):
        return self.existing_photo_rows + self.new_photo_rows

    def set_primary_photo(self, selected_row):
        for row in self.all_photo_rows():
            row.set_primary(row is selected_row)
        self.update_photo_label()

    def ensure_primary_photo(self):
        rows = self.all_photo_rows()
        if not rows:
            self.update_photo_label()
            return

        primary_rows = [row for row in rows if row.is_primary]
        selected = primary_rows[0] if primary_rows else rows[0]
        for row in rows:
            row.set_primary(row is selected)

        self.update_photo_label()

    def update_photo_label(self):
        existing_count = len(self.existing_photo_rows)
        new_count = len(self.new_photo_rows)
        total = existing_count + new_count

        if total == 0:
            self.photo_label.setText("No photographs selected")
        else:
            self.photo_label.setText(
                f"{existing_count} existing · {new_count} new · "
                f"{total} photograph(s). The ★ main photo is shown in All Photos."
            )

    def remove_existing_photo_row(self, row):
        answer = QMessageBox.question(
            self,
            "Delete photograph",
            f"Delete '{row.photo_name}' permanently from this specimen?",
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
            QMessageBox.StandardButton.No,
        )
        if answer != QMessageBox.StandardButton.Yes:
            return

        was_primary = row.is_primary
        self.deleted_photo_ids.add(row.photo_id)
        self.existing_photo_rows.remove(row)
        self.existing_photos_layout.removeWidget(row)
        row.deleteLater()

        if was_primary:
            self.ensure_primary_photo()
        else:
            self.update_photo_label()

    def remove_new_photo_row(self, row):
        if row not in self.new_photo_rows:
            return

        was_primary = row.is_primary
        index = self.new_photo_rows.index(row)
        self.new_photo_rows.pop(index)
        if index < len(self.photo_files):
            self.photo_files.pop(index)

        self.existing_photos_layout.removeWidget(row)
        row.deleteLater()

        if was_primary:
            self.ensure_primary_photo()
        else:
            self.update_photo_label()

    def save_specimen(self):
        mineral_name = self.name.text().strip()

        if not mineral_name:
            QMessageBox.warning(
                self,
                "Missing information",
                "Please enter the mineral name.",
            )
            return

        def parse_coordinate(field, minimum, maximum, label):
            raw = field.text().strip().replace(",", ".")
            if not raw:
                return None
            try:
                value = float(raw)
            except ValueError:
                raise ValueError(f"{label} must be a decimal number.")
            if not math.isfinite(value) or not minimum <= value <= maximum:
                raise ValueError(
                    f"{label} must be between {minimum} and {maximum}."
                )
            return value

        try:
            latitude = parse_coordinate(
                self.latitude, -90, 90, "Latitude"
            )
            longitude = parse_coordinate(
                self.longitude, -180, 180, "Longitude"
            )
        except ValueError as error:
            QMessageBox.warning(self, "Invalid coordinates", str(error))
            return

        if (latitude is None) != (longitude is None):
            QMessageBox.warning(
                self,
                "Incomplete coordinates",
                "Enter both latitude and longitude, or leave both empty.",
            )
            return

        purchase_price = None
        purchase_currency = None
        raw_purchase_price = self.purchase_price.text().strip()
        if raw_purchase_price:
            try:
                parsed_price = Decimal(
                    raw_purchase_price.replace(",", ".")
                )
                if not parsed_price.is_finite() or parsed_price < 0:
                    raise InvalidOperation
                purchase_price = parsed_price.quantize(Decimal("0.01"))
            except (InvalidOperation, ValueError):
                QMessageBox.warning(
                    self,
                    "Invalid purchase price",
                    "Enter a non-negative amount with no more than 2 decimal places.",
                )
                return

            if parsed_price != purchase_price:
                QMessageBox.warning(
                    self,
                    "Invalid purchase price",
                    "Purchase price can have no more than 2 decimal places.",
                )
                return

            if parsed_price > Decimal("999999999999.99"):
                QMessageBox.warning(
                    self,
                    "Invalid purchase price",
                    "Purchase price is too large.",
                )
                return

            purchase_currency = self.purchase_currency.currentData()
            if not purchase_currency:
                QMessageBox.warning(
                    self,
                    "Currency required",
                    "Please select the currency used for this purchase.",
                )
                return

        locality_name = self.locality.text().strip() or None
        country = self.country.text().strip() or None
        region = self.region.text().strip() or None

        # Origin precision is inferred automatically from the most specific
        # information available; there is no separate level selector.
        if locality_name:
            location_level = "locality"
        elif latitude is not None and longitude is not None:
            location_level = "coordinates"
        elif region:
            location_level = "region"
        elif country:
            location_level = "country"
        else:
            location_level = "unknown"

        data = {
            "mineral_name": mineral_name,
            "additional_names": [
                row.get_name()
                for row in self.additional_name_rows
                if row.get_name()
            ],
            "variety": self.variety.text().strip() or None,
            "chemical_formula": self.formula.text().strip() or None,
            "radioactivity_level": int(
                self.radioactivity_level.currentData() or 0
            ),
            "toxicity_level": int(
                self.toxicity_level.currentData() or 0
            ),
            "hygroscopic": self.hygroscopic.isChecked(),
            "secondary_minerals": [
                row.get_name()
                for row in self.secondary_mineral_rows
                if row.get_name()
            ],
            "locality_name": locality_name,
            "country": country,
            "region": region,
            "location_level": location_level,
            "latitude": latitude,
            "longitude": longitude,
            "coordinate_accuracy_m": self._coordinate_accuracy_m,
            "coordinate_source": (
                self.coordinate_source.text().strip() or None
            ),
            "weight_grams": self.weight.value() or None,
            "length_mm": self.length.value() or None,
            "width_mm": self.width.value() or None,
            "height_mm": self.height.value() or None,
            "acquisition_source": self.source.text().strip() or None,
            "purchase_price": purchase_price,
            "purchase_currency": purchase_currency,
            "description": self.description.toPlainText().strip() or None,
        }

        date = self.acquisition_date.date()

        if date > self.acquisition_date.minimumDate():
           data["acquisition_date"] = datetime.combine(
           date.toPython(),
           datetime.min.time()
           )

        try:
            reactions = [
                row.get_data()
                for row in self.fluorescence_rows
            ]

            reactions = [
                item for item in reactions
                if item["emission_color"]
                or item["notes"]
                or item["intensity"]
                or item["phosphorescence"]
            ]

            selected_primary = next(
                (row for row in self.all_photo_rows() if row.is_primary),
                None,
            )
            new_photo_files = [
                row.get_data() for row in self.new_photo_rows
            ]

            if self.editing_specimen_id is not None:
                existing_photo_data = dict(
                    row.get_data() for row in self.existing_photo_rows
                )
                primary_photo_key = None
                if selected_primary is not None:
                    if isinstance(selected_primary, ExistingPhotoRow):
                        primary_photo_key = (
                            f"existing:{selected_primary.photo_id}"
                        )
                    else:
                        primary_photo_key = (
                            f"new:{self.new_photo_rows.index(selected_primary)}"
                        )

                code = update_specimen(
                    self.editing_specimen_id,
                    data,
                    reactions,
                    new_photo_files,
                    existing_photo_data,
                    deleted_photo_ids=self.deleted_photo_ids,
                    primary_photo_key=primary_photo_key,
                )
                message = f"Specimen successfully updated!\n\nID: {code}"
            else:
                primary_photo_index = (
                    self.new_photo_rows.index(selected_primary)
                    if selected_primary in self.new_photo_rows
                    else None
                )
                code = create_specimen(
                    data,
                    reactions,
                    new_photo_files,
                    primary_photo_index=primary_photo_index,
                )
                message = f"Specimen successfully created!\n\nID: {code}"

            QMessageBox.information(
                self,
                "Specimen saved",
                message,
            )

            self.clear_form()
            self.saved.emit(code)

        except Exception as error:
            QMessageBox.critical(
                self,
                "Save error",
                str(error),
            )

    def open_location_picker(self):
        """Open the bundled offline map and copy the chosen point to the form."""
        try:
            current_latitude = (
                float(self.latitude.text().strip().replace(",", "."))
                if self.latitude.text().strip() else None
            )
            current_longitude = (
                float(self.longitude.text().strip().replace(",", "."))
                if self.longitude.text().strip() else None
            )
        except ValueError:
            current_latitude = current_longitude = None

        if (current_latitude is None) != (current_longitude is None):
            current_latitude = current_longitude = None

        dialog = OfflineLocationPickerDialog(
            latitude=current_latitude,
            longitude=current_longitude,
            country=self.country.text().strip(),
            accuracy_m=self._coordinate_accuracy_m or 0.0,
            parent=self,
        )
        if dialog.exec() != QDialog.DialogCode.Accepted:
            return

        selection = dialog.selected_location
        if not selection:
            return

        latitude = selection["latitude"]
        longitude = selection["longitude"]
        country = selection.get("country") or ""
        accuracy_m = float(selection.get("accuracy_m") or 0)

        self.latitude.setText(f"{latitude:.6f}")
        self.longitude.setText(f"{longitude:.6f}")

        if country:
            self.country.setText(country)

        self._coordinate_accuracy_m = accuracy_m or None
        if accuracy_m > 0:
            self.coordinate_source.setText(
                "Offline map click (Natural Earth low-resolution map)"
            )

    def set_edit_mode(self, specimen):
        """Populate the form with an existing specimen for editing."""
        self.clear_form()
        self.editing_specimen_id = specimen["id"]
        self.form_title.setText(f"Edit specimen · {specimen['code']}")
        self.form_subtitle.setText(
            "Update the specimen record. Remove unwanted photos or choose "
            "which one appears in the All Photos gallery."
        )
        self.save_button.setText("Save changes")

        self.name.setText(specimen.get("name") or "")
        self.variety.setText(specimen.get("variety") or "")
        self.formula.setText(specimen.get("formula") or "")
        self.radioactivity_level.setCurrentIndex(
            max(
                0,
                self.radioactivity_level.findData(
                    int(specimen.get("radioactivity_level") or 0)
                ),
            )
        )
        self.toxicity_level.setCurrentIndex(
            max(
                0,
                self.toxicity_level.findData(
                    int(specimen.get("toxicity_level") or 0)
                ),
            )
        )
        self.hygroscopic.setChecked(
            bool(specimen.get("hygroscopic", False))
        )
        self.locality.setText("" if specimen.get("locality") == "Unknown" else specimen.get("locality") or "")
        self.country.setText(specimen.get("country") or "")
        self.region.setText(specimen.get("region") or "")

        latitude = specimen.get("latitude")
        longitude = specimen.get("longitude")
        self.latitude.setText(
            f"{float(latitude):.6f}" if latitude is not None else ""
        )
        self.longitude.setText(
            f"{float(longitude):.6f}" if longitude is not None else ""
        )
        self._coordinate_accuracy_m = (
            float(specimen.get("coordinate_accuracy_m"))
            if specimen.get("coordinate_accuracy_m") is not None else None
        )
        self.coordinate_source.setText(
            specimen.get("coordinate_source") or ""
        )

        for value, field in [
            (specimen.get("weight"), self.weight),
            (specimen.get("length"), self.length),
            (specimen.get("width"), self.width),
            (specimen.get("height"), self.height),
        ]:
            field.setValue(value or 0)

        self.source.setText(specimen.get("acquisition_source") or "")
        purchase_price = specimen.get("purchase_price")
        self.purchase_price.setText(
            f"{purchase_price:.2f}" if purchase_price is not None else ""
        )
        currency_index = self.purchase_currency.findData(
            specimen.get("purchase_currency") or ""
        )
        self.purchase_currency.setCurrentIndex(
            currency_index if currency_index >= 0 else 0
        )
        self.description.setPlainText(specimen.get("description") or "")
        acquired = specimen.get("acquisition_date")
        if acquired:
            self.acquisition_date.setDate(QDate(
                acquired.year, acquired.month, acquired.day
            ))

        for name in specimen.get("additional_names", []):
            self.add_additional_name_row()
            self.additional_name_rows[-1].name.setText(name)

        for name in specimen.get("secondary_minerals", []):
            self.add_secondary_mineral_row()
            self.secondary_mineral_rows[-1].name.setText(name)

        for row in self.fluorescence_rows:
            row.deleteLater()
        self.fluorescence_rows.clear()
        for item in specimen.get("reactions", []):
            self.add_fluorescence_row()
            row = self.fluorescence_rows[-1]
            row.wavelength.setText(
                format_wavelength(item.get("wavelength") or 365)
            )
            uv_index = row.uv_type.findText(item.get("uv_type") or "")
            if uv_index >= 0:
                row.uv_type.setCurrentIndex(uv_index)
            row.color.setText(item.get("color") or "")
            intensity_index = row.intensity.findText(item.get("intensity") or "Not specified")
            row.intensity.setCurrentIndex(max(0, intensity_index))
            row.phosphorescence.setChecked(bool(item.get("phosphorescence")))
            row.duration.setText(item.get("duration") or "")
            row.notes.setText(item.get("notes") or "")
        if not self.fluorescence_rows:
            self.add_fluorescence_row()

        self.existing_photo_count = len(specimen.get("photos", []))

        for photo in specimen.get("photos", []):
            row = ExistingPhotoRow(photo)
            row.primary_requested.connect(self.set_primary_photo)
            row.delete_requested.connect(self.remove_existing_photo_row)
            self.existing_photo_rows.append(row)
            self.existing_photos_layout.addWidget(row)

        self.ensure_primary_photo()

    def clear_form(self):
        self.editing_specimen_id = None
        self.existing_photo_count = 0
        if self.form_title:
            self.form_title.setText("Add specimen")
            self.form_subtitle.setText("Register a new specimen in your collection.")
            self.save_button.setText("Save specimen")
        self.name.clear()
        self.variety.clear()
        self.formula.clear()
        self.radioactivity_level.setCurrentIndex(
            self.radioactivity_level.findData(0)
        )
        self.toxicity_level.setCurrentIndex(
            self.toxicity_level.findData(0)
        )
        self.hygroscopic.setChecked(False)

        for row in self.secondary_mineral_rows:
            row.deleteLater()
        self.secondary_mineral_rows.clear()

        for row in self.additional_name_rows:
            row.deleteLater()
        self.additional_name_rows.clear()

        self.locality.clear()
        self.country.clear()
        self.region.clear()
        self.latitude.clear()
        self.longitude.clear()
        self._coordinate_accuracy_m = None
        self.coordinate_source.clear()

        for field in [
            self.weight,
            self.length,
            self.width,
            self.height,
        ]:
            field.setValue(0)

        self.source.clear()
        self.purchase_price.clear()
        self.purchase_currency.setCurrentIndex(0)
        self.description.clear()
        self.acquisition_date.setDate(
            self.acquisition_date.minimumDate()
        )

        self.photo_files.clear()
        self.deleted_photo_ids.clear()

        for row in self.existing_photo_rows + self.new_photo_rows:
            self.existing_photos_layout.removeWidget(row)
            row.deleteLater()
        self.existing_photo_rows.clear()
        self.new_photo_rows.clear()
        self.update_photo_label()

        for row in self.fluorescence_rows:
            row.deleteLater()

        self.fluorescence_rows.clear()
        self.add_fluorescence_row()

        # A fresh form always opens at the beginning.
        if hasattr(self, "scroll"):
            self.scroll.verticalScrollBar().setValue(0)

