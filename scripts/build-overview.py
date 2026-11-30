#!/usr/bin/env python3
"""Build the three-page WEAVE overview from committed content and progress.

No network access or wall-clock timestamps. --check compares outputs without writing.
"""
from __future__ import annotations
import argparse
import hashlib
import io
import json
from pathlib import Path
from xml.sax.saxutils import escape

import reportlab
from reportlab import Version as REPORTLAB_VERSION
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.lib.colors import HexColor
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.pdfgen.canvas import Canvas
from reportlab.platypus import Paragraph

FONT_ROOT = Path(reportlab.__file__).resolve().parent / "fonts"
pdfmetrics.registerFont(TTFont("WeaveSans", str(FONT_ROOT / "Vera.ttf")))
pdfmetrics.registerFont(TTFont("WeaveSans-Bold", str(FONT_ROOT / "VeraBd.ttf")))
pdfmetrics.registerFontFamily("WeaveSans", normal="WeaveSans", bold="WeaveSans-Bold", italic="WeaveSans", boldItalic="WeaveSans-Bold")
ROOT = Path(__file__).resolve().parents[1]
INPUTS = ("docs/overview-content.json", "bootstrap/status.json", "bootstrap/roadmap.json", "scripts/build-overview.py", "requirements-docs.txt")
OUTPUT = "docs/WEAVE_Project_Overview.pdf"
METADATA = "docs/overview-build.json"
W, H = A4
M = 34.0
GAP = 14.0
COL = (W - 2 * M - GAP) / 2
NAVY = HexColor("#102137")
TEAL = HexColor("#008F84")
MINT = HexColor("#DFF3EF")
PALE = HexColor("#F3F6F9")
MUTED = HexColor("#536579")
LINE = HexColor("#D8E2EA")
WHITE = HexColor("#FFFFFF")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read_json(path: str) -> dict:
    return json.loads((ROOT / path).read_text(encoding="utf-8"))


def paragraph(text: str, width: float, size: float = 9.1, leading: float = 12.65, color=NAVY, bold: bool = False):
    style = ParagraphStyle("body", fontName="WeaveSans-Bold" if bold else "WeaveSans", fontSize=size,
                           leading=leading, textColor=color, spaceAfter=0, allowWidows=0, allowOrphans=0)
    p = Paragraph(text.replace("\n", "<br/>"), style)
    _, height = p.wrap(width, 2000)
    return p, height


def draw_par(c: Canvas, text: str, x: float, top: float, width: float, **kwargs) -> float:
    p, height = paragraph(text, width, **kwargs)
    p.drawOn(c, x, top - height)
    return top - height


def card_height(card: dict, width: float = COL, size: float = 9.1, leading: float = 12.65) -> float:
    total = 41.0
    for text in card["items"]:
        _, h = paragraph(text, width - 31, size, leading)
        total += h + 4
    return total + 5


def draw_card(c: Canvas, card: dict, x: float, top: float, height: float, size=9.1, leading=12.65) -> None:
    c.setFillColor(WHITE)
    c.setStrokeColor(LINE)
    c.roundRect(x, top - height, COL, height, 8, fill=1, stroke=1)
    c.setFillColor(TEAL)
    c.roundRect(x + 12, top - 29, 3, 15, 1.5, fill=1, stroke=0)
    title_end = draw_par(c, escape(card["title"]), x + 22, top - 14, COL - 33,
                        size=10.65, leading=13.2, bold=True)
    y = min(top - 39, title_end - 9)
    for text in card["items"]:
        c.setFillColor(TEAL)
        c.circle(x + 14.5, y - 5, 1.5, fill=1, stroke=0)
        y = draw_par(c, text, x + 22, y, COL - 31, size=size, leading=leading) - 4
    if y < top - height + 5:
        raise ValueError(f"Card overflow: {card['title']}")


def draw_grid(c: Canvas, cards: list[dict], top: float, minimum: float, size=9.1, leading=12.65) -> float:
    if len(cards) % 2:
        raise ValueError("Card layout requires pairs")
    y = top
    for i in range(0, len(cards), 2):
        height = max(card_height(cards[i], size=size, leading=leading), card_height(cards[i+1], size=size, leading=leading))
        if y - height < minimum:
            raise ValueError(f"Page cards overflow before {cards[i]['title']}: bottom={y-height:.1f}, minimum={minimum}")
        draw_card(c, cards[i], M, y, height, size, leading)
        draw_card(c, cards[i+1], M + COL + GAP, y, height, size, leading)
        y -= height + 11
    return y


