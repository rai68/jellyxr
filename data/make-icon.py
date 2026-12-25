#!/usr/bin/env python3
"""Rasterise the JellyXR icon (same design as io.github.jellyxr.svg) to PNG without extra libraries."""
import struct, sys, zlib

def render(size):
    ss = 4; S = size * ss; k = S / 256.0
    def inside_rr(x, y):  # rounded rect 8..248, r=56
        x0, y0, x1, y1, r = 8 * k, 8 * k, 248 * k, 248 * k, 56 * k
        if not (x0 <= x <= x1 and y0 <= y <= y1): return False
        cx = min(max(x, x0 + r), x1 - r); cy = min(max(y, y0 + r), y1 - r)
        return (x - cx) ** 2 + (y - cy) ** 2 <= r * r
    A, B, C = (100 * k, 70 * k), (188 * k, 128 * k), (100 * k, 186 * k)
    def inside_tri(x, y, grow=8 * k):  # triangle with rounded stroke approximated by edge distance
        def edge(p, q):
            nx, ny = q[1] - p[1], p[0] - q[0]; l = (nx * nx + ny * ny) ** .5
            return ((x - p[0]) * nx + (y - p[1]) * ny) / l
        return edge(A, B) <= grow and edge(B, C) <= grow and edge(C, A) <= grow
    c0, c1 = (0x00, 0xa4, 0xdc), (0x6a, 0x2b, 0xd9)
    rows = []
    for py in range(size):
        row = bytearray(b"\0")
        for px in range(size):
            acc = [0, 0, 0, 0]
            for sy in range(ss):
                for sx in range(ss):
                    x = px * ss + sx + .5; y = py * ss + sy + .5
                    if not inside_rr(x, y): continue
                    if inside_tri(x, y): col = (255, 255, 255)
                    else:
                        t = (x + y) / (2 * S); col = tuple(int(a + (b - a) * t) for a, b in zip(c0, c1))
                    acc[0] += col[0]; acc[1] += col[1]; acc[2] += col[2]; acc[3] += 255
            n = ss * ss; a = acc[3] / n
            if a: row += bytes([int(acc[0] / (acc[3] / 255)), int(acc[1] / (acc[3] / 255)), int(acc[2] / (acc[3] / 255)), int(a)])
            else: row += b"\0\0\0\0"
        rows.append(bytes(row))
    def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")

if __name__ == "__main__":
    size = int(sys.argv[2]) if len(sys.argv) > 2 else 256
    open(sys.argv[1], "wb").write(render(size))
