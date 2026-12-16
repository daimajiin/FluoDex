#!/usr/bin/env python3
"""Build a sparse, deterministic hierarchy of terrain symbol anchors.

Input is FluoDex's existing DEM-derived class PNG; no new geography is
invented. Randomized dart throwing uses a geographic minimum distance,
including across the antimeridian. Coarse anchors survive at finer levels.
The block image is only a spatial index, not a visual placement lattice.
"""
from pathlib import Path
import math
import argparse
import time
import numpy as np
from PIL import Image
from scipy.ndimage import uniform_filter

W, H = 4320, 2160
STEPS = (256, 128, 64, 32, 16, 8, 4, 2, 1)
MIN_SEPARATION = 1.58  # source-grid cells per index block width

def hash32(v):
    v = np.asarray(v, dtype=np.uint32)
    v = (v ^ (v >> np.uint32(16))) * np.uint32(0x7feb352d)
    v = (v ^ (v >> np.uint32(15))) * np.uint32(0x846ca68b)
    return v ^ (v >> np.uint32(16))

def positions(x,y):
    # The Rust renderer uses the same sub-cell offsets. Jitter remains well
    # inside the original classified source pixel, including along coastlines.
    seed = hash32(x.astype(np.uint32)*np.uint32(73856093) ^
                  y.astype(np.uint32)*np.uint32(19349663) ^ np.uint32(0xa511e9b3))
    jx = .07 + .86 * (seed & np.uint32(65535)).astype(np.float64)/65535.
    jy = .07 + .86 * (seed >> np.uint32(16)).astype(np.float64)/65535.
    return x+jx,y+jy

def build_levels(classes, assets, steps=STEPS):
    terrain_ids=np.flatnonzero(classes)
    all_y,all_x=np.divmod(terrain_ids,W)
    xx,yy=positions(all_x,all_y)
    terrain=classes.ravel()[terrain_ids]
    rng=np.random.default_rng(20261216)
    previous=[]
    counts={}
    for step in steps:
        start=time.monotonic()
        nx,ny=math.ceil(W/step),math.ceil(H/step)
        radius2=(MIN_SEPARATION*step)**2
        # The randomized dart process need not try every cell at coarse
        # scales. A dense set of randomized candidate coordinates avoids
        # selecting a regular pattern of block centers.
        count=min(len(all_x),math.ceil(len(all_x)*22/(step*step)))
        candidates=rng.choice(len(all_x),count,replace=False)
        if step >= 4:
            coverage=uniform_filter((classes>0).astype(np.float32),size=step,
                                    mode=('nearest','wrap'))
            candidates=candidates[coverage[all_y[candidates],all_x[candidates]] >= (.10 if step>=16 else .05)]
            del coverage
        # Slightly favor real higher mountain cells, reducing the chance a
        # small low hill obscures a major summit at overview scale.
        priority=rng.random(len(candidates)) - terrain[candidates]*.025
        candidates=candidates[np.argsort(priority,kind='stable')]
        accepted=[]
        grid={}
        # Convert once, so the hot loop below uses Python numbers.
        def insert(i):
            x,y=int(all_x[i]),int(all_y[i])
            bx,by=x//step,y//step
            grid[by*nx+bx]=(float(xx[i]),float(yy[i]))
            accepted.append(int(i))
        for i in previous:
            insert(i)
        # min separation is > sqrt(2)*step, so a geographic block never
        # contains two accepted points. The irregular final block at the
        # dateline means we look at one extra x block across the wrap.
        for i in candidates.tolist():
            x,y=int(all_x[i]),int(all_y[i])
            bx,by=x//step,y//step
            if by*nx+bx in grid:
                continue
            px,py=float(xx[i]),float(yy[i])
            valid=True
            # 5x5 neighboring bins suffice except at the wrap seam; include
            # a third column on either side there for the partial last bin.
            reach=3 if not 3<=bx<nx-3 else 2
            for gy in range(max(0,by-2),min(ny,by+3)):
                if not valid: break
                for off in range(-reach,reach+1):
                    q=grid.get(gy*nx+(bx+off)%nx)
                    if q is None: continue
                    dx=abs(q[0]-px)
                    dx=min(dx,W-dx)
                    if dx*dx+(q[1]-py)**2<radius2:
                        valid=False
                        break
            if valid: insert(i)
        # All cells are from the DEM, and each point has a unique block.
        result=np.zeros((ny,nx,3),np.uint8)
        chosen=np.array(accepted,dtype=np.intp)
        x,y=all_x[chosen],all_y[chosen]
        assert len(np.unique((y//step)*nx+x//step))==len(chosen)
        result[y//step,x//step,0]=terrain[chosen]
        result[y//step,x//step,1]=x%step
        result[y//step,x//step,2]=y%step
        Image.fromarray(result).save(assets/f'mountain_symbols_{step}.png',optimize=True)
        counts[step]=len(accepted)
        previous=accepted
        print(f'LOD {step:3}: {len(accepted):,} points ({time.monotonic()-start:.1f}s)',flush=True)
    return counts

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assets',type=Path,default=Path(__file__).resolve().parents[1]/'assets')
    args=parser.parse_args()
    classes=np.asarray(Image.open(args.assets/'mountain_classes.png').convert('L'))
    assert classes.shape==(H,W) and classes.max()==4
    build_levels(classes,args.assets)

if __name__=='__main__':main()
