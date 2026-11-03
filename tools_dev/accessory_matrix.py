# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Raster Figur x Accessoire als PNG (ref/plan/screenshots/accessories_matrix_*.png).

Aufruf: QT_QPA_PLATFORM=offscreen python tools_dev/accessory_matrix.py [--all] [figur ...]
--all zeigt auch nicht erlaubte Accessoires (zur Fehlersuche der Matrix)."""
import os
import sys
from dataclasses import replace
from pathlib import Path

_ROOT = Path(__file__).resolve().parent.parent
if str(_ROOT) not in sys.path:
    sys.path.insert(0, str(_ROOT))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PyQt6.QtCore import QRectF, Qt
from PyQt6.QtGui import QColor, QFont, QImage, QPainter, QPen
from PyQt6.QtWidgets import QApplication

from accessories import ACCESSORY_NAMES, allowed_accessories
from pet_sprites import BASE, CHARACTERS, PAD, PoseContext, compute_pose, draw_character

CELL = int(BASE + 2 * PAD)      # 208: Zeichenflaeche + transparenter Rand
POSES = (("idle", 0.5), ("sleep", 2.0), ("walk_right", 0.3), ("dance", 0.4))
OUTFIT = ("sunglasses", "beanie", "bow", "tail_bow", "teacup")


def render_cell(p: QPainter, x: int, y: int, cid: str, accs, key="idle", t=0.5, tail=None, flip=False, label=""):
    """Eine Zelle: dunkler Grund, Rahmen der 160er-Flaeche (gestrichelt) und Fensterkante (rot)."""
    p.save()
    p.translate(x, y)
    p.fillRect(0, 0, CELL, CELL, QColor("#2A2B31"))
    p.setPen(QPen(QColor("#4A4C55"), 1, Qt.PenStyle.DashLine))
    p.drawRect(int(PAD), int(PAD), int(BASE), int(BASE))
    p.setPen(QPen(QColor("#7A2D3A"), 1))
    p.drawRect(0, 0, CELL - 1, CELL - 1)
    pose = compute_pose(PoseContext(key=key, t=t, age=t))
    if tail is not None:
        pose.tail = tail
    pose.accessories = tuple(accs)
    p.translate(PAD, PAD)
    if flip:
        p.translate(BASE, 0)
        p.scale(-1, 1)
    draw_character(p, pose, cid)
    p.restore()
    if label:
        p.setPen(QColor("#C8CCD6"))
        p.setFont(QFont())
        p.drawText(QRectF(x + 3, y + 2, CELL - 6, 14), Qt.AlignmentFlag.AlignLeft, label)


def _sheet(w, h):
    img = QImage(w, h, QImage.Format.Format_ARGB32_Premultiplied)
    img.fill(QColor("#1A1B20"))
    p = QPainter(img)
    p.setRenderHints(QPainter.RenderHint.Antialiasing | QPainter.RenderHint.SmoothPixmapTransform
                     | QPainter.RenderHint.TextAntialiasing)
    return img, p


def save_figure_sheet(out_dir: Path, cid: str, show_all: bool = False, cols: int = 6):
    names = [a for a in ACCESSORY_NAMES if show_all or a in allowed_accessories(cid)]
    rows = -(-(len(names) + 1) // cols)
    img, p = _sheet(cols * CELL, rows * CELL)
    items = [("(nichts)", ())] + [(n, (n,)) for n in names]
    for i, (name, accs) in enumerate(items):
        ok = name in allowed_accessories(cid) or name == "(nichts)"
        render_cell(p, (i % cols) * CELL, (i // cols) * CELL, cid, accs, label=name + ("" if ok else " (nicht erlaubt)"))
    p.end()
    img.save(str(out_dir / f"accessories_matrix_{cid}.png"))


def save_pose_sheet(out_dir: Path, ids, name: str):
    """Pro Figur eine Zeile: Posen idle/sleep/walk/dance, Schwanz-Extremwerte, gespiegelt - mit Outfit."""
    cells = [(k, t, None, False, k) for k, t in POSES] + [
        ("idle", 0.5, -1.0, False, "tail -1"), ("idle", 0.5, 1.0, False, "tail +1"), ("idle", 0.5, None, True, "flip")]
    img, p = _sheet(len(cells) * CELL, len(ids) * CELL)
    for r, cid in enumerate(ids):
        outfit = [a for a in OUTFIT if a in allowed_accessories(cid)]
        for c, (k, t, tail, flip, lab) in enumerate(cells):
            render_cell(p, c * CELL, r * CELL, cid, outfit, k, t, tail, flip, f"{cid} {lab}")
    p.end()
    img.save(str(out_dir / f"accessories_matrix_{name}.png"))


def save_text_flip_sheet(out_dir: Path):
    """Text-Accessoires (Jahreszahl, Hacker-Code) normal und gespiegelt - muessen beide lesbar sein."""
    img, p = _sheet(4 * CELL, CELL)
    for i, (acc, flip) in enumerate((("new_year", False), ("new_year", True), ("hacker_glasses", False), ("hacker_glasses", True))):
        render_cell(p, i * CELL, 0, "cat_mochi", (acc,), flip=flip, label=f"{acc} {'flip' if flip else ''}")
    p.end()
    img.save(str(out_dir / "accessories_matrix_text_flip.png"))


def main(argv):
    app = QApplication.instance() or QApplication(sys.argv)
    assert app is not None
    show_all = "--all" in argv
    ids = [a for a in argv if a in CHARACTERS] or list(CHARACTERS)
    out_dir = _ROOT / "ref" / "plan" / "screenshots"
    out_dir.mkdir(parents=True, exist_ok=True)
    for cid in ids:
        save_figure_sheet(out_dir, cid, show_all)
    save_text_flip_sheet(out_dir)
    half = (len(ids) + 1) // 2
    save_pose_sheet(out_dir, ids[:half], "poses_1")
    if ids[half:]:
        save_pose_sheet(out_dir, ids[half:], "poses_2")
    print(f"Matrix gespeichert in {out_dir}")


if __name__ == "__main__":
    main(sys.argv[1:])
