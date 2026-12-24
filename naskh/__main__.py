import argparse
import os
import sys

from pdfminer.pdfdocument import PDFPasswordIncorrect
from pdfminer.psparser import PSException

from .output import DOUBT, convert


def pages(text):
    chosen = set()
    for part in text.split(","):
        first, _, last = part.partition("-")
        chosen.update(range(int(first) - 1, int(last or first)))
    return chosen


def main():
    parser = argparse.ArgumentParser(prog="naskh", description="Arabic text from PDF files, with doubtful words marked")
    parser.add_argument("file")
    parser.add_argument("-o", "--output", help="write to this file instead of the screen")
    parser.add_argument("-p", "--pages", type=pages, help="such as 3 or 10-20 or 1,4-6")
    parser.add_argument("--plain", action="store_true", help=f"leave out the mark {DOUBT} after doubtful words")
    given = parser.parse_args()
    try:
        found, _ = convert(given.file, given.pages, mark=not given.plain, workers=max(1, min(4, (os.cpu_count() or 1) // 2)))
    except PDFPasswordIncorrect:
        raise SystemExit(f"naskh: {given.file} is locked with a password")
    except OSError as error:
        raise SystemExit(f"naskh: {given.file}: {error.strerror}")
    except PSException:
        raise SystemExit(f"naskh: {given.file} is not a whole PDF file")
    if not found:
        raise SystemExit(f"naskh: {given.file} has no such pages")
    numbers = sorted(given.pages) if given.pages else range(len(found))
    bare = [str(number + 1) for number, page in zip(numbers, found) if not page]
    text = "\n\n".join("\n".join(page) for page in found if page) + "\n"
    if given.output:
        with open(given.output, "w", encoding="utf-8") as target:
            target.write(text)
    else:
        sys.stdout.write(text)
    if bare:
        print(f"naskh: no text on pages {', '.join(bare)}, probably pictures", file=sys.stderr)
    doubts = text.count(DOUBT)
    if doubts:
        print(f"naskh: {doubts} doubtful words, each marked {DOUBT}", file=sys.stderr)


if __name__ == "__main__":
    main()
