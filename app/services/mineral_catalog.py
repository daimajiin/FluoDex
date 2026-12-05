from functools import lru_cache

from app.core.paths import MINERAL_CATALOG_PATH


@lru_cache(maxsize=1)
def load_mineral_catalog():
    """Load the fixed, offline mineral and fluorescence reference from the project root."""
    entries = []
    if not MINERAL_CATALOG_PATH.is_file():
        return tuple(entries)

    for raw_line in MINERAL_CATALOG_PATH.read_text(
        encoding="utf-8-sig"
    ).splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue

        fields = [field.strip() for field in line.split("|")]
        name = fields[0] if fields else ""
        classification = (
            fields[1].upper() if len(fields) > 1 else "VARIETY"
        )
        if not name:
            continue

        fluorescence = {}
        for field in fields[2:]:
            if ":" not in field:
                continue
            wavelength_text, colors_text = field.split(":", 1)
            try:
                wavelength = int(wavelength_text.strip())
            except ValueError:
                continue
            colors = [
                color.strip()
                for color in colors_text.split(",")
                if color.strip()
            ]
            if colors:
                fluorescence[wavelength] = tuple(dict.fromkeys(colors))

        entries.append({
            "name": name,
            "classification": classification or "VARIETY",
            "fluorescence": fluorescence,
        })

    entries.sort(key=lambda item: (item["name"].casefold(), item["name"]))
    return tuple(entries)


def load_mineral_names():
    """Return the catalog names for QCompleter suggestions."""
    return tuple(item["name"] for item in load_mineral_catalog())


def reload_mineral_catalog():
    """Clear the cache after a text-file update and load the new snapshot."""
    load_mineral_catalog.cache_clear()
    return load_mineral_catalog()
