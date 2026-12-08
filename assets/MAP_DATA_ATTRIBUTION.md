# Offline map data attribution

The detailed offline map linework bundled in this folder was derived from the
intermediate-resolution geographic datasets distributed by the Matplotlib
Basemap data package (Basemap data 2.0.0):

- `countries_i.dat` — national borders;
- `gshhs_i.dat` — coastlines;
- `states_i.dat` — regional/state boundaries.

The source data were converted to compact FluoDex binary line assets and
simplified slightly for efficient desktop rendering. The source data package
is licensed under LGPL-3.0-or-later; copies of the LGPL and GPL license texts
are included in `assets/licenses/`.

Basemap project: https://github.com/matplotlib/basemap
Basemap data package: https://pypi.org/project/basemap-data/

The `world_countries_lowres.geojson` country lookup geometry is derived from
Natural Earth 1:110m Admin 0 country data, which Natural Earth places in the
public domain: https://www.naturalearthdata.com/. The land silhouette in
`world_land_background.png` is rendered from the GSHHS coastline polygons
distributed with Basemap data.

The `map_*_lod0.bin` through `map_*_lod3.bin` assets are additional levels of
simplified linework derived from the bundled FDM1 line assets above, under the
same license. They are generated with Ramer-Douglas-Peucker simplification by
`scripts/generate-map-lod.py`; the original linework remains unchanged.
