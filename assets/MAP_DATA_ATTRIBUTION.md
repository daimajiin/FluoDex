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

## Mountain terrain (1.2.28)

The mountain footprint, height-class grid, and symbol level-of-detail assets
(`mountain_*.png`) were generated from the Generic Mapping Tools (GMT)
`earth_relief_05m.grd`, a 5 arc-minute gridline-registered derivative of
SRTM15+ V2.1 (4321 × 2161 samples). The source grid metadata identifies the
2020 GMT 6.1 Gaussian-filtered (9.3 km full width) product.

- Source grid: https://generic-mapping-tools.iag.usp.br/gmt/data/earth_relief_05m.grd
- SHA-256: a433b1958f877cac5ed7fefe2659f559748b70612bac3201b09b4b37be96a1c0
- GMT documentation: https://docs.generic-mapping-tools.org/6.1/datasets/remote-data.html
- Tozer, B., Sandwell, D. T., Smith, W. H. F., Olson, C., Beale, J. R., &
  Wessel, P. (2019), *Global Bathymetry and Topography at 15 Arc Sec: SRTM15+*,
  Earth and Space Science, 6, https://doi.org/10.1029/2019EA000658.

FluoDex's derived terrain classification uses land elevation and local
elevation range; the graphics and height classes are cartographic
interpretations, not official mountain-range boundaries, exact individual
summits, or snow coverage. The land silhouette is also used to mask water.
The original GMT raster is not redistributed in the application archive.
The new assets are reproducible with `scripts/generate-mountain-relief.py`.


### Vintage artwork (1.2.29)

`mountain_ink_atlas.png` is original FluoDex illustration artwork generated
by `scripts/generate-mountain-ink.py`. No reference-map image or third-party
symbol assets are bundled. The mountain relief footprint's palette was
muted; the elevation-derived classification and LOD anchor assets are
unchanged from 1.2.28.


### Sparse anchor levels (1.2.30)

The shaded relief, terrain classes and original illustration atlas remain
unchanged. The symbol anchor assets are regenerated from
`mountain_classes.png` by `scripts/generate-mountain-points.py` using
deterministic separated point sampling. No additional geographic source
data or third-party artwork is included.
