#!/usr/bin/env python3
"""Build geographically registered terrain and symbol LODs from GMT earth_relief_05m.grd.

Requires Python 3, numpy, scipy, Pillow and GDAL (gdal_translate). No runtime
network or Python dependency. The input is the 4321x2161 gridline-registered
SRTM15+ V2.1 derivative distributed by GMT; use the URL documented in
assets/MAP_DATA_ATTRIBUTION.md.
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image
from scipy.ndimage import maximum_filter, minimum_filter

W, H = 4320, 2160
PALETTE = np.array([[0, 0, 0], [110, 108, 88], [147, 125, 97],
                    [166, 137, 105], [185, 157, 121]], dtype=np.float32)


def local_relief(z, land, radius):
    # Approximate constant physical distance across latitude bands. Never
    # include negative bathymetry in the local land elevation minimum.
    result = np.empty_like(z)
    low = np.where(land, z, 100000.)
    high = np.where(land, z, -100000.)
    for start in range(0, H, 60):   # five-degree bands
        end = min(start + 60, H)
        latitude = 90 - (start + end) / 24
        rx = min(16, max(radius, round(radius / max(.15, np.cos(np.radians(latitude))))))
        a, b = max(0, start - radius), min(H, end + radius)
        size = (2 * radius + 1, 2 * rx + 1)
        # Longitude is cyclic. Latitude is not.
        lo = minimum_filter(low[a:b], size=size, mode=('nearest', 'wrap'))
        hi = maximum_filter(high[a:b], size=size, mode=('nearest', 'wrap'))
        result[start:end] = np.maximum(hi[start-a:end-a] - lo[start-a:end-a], 0)
    return result


def make_classes(z, land):
    near = local_relief(z, land, 1)
    broad = local_relief(z, land, 3)
    # This is a cartographic classification, not an official mountain-range
    # boundary dataset. A high but flat plateau is not a mountain by itself.
    hills = land & (z > 35) & (near >= 55) & (broad >= 135)
    mountain = hills & ((near >= 125) & (broad >= 335)
                        | (z >= 850) & (near >= 95) & (broad >= 285))
    classes = np.zeros(z.shape, np.uint8)
    classes[hills] = 1
    classes[mountain] = 2
    classes[mountain & ((z >= 1200) | (near >= 600))] = 3
    classes[mountain & (z >= 2800)] = 4
    return classes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('grid', type=Path)
    parser.add_argument('--assets', type=Path,
                        default=Path(__file__).resolve().parents[1] / 'assets')
    args = parser.parse_args()
    args.assets.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        raw = Path(temp)/'relief.bil'
        subprocess.run(['gdal_translate', '-q', '-of', 'EHdr', str(args.grid), str(raw)],
                       check=True)
        hdr = raw.with_suffix('.hdr').read_text()
        fields = dict(line.split(None, 1) for line in hdr.splitlines() if line.strip())
        assert (int(fields['NCOLS']), int(fields['NROWS'])) == (W+1, H+1)
        assert abs(float(fields['ULXMAP'])+180) < 1e-8
        assert abs(float(fields['ULYMAP'])-90) < 1e-8
        assert abs(float(fields['XDIM'])-1/12) < 1e-8
        assert abs(float(fields['YDIM'])-1/12) < 1e-8
        nodes = np.fromfile(raw, dtype='<i2' if fields['BYTEORDER']=='I' else '>i2').reshape(H+1,W+1).astype(np.float32)
    assert np.isfinite(nodes).all() and (nodes > -32768).all()
    # Convert gridline registrations to pixel centers. Pixel x=0 spans
    # -180..-179.9167 degrees, y=0 spans 90..89.9167.
    z = (nodes[:-1,:-1] + nodes[:-1,1:] + nodes[1:,:-1] + nodes[1:,1:]) / 4
    del nodes
    # Also gate by the application's existing land silhouette, to avoid drawing
    # positive coastal interpolation over its sea pixels. Do not invent land.
    base = Image.open(args.assets/'world_land_background.png').convert('RGB')
    land_rgb = np.asarray(base.resize((W,H), Image.Resampling.BILINEAR))
    land = (z > 0) & (land_rgb[:,:,0] >= 22)
    del land_rgb
    classes = make_classes(z, land)
    Image.fromarray(classes).save(args.assets/'mountain_classes.png', optimize=True)
    # Precompute a nested sparse hierarchy using the existing classified
    # terrain. No need for source elevations when updating just the symbols.
    subprocess.run([sys.executable, str(Path(__file__).with_name('generate-mountain-points.py')),
                    '--assets', str(args.assets)], check=True)
    # Subtle northwest illumination. Keep the terrain's real footprint: flat
    # cells are transparent, not filled by broad arbitrary strokes.
    dx = (np.roll(z,-1,axis=1)-np.roll(z,1,axis=1))/2
    dy = np.gradient(z,axis=0)
    light = np.clip((dx+dy)/850., -.25, .25)
    rgb = np.clip(PALETTE[classes]*(1+light[:,:,None]),0,255).astype(np.uint8)
    alpha = np.array([0,65,95,120,143],np.uint8)[classes]
    rgba = np.dstack((rgb,alpha))
    # Cap the GPU texture at a portable 4096x2048; icon data retains full
    # source sampling. Straight alpha resampling is handled by Pillow RGBA.
    relief = Image.fromarray(rgba).resize((4096,2048),Image.Resampling.LANCZOS)
    relief.save(args.assets/'mountain_relief.png',optimize=True)
    print('Input SHA256:',hashlib.sha256(args.grid.read_bytes()).hexdigest())
    print('Classes:',np.bincount(classes.ravel(),minlength=5).tolist())
    print('Generated:', args.assets)

if __name__ == '__main__':
    main()