def footer(c: Canvas, content: dict, number: int, status: dict) -> None:
    c.setStrokeColor(LINE)
    c.line(M, 37, W - M, 37)
    c.setFont("WeaveSans", 7.5)
    c.setFillColor(MUTED)
    c.drawString(M, 25, content["footer"])
    c.setFont("WeaveSans-Bold", 7.5)
    c.drawRightString(W - M, 25, f"{number} / 3")
    c.setFont("WeaveSans", 6.9)
    c.drawString(M, 14, f"Updated {content['updated_on']} | Bootstrap {status['pack_version']} | Product {status['product_version']} | Planned capabilities")


def page_header(c: Canvas, title: str, intro: str, tag: str) -> None:
    c.setFillColor(PALE)
    c.rect(0, 0, W, H, fill=1, stroke=0)
    c.setFillColor(NAVY)
    c.rect(0, H - 121, W, 121, fill=1, stroke=0)
    c.setFillColor(HexColor("#61D8C9"))
    c.setFont("WeaveSans-Bold", 8.8)
    c.drawString(M, H - 31, f"WEAVE  /  {tag.upper()}")
    c.setFillColor(WHITE)
    title_size = min(23.0, 23.0 * (W - 2*M) / pdfmetrics.stringWidth(title, "WeaveSans-Bold", 23.0))
    c.setFont("WeaveSans-Bold", title_size)
    c.drawString(M, H - 67, title)
    bottom = draw_par(c, intro, M, H - 83, W - 2*M, size=9.7, leading=13.6, color=HexColor("#DCE8ED"))
    if bottom < H - 115:
        raise ValueError("Page header overflow")


def callout(c: Canvas, obj: dict, bottom: float, height: float) -> None:
    c.setFillColor(MINT)
    c.roundRect(M, bottom, W - 2*M, height, 8, fill=1, stroke=0)
    c.setFillColor(TEAL)
    c.setFont("WeaveSans-Bold", 9.0)
    c.drawString(M + 13, bottom + height - 18, obj["title"].upper())
    end = draw_par(c, obj["text"], M + 13, bottom + height - 28, W - 2*M - 26, size=9.6, leading=14)
    if end < bottom + 8:
        raise ValueError("Callout overflow")


