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

The Rust version opens the existing SQLite database in
`Documents/FluoDex/database/collection.sqlite` by default. From 1.2.33,
Settings → Data Storage can select an independent collection folder.
The saved active path is reopened on startup; unavailable collections
are not silently replaced. See `COLLECTION_STORAGE.md`.
Startup migrations add missing metadata columns without deleting existing
origin data. The Mountains visibility preference is global and persistent
across launches and collection changes.

## Map data sources and licenses

The country lookup outlines are derived from Natural Earth 1:110m Admin 0 countries, which Natural Earth places in the public domain. The detailed display linework is derived from the intermediate-resolution datasets distributed with Matplotlib Basemap data 2.0.0 (countries, GSHHS coastlines, and state boundaries). These linework assets were simplified slightly and converted to compact FluoDex binary files. The Basemap data package is licensed under LGPL-3.0-or-later; license texts and attribution are included in `assets/licenses/` and `assets/MAP_DATA_ATTRIBUTION.md`.

### Schematic mountain ranges (1.2.26)

The `src/mountain_ranges.rs` module contains hand-generalized longitude/latitude axes for major mountain systems worldwide. It is an optional offline visual overlay, not a terrain/elevation dataset or a source for locality coordinates. The map and origin picker share the Mountains switch. Range labels are zoom-dependent; specimen markers remain above the overlay and retain their original interaction behavior.

### Elevation-derived illustrated mountain terrain (1.2.28)

The 1.2.26 schematic ridge strokes have been replaced with a contiguous
footprint calculated from GMT's SRTM15+ V2.1-derived 5-arc-minute elevation
grid (about 9.3 km north–south at the equator). The terrain's position and
area come from the source grid and local relief, not a constant-width band
around the former ridge axes. The former axes are retained solely for names.

- Four cartographic terrain classes distinguish hills, lower mountains,
  medium mountains and high mountains. The generator considers relief
  across neighborhoods at two scales and absolute land elevation, so a
  perfectly flat high plateau does not automatically receive a mountain icon.
- `mountain_relief.png` is the transparent shaded footprint, registered to
  the same longitude/latitude coordinates as the existing world texture.
- `mountain_classes.png` is the full 4320 × 2160 pixel-center terrain grid.
  `mountain_symbols_{2,4,8,16,32,64,128}.png` hold precomputed symbol
  anchors: red is the class, green and blue are pixel offsets within a block.
  Every visible symbol is anchored to a correctly classified terrain cell.
- Coarser levels suppress tiny fragments and use stable irregular anchor
  choices, so panning does not randomly rearrange the illustration. The
  footprint remains continuous even at world scale.
- The illustrated hills have rounded silhouettes; taller mountains have
  shaded facets, larger icons and light summit highlights. These highlights
  are decorative rather than actual snow observations.
- Both map screens share the Mountains switch. Border lines, labels and
  collection markers are drawn over the terrain. No online requests or new
  database columns are needed.

Mountain boundaries are transitional, and this globally downsampled source
does not provide cadastral boundaries or local-scale topography; small
features and details below its resolution are necessarily generalized.
See `assets/MAP_DATA_ATTRIBUTION.md` for the data source and reproduction
instructions. To regenerate after downloading the exact source grid:

```sh
python3 scripts/generate-mountain-relief.py /path/to/earth_relief_05m.grd
```

The optional generator needs numpy, scipy, Pillow and GDAL. Normal Rust
builds use the committed PNG assets and do not require these dependencies.


### Vintage ink-style mountain artwork (1.2.29)

The DEM-derived footprint and the terrain classes/anchor positions from
1.2.28 are unchanged. Only the colors and illustration have been revised.
A restrained warm monochrome footprint distinguishes rugged terrain without
overpowering the ink symbols. Four increasingly tall types illustrate hills,
lower mountains, intermediate mountains and high mountains. The hill
silhouettes are open curved strokes, while the mountain profiles feature
uneven ridges, one inked flank and open opposing slopes with contour marks.

The original 768 × 512 RGBA atlas (`assets/mountain_ink_atlas.png`) contains
six visually varied 128 × 128 sprites per height class with fully transparent
gutter padding. It is embedded at build time and loaded once. The existing
world projection, data-selected geographic anchors, marker hit testing and
zoom-dependent levels of detail are unchanged. Selection is deterministic
from each source cell, so moving the map does not reshuffle the artwork.
The warm light ink is intentionally adapted to FluoDex's existing dark map.
Rebuild the atlas with `python3 scripts/generate-mountain-ink.py` (Pillow
only). The illustrations are original paths and do not include any assets
from the supplied reference map. As before, geographic precision is limited
by the source grid; the icons are symbolic and not measurements of individual
mountain outlines or exact individual peak elevations.


### Sparse irregular mountain illustration (1.2.30)

The elevation-derived footprint, full terrain-class grid and illustrated
atlas are unchanged. The new symbol sampling is independent of the shaded
area; reducing the number of icons does not remove any terrain from it.

- Nine nested levels (`mountain_symbols_{1,2,4,8,16,32,64,128,256}.png`)
  use pseudorandom candidate ordering and minimum anchor separation, including
  across the antimeridian. Every anchor belongs to a nonzero terrain cell.
  Grid blocks are used only for indexing, not placement. Sub-cell offsets
  derived from a stable hash remove the visible regular alignment even at
  the highest zoom.
- At a given source level, the sparse levels contain about 23–33% of the
  previous number of anchors. The renderer selects a level by zoom and window
  size. Coarser anchors are retained on finer levels, so as detail becomes
  visible it is added around existing symbols. Neither moving the viewport
  nor reopening the program reshuffles their positions.
- Height class, atlas variant and small size variations remain independent
  of the viewport. The same sparse terrain layer serves both map screens.

To reproduce only the symbol placement from the bundled classification,
without downloading any elevation data:

```sh
python3 scripts/generate-mountain-points.py
```

The optional generator needs numpy, scipy and Pillow; normal Rust builds
need none of these Python dependencies. The full terrain regeneration script also calls this generator.
