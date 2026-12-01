"""Draws phj.ico and phw.ico, the icons of a Phai Studio project file (.phj) and workspace file
(.phw) in Explorer, beside phf.ico (make_phf_icon.py) and in its greens: a page with its corner
folded and the bamboo leaves, holding a project's tree - a top row and two rows under it. A
workspace is two such pages, one behind the other. The small sizes are drawn simpler.

    python apps/studio/art/make_project_icons.py   ->  apps/studio/phj.ico, apps/studio/phw.ico
"""
import os

from PIL import Image, ImageDraw

from make_phf_icon import DEEP, LEAF, PALE, WHITE, curve, write_ico


def page_at(d, s, k, dx=0.0, dy=0.0, scale=1.0, back=False):
    """The page of make_phf_icon, moved by (dx, dy) of `s` and scaled; a back page is pale."""
    left, top = s * (0.16 + dx), s * (0.06 + dy)
    right, bottom = left + s * 0.68 * scale, top + s * 0.88 * scale
    fold = s * 0.22 * scale
    outline = [(left, top), (right - fold, top), (right, top + fold), (right, bottom), (left, bottom)]
    d.polygon(outline, fill=PALE if back else WHITE)
    d.line(outline + [outline[0]], fill=DEEP, width=k, joint="curve")
    d.polygon([(right - fold, top), (right - fold, top + fold), (right, top + fold)], fill=WHITE if back else PALE)
    d.line([(right - fold, top), (right - fold, top + fold), (right, top + fold)], fill=DEEP, width=k, joint="curve")
    return left, top, right, bottom


def tree(d, s, k, left, top, right, bottom, fine=True):
    """A project's tree: the project's row, and two rows under it joined by a line."""
    w = right - left
    row = s * 0.075
    x0, y0 = left + w * 0.16, top + (bottom - top) * 0.42
    d.rounded_rectangle([x0, y0, right - w * 0.16, y0 + row], radius=row * 0.3, fill=DEEP)
    x1 = x0 + w * 0.16
    for i in (1, 2):
        y = y0 + i * row * 2.0
        d.rounded_rectangle([x1, y, right - w * (0.16 if i == 1 else 0.3), y + row], radius=row * 0.3, fill=LEAF)
        if fine:
            mid = x0 + w * 0.06
            d.line([(mid, y0 + row), (mid, y + row / 2), (x1, y + row / 2)], fill=DEEP, width=max(1, k // 2 + 1))


def leaves(d, s, left, top):
    ox, oy, u = left + s * 0.02, top + s * 0.02, s / 64 * 1.25
    at = lambda pts: [(ox + (x - 36) * u, oy + (y - 8) * u) for x, y in pts]
    d.polygon(at(curve((38, 17), [((42, 11.5), (47, 9), (53, 9.5)), ((49, 14.5), (44, 17), (38, 17))])), fill=LEAF)
    d.polygon(at(curve((38, 17), [((42.5, 16.5), (47, 17.5), (50.5, 20)), ((46, 21.5), (41.5, 20.5), (38, 17))])), fill=DEEP)


def project(s, fine=True):
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    k = max(1, round(s * (0.022 if fine else 0.07)))
    box = page_at(d, s, k)
    tree(d, s, k, *box, fine=fine)
    if fine:
        leaves(d, s, box[0], box[1])
    return img


def workspace(s, fine=True):
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    k = max(1, round(s * (0.022 if fine else 0.07)))
    page_at(d, s, k, dx=0.08, dy=-0.03, scale=0.9, back=True)
    box = page_at(d, s, k, dx=-0.08, dy=0.07, scale=0.9)
    tree(d, s, k, *box, fine=fine)
    if fine:
        leaves(d, s, box[0], box[1])
    return img


def render(draw, s):
    if s <= 24:
        return draw(8 * s, fine=False).resize((s, s), Image.LANCZOS)
    return draw(4 * s).resize((s, s), Image.LANCZOS)


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    sizes = [16, 24, 32, 48, 64, 256]
    sheet = Image.new("RGBA", (2 * (sum(sizes) + 10 * len(sizes)), 256), (240, 240, 240, 255))
    x = 0
    for name, draw in (("phj", project), ("phw", workspace)):
        images = [render(draw, s) for s in sizes]
        write_ico(os.path.join(here, "..", f"{name}.ico"), images)
        for im, s in zip(images, sizes):
            sheet.alpha_composite(im, (x, 256 - s))
            x += s + 10
    sheet.save(os.path.join(os.environ.get("PHF_SHEET_DIR", here), "project-icons-sheet.png"))
