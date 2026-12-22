#!/usr/bin/env python3
"""The PencilCAD mark: an isometric cube drawn in lines, whose missing edge is the pencil drawing it.

    python3 assets/icons/app/shared/source/mark.py

writes assets/branding/logo/pencilcad-mark.svg, assets/icons/app/ios/icon-1024.{svg,png} and
assets/icons/app/macos/exports/icon.icns, and prints the faces that crates/viewport/src/app_icon.rs
holds (`cargo xtask app-icons` then draws the Linux and Windows files). Needs shapely, cairosvg and
Pillow.
"""

import io
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]

RADIUS = 400  # the cube's outline, a hexagon: centre line
LINE = 88  # width of the cube's lines
PENCIL = 190  # width of the pencil
GAP = 34  # between the pencil and the outline it crosses
POINT, WOOD, BODY = 74, 210, 560  # where the point, the wood and the body end, from the tip
ERASER = (586, 655)

GREEN = ((45, 212, 191), (13, 148, 136))
WOOD_COLOURS = ((255, 237, 204), (253, 221, 170))
LIT = ((252, 211, 77), (251, 191, 36))
SHADED = ((245, 158, 11), (217, 119, 6))
ERASER_COLOURS = ((251, 146, 120), (225, 90, 70))
BACKGROUND = ("#2b3947", "#131b23")


def direction(degrees):
    return math.cos(math.radians(degrees)), -math.sin(math.radians(degrees))


def scaled(v, k):
    return v[0] * k, v[1] * k


def added(a, b):
    return a[0] + b[0], a[1] + b[1]


AXIS = direction(30)  # from the pencil's tip to its eraser
ACROSS = (-AXIS[1], AXIS[0])


def pencil(along, across):
    return added(scaled(AXIS, along), scaled(ACROSS, across))


def outer(degrees):
    return scaled(direction(degrees), RADIUS + LINE / math.sqrt(3))


def inner(degrees):
    return scaled(direction(degrees), RADIUS - LINE / math.sqrt(3))


def cut(a, b, across):
    """The point of a-b at that distance from the pencil's axis."""
    da, db = (p[0] * ACROSS[0] + p[1] * ACROSS[1] for p in (a, b))
    t = (across - da) / (db - da)
    return a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t


def edge_to_tip(degrees, inside):
    """An edge from a corner to the tip, mitred with the other one on its `inside`."""
    along = direction(degrees)
    side = scaled((-along[1], along[0]), inside * LINE / 2)
    mitre = LINE / 2 / math.sqrt(3)
    return [
        added(scaled(along, mitre), side),
        added(scaled(along, RADIUS), side),
        added(scaled(along, RADIUS), scaled(side, -1)),
        added(scaled(along, -mitre), scaled(side, -1)),
    ]


def faces():
    """Each part: outline, gradient start and end, and their colours."""
    clear, half = PENCIL / 2 + GAP, PENCIL / 2
    lines = [[outer(90), inner(90), cut(inner(90), inner(30), -clear), cut(outer(90), outer(30), -clear)]]
    lines += [[outer(a), inner(a), inner(a - 60), outer(a - 60)] for a in (150, 210, 270, 330)]
    lines += [[inner(330), outer(330), cut(outer(330), outer(30), clear), cut(inner(330), inner(30), clear)]]
    lines += [edge_to_tip(150, -1), edge_to_tip(270, 1)]
    tip = half * POINT / WOOD
    lines += [[pencil(0, 0), pencil(POINT, -tip), pencil(POINT, tip)]]
    parts = [(line, (0, -RADIUS), (0, RADIUS), GREEN) for line in lines]
    wood = [pencil(POINT, -tip), pencil(WOOD, -half), pencil(WOOD, half), pencil(POINT, tip)]
    parts.append((wood, pencil(POINT, 0), pencil(WOOD, 0), WOOD_COLOURS))
    for low, high, colours in ((-half, 0, LIT), (0, half, SHADED)):
        body = [pencil(WOOD, low), pencil(BODY, low), pencil(BODY, high), pencil(WOOD, high)]
        parts.append((body, pencil(WOOD, 0), pencil(BODY, 0), colours))
    near, far = ERASER
    eraser = [pencil(near, -half), pencil(far, -half), pencil(far, half), pencil(near, half)]
    parts.append((eraser, pencil(BODY, -half), pencil(BODY, half), ERASER_COLOURS))
    points = [p for part in parts for p in part[0]]
    left, top = min(p[0] for p in points), min(p[1] for p in points)
    width, height = max(p[0] for p in points) - left, max(p[1] for p in points) - top

    def moved(p):
        return round(p[0] - left, 1), round(p[1] - top, 1)

    return [([moved(p) for p in q], moved(a), moved(b), c) for q, a, b, c in parts], (round(width, 1), round(height, 1))


