#!/usr/bin/env python3
"""Generate original pen-and-ink relief symbols for FluoDex's dark world map.

Four rows (hills to high peaks), six deterministic variations per row.
Artwork is drawn from original geometric paths; no third-party sprite or map
artwork is used. Pillow is only required to regenerate the committed atlas.
"""
from pathlib import Path

from PIL import Image, ImageDraw

CELL = 128
LOGICAL = 32
SCALE = CELL / LOGICAL
VARIANTS = 6
# Warm monochrome "ink", reversed for a dark map rather than parchment.
INK = (218, 204, 174, 245)
SHADE = (189, 168, 130, 235)
HATCH = (204, 186, 152, 215)
FAINT = (164, 151, 124, 210)

# Each mountain is a different serrated profile with an angular shadow edge
# and short contour marks on its unfilled slope. Coordinates are normalized
# with the base near y=4; the cells have ample transparent gutter padding.
PEAKS = [
    dict(outline=[(-8.1,4.0),(-6.3,1.8),(-4.8,0.9),(-3.8,-2.4),(-2.2,-4.8),(-1.0,-9.4),(0.5,-5.7),(1.6,-4.1),(2.0,-1.6),(3.3,-2.2),(5.4,1.5),(7.7,3.7)],
         shade=[(-8.1,4.0),(-6.3,1.8),(-4.8,0.9),(-3.8,-2.4),(-2.2,-4.8),(-1,-9.4),(-0.2,-4.9),(-0.9,-2.4),(0.9,0.7),(-0.2,3.4),(-2.8,2.8),(-4.1,4.1),(-6.0,3.5)],
         hatches=[[(1.0,-3.7),(2.1,-1.1),(3.0,0.1)],[(2.8,-0.5),(4.5,2.2)],[(0.6,0.6),(1.4,2.7)]]),
    dict(outline=[(-8.5,3.8),(-6.4,2.6),(-4.9,-0.5),(-3.0,-2.0),(-1.7,-5.7),(-0.1,-9.8),(1.1,-6.7),(2.7,-4.8),(3.0,-2.9),(5.4,-0.7),(6.1,1.9),(8.2,3.6)],
         shade=[(-8.5,3.8),(-6.4,2.6),(-4.9,-0.5),(-3.0,-2.0),(-1.7,-5.7),(-0.1,-9.8),(-0.5,-5.2),(0.4,-3.1),(-0.6,-1.0),(1.0,2.7),(-1.5,3.0),(-2.8,4.0),(-5.3,3.0)],
         hatches=[[(1.0,-4.8),(1.8,-2.5),(3.5,-0.6)],[(3.7,0.0),(4.6,2.2)],[(0.9,-0.5),(1.6,1.3)]]),
    dict(outline=[(-9.0,3.5),(-7.3,1.7),(-5.3,0.3),(-4.2,-3.0),(-2.9,-2.4),(-1.2,-6.2),(0.8,-10.0),(1.6,-5.4),(3.0,-3.7),(4.1,-0.6),(5.1,0.2),(6.3,2.4),(8.8,3.8)],
         shade=[(-9,3.5),(-7.3,1.7),(-5.3,0.3),(-4.2,-3),(-2.9,-2.4),(-1.2,-6.2),(0.8,-10),(-0.1,-6.0),(0.7,-3.1),(-0.9,-1.6),(0.6,0.9),(-1.0,3.6),(-3.2,2.9),(-4.7,3.7),(-6.4,3.2)],
         hatches=[[(1.9,-4.1),(2.6,-1.4),(4.2,0.0)],[(2.1,-0.8),(2.9,1.4)],[(4.6,0.6),(5.6,2.5)]]),
]


def cubic(p0, p1, p2, p3, count=18):
    return [tuple((1-t)**3*p0[i]+3*(1-t)**2*t*p1[i]
                  +3*(1-t)*t*t*p2[i]+t**3*p3[i] for i in range(2))
            for t in (j/count for j in range(count+1))]


