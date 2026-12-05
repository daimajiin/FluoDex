
from PySide6.QtWidgets import (
    QMainWindow,
    QWidget,
    QHBoxLayout,
    QVBoxLayout,
    QStackedWidget,
    QLabel,
    QMessageBox,
)
from PySide6.QtCore import QSettings

from app.core.config import (
    WINDOW_WIDTH,
    WINDOW_HEIGHT,
    MIN_WINDOW_WIDTH,
    MIN_WINDOW_HEIGHT,
)

from app.ui.sidebar import Sidebar
from app.ui.dashboard import Dashboard
from app.ui.specimen_form import SpecimenForm
from app.ui.collection import CollectionPage
from app.ui.specimen_details import SpecimenDetails
from app.ui.specimen_list import SpecimenListPage
from app.ui.map_page import MapPage
from app.ui.mineral_catalog import MineralCatalogPage

from app.services.photo_repository import (
    get_specimen_details,
)
from app.services.specimen_service import (
    delete_specimen as delete_specimen_record,
)
from app.services.thumbnail_service import ThumbnailMigrationWorker


class PlaceholderPage(QWidget):
    def __init__(self, title, description):
        super().__init__()

        layout = QVBoxLayout(self)
        layout.setContentsMargins(35, 30, 35, 30)

        heading = QLabel(title)
        heading.setObjectName("PageTitle")

        subtitle = QLabel(description)
        subtitle.setObjectName("Subtitle")

        layout.addWidget(heading)
        layout.addWidget(subtitle)
        layout.addStretch()