def paths(parts):
    """SVG gradients and paths; the cube's lines are joined into one path, so no seam shows."""
    from shapely.geometry import Polygon
    from shapely.ops import unary_union

    lines = [p for p in parts if p[3] is GREEN]
    # Grown and shrunk again by a hair, which closes the seams that rounding leaves.
    joined = unary_union([Polygon(p[0]).buffer(0.3, join_style=2) for p in lines]).buffer(-0.3, join_style=2)
    rings = [[tuple(round(v, 1) for v in p) for p in ring.coords[:-1]] for ring in (joined.exterior, *joined.interiors)]
    drawn = [(rings, *lines[0][1:])] + [([q], a, b, c) for q, a, b, c in parts if c is not GREEN]
    defs = body = ""
    for i, (rings, a, b, colours) in enumerate(drawn):
        d = " ".join("M" + " L".join(f"{x} {y}" for x, y in ring) + " Z" for ring in rings)
        stops = "".join(f'<stop offset="{k}" stop-color="#{r:02x}{g:02x}{bl:02x}"/>' for k, (r, g, bl) in enumerate(colours))
        defs += f'<linearGradient id="pc{i}" x1="{a[0]}" y1="{a[1]}" x2="{b[0]}" y2="{b[1]}" gradientUnits="userSpaceOnUse">{stops}</linearGradient>'
        body += f'<path d="{d}" fill="url(#pc{i})" fill-rule="evenodd"/>'
    return f"<defs>{defs}</defs>", body


def mark(parts, extent):
    defs, body = paths(parts)
    w, h = extent
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w:.0f}" height="{h:.0f}" role="img">'
        f"<title>PencilCAD</title>{defs}{body}</svg>\n"
    )


def tile(parts, extent, share=0.68, corner=0, inset=0):
    """The mark on its dark background, 1024 square: an iPad icon, or a macOS one with a margin."""
    defs, body = paths(parts)
    side = 1024 - 2 * inset
    s = side * share / max(extent)
    x, y = (1024 - extent[0] * s) / 2, (1024 - extent[1] * s) / 2
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" role="img"><title>PencilCAD</title>'
        f'<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{BACKGROUND[0]}"/>'
        f'<stop offset="1" stop-color="{BACKGROUND[1]}"/></linearGradient>{defs}'
        f'<rect x="{inset}" y="{inset}" width="{side}" height="{side}" rx="{corner}" fill="url(#bg)"/>'
        f'<g transform="translate({x:.2f} {y:.2f}) scale({s:.5f})">{body}</g></svg>\n'
    )


def main():
    import cairosvg
    from PIL import Image

    parts, extent = faces()
    logo, app = ROOT / "assets/branding/logo", ROOT / "assets/icons/app"
    for folder in (logo, app / "ios", app / "macos/exports"):
        folder.mkdir(parents=True, exist_ok=True)
    (logo / "pencilcad-mark.svg").write_text(mark(parts, extent))
    ios = tile(parts, extent)
    (app / "ios/icon-1024.svg").write_text(ios)
    # No alpha channel: the App Store and Xcode refuse one in an iPad icon.
    Image.open(io.BytesIO(cairosvg.svg2png(ios.encode()))).convert("RGB").save(app / "ios/icon-1024.png")
    mac = tile(parts, extent, corner=185, inset=100)
    Image.open(io.BytesIO(cairosvg.svg2png(mac.encode()))).convert("RGBA").save(app / "macos/exports/icon.icns")
    print("extent", extent)
    for face in parts:
        print(face)


if __name__ == "__main__":
    main()
