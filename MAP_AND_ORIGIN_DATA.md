# Map and specimen-origin data

## Fully offline map

The Rust edition draws bundled offline vector linework directly in egui. It does not use a browser, map tiles, remote JavaScript, geocoding services or network requests.

The land-and-water background is `assets/world_land_background.png`. The detailed display assets are `assets/map_coastlines.bin`, `assets/map_country_borders.bin` and `assets/map_state_borders.bin`. They are derived from intermediate-resolution Basemap data and include detailed coastlines, country borders, and regional/state boundaries. The separate `assets/world_countries_lowres.geojson` remains in use for point-in-country lookup and automatic country selection. The lookup polygons are generalized, so the selected country is approximate near complex borders. The map is suitable for visual orientation and approximate point selection, not surveying or navigation.

The map uses an equirectangular projection. The collection map resizes to the available window area, with the origin list taking only the width it needs. It supports wheel zoom, zoom controls and drag-to-pan. Graticule labels adapt to the zoom level. Clicking in the location picker converts the cursor position to latitude and longitude. When the click falls inside a country lookup polygon, the country field is filled automatically.

The location picker stores the selected latitude and longitude and fills the country when it can be detected. Coordinate-accuracy and coordinate-source fields are no longer shown or edited in the application, and map markers no longer draw uncertainty circles. The legacy SQLite columns are retained for compatibility with existing databases; their stored values are ignored by the interface.

## Map display

- Exact-coordinate records are grouped by rounded coordinate and appear as purple markers.
- Country-only records are grouped by country and placed at the approximate centroid of the country's largest land polygon; these markers are amber to distinguish estimated positions from recorded coordinates.
- Nearby visible location markers are clustered whenever their screen-space halos would overlap. The cluster count is the sum of specimens, and clusters split as the map is zoomed in. Purple clusters contain only exact records, amber only country-center records, and teal both.
- Every marker displays the number of specimens it represents. The collection map supports zoom up to 256×, subject to the detail of the bundled map.
- Clicking a marker for one specimen opens that specimen. Clicking a marker representing several specimens opens the origins panel filtered to that group so an individual record can be selected.
- No country-of-origin contour is highlighted. Normal country boundaries remain part of the basemap for geographic context.
- Records without a country or coordinates remain in `Not mapped`.
- The origins panel lists mapped specimens together in ascending great-circle distance from the current map center (including approximate country centers). Unmapped specimens appear last. The order updates during panning; the panel remains vertically scrollable and independently clipped. Show all origins clears the selected group. All list text is left-aligned, long text wraps, and clicking anywhere on a row opens its specimen record. Rivers are not drawn on either map.

## Origin detail level

`localities.location_level` stores one of:

- `unknown` — origin is unknown;
- `country` — only the country is known;
- `coordinates` — coordinates are recorded, but no named locality is known;
- `region` — a region is known;
- `locality` — a locality or deposit is known;
- `mine` — a specific mine or quarry is known.

The origin detail level is separate from coordinate precision.

## Coordinates

The `localities` table stores latitude and longitude in decimal degrees. Latitude and longitude must be entered as a pair. For a country-only record, leave both empty so the map can place an explicitly approximate marker near the centre of the country's main landmass. The legacy `coordinate_accuracy_m` and `coordinate_source` columns remain in the database to preserve compatibility, but the application no longer exposes or uses them.

## Existing databases

The Rust version opens the existing SQLite database in `Documents/FluoDex/database/collection.sqlite`. Startup migrations add missing metadata columns without deleting existing origin data.

## Map data sources and licenses

The country lookup outlines are derived from Natural Earth 1:110m Admin 0 countries, which Natural Earth places in the public domain. The detailed display linework is derived from the intermediate-resolution datasets distributed with Matplotlib Basemap data 2.0.0 (countries, GSHHS coastlines, and state boundaries). These linework assets were simplified slightly and converted to compact FluoDex binary files. The Basemap data package is licensed under LGPL-3.0-or-later; license texts and attribution are included in `assets/licenses/` and `assets/MAP_DATA_ATTRIBUTION.md`.

### Schematic mountain ranges (1.2.26)

The `src/mountain_ranges.rs` module contains hand-generalized longitude/latitude axes for major mountain systems worldwide. It is an optional offline visual overlay, not a terrain/elevation dataset or a source for locality coordinates. The map and origin picker share the Mountains switch. Range labels are zoom-dependent; specimen markers remain above the overlay and retain their original interaction behavior.