def paint_peak(draw, x, y, sx, sy, variant, detail=True):
    form = PEAKS[variant % len(PEAKS)]
    mirror = -1 if variant >= 3 else 1
    def coords(path):
        return [((16+x+mirror*a*sx)*SCALE, (16+y+b*sy)*SCALE) for a,b in path]
    def stroke(path, color=INK, width=.78):
        draw.line(coords(path), fill=color, width=max(1, round(width*SCALE)), joint='curve')
    # No solid triangle or straight horizontal baseline: only a ragged
    # inked half-face, an open silhouette and a few fine slope strokes.
    # Clear the foreground silhouette before painting its open face, so
    # a distant outline never shines through a nearer, unfilled slope.
    draw.polygon(coords(form['outline']+[(5.0,4.2),(1.2,4.6),(-3.2,4.5),(-6.0,4.3)]), fill=(0,0,0,0))
    draw.polygon(coords(form['shade']), fill=SHADE)
    stroke(form['outline'], INK, .74 if detail else .82)
    if detail:
        for index,path in enumerate(form['hatches']):
            stroke(path, HATCH, .44 if index else .52)
    # Broken scree/foothill at the foot, not a closed geometric base.
    stroke([(-8.1,3.7),(-6.7,4.1),(-5.6,3.8)], FAINT,.47)
    stroke([(4.7,3.0),(6.2,3.6),(7.9,3.5)], FAINT,.44)


def paint_hill(draw, x, y, sx, sy, variant):
    mirror = -1 if variant % 2 else 1
    a = cubic((-6.7,2.6),(-4.2,2.5),(-3.4,-1.8),(-0.8,-1.9))
    b = cubic(a[-1],(1.8,-2.0),(2.8,.4),(6.0,2.4))
    curve = a+b[1:]
    def coords(path):
        return [((16+x+mirror*a*sx)*SCALE,(16+y+b*sy)*SCALE) for a,b in path]
    # Hill symbols deliberately have no solid area; the drawn crescent is
    # wide, shallow and open, inspired by traditional hill cartography.
    draw.line(coords(curve), fill=INK, width=3, joint='curve')
    side = cubic((-5.7,2.2),(-4.1,1.5),(-3.4,-.1),(-2.2,-.8))
    draw.line(coords(side), fill=SHADE, width=4, joint='curve')
    side2 = cubic((.5,-.9),(1.8,-.6),(2.4,.4),(3.5,1.5))
    draw.line(coords(side2), fill=FAINT, width=2, joint='curve')


def glyph(class_id, variation):
    image = Image.new('RGBA',(CELL,CELL))
    draw = ImageDraw.Draw(image)
    # Front/back overlap and differing profiles emulate an illustrated
    # group of actual peaks rather than identical repeated pyramids.
    if class_id == 1:
        paint_hill(draw,4.1,-1.4,.59,.65,variation+1)
        paint_hill(draw,-1.6,.6,.77,.94,variation)
        if variation in (1,4):
            paint_hill(draw,5.2,2.2,.43,.50,variation)
    elif class_id == 2:
        if variation % 2:
            paint_peak(draw,4.5,0.4,.48,.47,(variation+2)%6,False)
        paint_peak(draw,-.8,1.3,.77,.65,variation,True)
    elif class_id == 3:
        paint_peak(draw,5.2,-1.0,.64,.77,(variation+2)%6,True)
        paint_peak(draw,-2.8,.8,.90,.96,variation,True)
        if variation % 2:
            paint_hill(draw,-4.2,4.0,.45,.43,variation)
    elif class_id == 4:
        paint_peak(draw,6.1,-1.9,.78,.98,(variation+2)%6,True)
        if variation in (0,2,4):
            paint_peak(draw,-6.0,.6,.60,.69,(variation+1)%6,False)
        paint_peak(draw,-1.7,-.3,1.10,1.33,variation,True)
    return image


def main():
    atlas = Image.new('RGBA',(CELL*VARIANTS,CELL*4))
    for class_id in range(1,5):
        for variation in range(VARIANTS):
            image = glyph(class_id,variation)
            box=image.getbbox()
            assert box and box[0] >= 2 and box[1] >= 2 and box[2] <= CELL-2 and box[3] <= CELL-2, (class_id, variation,box)
            atlas.paste(image,(CELL*variation,CELL*(class_id-1)))
    out=Path(__file__).resolve().parents[1]/'assets'/'mountain_ink_atlas.png'
    atlas.save(out,optimize=True)
    print(out, atlas.size)

if __name__ == '__main__':
    main()
