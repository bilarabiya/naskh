import struct
import subprocess
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).parent
PARTS = 256


def unit(pictures):
    pictures = pictures.astype(np.float32)
    return pictures / np.linalg.norm(pictures, axis=1, keepdims=True)


def main():
    data = np.load(HERE / "shapes.npz")
    letters, digits = unit(data["pictures"]), unit(data["digit_pictures"])
    _, axes = np.linalg.eigh((letters.T @ letters + digits.T @ digits).astype(np.float64))
    basis = axes[:, ::-1][:, :PARTS].T.astype(np.float32)
    texts = "\n".join(data["texts"].tolist()).encode()
    places = data["digit_kinds"].astype(int) * 10 + data["digit_values"]
    rows = (
        basis, letters @ basis.T, data["traits"].astype(np.float32), data["labels"].astype(np.uint8),
        digits @ basis.T, data["digit_traits"].astype(np.float32), places.astype(np.uint8),
    )
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder, "shapes.bin")
        with open(path, "wb") as out:
            out.write(struct.pack("<5I", len(texts), PARTS, PARTS, len(letters), len(digits)) + texts)
            for row in rows:
                out.write(row.tobytes())
        command = ["cargo", "run", "--release", "--quiet", "--example", "pack", "--", path, "teach/words.tsv", "data/naskh.bin"]
        subprocess.run(command, cwd=HERE.parent, check=True)


if __name__ == "__main__":
    main()
