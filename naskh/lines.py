import unicodedata
from dataclasses import dataclass


TOUCH = 0.06


@dataclass
class Line:
    words: list
    left: bool
    other: list | None = None
    squeezed: bool = False


def is_mark(text):
    return bool(text) and all(unicodedata.combining(c) for c in text)


def arabic(text):
    return any("\u0620" <= c <= "\u064a" or "\ufb50" <= c <= "\ufefc" or c in "\u0660\u066e\u066f" for c in text) and not text.isdigit()


def latin(text):
    return any(c.isalpha() and ord(c) < 0x250 for c in text)


def lines(glyphs, shapes):
    rows = []
    for glyph in sorted((g for g in glyphs if g.size > 0), key=lambda g: -g.y):
        for row in rows[-4:]:
            if abs(row[0].y - glyph.y) < 0.3 * max(row[0].size, glyph.size):
                row.append(glyph)
                break
        else:
            rows.append([glyph])
    parts = []
    for row in rows:
        settle(row, shapes)
        row.sort(key=lambda g: (-(g.x + g.width / 2), g.order))
        part, edge = [], None
        for glyph in row:
            if edge is not None and edge - (glyph.x + glyph.width) > 1.8 * glyph.size:
                parts.append(part)
                part, edge = [], None
            part.append(glyph)
            edge = glyph.x if edge is None else min(edge, glyph.x)
        parts.append(part)
    parts = [part for part in parts if any(not shapes[g.key].empty for g in part)]
    parts.sort(key=lambda part: min(g.order for g in part))
    return [split(part, shapes) for part in parts]


def settle(row, shapes):
    inked = [g for g in row if not shapes[g.key].empty and g.width]
    for glyph in row:
        if not shapes[glyph.key].empty or not glyph.width:
            continue
        for other in inked:
            shared = min(glyph.x + glyph.width, other.x + other.width) - max(glyph.x, other.x)
            if shared > 0.3 * min(glyph.width, other.width) and glyph.x + glyph.width >= other.x + 0.5 * other.width and glyph.x < other.x + 0.5 * other.width:
                glyph.width = max(0.01, min(glyph.width, other.x - glyph.x))
                glyph.x = other.x - glyph.width - 0.01
                break


def joining(glyph, shapes):
    return arabic(glyph.text) or not glyph.text.strip() and shapes[glyph.key].form is not None


def split(part, shapes):
    whole, close, wide = cut(part, shapes, True)
    if not close or whole.left:
        return whole
    apart = cut(part, shapes, False)[0]
    if close > 2 and close > 5 * wide:
        return Line(apart.words, False, whole.words, True)
    return Line(whole.words, False, apart.words)


def cut(part, shapes, merge):
    left = sum(latin(g.text) for g in part) > 2 * sum(arabic(g.text) or not g.text.strip() and not shapes[g.key].empty for g in part)
    first = next((g for g in part if g.text.strip() and not shapes[g.key].empty), None)
    left = left and not (first and arabic(first.text))
    if left:
        part = sorted(part, key=lambda g: (g.x, g.order))
    words, word, edge, waiting, close, wide = [], [], None, False, 0, 0
    for glyph in part:
        shape = shapes[glyph.key]
        blank = shape.empty or shape.form is None and glyph.text.isspace()
        start = glyph.x if left else -(glyph.x + glyph.width)
        end = glyph.x + glyph.width if left else -glyph.x
        apart = edge is not None and start - edge > 0.17 * glyph.size
        if blank:
            waiting = True
            continue
        touching = edge is not None and start - edge < TOUCH * glyph.size
        same = bool(word) and touching and joining(word[-1], shapes) and joining(glyph, shapes)
        wide += waiting and edge is not None and start - edge > 0.15 * glyph.size
        close += waiting and same
        if word and (apart or waiting and not (merge and same)):
            words.append(word)
            word = []
        waiting = False
        word.append(glyph)
        edge = end if edge is None else max(edge, end)
    if word:
        words.append(word)
    return Line(words, left), close, wide
