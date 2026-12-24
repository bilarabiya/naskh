from functools import lru_cache
from pathlib import Path

import numpy as np

SIDE = 28
EDGE = 0.05
DATA = Path(__file__).with_name("shapes.npz")


def picture(ink, left, top, advance, size):
    rows, cols = np.nonzero(ink > 90)
    if not len(rows):
        return None
    first_row, last_row, first_col, last_col = rows.min(), rows.max() + 1, cols.min(), cols.max() + 1
    part = ink[first_row:last_row, first_col:last_col].astype(np.float32) / 255
    height, width = part.shape
    scale = (SIDE - 4) / max(height, width)
    tall, wide = max(1, round(height * scale)), max(1, round(width * scale))
    sheet = np.zeros((SIDE, SIDE), np.float32)
    sheet[(SIDE - tall) // 2 : (SIDE - tall) // 2 + tall, (SIDE - wide) // 2 : (SIDE - wide) // 2 + wide] = shrink(part, tall, wide)
    soft = np.pad(sheet, 1)
    soft = (soft[:-2] + 2 * soft[1:-1] + soft[2:]) / 4
    soft = (soft[:, :-2] + 2 * soft[:, 1:-1] + soft[:, 2:]) / 4
    above, below = top - first_row, last_row - top
    start, end = left + first_col, left + last_col
    traits = [
        np.log(width / height),
        below / height,
        height / size,
        float(start < EDGE * size * 0.6),
        float(advance - end < EDGE * size * 0.6),
        *dots(part > 0.4, above),
    ]
    return soft.ravel() / (np.linalg.norm(soft) + 1e-6), np.array(traits, np.float32), float((part > 0.4).mean())


def floating(shape):
    below, height = shape[1][1], shape[1][2]
    return height < 0.35 and (below < -1.1 or below > 1.3)


def stretch(shape):
    traits = shape[1]
    return shape[2] > 0.9 and traits[2] < 0.16 and traits[0] > -0.6 and traits[3] and traits[4] and not traits[5:].any()


def shrink(part, tall, wide):
    height, width = part.shape
    total = np.pad(part.cumsum(0).cumsum(1), ((1, 0), (1, 0)))
    y, x = np.linspace(0, height, tall + 1), np.linspace(0, width, wide + 1)

    def at(ys, xs):
        y0, x0 = np.minimum(ys.astype(int), height - 1), np.minimum(xs.astype(int), width - 1)
        fy, fx = (ys - y0)[:, None], (xs - x0)[None]
        return (total[np.ix_(y0, x0)] * (1 - fy) * (1 - fx) + total[np.ix_(y0 + 1, x0)] * fy * (1 - fx)
                + total[np.ix_(y0, x0 + 1)] * (1 - fy) * fx + total[np.ix_(y0 + 1, x0 + 1)] * fy * fx)

    sums = at(y, x)
    return np.diff(np.diff(sums, axis=0), axis=1) * (tall * wide) / (height * width)


def blobs(ink):
    height, width = ink.shape
    seen, found = np.zeros(ink.shape, bool), []
    for y, x in zip(*np.nonzero(ink)):
        if seen[y, x]:
            continue
        stack, place = [(y, x)], []
        seen[y, x] = True
        while stack:
            row, col = stack.pop()
            place.append((row, col))
            for r, c in ((row + 1, col), (row - 1, col), (row, col + 1), (row, col - 1)):
                if 0 <= r < height and 0 <= c < width and ink[r, c] and not seen[r, c]:
                    seen[r, c] = True
                    stack.append((r, c))
        found.append(place)
    return found


def dotted(ink):
    if ink.size > 3600:
        return False
    found = [place for place in blobs(ink > 90) if len(place) > 6]
    for place in found:
        rows, cols = [r for r, _ in place], [c for _, c in place]
        tall, wide = max(rows) - min(rows) + 1, max(cols) - min(cols) + 1
        centre = ((min(rows) + max(rows)) // 2, (min(cols) + max(cols)) // 2)
        if not 0.6 < wide / tall < 1.7 or len(place) < 0.45 * tall * wide or centre not in place:
            return False
    return 0 < len(found) < 4


def dots(ink, line):
    pieces = [(len(place), sum(r for r, _ in place) / len(place)) for place in blobs(ink)]
    pieces.sort(reverse=True)
    if not pieces:
        return 0.0, 0.0
    body = pieces[0][1]
    small = [p for p in pieces[1:] if p[0] > 0.004 * ink.size]
    area = pieces[0][0]
    return sum(p[0] for p in small if p[1] < body) / area, sum(p[0] for p in small if p[1] >= body) / area


WEIGHTS = np.array([0.16, 0.22, 0.0, 0.05, 0.05, 0.25, 0.25], np.float32)


class Library:
    def __init__(self, pictures, traits, labels, texts):
        self.pictures, self.traits, self.labels, self.texts = pictures, traits, labels, list(texts)

    @classmethod
    @lru_cache(1)
    def load(cls):
        data = np.load(DATA)
        pictures = data["pictures"].astype(np.float32)
        pictures /= np.linalg.norm(pictures, axis=1, keepdims=True)
        return cls(pictures, data["traits"], data["labels"], data["texts"].tolist())

    def likeness(self, shape, skip=None):
        soft, traits = shape[:2]
        near = self.pictures @ soft
        near = near - np.minimum(np.abs(self.traits - traits), 1) @ WEIGHTS
        if skip is not None:
            near = np.where(skip, -9, near)
        best = np.full((3, len(self.texts)), -1.0, np.float32)
        order = np.argsort(near)[-400:][::-1]
        count = np.zeros(len(self.texts), int)
        for at in order:
            label = self.labels[at]
            if count[label] < 3:
                best[count[label], label] = near[at]
                count[label] += 1
        first = best[0]
        score = np.where(count > 0, 0.7 * first + 0.3 * np.where(count > 1, best[1], first - 0.1), -1)
        return score


class Digits:
    @classmethod
    @lru_cache(1)
    def load(cls):
        data = np.load(DATA)
        found = cls()
        found.pictures = data["digit_pictures"].astype(np.float32)
        found.pictures /= np.linalg.norm(found.pictures, axis=1, keepdims=True)
        found.traits, found.places = data["digit_traits"], data["digit_kinds"].astype(int) * 10 + data["digit_values"]
        return found

    def likeness(self, shape):
        near = self.pictures @ shape[0] - np.minimum(np.abs(self.traits - shape[1]), 1) @ WEIGHTS
        best = np.full(20, -1.0)
        np.maximum.at(best, self.places, near)
        return best.reshape(2, 10)