class MainWindow(QMainWindow):

    def __init__(self):
        super().__init__()

        self.setWindowTitle("FluoDex")
        self.setMinimumSize(
            MIN_WINDOW_WIDTH,
            MIN_WINDOW_HEIGHT,
        )

        # Keep the legacy settings namespace so window geometry and other
        # preferences survive the FluoroVault -> FluoDex rename.
        self.settings = QSettings("FluoroVault", "FluoroVault")
        self._restore_window_size()

        central = QWidget()
        central.setObjectName("MainContent")

        root = QHBoxLayout(central)
        root.setContentsMargins(0, 0, 0, 0)
        root.setSpacing(0)

        self.sidebar = Sidebar()
        self.pages = QStackedWidget()

        self.dashboard = Dashboard(
            on_add=lambda: self.navigate(4),
            on_open_specimen=self.open_specimen,
        )

        self.collection = CollectionPage()
        self.specimen_list = SpecimenListPage()
        self.map_page = MapPage(on_open_specimen=self.open_specimen)
        self.specimen_form = SpecimenForm()
        self.mineral_catalog = MineralCatalogPage()
        self.details = SpecimenDetails()

        self.pages.addWidget(self.dashboard)       # 0
        self.pages.addWidget(self.collection)      # 1
        self.pages.addWidget(self.specimen_list)   # 2
        self.pages.addWidget(self.map_page)        # 3
        self.pages.addWidget(self.specimen_form)   # 4
        self.pages.addWidget(self.mineral_catalog) # 5
        self.pages.addWidget(
            PlaceholderPage(
                "Settings",
                "Application preferences and data management.",
            )
        )                                          # 6
        self.pages.addWidget(self.details)         # 7

        self.sidebar.navigation_changed.connect(
            self.navigate
        )

        self.collection.specimen_selected.connect(
            self.open_specimen
        )
        self.specimen_list.specimen_selected.connect(
            self.open_specimen
        )

        self.specimen_form.saved.connect(
            self.on_specimen_saved
        )

        self._details_return_page = 1
        self.details.back_requested.connect(self.back_from_details)
        self.details.edit_requested.connect(self.edit_specimen)
        self.details.delete_requested.connect(self.delete_specimen)
        self.details.map_requested.connect(self.show_specimen_on_map)
        self.specimen_list.delete_requested.connect(self.delete_specimen)

        root.addWidget(self.sidebar)
        root.addWidget(self.pages, 1)

        self.setCentralWidget(central)

        # Older collections have no preview files yet. Build them in a
        # background thread so the first launch remains responsive.
        self.thumbnail_migration_worker = ThumbnailMigrationWorker()
        self.thumbnail_migration_worker.completed.connect(
            self.on_thumbnail_migration_completed
        )
        self.thumbnail_migration_worker.start()

    def on_thumbnail_migration_completed(self, created, failed):
        if (
            (created or failed)
            and self.pages.currentWidget() is self.collection
        ):
            # Refresh only if the gallery is currently visible, preserving
            # its scroll position while the old previews are replaced.
            scroll_value = self.collection.scroll.verticalScrollBar().value()
            self.collection.refresh()
            self.collection.scroll.verticalScrollBar().setValue(scroll_value)

    def navigate(self, index):
        # The sidebar's Add specimen action and the dashboard's Add button
        # both enter through this method. Always clear stale edit state before
        # opening a new record form.
        if index == 4:
            self.specimen_form.clear_form()

        # Rebuild the dashboard before displaying it so its statistics and
        # recent specimens are always current. Explicitly select the new
        # widget after replacing it in QStackedWidget.
        if index == 0:
            self.refresh_dashboard()
            self.pages.setCurrentWidget(self.dashboard)
        else:
            self.pages.setCurrentIndex(index)

        sidebar_index = (
            self._details_return_page if index == 7 else index
        )
        self.sidebar.select(sidebar_index)

        if index == 1:
            self.collection.refresh()

        elif index == 2:
            self.specimen_list.refresh()

        elif index == 3:
            self.map_page.refresh()

        elif index == 5:
            self.mineral_catalog.refresh()

    def open_specimen(self, specimen_id):
        specimen = get_specimen_details(specimen_id)

        if specimen is None:
            return

        current_index = self.pages.currentIndex()
        self._details_return_page = (
            current_index if current_index in {1, 2, 3} else 1
        )
        self.details.set_specimen(specimen)
        self.navigate(7)

    def back_from_details(self):
        self.navigate(self._details_return_page)

    def show_specimen_on_map(self, specimen_id):
        self.navigate(3)
        if not self.map_page.focus_specimen(specimen_id):
            QMessageBox.information(
                self,
                "Location unavailable",
                (
                    "This specimen has no location that can be shown on "
                    "the offline map. Add coordinates or a country first."
                ),
            )

    def edit_specimen(self, specimen_id):
        specimen = get_specimen_details(specimen_id)
        if specimen is None:
            return
        # Navigate first (which resets the form for a new entry), then
        # populate it with the selected specimen's data.
        self.navigate(4)
        self.specimen_form.set_edit_mode(specimen)

    def delete_specimen(self, specimen_id):
        specimen = get_specimen_details(specimen_id)
        if specimen is None:
            QMessageBox.warning(
                self,
                "Specimen not found",
                "This specimen may already have been deleted.",
            )
            return

        answer = QMessageBox.question(
            self,
            "Delete specimen",
            (
                f'Permanently delete "{specimen["name"]}" '
                f'({specimen["code"]})?\\n\\n'
                "This will also delete its photographs, documents, "
                "UV observations and associated names. "
                "This action cannot be undone."
            ),
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
            QMessageBox.StandardButton.No,
        )
        if answer != QMessageBox.StandardButton.Yes:
            return

        current_index = self.pages.currentIndex()
        return_page = (
            self._details_return_page if current_index == 7
            else current_index
        )

        try:
            result = delete_specimen_record(specimen_id)
        except Exception as error:
            QMessageBox.critical(
                self,
                "Delete error",
                f"The specimen could not be deleted.\\n\\n{error}",
            )
            return

        self.refresh_dashboard()
        self.navigate(
            return_page if return_page in {1, 2, 3} else 1
        )

        if not result.get("files_removed", True):
            QMessageBox.warning(
                self,
                "Specimen deleted; files need cleanup",
                (
                    "The specimen was removed from the database, but its "
                    "data folder could not be deleted. You can remove it "
                    "manually:\\n\\n"
                    f'{result.get("folder_path") or "(folder path unavailable)"}'
                ),
            )

    def refresh_dashboard(self):
        old_page = self.dashboard
        was_current = self.pages.currentWidget() is old_page
        old_index = self.pages.indexOf(old_page)

        new_dashboard = Dashboard(
            on_add=lambda: self.navigate(4),
            on_open_specimen=self.open_specimen,
        )

        self.pages.removeWidget(old_page)
        old_page.deleteLater()

        self.dashboard = new_dashboard
        self.pages.insertWidget(max(old_index, 0), self.dashboard)

        if was_current:
            self.pages.setCurrentWidget(self.dashboard)

    def _restore_window_size(self):
        """Restore the last window geometry, with safe size fallbacks."""
        geometry = self.settings.value("window/geometry")
        if geometry and self.restoreGeometry(geometry):
            return

        width = self.settings.value("window/width", WINDOW_WIDTH, type=int)
        height = self.settings.value("window/height", WINDOW_HEIGHT, type=int)
        width = max(width, MIN_WINDOW_WIDTH)
        height = max(height, MIN_WINDOW_HEIGHT)
        self.resize(width, height)

    def closeEvent(self, event):
        # saveGeometry also remembers the window position and handles
        # normal/maximized window states when Qt restores it next time.
        self.settings.setValue("window/geometry", self.saveGeometry())

        if not self.isMaximized() and not self.isFullScreen():
            self.settings.setValue("window/width", self.width())
            self.settings.setValue("window/height", self.height())

        self.settings.sync()
        super().closeEvent(event)

    def on_specimen_saved(self, specimen_code):
        self.collection.refresh()
        self.refresh_dashboard()
        self.navigate(1)

