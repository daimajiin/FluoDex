"""Shared display helpers for specimen safety and handling indicators."""

import html


LEVEL_COLORS = {
    1: "#35C978",  # green
    2: "#F2C94C",  # yellow
    3: "#F06464",  # red
}


def _level(value):
    try:
        return max(0, min(3, int(value or 0)))
    except (TypeError, ValueError):
        return 0


def specimen_indicators_html(specimen):
    """Return compact, colour-coded indicator glyphs for a specimen."""
    indicators = []

    for key, glyph in (
        ("radioactivity_level", "☢"),
        ("toxicity_level", "☣"),
    ):
        level = _level(specimen.get(key))
        if level:
            color = LEVEL_COLORS[level]
            indicators.append(
                f'<span style="color:{color}; font-weight:700;">'
                f'{"".join(glyph for _ in range(level))}</span>'
            )

    if specimen.get("hygroscopic"):
        indicators.append(
            '<span style="color:#70C6F2; font-weight:700;">⛆</span>'
        )

    return " ".join(indicators)


def specimen_name_html(specimen):
    """Escape the mineral name and append its specimen-specific indicators."""
    name = html.escape(str(specimen.get("name") or "Unnamed specimen"))
    indicators = specimen_indicators_html(specimen)
    return name + (f"&nbsp;&nbsp;{indicators}" if indicators else "")


def specimen_indicators_tooltip(specimen):
    """Provide readable indicator descriptions for mouse hover."""
    descriptions = []

    radioactivity = _level(specimen.get("radioactivity_level"))
    toxicity = _level(specimen.get("toxicity_level"))

    if radioactivity:
        descriptions.append(f"Radioactivity level: {radioactivity}/3")
    if toxicity:
        descriptions.append(f"Toxicity level: {toxicity}/3")
    if specimen.get("hygroscopic"):
        descriptions.append("Hygroscopic")

    return "\n".join(descriptions)
