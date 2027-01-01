#!/usr/bin/env python3
"""Generates ``assets/nimbus.ico`` — the application icon.

The icon is drawn analytically (signed distance fields) so it is smooth at every
size, then packed as a multi-resolution ICO with uncompressed 32-bit BMP
entries, which every Windows version understands.

Run it with:

    python script/make_icon.py
"""

import math
import os
import struct

SIZES = (16, 24, 32, 48, 64, 128, 256)

# Sky-blue vertical gradient, matching the app accent.
TOP = (0x38, 0xBD, 0xF8)
BOTTOM = (0x0E, 0xA5, 0xE9)
TICK = (0xFF, 0xFF, 0xFF)

# Geometry, in normalised [0, 1] coordinates.
HALF = 0.44
RADIUS = 0.22
TICK_A = (0.295, 0.515)
TICK_B = (0.425, 0.645)
TICK_C = (0.725, 0.355)
TICK_HALF_WIDTH = 0.078


def rounded_box_sdf(px, py):
    """Signed distance to a rounded square centred in the canvas."""
    qx = abs(px - 0.5) - (HALF - RADIUS)
    qy = abs(py - 0.5) - (HALF - RADIUS)
    outside = math.hypot(max(qx, 0.0), max(qy, 0.0))
    return min(max(qx, qy), 0.0) + outside - RADIUS


def segment_distance(px, py, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    length_sq = vx * vx + vy * vy
    t = 0.0 if length_sq == 0 else max(0.0, min(1.0, (wx * vx + wy * vy) / length_sq))
    dx, dy = px - (ax + t * vx), py - (ay + t * vy)
    return math.hypot(dx, dy)


def tick_sdf(px, py):
    return min(
        segment_distance(px, py, *TICK_A, *TICK_B),
        segment_distance(px, py, *TICK_B, *TICK_C),
    )


def coverage(sdf, size):
    """Anti-aliased coverage over roughly one device pixel."""
    return max(0.0, min(1.0, 0.5 - sdf * size))


def render(size):
    pixels = []
    for y in range(size):
        for x in range(size):
            px = (x + 0.5) / size
            py = (y + 0.5) / size

            body = coverage(rounded_box_sdf(px, py), size)
            if body <= 0.0:
                pixels.append((0, 0, 0, 0))
                continue

            tick = coverage(tick_sdf(px, py) - TICK_HALF_WIDTH, size)

            t = py
            bg = tuple(round(TOP[i] + (BOTTOM[i] - TOP[i]) * t) for i in range(3))
            color = tuple(round(bg[i] + (TICK[i] - bg[i]) * tick) for i in range(3))
            pixels.append((color[0], color[1], color[2], round(body * 255)))

    return pixels


def bmp_entry(size, pixels):
    """One 32-bit bottom-up BMP payload (XOR mask + empty AND mask)."""
    header = struct.pack(
        "<IiiHHIIiiII",
        40,          # biSize
        size,        # biWidth
        size * 2,    # biHeight (XOR + AND)
        1,           # biPlanes
        32,          # biBitCount
        0,           # biCompression (BI_RGB)
        size * size * 4,
        0, 0, 0, 0,
    )

    xor = bytearray()
    for y in range(size - 1, -1, -1):
        for x in range(size):
            r, g, b, a = pixels[y * size + x]
            xor += bytes((b, g, r, a))

    row_bytes = ((size + 31) // 32) * 4
    and_mask = bytes(row_bytes * size)

    return header + bytes(xor) + and_mask


def write_ico(path):
    entries = []
    for size in SIZES:
        entries.append((size, bmp_entry(size, render(size))))

    offset = 6 + 16 * len(entries)
    header = struct.pack("<HHH", 0, 1, len(entries))

    directory = bytearray()
    blobs = bytearray()
    for size, blob in entries:
        width = 0 if size >= 256 else size
        height = 0 if size >= 256 else size
        directory += struct.pack(
            "<BBBBHHII", width, height, 0, 0, 1, 32, len(blob), offset + len(blobs)
        )
        blobs += blob

    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as handle:
        handle.write(header + bytes(directory) + bytes(blobs))

    print(f"wrote {path} ({os.path.getsize(path)} bytes, {len(entries)} sizes)")


if __name__ == "__main__":
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    write_ico(os.path.join(root, "assets", "nimbus.ico"))