def build(content: dict, status: dict, roadmap: dict) -> bytes:
    milestones = roadmap["milestones"]
    by_id = {m["id"]: m for m in milestones}
    states = {m["id"]: m for m in status["milestones"]}
    current = status["current_milestone"]
    if current not in by_id or set(states) != set(by_id):
        raise ValueError("Milestone status and roadmap do not agree")
    if len(milestones) != 9:
        raise ValueError("Overview layout supports nine milestones; redesign deliberately if roadmap changes")
    buffer = io.BytesIO()
    c = Canvas(buffer, pagesize=A4, invariant=1, pageCompression=1)
    c.setTitle("WEAVE - Universal Reuse & Standards Engine")
    c.setAuthor("WEAVE Project")
    c.setSubject("Project overview, planned capabilities and evidence-based milestone progress")
    c.setCreator("WEAVE scripts/build-overview.py")

    c.setFillColor(PALE)
    c.rect(0, 0, W, H, fill=1, stroke=0)
    c.setFillColor(NAVY)
    c.rect(0, H - 243, W, 243, fill=1, stroke=0)
    c.setFillColor(HexColor("#61D8C9"))
    c.setFont("WeaveSans-Bold", 9)
    c.drawString(M, H - 31, "PROJECT OVERVIEW  /  AGENT-FIRST REUSE")
    c.setFillColor(WHITE)
    c.setFont("WeaveSans-Bold", 48)
    c.drawString(M, H - 96, content["title"])
    c.setFillColor(HexColor("#BCEEE9"))
    c.setFont("WeaveSans-Bold", 15)
    c.drawString(M, H - 126, content["subtitle"])
    c.setFillColor(WHITE)
    c.setFont("WeaveSans-Bold", 13)
    c.drawString(M, H - 157, content["tagline"])
    draw_par(c, content["mission"], M, H - 176, W - 2*M, size=11.0, leading=16, color=HexColor("#DEE9EE"))
    draw_grid(c, content["page1_cards"], H - 258, 159, size=9.45, leading=13.1)
    callout(c, content["page1_callout"], 53, 85)
    footer(c, content, 1, status)
    c.showPage()

    page_header(c, content["page2_title"], content["page2_intro"], "Reuse, standards & workflow")
    draw_grid(c, content["page2_cards"], H - 136, 139, size=8.65, leading=11.9)
    callout(c, content["page2_callout"], 52, 79)
    footer(c, content, 2, status)
    c.showPage()

    page_header(c, content["page3_title"], content["page3_intro"], "Intelligence, evolution & recovery")
    draw_grid(c, content["page3_cards"], H - 136, 348, size=8.65, leading=11.9)
    top = 333.0
    c.setFillColor(NAVY)
    c.setFont("WeaveSans-Bold", 15)
    c.drawString(M, top - 8, "Build timeline")
    marker = f"WE ARE HERE: {current}"
    c.setFillColor(TEAL)
    c.roundRect(W - M - 154, top - 14, 154, 23, 5, fill=1, stroke=0)
    c.setFont("WeaveSans-Bold", 10)
    c.setFillColor(WHITE)
    c.drawCentredString(W - M - 77, top - 6, marker)
    current_title = by_id[current]["title"]
    current_state = states[current]["status"].replace("_", " ")
    draw_par(c, f"<b>{escape(current_title)}</b> - {escape(current_state)}", M, top - 25, W - 2*M, size=9.5, leading=13)
    box_w = (W - 2*M - 16) / 3
    grid_top = top - 52
    box_h = 61.0
    for i, milestone in enumerate(milestones):
        mid = milestone["id"]
        row, col = divmod(i, 3)
        x = M + col * (box_w + 8)
        y = grid_top - row * (box_h + 8)
        active = mid == current
        state = states[mid]["status"].replace("_", " ")
        c.setFillColor(MINT if active else WHITE)
        c.setStrokeColor(TEAL if active else LINE)
        c.setLineWidth(1.4 if active else 0.7)
        c.roundRect(x, y - box_h, box_w, box_h, 6, fill=1, stroke=1)
        c.setFillColor(TEAL if active else MUTED)
        c.setFont("WeaveSans-Bold", 8)
        c.drawString(x + 9, y - 13, f"{mid}  |  {state.upper()}")
        draw_par(c, escape(content["timeline_labels"].get(mid, milestone["title"])), x+9, y-20, box_w-18, size=9.5, leading=11.5, bold=True)
        c.setFillColor(MUTED)
        c.setFont("WeaveSans", 7.4)
        c.drawString(x + 9, y - box_h + 8, "Target: " + milestone["release"])
    draw_par(c, content["timeline_note"], M, 69, W - 2*M, size=8.1, leading=10.7, color=MUTED)
    footer(c, content, 3, status)
    c.showPage()
    c.save()
    return buffer.getvalue()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Fail if committed PDF or build metadata differs; do not write")
    parser.add_argument("--output", type=Path, help="Write PDF to a separate review path; do not update repository metadata")
    args = parser.parse_args()
    if args.check and args.output:
        parser.error("--check and --output are mutually exclusive")
    content, status, roadmap = read_json(INPUTS[0]), read_json(INPUTS[1]), read_json(INPUTS[2])
    pdf = build(content, status, roadmap)
    metadata = {
        "schema_version": "1.0",
        "generator": "scripts/build-overview.py",
        "reportlab_version": REPORTLAB_VERSION,
        "font_sha256": {name: digest((FONT_ROOT/name).read_bytes()) for name in ("Vera.ttf", "VeraBd.ttf")},
        "input_sha256": {name: digest((ROOT/name).read_bytes()) for name in INPUTS},
        "output": OUTPUT,
        "output_sha256": digest(pdf),
        "pages": 3,
        "current_milestone": status["current_milestone"],
        "updated_on": content["updated_on"],
        "note": "Deterministic build metadata. Rendered visual inspection is a separate release check."
    }
    meta_bytes = (json.dumps(metadata, indent=2, sort_keys=True) + "\n").encode()
    if args.check:
        stale = [name for name, data in [(OUTPUT, pdf), (METADATA, meta_bytes)]
                 if not (ROOT/name).is_file() or (ROOT/name).read_bytes() != data]
        if stale:
            print(json.dumps({"result":"FAIL", "stale":stale, "action":"Run python3 scripts/build-overview.py, render and inspect all pages, then refresh the pack manifest."}))
            return 1
        print(json.dumps({"result":"PASS", "scope":"Deterministic brochure bytes and source hashes", "pages":3, "current_milestone":status["current_milestone"]}))
        return 0
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_bytes(pdf)
        print(json.dumps({"result":"BUILT", "output":str(args.output), "pages":3, "sha256":digest(pdf)}))
        return 0
    (ROOT/OUTPUT).write_bytes(pdf)
    (ROOT/METADATA).write_bytes(meta_bytes)
    print(json.dumps({"result":"BUILT", "output":OUTPUT, "pages":3, "current_milestone":status["current_milestone"], "sha256":digest(pdf)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
