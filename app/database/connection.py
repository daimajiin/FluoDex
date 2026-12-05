
from sqlalchemy import create_engine, event, inspect, text
from sqlalchemy.orm import sessionmaker

from app.core.paths import DATABASE_PATH
from app.database.models import Base


engine = create_engine(
    f"sqlite:///{DATABASE_PATH}",
    echo=False,
    connect_args={"check_same_thread": False},
)


@event.listens_for(engine, "connect")
def enable_sqlite_foreign_keys(dbapi_connection, connection_record):
    cursor = dbapi_connection.cursor()
    cursor.execute("PRAGMA foreign_keys=ON")
    cursor.execute("PRAGMA journal_mode=WAL")
    cursor.close()


SessionLocal = sessionmaker(
    bind=engine,
    autoflush=False,
    expire_on_commit=False,
)


def initialize_database():
    Base.metadata.create_all(bind=engine)

    # Upgrade older databases: move the former Russian-name field into
    # the general alternate-name collection without deleting user data.
    inspector = inspect(engine)
    if "specimens" in inspector.get_table_names():
        columns = {
            column["name"]
            for column in inspector.get_columns("specimens")
        }
        if "russian_name" in columns:
            with engine.begin() as connection:
                connection.execute(text("""
                    INSERT INTO additional_names (specimen_id, name)
                    SELECT s.id, TRIM(s.russian_name)
                    FROM specimens AS s
                    WHERE s.russian_name IS NOT NULL
                      AND TRIM(s.russian_name) <> ''
                      AND NOT EXISTS (
                          SELECT 1
                          FROM additional_names AS a
                          WHERE a.specimen_id = s.id
                            AND LOWER(TRIM(a.name)) = LOWER(TRIM(s.russian_name))
                      )
                """))

    # Add specimen safety / handling properties without changing existing
    # records. Older collections receive neutral defaults (0 / False).
    if "specimens" in inspector.get_table_names():
        specimen_columns = {
            column["name"]
            for column in inspector.get_columns("specimens")
        }
        with engine.begin() as connection:
            if "radioactivity_level" not in specimen_columns:
                connection.execute(text(
                    "ALTER TABLE specimens "
                    "ADD COLUMN radioactivity_level INTEGER "
                    "NOT NULL DEFAULT 0"
                ))
            if "toxicity_level" not in specimen_columns:
                connection.execute(text(
                    "ALTER TABLE specimens "
                    "ADD COLUMN toxicity_level INTEGER "
                    "NOT NULL DEFAULT 0"
                ))
            if "hygroscopic" not in specimen_columns:
                connection.execute(text(
                    "ALTER TABLE specimens "
                    "ADD COLUMN hygroscopic BOOLEAN "
                    "NOT NULL DEFAULT 0"
                ))
            if "purchase_price" not in specimen_columns:
                connection.execute(text(
                    "ALTER TABLE specimens "
                    "ADD COLUMN purchase_price NUMERIC(14, 2)"
                ))
            if "purchase_currency" not in specimen_columns:
                connection.execute(text(
                    "ALTER TABLE specimens "
                    "ADD COLUMN purchase_currency VARCHAR(3)"
                ))

    # Add locality precision metadata without deleting existing origin data.
    if "localities" in inspector.get_table_names():
        locality_columns = {
            column["name"]
            for column in inspector.get_columns("localities")
        }
        with engine.begin() as connection:
            if "location_level" not in locality_columns:
                connection.execute(text(
                    "ALTER TABLE localities "
                    "ADD COLUMN location_level VARCHAR(30) "
                    "NOT NULL DEFAULT 'unknown'"
                ))
                connection.execute(text("""
                    UPDATE localities
                    SET location_level = CASE
                        WHEN name IS NOT NULL AND TRIM(name) <> ''
                             AND country IS NOT NULL AND TRIM(country) <> ''
                             AND LOWER(TRIM(name)) <> LOWER(TRIM(country))
                            THEN 'locality'
                        WHEN region IS NOT NULL AND TRIM(region) <> ''
                            THEN 'region'
                        WHEN country IS NOT NULL AND TRIM(country) <> ''
                            THEN 'country'
                        WHEN name IS NOT NULL AND TRIM(name) <> ''
                            THEN 'locality'
                        ELSE 'unknown'
                    END
                """))
            if "coordinate_accuracy_m" not in locality_columns:
                connection.execute(text(
                    "ALTER TABLE localities ADD COLUMN coordinate_accuracy_m FLOAT"
                ))
            if "coordinate_source" not in locality_columns:
                connection.execute(text(
                    "ALTER TABLE localities ADD COLUMN coordinate_source VARCHAR(255)"
                ))

    # Distinguish newly selected normal-light photographs from older photos
    # whose wavelength was simply left blank. This migration runs only once.
    if "photos" in inspector.get_table_names():
        with engine.begin() as connection:
            connection.execute(text("""
                CREATE TABLE IF NOT EXISTS app_migrations (
                    name TEXT PRIMARY KEY,
                    applied_at DATETIME DEFAULT CURRENT_TIMESTAMP
                )
            """))
            migration_name = "photo_type_normal_vs_not_specified_v1"
            already_applied = connection.execute(
                text("SELECT 1 FROM app_migrations WHERE name = :name"),
                {"name": migration_name},
            ).scalar()

            if not already_applied:
                connection.execute(text("""
                    UPDATE photos
                    SET photo_type = 'uv'
                    WHERE wavelength_nm IS NOT NULL
                      AND LOWER(COALESCE(photo_type, '')) = 'normal'
                """))
                connection.execute(text("""
                    UPDATE photos
                    SET photo_type = 'not_specified'
                    WHERE wavelength_nm IS NULL
                      AND LOWER(COALESCE(photo_type, '')) IN ('normal', '')
                """))
                connection.execute(
                    text("INSERT INTO app_migrations (name) VALUES (:name)"),
                    {"name": migration_name},
                )


def get_session():
    return SessionLocal()

