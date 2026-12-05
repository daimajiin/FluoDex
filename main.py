
import sys
from pathlib import Path

from PySide6.QtWidgets import QApplication

from app.core.paths import initialize_directories
from app.core.config import APP_NAME
from app.database.connection import initialize_database
from app.ui.main_window import MainWindow


def resource_path(relative_path):
    """Find bundled resources or resources in the source project."""
    relative_path = Path(relative_path)

    candidates = []

    bundle_dir = getattr(sys, "_MEIPASS", None)
    if bundle_dir:
        candidates.append(Path(bundle_dir) / relative_path)

    project_dir = Path(__file__).resolve().parent
    candidates.append(project_dir / relative_path)

    for candidate in candidates:
        if candidate.is_file():
            return candidate

    raise FileNotFoundError(
        f"Resource not found: {relative_path}. "
        f"Checked: {candidates}"
    )


def main():
    initialize_directories()
    initialize_database()

    app = QApplication(sys.argv)
    app.setApplicationName(APP_NAME)
    app.setOrganizationName("FluoDex")

    app.setStyle("Fusion")

    stylesheet_path = resource_path(
        "app/ui/styles/dark.qss"
    )

    with open(stylesheet_path, "r", encoding="utf-8") as stylesheet:
        app.setStyleSheet(stylesheet.read())

    window = MainWindow()
    window.show()

    sys.exit(app.exec())


if __name__ == "__main__":
    main()
