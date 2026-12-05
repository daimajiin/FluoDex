# Map and specimen-origin data

## Fully offline map

The `Map` section uses a Qt painter widget and bundled Natural Earth low-resolution
country geometry. It does not use a browser, WebEngine, Leaflet, map tiles, remote
JavaScript, geocoding services, or network requests.

The bundled file is:

`app/assets/world_countries_lowres.geojson`

It contains generalized country outlines for offline display. The geometry is
intentionally simplified, so the map is suitable for visual orientation and
approximate point selection, not surveying or navigation.

The map uses an equirectangular projection. Clicking or dragging in the
`Choose on offline map…` dialog converts the cursor position to latitude and
longitude. When the click falls inside a country polygon, the country field is
filled automatically.

The map fills the available map viewport without an inset rounded frame. It
supports mouse-wheel zoom, `+` / `−` controls, and drag-to-pan. The location
picker uses right-drag to pan so left-drag remains available for moving the
selected point. Zoom ranges from 100% to 1000%; the bundled country geometry is
low-resolution, so higher zoom enlarges the existing outlines rather than
adding geographic detail.

For map-picked coordinates, the application estimates a conservative
uncertainty radius from the displayed map scale and stores it in
`coordinate_accuracy_m`. This is an internal map metadata value, not a visible
specimen-form field and not GPS accuracy. Manually entered coordinates do not
receive an automatically invented uncertainty value.

## Map display

- Coordinate records appear as purple markers.
- If an uncertainty radius is present, a translucent ellipse indicates its
  approximate extent in the map projection.
- Country-only records highlight the country outline rather than inventing a
  point at the country's centre.
- Records without a country or coordinates remain in `Not mapped`.
- The side panel lists the specimens in each group and opens their specimen
  records.

## Origin detail level

`localities.location_level` stores one of:

- `unknown` — origin is unknown;
- `country` — only the country is known;
- `coordinates` — coordinates are recorded, but no named locality is known;
- `region` — a region is known;
- `locality` — a locality or deposit is known;
- `mine` — a specific mine or quarry is known.

The origin detail level is separate from coordinate precision.

## Coordinates and uncertainty

The `localities` table stores:

- `latitude` — latitude in decimal degrees, optional;
- `longitude` — longitude in decimal degrees, optional;
- `coordinate_accuracy_m` — automatically estimated uncertainty radius for
  points selected on the offline map, optional;
- `coordinate_source` — source of the coordinate, e.g. GPS, geological map,
  museum label, or offline map click.

Latitude and longitude must be entered as a pair. For a country-only record,
leave both empty so the map highlights the country rather than placing a
misleading marker.

## Existing databases

The existing SQLite migration adds missing metadata columns to `localities`
without deleting existing origin data. Existing records keep their names,
countries, regions, and coordinates.

## Natural Earth data

The generalized country outlines are derived from Natural Earth
(1:110m Admin 0 countries). Natural Earth datasets are public domain. The
bundled data is provided for offline display and has been simplified further
for a compact application footprint.

## Dependencies

The application no longer requires `PySide6-WebEngine`. Install the remaining
dependencies with:

```bash
pip install -r requirements.txt
```


## Map aspect ratio

The world map keeps a fixed 1.7:1 display ratio. When the application window
changes shape, the largest possible 1.7:1 map is centred in the available map
area, with any unused space left as a dark background. The map is clipped only
to its own fitted viewport when zoomed; the initial World view shows the full
world. The collection-origins list is an optional floating panel so the map
can use the full content width when the list is hidden.


## Application rename

The visible application name is FluoDex. The existing on-disk data directory
is intentionally still named `FluoroVault` for backward compatibility. This
prevents the renamed application from appearing to have an empty collection
or creating a second database. The legacy QSettings namespace is also retained
so saved window dimensions and preferences continue to load.


## Map navigation

Every visit to the Map page starts at 100% and resets the centre to the full
world. The `World` button performs the same action at any time. Wheel zoom
and map panning remain available. The `Collection origins` button toggles the
specimen/location list as a floating panel over the map.


## Map page interaction fixes

The main collection map and location picker both zoom directly from the
mouse wheel without requiring Ctrl. Conventional wheel notches change zoom
by 25%; high-resolution wheel and trackpad pixel deltas are handled as
fractional steps for smoother zoom. The World button and each visit to the
Map page restore the complete world view.

The Collection origins list is a right-side overlay above the full map canvas.
It is hidden initially and is explicitly raised when opened so it remains
visible without reducing the map's available drawing area.


## Collection origins sorting

The Collection origins panel is dynamically sorted by great-circle distance
from the current geographic centre of the map viewport. Coordinate groups use
their stored latitude/longitude. Country-only groups use area-weighted
centroids calculated from the bundled offline Natural Earth country polygons.
The list re-sorts after zooming or panning; groups without coordinates are
placed after mapped origins, and specimens with no recorded country remain last.
