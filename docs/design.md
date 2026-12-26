# naskh: clean Arabic text from PDF files

## The problem

Many Arabic PDF files look right on the screen, but the text copied or extracted from them is broken. The file keeps a list that says which letter each drawn shape stands for, and in Arabic files that list is often wrong: a letter is recorded as a space, as another letter, or a pair of letters is recorded in reverse. Search, copying, screen readers and archives all depend on that list.

## What it does

`naskh file.pdf -o file.txt` writes the text of the file. A word the program is not sure of is followed by `[؟]`. `--plain` leaves the marks out, and `-p 10-20` reads only some pages.

Goals: right letters, words kept whole, lines in reading order, and no silent guesses where doubt can be seen.

Not in this version: scanned pages, tables kept as tables, vowel marks restored where the file lost them, and any window or web page.

## How it decides

Every shape in a file has its own number and its own drawing, even when the recorded letter is wrong. So the program solves each shape once for the whole file, from four witnesses:

1. The letter table inside the embedded font, when it is still there. It is almost always right.
2. The drawing of the shape, compared with 47,472 drawings learned from 81 free fonts (GPL and OFL).
3. The words. A choice that turns the words of the file into known words wins over one that does not.
4. The recorded letter. It is trusted as far as the font earns it, measured by how often its recorded text gives real words.

Some programs, LibreOffice and Chromium among them, also state the right letters beside a group of shapes, in a tag called ActualText. When a group draws one letter, or one shape for a pair, the stated letters are believed before all four witnesses, with their vowel marks. A tag that covers a longer run of shapes is ignored, because it does not say which shape is which letter.

Recorded spaces are also checked. A space with no visible room is doubtful, so both ways of splitting are kept and the one that gives real words wins.

Some fonts, such as Noto Naskh, draw the body of a letter and its dots as separate shapes, so files made by a browser hold bodies without dots. Loose dots, hamzas and maddas are joined to the body they sit on, and the whole drawing is solved as one shape.

Recorded digits are checked against their drawings too. Some files record ٥ as 2 or ٠ as 4. A corrected number is always marked.

When only a few pages are asked for, some neighbouring pages are read as evidence and not written.

## Ways considered

1. Repairing the extracted text afterwards. Rejected: once a letter is recorded as a space, the text alone cannot say which letter it was.
2. Reading the page as a picture. It works for scanned pages too, but it is slow and makes new mistakes in files whose shapes are exact.
3. Solving the shapes, as above. Chosen.

## How it was measured

The files are United Nations documents, which are published both as PDF and as Word, so the right text is known. "Words right" counts the words of the Word file found in the output.

Five sets were used. The first was for building. Each of the other four was run once without having been looked at, and only then used for further fixes.

The last unseen set has 9 files and 118,081 words. Words right: 99.5% on average, 96.2% in the weakest file. On the same files: pdftotext 42.8%, PDFium 44.3%, arafix 44.3%, qalam 87.6%.

The unseen set before it had 8 files. Six gave 99.8% or more, and two gave 84.5% and 86.7% because of false spaces inside words. That was fixed before the last set was run.

After the last set, one more fault was fixed: shapes recorded as Latin letters. The weakest file went from 96.2% to 99.8%. That figure is not from an unseen file.

### Second round

Six new United Nations files, 33,141 words, run once unseen: 99.6% of words right on average, 99.1% in the weakest. On the same files: pdftotext 24.3%, PDFium 25.8%, arafix 25.9%, qalam 59.9%.

Seven files from other publishers (universities and ministries in Saudi Arabia, Egypt and Tunisia, and one guide). They have no Word version, so only the share of words found in the word list could be counted, which does not show a real but wrong word or a wrong number. Three of them were unseen: naskh 98.3% to 98.5%, qalam 96.8% to 98.0%, pdftotext 70.4% to 87.8%. The guide has its letters turned into lines, and no tool finds text in it. Five pages in all were compared with their pictures by eye.

Reading those pages found two silent faults, both fixed since: a pair recorded as one letter («بين» as «بن») and wrong digits in one journal. The digit check was then run on 55 files. It changed 7 digit shapes, all in that journal and all correct.

### Files made by a browser

One text of 1,226 words was printed from Chromium in seven popular web fonts: Almarai, Amiri, Cairo, IBM Plex Sans Arabic, Noto Naskh, Scheherazade New and Tajawal. Its notes were not printed, which leaves about 98.4% as the most that can be found. The program now finds 97.8% to 98.4%. This text was used while fixing, so these are not unseen results. In Noto Naskh, arafix found 6.8%, pdftotext 21.6% and qalam 95.8%.

### The second version

Everything above was measured with the first version, written in Python. The second, one program in Rust, keeps the same rules. How it was moved and compared is in `docs/one-program.md`. On 8 new United Nations files, 48,895 words, run once unseen, both versions found 99.9%.

### Files made by LibreOffice

Until version 0.2.1 every measured file came from Word or a browser, and the stated letters were not read. Real Arabic Word files from the web were turned into PDF by LibreOffice and compared with their own text. Both sets were run unseen. The first then showed one more fault, a full stop between letters read as a letter («م.م.» as «مهمه»), which is fixed, so its figure is no longer from unseen files: before that fix it was 98.2%.

1. 66 files in the fonts a common system has, 109,390 words: version 0.2.0 found 95.5%, version 0.2.1 finds 98.3%, pdftotext 85.2%.
2. 38 files in Noto Naskh and Noto Sans, the Arabic fonts Fedora comes with, 88,895 words: version 0.2.0 found 74.7%, version 0.2.1 finds 99.3%, pdftotext 27.4%.

No file got worse in either set. Of 60 older files, 51 come out exactly as before, and the other nine were made by a browser.

## Known limits

1. Files with a known right text come from one publisher, or were made by LibreOffice or Chromium from a known text. Files from other programs are not measured.
2. The marks miss most errors. On the unseen files they caught 37 of 250 wrong words. They seldom mark a right one: 13 in 33,243.
3. Notes at the foot of a page and side by side columns can come out in a different order from the original.
4. A space can be lost where a line is tight, such as «تطبيقاكاملا».
5. When a file records alef as a quotation mark, as one university journal does, words such as «الفعل» still come out broken.
