import io
import logging
import os
from concurrent.futures import ProcessPoolExecutor
import unicodedata
from collections import defaultdict
from dataclasses import dataclass, field

import freetype
import numpy as np
from fontTools.agl import UV2AGL
from fontTools.cffLib import CFFFontSet
from fontTools.encodings.StandardEncoding import StandardEncoding
from fontTools.ttLib import TTFont
from pdfminer.converter import PDFLayoutAnalyzer
from pdfminer.pdffont import PDFUnicodeNotDefined
from pdfminer.pdfinterp import PDFPageInterpreter, PDFResourceManager
from pdfminer.pdfpage import PDFPage
from pdfminer.pdftypes import PDFStream, resolve1

from .shapes import dotted, floating, picture

SIZE = 96
LONG = 40
BODIES = "احدرسصطعىه"
CARRIERS = "اويى"
HAMZAS = ("\u0653", "\u0654", "\u0655")
DOTLESS = dict.fromkeys("\u066e\u066f\u06a1\u06ba\u0000", "")
TWINS = {"\u06cc": "ى", "\u06d5": "ه", "\u06be": "ه", "\u06c1": "ه", "\u06a9": "ك"}
logging.getLogger("pdfminer").setLevel(logging.ERROR)


@dataclass(slots=True)
class Glyph:
    key: tuple
    text: str
    x: float
    y: float
    width: float
    size: float
    order: int


@dataclass
class Shape:
    form: tuple | None
    empty: bool
    middle: float = 0.0
    named: str = ""


@dataclass
class Document:
    pages: list = field(default_factory=list)
    shapes: dict = field(default_factory=dict)
    names: dict = field(default_factory=dict)


class Manager(PDFResourceManager):
    def get_font(self, objid, spec):
        font = super().get_font(objid, spec)
        font.source = spec
        font.number = objid or f"{os.getpid()}.{id(font)}"
        return font


