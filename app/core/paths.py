from pathlib import Path

# Static reference data ships beside main.py and remains independent of the
# user's writable collection/database folder.
PROJECT_ROOT = Path(__file__).resolve().parents[2]
MINERAL_CATALOG_PATH = PROJECT_ROOT / "mineral_catalog.txt"

# Keep the existing data-folder name during the rebrand so users retain
# their current SQLite database, specimen photos, backups and logs.
LEGACY_DATA_DIR_NAME = "FluoDex"

#DATA_DIR = (
#    Path.home()
#    / "Library"
#    / "Application Support"
#    / LEGACY_DATA_DIR_NAME
#)

#DATA_DIR = (
#   Path.cwd()
#    / LEGACY_DATA_DIR_NAME
#)

DATA_DIR = (
    Path.home()
    / "Documents"
    / LEGACY_DATA_DIR_NAME
)


DATABASE_DIR = DATA_DIR / "database"
SPECIMENS_DIR = DATA_DIR / "specimens"
BACKUPS_DIR = DATA_DIR / "backups"
LOGS_DIR = DATA_DIR / "logs"

DATABASE_PATH = DATABASE_DIR / "collection.sqlite"


def initialize_directories():
    directories = [
        DATA_DIR,
        DATABASE_DIR,
        SPECIMENS_DIR,
        BACKUPS_DIR,
        LOGS_DIR,
    ]

    for directory in directories:
        directory.mkdir(parents=True, exist_ok=True)
