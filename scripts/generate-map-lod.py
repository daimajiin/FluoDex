#!/usr/bin/env python3
"""Generate offline level-of-detail assets from the original FDM1 linework.

Run from any directory: python3 scripts/generate-map-lod.py
Only the standard library is needed. Original assets are never modified.
"""
from pathlib import Path
import math
import struct

ASSETS = Path(__file__).resolve().parents[1] / 'assets'
# Keep in sync with LOD_TOLERANCES in src/map_data.rs.
LEVELS = (0.4, 0.16, 0.064, 0.0256)
LAYERS = ('coastlines', 'country_borders', 'state_borders')


def read_lines(path):
    data = path.read_bytes()
    if data[:4] != b'FDM1':
        raise ValueError(f'Invalid asset: {path}')
    count, = struct.unpack_from('<I', data, 4)
    offset = 8
    lines = []
    for _ in range(count):
        size, = struct.unpack_from('<I', data, offset)
        offset += 4
        if size < 2 or offset + size * 8 > len(data):
            raise ValueError(f'Invalid line: {path}')
        points = list(struct.iter_unpack('<ff', data[offset:offset + size * 8]))
        if any(not (math.isfinite(x) and math.isfinite(y)) for x, y in points):
            raise ValueError(f'Invalid coordinate: {path}')
        lines.append(points)
        offset += size * 8
    if offset != len(data):
        raise ValueError(f'Unexpected trailing bytes: {path}')
    return lines


def write_lines(path, lines):
    with path.open('wb') as file:
        file.write(struct.pack('<4sI', b'FDM1', len(lines)))
        for points in lines:
            file.write(struct.pack('<I', len(points)))
            for point in points:
                file.write(struct.pack('<ff', *point))


def simplify(points, tolerance):
    """Iterative Ramer-Douglas-Peucker, preserving original endpoints.

    Completely subpixel paths can be omitted. Never introduce a longitude
    jump across the dateline; the renderer treats such jumps as seams.
    """
    xs, ys = zip(*points)
    if math.hypot(max(xs) - min(xs), max(ys) - min(ys)) <= tolerance:
        return []
    keep = {0, len(points) - 1}
    pending = [(0, len(points) - 1)]
    limit = tolerance * tolerance
    while pending:
        first, last = pending.pop()
        if last <= first + 1:
            continue
        ax, ay = points[first]
        bx, by = points[last]
        dx, dy = bx - ax, by - ay
        length_sq = dx * dx + dy * dy
        furthest = None
        max_dist = limit
        for i in range(first + 1, last):
            x, y = points[i]
            vx, vy = x - ax, y - ay
            t = max(0.0, min(1.0, (vx * dx + vy * dy) / length_sq)) if length_sq else 0.0
            distance = (vx - t * dx) ** 2 + (vy - t * dy) ** 2
            if distance > max_dist:
                furthest, max_dist = i, distance
        if furthest is None and abs(dx) > 180.0:
            furthest = (first + last) // 2
        if furthest is not None:
            keep.add(furthest)
            pending.extend(((first, furthest), (furthest, last)))
    result = [points[i] for i in sorted(keep)]
    # These are strokes, not filled polygons: a very narrow island can
    # become an out-and-back stroke within the same error tolerance.
    return [] if len(result) == 2 and result[0] == result[1] else result


def main():
    for layer in LAYERS:
        source = read_lines(ASSETS / f'map_{layer}.bin')
        print(f'{layer}: original {len(source)} paths, {sum(map(len, source)):,} points')
        for level, tolerance in enumerate(LEVELS):
            lines = [simple for points in source if (simple := simplify(points, tolerance))]
            path = ASSETS / f'map_{layer}_lod{level}.bin'
            write_lines(path, lines)
            print(f'  LOD {level}: {len(lines)} paths, {sum(map(len, lines)):,} points')


if __name__ == '__main__':
    main()
