import argparse
import difflib
import re
import subprocess
import unicodedata
import zipfile
import xml.etree.ElementTree as ElementTree
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

PROGRAM = Path(__file__).parent / "target/release/naskh"
SPACE = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
HIDDEN = re.compile("[\u064b-\u065f\u0670\u0640\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]")


def words(text):
    return re.findall("[\u0621-\u064a]+", HIDDEN.sub("", unicodedata.normalize("NFKC", text)))


def right(path):
    lines = []
    with zipfile.ZipFile(path) as archive:
        for name in archive.namelist():
            if not re.fullmatch(r"word/(document|footnotes)\.xml", name):
                continue
            for paragraph in ElementTree.fromstring(archive.read(name)).iter(SPACE + "p"):
                pieces = [piece for piece in paragraph.iter() if piece.tag in (SPACE + "t", SPACE + "tab", SPACE + "br")]
                lines.append("".join(piece.text or "" if piece.tag == SPACE + "t" else " " for piece in pieces))
    return words("\n".join(lines))


def measure(path):
    text = subprocess.run([PROGRAM, "--plain", path], capture_output=True, text=True, check=True).stdout
    want, got = right(path.with_suffix(".docx")), words(text)
    ordered = sum(block.size for block in difflib.SequenceMatcher(None, want, got, autojunk=False).get_matching_blocks())
    found = Counter(want) & Counter(got)
    return path.stem, len(want), 100 * sum(found.values()) / len(want), 100 * ordered / len(want), (Counter(got) - found).most_common(8)


def main():
    parser = argparse.ArgumentParser(description="Compare PDF files with the Word files of the same name beside them")
    parser.add_argument("folder", type=Path)
    given = parser.parse_args()
    paths = [path for path in sorted(given.folder.glob("*.pdf")) if path.with_suffix(".docx").exists()]
    with ThreadPoolExecutor(3) as pool:
        for name, count, found, ordered, extra in pool.map(measure, paths):
            print(f"{name}: {count} words, found {found:.1f}%, in order {ordered:.1f}%")
            print("   not in the Word file:", " ".join(word for word, _ in extra))


if __name__ == "__main__":
    main()
