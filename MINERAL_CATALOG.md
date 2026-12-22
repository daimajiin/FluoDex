# FluoDex offline mineral catalog

The application reads `mineral_catalog.txt` from the project root. The file is
a fixed, local text snapshot; no internet connection is used to load the
Catalog page or autocomplete suggestions.

## Mineral names and classification

FluoDex 1.2.35 includes the complete name list published by Fluomin:

https://fluomin.org/uk/list.php?liste=1

The snapshot was retrieved on 2026-12-22. The source lists 1,153 rows, with
two spellings of Lizardite that differ only by case. These are represented by
one IMA entry in the app. All 169 previous entries (including Spinel, absent
from that snapshot) are retained. The resulting catalog contains 1,153 unique
case-insensitive names: 984 new and 169 existing.

Names are displayed in sentence case, retaining elemental suffix casing for new entries.
`IMA` follows the source's capitalization convention for recognized minerals;
`VARIETY` includes varieties, synonyms, discredited names and other entries.
This is a snapshot of Fluomin's classification, not a separate validation
against the current IMA registry.

Only the previously recorded wavelength and color values are retained. The
complete name list does not supply wavelength-specific colors, so all new
entries intentionally show "UV colors not recorded" rather than guessed data.
The expanded catalog is also used for mineral-name autocomplete.

## Fluorescence data

The wavelength fields use these mappings:

- `365` = longwave UV (LW)
- `320` = midwave UV (MW)
- `254` = shortwave UV (SW)

The source for the catalog-wide representative colors is Fluomin's Pocket
Guide:

https://www.fluomin.org/uk/poche.php

For 11 minerals that already had detailed color lists from individual Fluomin
fiches in the previous catalog, those multiple colors are retained. For the
other entries, FluoDex uses the representative color(s) listed in the Pocket
Guide for each wavelength. This means those entries are concise summaries,
not an exhaustive list of every color ever reported for that mineral.

An empty wavelength field means no color has been recorded in this local catalog for that wavelength. It does not prove that the mineral is non-fluorescent. Where the
Pocket Guide explicitly says `Not fluorescent`, that status is stored and
shown as a neutral gray `none` tag.

Seven catalog names currently have no wavelength color entry in the Pocket
Guide: Ascharite, Attapulgite, Bassetite, Plumbogummite, Tourmaline, Trona,
and Uranocircite. They are intentionally left without invented colors.
Some entries use the corresponding Fluomin parent entry where the Pocket
Guide identifies them as a synonym or variety: Achroite / Elbaite,
Adularia / Orthoclase, Agalmatolite / Pyrophyllite, Apatite / Fluorapatite,
Apophyllite / Fluorapophyllite, Barytine / Baryte, and Calamine /
Hemimorphite. Goshenite uses the bluish-white SW color specifically noted
under Beryl. Broad or related names are not assigned colors from a different
species: Tourmaline and Uranocircite remain blank where only narrower
entries are available.

## Text-file format

The catalog can be extended by adding lines in the format:

`Mineral name|IMA|365:Green|320:Green|254:Green`

or

`Variety name|VARIETY|365:Blue|254:White`

Colors for one wavelength are comma-separated:

`Marshite|IMA|365:Red|320:Red|254:Red`

Blank lines and lines beginning with `#` are ignored. The catalogue page
displays one colored tag per wavelength. Multi-color entries render as
horizontal gradients, and hovering a tag shows the full list of recorded
color names.
