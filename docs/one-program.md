# naskh as one program

Written and approved on 2026-12-25.

## Why

The way naskh reads a file is good: 99.5% and 99.6% of words right on files it had not seen. What surrounds it is heavy. It needs Python and 141 MB of libraries in a development folder, 20 pages of a book take 15 seconds and 411 MB of memory, and a book of 342 pages takes a minute and a half.

Measured on 20 pages of one book, using one core: more than half of the time goes to taking the PDF file apart in Python, and most of the rest to comparing each shape with 47,472 learned pictures and to weighing words. None of this is hard work for a compiled program.

## What changes for people

1. One file to download, with nothing to install beside it. It works on any Linux system with an Intel or AMD processor.
2. The same command and the same options: `-o`, `-p`, `--plain`, the mark `[؟]`, and the same messages.
3. `dabt add pdf` installs it, and no longer needs Python packages.
4. When pages are only pictures, the message names `kashf`, which reads them.

What is lost: `from naskh.output import convert` for Python programs. The Python version stays in the history under the tag of 0.1.0, and `naskh file.pdf` can be run from any language.

## Targets

1. Words right: no scored file may come out worse than in the Python version.
2. Size: under 8 MB, words and shapes included.
3. Speed: the book of 342 pages in under 10 seconds on the same computer.
4. Memory: under 200 MB on that book.

If the first target is missed the Python version stays. The other three are aims, and the real numbers will be written whatever they are.

## Parts

1. `pages`: opens the file with hayro, the library Kashf already uses (Apache 2.0 or MIT). It gives every letter with its drawing, place, width, recorded letter and font.
2. `shapes`: draws a shape at 96 pixels, makes the 28 by 28 picture and the seven traits, and compares it with the learned ones.
3. `lines`: groups letters into lines and words, and joins loose dots and hamzas to their body.
4. `solve`: chooses the letter of each shape from the four witnesses.
5. `output`: orders mixed Arabic and Latin text, splits and joins words, and marks doubt.
6. `data`: words and shapes in a packed form.

The rules and their numbers move over unchanged. New ideas wait until both versions agree, so that a difference always means a mistake in the move.

## Making the data small

1. Shapes: 13.4 MB today. Keeping 64 numbers for each picture instead of 784 keeps 95.7% of it on average and takes 3 MB. Pictures that change no answer can then be dropped. The choice is made on the letters of the measuring files, not on this average.
2. Words: 3.2 MB as text, 0.8 MB when packed.

## How it is checked

1. Step by step against the Python version on the same files: letters and places first, then pictures, lines, chosen letters and final text. Each step is right before the next begins.
2. The 45 United Nations files with a known right text, both versions, word by word.
3. The 7 files from other publishers and the 7 printed by a browser.
4. Broken, locked, empty and cut files, and random damage: a clear message, never a crash.
5. A few new files that neither version has seen, at the very end, run once.
6. The finished program on clean Debian, Ubuntu, Fedora, Arch, Alpine and Void without a network.

## Risks

1. hayro may open some fonts differently from the Python libraries. This is why letters and places are compared first. If it falls short, its font part can be used directly or fixed.
2. Letters drawn by a slightly different method may change a close decision. The learned pictures can be drawn again with the new method, from the same 81 fonts.

## Ways considered

1. Making the Python version faster: the libraries would remain, and so would most of the time.
2. Packing Python and its libraries into one file: easy to install, but large and just as slow.
3. Putting it inside Kashf, as one command for every PDF. Tempting, but Kashf carries 21 MB for reading pictures, and most files do not need it. Both share their code for opening files, so joining them later stays possible.
4. A Rust program of its own, as above. Recommended.

## Order of work

1. `pages`, compared with the Python version on all files. This answers the largest risk first.
2. `shapes` and the packed data.
3. `lines`, `solve`, `output`.
4. Measuring, damage tests, speed.
5. Release build, README, dabt and the website page, shown before anything is published.

## Result

Measured on 2026-12-25, on a computer with 16 threads.

1. Words right: no scored file came out worse. Four came out slightly better and the rest are equal. On 8 new files with 48,895 words, run once, both versions find 99.9%.
2. Time: the book of 342 pages takes 1.0 second instead of 89, and 4.4 seconds when only two threads are allowed.
3. Memory: 272 MB on that book. The aim of 200 MB was missed. With two threads it is 196 MB.
4. Size: 11.3 MB, and 8.1 MB to download. The aim of 8 MB was missed.
5. 600 randomly damaged files: no crash.
6. The same output on clean Debian, Ubuntu 22.04, Fedora, Arch, Alpine and Void without a network.

Shapes keep 256 numbers for each picture, not 64: with 64 or 96, close decisions tipped the wrong way.

Two rules were added. A font's own letter is no longer replaced to make a very rare word, and a mark such as a bracket is only considered when the drawing is close to one.

One word in a university book, «تغويل», was read correctly by the Python version with a mark of doubt, and is now read «تغوبل» without one, 36 times.