class Font:
    def __init__(self, font):
        self.font, self.face, self.gids, self.named, self.inks = font, None, None, {}, {}
        descriptor = font.descriptor
        for name in ("FontFile2", "FontFile3", "FontFile"):
            stream = resolve1(descriptor.get(name))
            if isinstance(stream, PDFStream):
                try:
                    self.open(name, stream.get_data())
                except Exception:
                    self.face = None
                try:
                    self.named = own_names(stream.get_data()) if name == "FontFile2" else {}
                except Exception:
                    self.named = {}
                break

    def open(self, name, data):
        self.face = freetype.Face(io.BytesIO(data))
        self.face.set_pixel_sizes(0, SIZE)
        self.wide = self.font.is_multibyte()
        spec = getattr(self.font, "source", None) or {}
        if self.wide:
            mapped = resolve1(spec.get("CIDToGIDMap"))
            if isinstance(mapped, PDFStream):
                raw = mapped.get_data()
                self.gids = {at // 2: raw[at] * 256 + raw[at + 1] for at in range(0, len(raw) - 1, 2)}
            elif name == "FontFile3" and data[:4] != b"OTTO":
                fonts = CFFFontSet()
                fonts.decompile(io.BytesIO(data), None)
                top = fonts[0]
                if hasattr(top, "ROS"):
                    self.gids = {int(glyph[3:]): at for at, glyph in enumerate(top.charset) if glyph[3:].isdigit()}
            return
        names = {}
        encoding = resolve1(spec.get("Encoding"))
        base = encoding.get("BaseEncoding") if isinstance(encoding, dict) else encoding
        names |= standard(getattr(base, "name", None), name)
        if isinstance(encoding, dict):
            code = 0
            for item in resolve1(encoding.get("Differences")) or []:
                item = resolve1(item)
                if isinstance(item, int):
                    code = item
                else:
                    names[code] = item.name if isinstance(item.name, str) else item.name.decode("latin1")
                    code += 1
        self.gids, order = {}, {}
        for charmap in self.face.charmaps:
            self.face.set_charmap(charmap)
            for code in range(256):
                at = self.face.get_char_index(code) or self.face.get_char_index(0xF000 + code)
                if at:
                    self.gids.setdefault(code, at)
        if name == "FontFile3" and data[:4] != b"OTTO":
            fonts = CFFFontSet()
            fonts.decompile(io.BytesIO(data), None)
            inner = getattr(fonts[0], "Encoding", None)
            order = {glyph: at for at, glyph in enumerate(fonts[0].charset)}
            if isinstance(inner, list):
                names = {code: glyph for code, glyph in enumerate(inner) if glyph != ".notdef"} | names
        for code, glyph in names.items():
            at = order.get(glyph, 0) if order else self.face.get_name_index(glyph.encode())
            if at:
                self.gids[code] = at

    def glyph(self, cid):
        return cid if self.gids is None else self.gids.get(cid)

    def ink(self, cid):
        if cid not in self.inks:
            self.inks[cid] = self.render(self.glyph(cid))
        return self.inks[cid]

    def render(self, gid):
        if self.face is None or gid is None:
            return None
        try:
            self.face.load_glyph(gid, freetype.FT_LOAD_RENDER | freetype.FT_LOAD_NO_HINTING)
        except freetype.FT_Exception:
            return None
        slot = self.face.glyph
        bitmap = slot.bitmap
        if not bitmap.width or not bitmap.rows:
            return ()
        ink = np.array(bitmap.buffer, np.uint8).reshape(bitmap.rows, bitmap.pitch)[:, : bitmap.width]
        return ink, slot.bitmap_left, slot.bitmap_top

    def shape(self, cid):
        found = self.ink(cid)
        if not found:
            return Shape(None, found is not None)
        ink, left, top = found
        form = picture(ink, left, top, self.font.char_width(cid) * SIZE, SIZE)
        return Shape(form, False, (left + ink.shape[1] / 2) / SIZE, self.named.get(self.glyph(cid), ""))

    def whole(self, cid, pieces):
        parts = [(self.ink(cid), 0, 0)] + [(self.ink(piece), round(right * SIZE), round(up * SIZE)) for piece, right, up in pieces]
        first = min(left + right for (_, left, _), right, _ in parts)
        last = max(left + right + ink.shape[1] for (ink, left, _), right, _ in parts)
        high = max(top + up for (_, _, top), _, up in parts)
        low = min(top + up - ink.shape[0] for (ink, _, top), _, up in parts)
        sheet = np.zeros((high - low, last - first), np.uint8)
        for (ink, left, top), right, up in parts:
            row, col = high - top - up, left + right - first
            place = sheet[row : row + ink.shape[0], col : col + ink.shape[1]]
            np.maximum(place, ink, out=place)
        return Shape(picture(sheet, first, high, self.font.char_width(cid) * SIZE, SIZE), False)


def simple(text):
    plain = unicodedata.normalize("NFKC", text)
    return DOTLESS.get(plain, TWINS.get(plain, plain))


def own_names(data):
    font = TTFont(io.BytesIO(data), lazy=True)
    found = {}
    for table in font["cmap"].tables if "cmap" in font else ():
        if not table.isUnicode():
            continue
        for code, glyph in table.cmap.items():
            if 0x0620 <= code <= 0x06FF or 0xFB50 <= code <= 0xFDFB or 0xFE80 <= code <= 0xFEFC:
                text = unicodedata.normalize("NFKC", chr(code)).replace(" ", "")
                at = font.getGlyphID(glyph)
                if at not in found or code > 0xFB00:
                    found[at] = text
    return found


def standard(base, program):
    if base in ("WinAnsiEncoding", "MacRomanEncoding"):
        table = "cp1252" if base == "WinAnsiEncoding" else "mac_roman"
        letters = {code: bytes([code]).decode(table, "ignore") for code in range(32, 256)}
        return {code: UV2AGL[ord(c)] for code, c in letters.items() if c and ord(c) in UV2AGL}
    if program == "FontFile":
        return {code: glyph for code, glyph in enumerate(StandardEncoding) if glyph != ".notdef"}
    return {}


class Collector(PDFLayoutAnalyzer):
    def __init__(self, manager, document):
        super().__init__(manager)
        self.document, self.fonts, self.round = document, {}, {}

    def begin_page(self, page, ctm):
        super().begin_page(page, ctm)
        self.glyphs, self.origins = [], []

    def end_page(self, page):
        self.document.pages.append(self.gather())
        self.pageno += 1

    def gather(self):
        pieces = defaultdict(list)
        for glyph in self.glyphs:
            if self.loose(glyph):
                body = self.body(glyph)
                if body is not None:
                    pieces[body.order].append(glyph)
        if not pieces:
            return self.glyphs
        taken = {id(piece) for group in pieces.values() for piece in group}
        broken = {self.glyphs[at].key[0] for at in pieces}
        for at, group in pieces.items():
            body = self.glyphs[at]
            x, y = self.origins[at]
            placed = []
            for piece in group:
                right, up = self.origins[piece.order]
                placed.append((piece.key[1], round((right - x) / body.size * 24) / 24, round((up - y) / body.size * 24) / 24))
            marks = "".join(piece.text for piece in group if piece.text in HAMZAS)
            text = unicodedata.normalize("NFC", simple(body.text) + marks)
            number, cid = body.key
            body.key = (number, (cid, *sorted(placed)))
            dotted_too = any(piece.text not in HAMZAS for piece in group)
            text = text or "\0"
            body.text = "" if text == "\0" or len(text) != 1 and text not in ("لأ", "لإ", "لآ") or unicodedata.combining(text[-1]) or dotted_too and text in BODIES else text
            if body.key not in self.document.shapes:
                self.document.shapes[body.key] = self.fonts[number].whole(cid, sorted(placed))
        for glyph in self.glyphs:
            if glyph.key[0] in broken:
                glyph.text = simple(glyph.text) if len(glyph.text) == 1 else glyph.text
        return [glyph for glyph in self.glyphs if id(glyph) not in taken]

    def loose(self, glyph):
        number, cid = glyph.key
        shape = self.document.shapes[glyph.key]
        if shape.form is None or glyph.width or glyph.text.strip("\0 ") and glyph.text not in HAMZAS:
            return False
        if glyph.key not in self.round:
            self.round[glyph.key] = glyph.text in HAMZAS or dotted(self.fonts[number].ink(cid)[0])
        return self.round[glyph.key] or floating(shape.form)

    def body(self, piece):
        near = self.glyphs[max(0, piece.order - 6) : piece.order + 7]
        fits = [
            glyph for glyph in near
            if glyph.key[0] == piece.key[0] and glyph.width and self.document.shapes[glyph.key].form is not None
            and abs(self.origins[glyph.order][1] - self.origins[piece.order][1]) < piece.size
            and glyph.x - 0.05 * glyph.size <= piece.x <= glyph.x + glyph.width + 0.05 * glyph.size
        ]
        if piece.text in HAMZAS:
            fits = [glyph for glyph in fits if simple(glyph.text)[-1:] in ("", *CARRIERS)] or fits
        elif not self.round[piece.key]:
            fits = [glyph for glyph in fits if simple(glyph.text)[-1:] == "ا"]
        return min(fits, key=lambda glyph: abs(glyph.x + glyph.width / 2 - piece.x), default=None)

    def begin_figure(self, name, bbox, matrix):
        pass

    def end_figure(self, name):
        pass

    def render_image(self, name, stream):
        pass

    def paint_path(self, *args):
        pass

    def render_char(self, matrix, font, fontsize, scaling, rise, cid, ncs, graphicstate):
        number = font.number
        if number not in self.fonts:
            self.fonts[number] = Font(font)
        key = (number, cid)
        if key not in self.document.shapes:
            self.document.shapes[key] = self.fonts[number].shape(cid)
        try:
            text = font.to_unichr(cid)
        except PDFUnicodeNotDefined:
            text = ""
        if any("\ue000" <= c <= "\uefff" or "\uf100" <= c <= "\uf8ff" for c in text):
            text = ""
        advance = font.char_width(cid) * fontsize * scaling
        form = self.document.shapes[key].form
        if text and form is not None and not floating(form) and all(unicodedata.combining(c) for c in text) and font.char_width(cid) > 0.2:
            text = ""
        a, b, c, d, x, y = matrix
        size = abs(fontsize) * max(abs(d), abs(c))
        y += rise * d
        along = a
        if abs(b) > abs(a):
            x, y, along = (y, 1e5 - x, b) if b > 0 else (-y, 2e5 + x, -b)
        origin = (x, y)
        left, right = sorted((x, x + advance * along))
        if right - left < 0.02 * size:
            left = right = left + self.document.shapes[key].middle * size
        self.origins.append(origin)
        self.glyphs.append(Glyph(key, text, left, y, right - left, size, len(self.glyphs)))
        return advance


def part(path, pages):
    document = Document()
    manager = Manager()
    device = Collector(manager, document)
    interpreter = PDFPageInterpreter(manager, device)
    with open(path, "rb") as source:
        for page in PDFPage.get_pages(source, pagenos=pages, check_extractable=False):
            interpreter.process_page(page)
    document.names = {number: str(font.font.fontname).split("+")[-1] for number, font in device.fonts.items()}
    return document


def read(path, pages=None, workers=1):
    with open(path, "rb") as source:
        count = sum(1 for _ in PDFPage.get_pages(source, check_extractable=False))
    chosen = sorted(number for number in (range(count) if pages is None else pages) if 0 <= number < count)
    if workers < 2 or len(chosen) <= LONG:
        return part(path, set(chosen)) if chosen else Document()
    size = -(-len(chosen) // workers)
    pieces = [set(chosen[at : at + size]) for at in range(0, len(chosen), size)]
    whole = Document()
    with ProcessPoolExecutor(workers) as pool:
        for piece in pool.map(part, [path] * len(pieces), pieces):
            whole.pages += piece.pages
            whole.shapes = {**piece.shapes, **whole.shapes}
            whole.names.update(piece.names)
    return whole
